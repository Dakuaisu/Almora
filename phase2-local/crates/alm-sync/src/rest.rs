//! The device transport: `SalesAuthority` over PostgREST RPC (`POST <base>/rpc/<function>`, as
//! Supabase serves it under `/rest/v1`), with the account's JWT as the Bearer token and the
//! project's public API key. The functions check the role claim themselves; refusals arrive as
//! the SQLSTATE codes of the migrations and map to typed errors. No credentials live here.
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use alm_core::Role;
use alm_core::projection::ProjectionBatch;
use alm_core::projection::stored::LIST_EDITS;
use serde_json::{Value, json};

use crate::{AuthorityError, Intent, Lookup, Outcome, PullSince, RequestId, SalesAuthority, wire};

/// The largest answer read (a full projection of 20,000 bills is about 21 MB).
const MAX_ANSWER_BYTES: u64 = 512 * 1024 * 1024;

/// The overall time limit of a full projection pull.
const FULL_PULL_LIMIT: Duration = Duration::from_secs(180);

/// The overall time limit of filling an empty server: a whole shop goes up in one request and the
/// server may work on it for 150 seconds.
const FILL_LIMIT: Duration = Duration::from_secs(180);

#[derive(Clone)]
pub struct RestAuthority {
    base: String,
    apikey: String,
    /// The JWT presented for each role this device may act as.
    tokens: Vec<(Role, String)>,
    /// This device's identity, sent as `x-alm-device` for the authority's activity log.
    device: String,
    agent: ureq::Agent,
    /// Set once the server has no `pull_changes` that takes a format; clones share it.
    no_format: Arc<AtomicBool>,
}

impl RestAuthority {
    /// `base` is the PostgREST root (e.g. `http://127.0.0.1:3000` or a Supabase project's
    /// `https://<ref>.supabase.co/rest/v1`); `apikey` is the public (anon) key.
    pub fn new(base: &str, apikey: &str) -> Self {
        let agent = crate::http::agent(Duration::from_secs(20));
        Self {
            base: base.trim_end_matches('/').to_owned(),
            apikey: apikey.to_owned(),
            tokens: Vec::new(),
            device: String::new(),
            agent,
            no_format: Arc::default(),
        }
    }

    /// Presents `jwt` when acting as `role`.
    #[must_use]
    /// The PostgREST root this authority sends to.
    pub fn base(&self) -> &str {
        &self.base
    }

    pub fn with_token(mut self, role: Role, jwt: &str) -> Self {
        self.tokens.retain(|(r, _)| *r != role);
        self.tokens.push((role, jwt.to_owned()));
        self
    }

    /// Replaces the JWT presented as `role` (a refreshed session token).
    pub fn set_token(&mut self, role: Role, jwt: &str) {
        self.tokens.retain(|(r, _)| *r != role);
        self.tokens.push((role, jwt.to_owned()));
    }

    /// The JWT currently presented as `role`, if any.
    pub fn token(&self, role: Role) -> Option<&str> {
        self.tokens
            .iter()
            .find(|(r, _)| *r == role)
            .map(|(_, t)| t.as_str())
    }

    /// Names this device in every request (`x-alm-device`).
    #[must_use]
    pub fn with_device(mut self, device: &str) -> Self {
        device.clone_into(&mut self.device);
        self
    }

    /// Calls one RPC function as `role`. A role without a token cannot send a request.
    ///
    /// # Errors
    /// The function's refusal as a typed error; `Unavailable` when no answer arrived.
    pub fn rpc(&self, role: Role, function: &str, args: &Value) -> Result<Value, AuthorityError> {
        let (status, value) = self.answer_within(role, function, args, None)?;
        accepted(status, value)
    }

    /// The status and body of one call, with its own overall time limit instead of the agent's
    /// 20 seconds.
    fn answer_within(
        &self,
        role: Role,
        function: &str,
        args: &Value,
        limit: Option<Duration>,
    ) -> Result<(u16, Value), AuthorityError> {
        let token = self
            .tokens
            .iter()
            .find(|(r, _)| *r == role)
            .map(|(_, t)| t)
            .ok_or(AuthorityError::SignedOut)?;
        let mut request = self.agent.post(&format!("{}/rpc/{function}", self.base));
        if let Some(limit) = limit {
            request = request.config().timeout_global(Some(limit)).build();
        }
        let mut response = request
            .header("apikey", &self.apikey)
            .header("Authorization", &format!("Bearer {token}"))
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .header("x-alm-device", &self.device)
            .send(args.to_string())
            .map_err(|err| {
                if crate::http::is_not_sent(&err) {
                    AuthorityError::NotSent
                } else {
                    AuthorityError::Unavailable
                }
            })?;
        let status = response.status().as_u16();
        // ureq reads at most 10 MB by default; a shop's full projection is larger.
        let body = response
            .body_mut()
            .with_config()
            .limit(MAX_ANSWER_BYTES)
            .read_to_string()
            .map_err(|_| AuthorityError::Unavailable)?;
        let value: Value = if body.trim().is_empty() {
            Value::Null
        } else {
            match serde_json::from_str(&body) {
                Ok(value) => value,
                Err(_) if matches!(status, 401 | 403) => Value::Null,
                Err(_) => return Err(AuthorityError::Unavailable),
            }
        };
        Ok((status, value))
    }

