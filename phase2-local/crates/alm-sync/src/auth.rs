//! A person's session with the hosted auth service (GoTrue, as Supabase serves it under
//! `/auth/v1`): password sign-in, refresh and sign-out. The access token is the JWT the REST
//! authority presents; the role the device acts as is read from that token's `app_metadata`,
//! which only an admin or service call can set. Tokens live in memory only.
use std::time::Duration;

use alm_core::Role;
use serde_json::{Value, json};

/// Seconds before expiry at which [`GoTrueSession::access_token`] refreshes.
const REFRESH_MARGIN: u64 = 75;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AuthError {
    /// The service refused: wrong email or password, or a refresh token that was revoked or
    /// used up (sign in again). Carries the service's message.
    Refused(String),
    /// No answer from the service.
    Unavailable,
    /// The answer was not a session.
    Invalid,
}

pub struct GoTrueSession {
    base: String,
    apikey: String,
    access: String,
    refresh: String,
    expires_at: u64,
    user: String,
    email: String,
    /// The role last confirmed by the server, used before a fresh access token is fetched.
    confirmed_role: Option<Role>,
    agent: ureq::Agent,
}

impl std::fmt::Debug for GoTrueSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GoTrueSession")
            .field("base", &self.base)
            .field("user", &self.user)
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub struct RefreshCall {
    base: String,
    apikey: String,
    refresh: String,
    agent: ureq::Agent,
}

impl RefreshCall {
    pub fn refresh_token(&self) -> &str {
        &self.refresh
    }

    /// Sends the refresh grant without holding app state.
    ///
    /// # Errors
    /// [`AuthError`]; `Refused` when the refresh token was revoked or used up.
    pub fn send(&self) -> Result<Refreshed, AuthError> {
        let answer = post_json(
            &self.agent,
            &self.base,
            &self.apikey,
            "/token?grant_type=refresh_token",
            None,
            &json!({"refresh_token": self.refresh}),
        )?;
        parse_session(&answer)
    }
}

#[derive(Clone, Eq, PartialEq)]
pub struct Refreshed {
    access: String,
    refresh: String,
    expires_at: u64,
    user: String,
    email: String,
}

impl std::fmt::Debug for Refreshed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Refreshed")
            .field("user", &self.user)
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}

impl Refreshed {
    pub fn role(&self) -> Option<Role> {
        token_role(&self.access)
    }
}