    /// Pulls changes with an explicit overall time limit.
    ///
    /// # Errors
    /// As [`SalesAuthority::pull`].
    pub fn pull_within(
        &self,
        role: Role,
        since: Option<PullSince>,
        limit: Duration,
    ) -> Result<ProjectionBatch, AuthorityError> {
        let started = Instant::now();
        let mut args = json!({
            "p_checkpoint": since.map(|s| s.checkpoint),
            "p_role": wire::role_claim(role),
            "p_as_of_ms": since.map(|s| s.as_of_ms),
        });
        if !self.no_format.load(Ordering::Relaxed) {
            args["p_format"] = json!(LIST_EDITS);
        }
        let (mut status, mut value) =
            self.answer_within(role, "pull_changes", &args, Some(limit))?;
        // PostgREST finds a function by its argument names: a server from before the format has
        // none for these, and answers the request that names no format.
        if status == 404
            && value["code"] == "PGRST202"
            && args
                .as_object_mut()
                .is_some_and(|args| args.remove("p_format").is_some())
        {
            let left = limit
                .checked_sub(started.elapsed())
                .filter(|left| !left.is_zero())
                .ok_or(AuthorityError::Unavailable)?;
            (status, value) = self.answer_within(role, "pull_changes", &args, Some(left))?;
            if (200..=299).contains(&status) {
                self.no_format.store(true, Ordering::Relaxed);
            }
        }
        wire::decode_batch(&accepted(status, value)?, role)
    }
}

/// The body of an accepted call, or its refusal.
fn accepted(status: u16, value: Value) -> Result<Value, AuthorityError> {
    match status {
        200..=299 => Ok(value),
        _ => Err(refusal(status, &value)),
    }
}

/// A non-2xx answer: the function's SQLSTATE when there is one, else by HTTP status. A server
/// error without a code may have committed, so it stays unknown.
fn refusal(status: u16, value: &Value) -> AuthorityError {
    match value["code"].as_str() {
        Some(code) if code.starts_with("ALM") || code == "42501" => {
            wire::refusal(code, value["message"].as_str().unwrap_or_default())
        }
        // PostgREST's JWT errors: PGRST301 invalid, PGRST302 none sent, PGRST303 expired or a
        // claim not valid.
        Some("PGRST301" | "PGRST302" | "PGRST303") => AuthorityError::SignedOut,
        _ => match status {
            401 | 403 => AuthorityError::GatewayAuth,
            400 | 404 | 409 | 422 => AuthorityError::Invalid,
            _ => AuthorityError::Unavailable,
        },
    }
}

impl SalesAuthority for RestAuthority {
    fn submit(
        &mut self,
        role: Role,
        request: &RequestId,
        intent: &Intent,
    ) -> Result<Outcome, AuthorityError> {
        let (function, terms) = wire::command(intent);
        let limit = matches!(intent, Intent::FillFromBackup(_)).then_some(FILL_LIMIT);
        let (status, value) = self.answer_within(
            role,
            function,
            &json!({"p_request_id": request.as_str(), "p_terms": terms}),
            limit,
        )?;
        wire::outcome(&accepted(status, value)?)
    }

    fn status(&self, role: Role, request: &RequestId) -> Result<Option<Outcome>, AuthorityError> {
        let value = self.rpc(
            role,
            "request_status",
            &json!({"p_request_id": request.as_str()}),
        )?;
        wire::status(&value)
    }

    fn lookup(
        &self,
        role: Role,
        request: &RequestId,
        intent: &Intent,
    ) -> Result<Lookup, AuthorityError> {
        let (function, terms) = wire::lookup_terms(intent);
        let value = self.rpc(
            role,
            "request_lookup",
            &json!({"p_request_id": request.as_str(), "p_command": function, "p_terms": terms}),
        )?;
        wire::lookup(&value)
    }

    fn allocate_gst_number(&mut self, role: Role, bill_id: &str) -> Result<u64, AuthorityError> {
        self.rpc(
            role,
            "allocate_gst_bill_number",
            &json!({"p_bill_id": bill_id}),
        )?
        .as_u64()
        .ok_or(AuthorityError::Invalid)
    }

    fn pull(
        &self,
        role: Role,
        since: Option<PullSince>,
    ) -> Result<ProjectionBatch, AuthorityError> {
        // From a checkpoint the authority answers with the changes since it (or everything when
        // the checkpoint is older than its change history or for another role). A shop's full
        // projection is tens of megabytes: either answer gets more time than a command.
        self.pull_within(role, since, FULL_PULL_LIMIT)
    }
}