fn agent() -> ureq::Agent {
    crate::http::agent(Duration::from_secs(20))
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl GoTrueSession {
    /// Signs in with email and password. `base` is the auth root (`http://127.0.0.1:9999`, or a
    /// Supabase project's `https://<ref>.supabase.co/auth/v1`); `apikey` its public key.
    ///
    /// # Errors
    /// [`AuthError`].
    pub fn sign_in(
        base: &str,
        apikey: &str,
        email: &str,
        password: &str,
    ) -> Result<Self, AuthError> {
        let mut session = Self {
            base: base.trim_end_matches('/').to_owned(),
            apikey: apikey.to_owned(),
            access: String::new(),
            refresh: String::new(),
            expires_at: 0,
            user: String::new(),
            email: String::new(),
            confirmed_role: None,
            agent: agent(),
        };
        let answer = post_json(
            &session.agent,
            &session.base,
            &session.apikey,
            "/token?grant_type=password",
            None,
            &json!({"email": email, "password": password}),
        )?;
        let refreshed = parse_session(&answer)?;
        session.apply_refresh(refreshed)?;
        Ok(session)
    }

    /// Rebuilds a stored session for offline startup with no access token yet, so it counts as
    /// expired until the background refresh succeeds. `role` is the role the server last
    /// confirmed.
    pub fn from_stored(
        base: &str,
        apikey: &str,
        refresh_token: &str,
        user: &str,
        email: &str,
        role: Role,
    ) -> Self {
        Self {
            base: base.trim_end_matches('/').to_owned(),
            apikey: apikey.to_owned(),
            access: String::new(),
            refresh: refresh_token.to_owned(),
            expires_at: 0,
            user: user.to_owned(),
            email: email.to_owned(),
            confirmed_role: Some(role),
            agent: agent(),
        }
    }

    /// The current access token without triggering a network refresh.
    pub fn current_access_token(&self) -> &str {
        &self.access
    }

    /// The current refresh token, for the platform credential store (it changes on every
    /// refresh).
    pub fn refresh_token(&self) -> &str {
        &self.refresh
    }

    /// True once the access token is within the refresh margin of expiry at `now`.
    pub const fn needs_refresh_at(&self, now: u64) -> bool {
        now.saturating_add(REFRESH_MARGIN) >= self.expires_at
    }

    pub fn needs_refresh(&self) -> bool {
        self.needs_refresh_at(now())
    }

    /// True once the access token has reached expiry at `now`.
    pub const fn is_expired_at(&self, now: u64) -> bool {
        now >= self.expires_at
    }

    pub fn is_expired(&self) -> bool {
        self.is_expired_at(now())
    }

    /// Captures the refresh request so it can be sent without holding app state.
    pub fn prepare_refresh(&self) -> RefreshCall {
        RefreshCall {
            base: self.base.clone(),
            apikey: self.apikey.clone(),
            refresh: self.refresh.clone(),
            agent: self.agent.clone(),
        }
    }

    /// Installs a completed refresh result on this session.
    ///
    /// # Errors
    /// `Refused` if the refreshed token names a different user than this session.
    pub fn apply_refresh(&mut self, refreshed: Refreshed) -> Result<&str, AuthError> {
        if !self.user.is_empty() && refreshed.user != self.user {
            return Err(AuthError::Refused("session user changed".into()));
        }
        self.access = refreshed.access;
        self.refresh = refreshed.refresh;
        self.expires_at = refreshed.expires_at;
        self.user = refreshed.user;
        self.email = refreshed.email;
        self.confirmed_role = token_role(&self.access);
        Ok(&self.access)
    }

    /// Exchanges the refresh token for a new access token (and refresh token).
    ///
    /// # Errors
    /// [`AuthError`]; `Refused` when the refresh token was revoked (signed out elsewhere).
    pub fn refresh(&mut self) -> Result<(), AuthError> {
        self.renew_access_token().map(drop)
    }

    /// Refreshes the session and returns the newly issued token regardless of local clock skew.
    ///
    /// # Errors
    /// As [`Self::refresh`].
    pub fn renew_access_token(&mut self) -> Result<&str, AuthError> {
        let refreshed = self.prepare_refresh().send()?;
        self.apply_refresh(refreshed)
    }

    /// The access token, refreshed before expiry with room for a slow device clock.
    ///
    /// # Errors
    /// As [`Self::refresh`].
    pub fn access_token_at(&mut self, now: u64) -> Result<&str, AuthError> {
        if self.needs_refresh_at(now) {
            self.refresh()?;
        }
        Ok(&self.access)
    }

    /// [`Self::access_token_at`] with the wall clock.
    ///
    /// # Errors
    /// As [`Self::refresh`].
    pub fn access_token(&mut self) -> Result<&str, AuthError> {
        self.access_token_at(now())
    }

    /// Ends the session at the service (its refresh tokens are revoked).
    ///
    /// # Errors
    /// [`AuthError`]; the session is dropped either way.
    pub fn sign_out(mut self) -> Result<(), AuthError> {
        self.access_token()?;
        post_json(
            &self.agent,
            &self.base,
            &self.apikey,
            "/logout",
            Some(&self.access),
            &json!({}),
        )
        .map(|_| ())
    }

    /// The role the token grants (`app_metadata.role`), or the last confirmed role while no
    /// access token has been fetched yet.
    pub fn role(&self) -> Option<Role> {
        if self.access.is_empty() {
            self.confirmed_role
        } else {
            token_role(&self.access)
        }
    }

    /// The signed-in user's ID (the token's subject).
    pub fn user_id(&self) -> &str {
        &self.user
    }

    pub fn email(&self) -> &str {
        &self.email
    }

    /// When the access token expires (seconds since the epoch).
    pub const fn expires_at(&self) -> u64 {
        self.expires_at
    }
}

fn post_json(
    agent: &ureq::Agent,
    base: &str,
    apikey: &str,
    path: &str,
    bearer: Option<&str>,
    body: &Value,
) -> Result<Value, AuthError> {
    let mut request = agent
        .post(&format!("{base}{path}"))
        .header("apikey", apikey)
        .header("Content-Type", "application/json");
    if let Some(token) = bearer {
        request = request.header("Authorization", &format!("Bearer {token}"));
    }
    let mut response = request
        .send(body.to_string())
        .map_err(|_| AuthError::Unavailable)?;
    let status = response.status().as_u16();
    if matches!(status, 408 | 425 | 429 | 500..=599) {
        return Err(AuthError::Unavailable);
    }
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|_| AuthError::Unavailable)?;
    let value = if text.trim().is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&text).map_err(|_| AuthError::Unavailable)?
    };
    match status {
        200..=299 => Ok(value),
        400..=499 => {
            let reason = ["error_description", "msg", "message", "error"]
                .iter()
                .find_map(|k| value[*k].as_str());
            if path.ends_with("grant_type=refresh_token") && !refresh_refused(&value, reason) {
                return Err(AuthError::Unavailable);
            }
            Err(reason.map_or(AuthError::Unavailable, |s| AuthError::Refused(s.to_owned())))
        }
        _ => Err(AuthError::Unavailable),
    }
}

fn parse_session(answer: &Value) -> Result<Refreshed, AuthError> {
    let (Some(access), Some(refresh)) = (
        answer["access_token"].as_str().filter(|s| !s.is_empty()),
        answer["refresh_token"].as_str().filter(|s| !s.is_empty()),
    ) else {
        return Err(AuthError::Invalid);
    };
    let claims = token_claims(access).ok_or(AuthError::Invalid)?;
    let user = claims["sub"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or(AuthError::Invalid)?;
    let expires_at = answer["expires_at"]
        .as_u64()
        .or_else(|| claims["exp"].as_u64())
        .ok_or(AuthError::Invalid)?;
    Ok(Refreshed {
        access: access.to_owned(),
        refresh: refresh.to_owned(),
        expires_at,
        user: user.to_owned(),
        email: claims["email"].as_str().unwrap_or_default().to_owned(),
    })
}

fn refresh_refused(value: &Value, reason: Option<&str>) -> bool {
    matches!(value["error_code"].as_str(), Some(
        "refresh_token_not_found" | "refresh_token_already_used" | "session_not_found"
        | "session_expired" | "user_not_found" | "user_banned"
    )) || value["error"].as_str() == Some("invalid_grant")
        // Older GoTrue releases return only a description.
        || reason.is_some_and(|s| s == "Invalid Refresh Token" || s.starts_with("Invalid Refresh Token:"))
}

/// The role a JWT's `app_metadata.role` grants; `user_metadata` is never read.
pub fn token_role(jwt: &str) -> Option<Role> {
    match token_claims(jwt)?["app_metadata"]["role"].as_str()? {
        "owner" => Some(Role::Owner),
        "manager" => Some(Role::Manager),
        _ => None,
    }
}

/// A JWT's claims (its payload), unverified: the authority verifies the signature.
pub fn token_claims(jwt: &str) -> Option<Value> {
    let payload = jwt.split('.').nth(1)?;
    serde_json::from_slice(&base64url_decode(payload)?).ok()
}

/// The bytes of base64 text, in the alphabet of URLs or the ordinary one.
pub fn base64url_decode(text: &str) -> Option<Vec<u8>> {
    let mut bits = 0_u32;
    let mut count = 0;
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    for byte in text.bytes().filter(|b| *b != b'=') {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => return None,
        };
        bits = (bits << 6) | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push(u8::try_from((bits >> count) & 0xff).ok()?);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_role_comes_from_app_metadata_only() {
        let token = |claims: &str| {
            let encode = |bytes: &[u8]| {
                const A: &[u8; 64] =
                    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
                let mut out = String::new();
                for chunk in bytes.chunks(3) {
                    let n = chunk.iter().fold(0_u32, |n, b| (n << 8) | u32::from(*b))
                        << (8 * (3 - chunk.len()));
                    for i in 0..=chunk.len() {
                        out.push(char::from(A[((n >> (18 - 6 * i)) & 63) as usize]));
                    }
                }
                out
            };
            format!("e30.{}.sig", encode(claims.as_bytes()))
        };
        assert_eq!(
            token_role(&token(r#"{"app_metadata":{"role":"owner"}}"#)),
            Some(Role::Owner)
        );
        assert_eq!(
            token_role(&token(
                r#"{"app_metadata":{"role":"manager"},"user_metadata":{"role":"owner"}}"#
            )),
            Some(Role::Manager)
        );
        assert_eq!(
            token_role(&token(r#"{"user_metadata":{"role":"owner"}}"#)),
            None
        );
        assert_eq!(token_role("not a token"), None);
        assert_eq!(base64url_decode("aGk"), Some(b"hi".to_vec()));
    }
}
