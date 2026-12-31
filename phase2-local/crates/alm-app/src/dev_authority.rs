//! DEVELOPMENT ONLY: an Owner may point this device at a REST authority (a local PostgREST over
//! the migrated schema, with its GoTrue auth service) instead of the built-in simulation. The
//! REST and auth URLs and the public key are kept in this device's data folder; each person
//! then signs in with their own email and password and the role comes only from their token.
//! Access tokens stay in memory; only the refresh token is kept, in the platform credential
//! store (`credentials`). Never put real credentials in the repository.
use std::path::Path;

use crate::ipc::State;
use alm_core::Role;
use alm_sync::{AuthError, GoTrueSession, RestAuthority, SalesAuthority};

use crate::bill_entry::question::Next;
use crate::gst_print::esc;
use crate::{AppState, Trial, text, with};

#[path = "hosted_config.rs"]
mod hosted_config;
pub(crate) use hosted_config::startup_config;

/// Three lines: REST URL, auth URL, public key. No token is ever written.
const FILE: &str = "rest-authority.txt";

/// The REST authority this device signs in to.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RestConfig {
    pub(crate) url: String,
    pub(crate) auth: String,
    pub(crate) apikey: String,
}

const URL_RULE: &str = "Enter HTTPS server and sign-in URLs (HTTP is allowed only on loopback).";

impl RestConfig {
    /// A server on this computer: only a developer has one.
    fn is_development(&self) -> bool {
        self.url.starts_with("http://")
    }
}

fn checked_base(input: &str) -> Result<tauri::Url, String> {
    if input.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(URL_RULE.into());
    }
    let url = tauri::Url::parse(input).map_err(|_| URL_RULE)?;
    let allowed = matches!(
        (url.scheme(), url.host_str()),
        ("https", Some(_)) | ("http", Some("127.0.0.1" | "[::1]" | "localhost"))
    );
    if !allowed
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(URL_RULE.into());
    }
    Ok(url)
}

pub(crate) fn read(device_root: &Path) -> Result<Option<RestConfig>, String> {
    let body = match std::fs::read_to_string(device_root.join(FILE)) {
        Ok(body) => body,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(text(error)),
    };
    let mut lines = body.lines();
    let (url, auth) = (
        lines.next().unwrap_or_default(),
        lines.next().unwrap_or_default(),
    );
    let url = checked_base(url)?;
    let auth = checked_base(auth)?;
    Ok(Some(RestConfig {
        url: url.as_str().trim_end_matches('/').into(),
        auth: auth.as_str().trim_end_matches('/').into(),
        apikey: lines.next().unwrap_or_default().into(),
    }))
}

#[cfg(test)]
#[test]
fn development_connections_require_encryption_off_device() {
    let root = crate::screen_tests::Root::new("authority-base-policy");
    let mut trial = Trial::open(&root.0, None).unwrap();
    for (rest, auth) in [
        ("http://192.0.2.1:3000", "http://127.0.0.1:9"),
        (
            "https://authority.example.test/rest/v1",
            "http://192.0.2.1:9999",
        ),
    ] {
        assert!(trial.settings_rest(&RestForm::new(rest, auth, "")).is_err());
    }
    trial
        .settings_rest(&RestForm::new(
            "http://[::1]:3000",
            "https://authority.example.test/auth/v1",
            "",
        ))
        .unwrap();
    assert!(trial.signed_out()); // only configuration; no network traffic
    std::fs::write(
        root.0.join(FILE),
        "http://192.0.2.1:3000\nhttp://127.0.0.1:9\n",
    )
    .unwrap();
    assert!(read(&root.0).is_err());
}

/// This device install's identity: in its request IDs and the authority's activity log. Made
/// once, kept in the device data folder (`device-id.txt`) across restarts and restores; an ID
/// made by an earlier build is kept as it is.
pub(crate) fn device_id(device_root: &Path) -> Result<String, String> {
    let path = device_root.join("device-id.txt");
    if let Ok(id) = std::fs::read_to_string(&path) {
        let id = id.trim();
        if alm_sync::RequestId::new(id).is_ok() && id.len() <= 32 && !id.contains(':') {
            return Ok(id.to_owned());
        }
    }
    let id = format!("dev-{:016x}", random_u64());
    std::fs::write(&path, format!("{id}\n")).map_err(text)?;
    Ok(id)
}

/// 64 random bits from std only: the process's randomly keyed `RandomState` hashers over the
/// time, the process ID and a stack address.
pub(crate) fn random_u64() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let marker = 0u8;
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u128(nanos);
    hasher.write_u32(std::process::id());
    hasher.write_usize(std::ptr::addr_of!(marker) as usize);
    let first = hasher.finish();
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u64(first);
    hasher.write_u128(nanos);
    first ^ hasher.finish().rotate_left(29)
}

/// The Settings card (Owner only) that chooses the server, for development: a shop whose server
/// is set up sees its address, which the sidebar leaves out, and what concerns its sign-in.
pub(crate) fn card(
    config: Option<&RestConfig>,
    signed_in: Option<(&str, Role)>,
    not_remembered: bool,
) -> String {
    let remember = if not_remembered && signed_in.is_some() {
        NOT_REMEMBERED
    } else {
        ""
    };
    if let Some(config) = config.filter(|c| !c.is_development()) {
        return format!(
            r#"<div class="card" style="margin-bottom:14px"><div class="sectit">Server</div><p class="help">This device works with the server at <b>{}</b>.</p></div>"#,
            esc(&config.url)
        ) + &crate::views::notice(remember);
    }
    let status = match (config, signed_in) {
        (None, _) => "Using the built-in simulation.".to_owned(),
        (Some(c), Some((email, role))) => format!(
            "Using the server at <b>{}</b>, signed in as <b>{}</b> ({}).",
            esc(&c.url),
            esc(email),
            role_name(role)
        ),
        (Some(c), None) => format!("Using the server at <b>{}</b>.", esc(&c.url)),
    };
    let (url_input, code_input) = (crate::views::URL_INPUT, crate::views::CODE_INPUT);
    let (url, auth) = config.map_or(("", ""), |c| (&c.url, &c.auth));
    format!(
        r#"<div class="card" style="margin-bottom:14px"><div class="sectit">🧪 Development server</div><p class="help">Development only, this device only: work with a server instead of the built-in simulation; each person then signs in with their own account and their role comes from the server. Never enter real credentials. {status} {remember}</p><form data-action="settings_rest" data-payload="terms"><div class="f2"><div><label>Server (REST) URL <input class="inp" name="url"{url_input} placeholder="http://127.0.0.1:3000" value="{}"></label></div><div><label>Sign-in (auth) URL <input class="inp" name="auth"{url_input} placeholder="http://127.0.0.1:9999" value="{}"></label></div></div><div class="field"><label>API key <input class="inp" name="apikey"{code_input} placeholder="public (anon) key"></label></div><div class="row"><button class="btn primary" type="submit">Use this server</button><button class="btn" type="button" data-action="settings_rest_off">Use the built-in simulation</button></div></form></div>"#,
        esc(url),
        esc(auth)
    )
}

const fn role_name(role: Role) -> &'static str {
    match role {
        Role::Owner => "Owner",
        Role::Manager => "Manager",
    }
}

/// The sign-in screen shown for every tab while this device uses a REST authority and nobody
/// is signed in. The role is never chosen here: it comes from the account's token.
pub(crate) fn login_screen(config: &RestConfig, message: &str) -> String {
    let (email_input, password_input) = (crate::views::EMAIL_INPUT, crate::views::PASSWORD_INPUT);
    format!(
        r#"<div class="card" style="max-width:420px;margin:24px auto"><div class="sectit">Sign in</div><p class="help">{}Sign in with your own account; what you may do comes from the role the Owner gave it. This device keeps you signed in until you sign out.</p>{}<form data-action="rest_login" data-payload="terms"><div class="field"><label>Email <input class="inp" name="email"{email_input} autocomplete="username" required></label></div><div class="field"><label>Password <input class="inp" name="password"{password_input} autocomplete="current-password" required></label></div><div class="row"><button class="btn primary" type="submit">Sign in</button></div></form></div>"#,
        if config.is_development() {
            format!("Development server <b>{}</b>. ", esc(&config.url))
        } else {
            String::new()
        },
        if message.is_empty() {
            String::new()
        } else {
            format!(r#"<div class="help" role="status">{}</div>"#, esc(message))
        }
    )
}

/// The offline lock screen shown once the device has gone past its offline viewing limit, its
/// clock moved backwards, or nothing was ever received. No shop figures, names or drafts appear.
pub(crate) fn locked_screen(lock: crate::device::OfflineLock, utc_offset_minutes: i32) -> String {
    let reason = match lock {
        crate::device::OfflineLock::ClockBack => {
            "This device's date or time looks wrong (earlier than the server's last answer). Check the device clock, or connect to the internet and this screen will open by itself.".to_owned()
        }
        crate::device::OfflineLock::Expired { since_ms } => format!(
            "There has been no answer from the server since {}. Connect to the internet to continue; this screen opens by itself as soon as the server answers.",
            esc(&alm_core::projection::activity_time(
                since_ms,
                utc_offset_minutes
            ))
        ),
        crate::device::OfflineLock::Empty => "This device has not received the shop's data yet. Connect to the internet to continue; this screen opens by itself as soon as the server answers.".to_owned(),
    };
    format!(
        r#"<div class="card" style="max-width:440px;margin:24px auto" role="status"><div class="sectit">Connection needed</div><p class="help" style="margin:8px 0 14px">{reason}</p><div class="row" style="gap:8px;margin-top:12px"><button class="btn primary" type="button" data-action="sync_now">Check again</button><button class="btn" type="button" data-action="rest_logout">Sign out / switch account</button></div></div>"#
    )
}

/// A new standalone GST bill's number from the authority in use (the fields apart, so a form
/// borrowed from the trial can stay open).
pub(crate) fn allocate_gst(
    rest: &mut Option<RestAuthority>,
    local: &mut alm_sync::LocalAuthority,
    bill: u64,
) -> Result<u64, alm_sync::AuthorityError> {
    let key = alm_sync::gst_bill_key(bill);
    match rest {
        Some(rest) => rest.allocate_gst_number(Role::Owner, &key),
        None => local.allocate_gst_number(Role::Owner, &key),
    }
}

#[derive(serde::Deserialize)]
pub struct RestForm {
    url: String,
    #[serde(default)]
    auth: String,
    #[serde(default)]
    apikey: String,
}

#[cfg(test)]
impl RestForm {
    pub(crate) fn new(url: &str, auth: &str, apikey: &str) -> Self {
        Self {
            url: url.into(),
            auth: auth.into(),
            apikey: apikey.into(),
        }
    }
}

#[derive(serde::Deserialize)]
pub struct LoginForm {
    email: String,
    password: String,
}

#[cfg(test)]
impl LoginForm {
    pub(crate) fn new(email: &str, password: &str) -> Self {
        Self {
            email: email.into(),
            password: password.into(),
        }
    }
}

pub(crate) const SESSION_ENDED: &str = "Your session ended: sign in again.";
pub(crate) const RENEWAL_IN_PROGRESS: &str = "Renewing your sign-in — press again in a moment.";

/// Non-secret session metadata kept next to the device files so launch can open offline
/// without waiting for the sign-in service. The refresh token stays in the credential store.
/// Stored as four newline-separated lines: account ID, role, email, and `last_answered_ms`.
#[derive(Clone, Debug)]
struct SignedInRecord {
    account: String,
    role: String,
    email: String,
    last_answered_ms: u64,
}

impl SignedInRecord {
    fn encode(&self) -> Result<String, String> {
        if self.account.is_empty()
            || self.account.contains(['\n', '\r'])
            || self.role.contains(['\n', '\r'])
            || self.email.contains(['\n', '\r'])
        {
            return Err("Invalid sign-in metadata.".into());
        }
        Ok(format!(
            "{}\n{}\n{}\n{}\n",
            self.account, self.role, self.email, self.last_answered_ms
        ))
    }

    fn decode(raw: &str) -> Option<Self> {
        let mut lines = raw.lines();
        let account = lines.next()?;
        let role = lines.next()?;
        let email = lines.next()?;
        let last_answered_ms = lines.next()?.parse().ok()?;
        if lines.next().is_some() || account.is_empty() || !matches!(role, "owner" | "manager") {
            return None;
        }
        Some(Self {
            account: account.to_owned(),
            role: role.to_owned(),
            email: email.to_owned(),
            last_answered_ms,
        })
    }
}

const SIGNED_IN_TMP: &str = "signed-in-account.txt.tmp";

/// Reads the account ID from `signed-in-account.txt`, accepting either the four-line record or
/// an earlier build's plain account ID line (for cleanup).
pub(crate) fn saved_account_id(device_root: &Path) -> std::io::Result<Option<String>> {
    match std::fs::read_to_string(device_root.join(SIGNED_IN)) {
        Ok(raw) => {
            if let Some(record) = SignedInRecord::decode(&raw) {
                return Ok(Some(record.account));
            }
            let trimmed = raw.trim();
            if !trimmed.is_empty() && !trimmed.contains(['\n', '\r']) {
                return Ok(Some(trimmed.to_owned()));
            }
            Ok(None)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub(crate) fn write_atomic(path: &Path, tmp: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write as _;
    let mut file = std::fs::File::create(tmp).map_err(text)?;
    file.write_all(bytes).map_err(text)?;
    file.sync_all().map_err(text)?;
    drop(file);
    std::fs::rename(tmp, path).map_err(text)
}

/// The account signed in last (non-secret metadata): whose refresh token to open with.
pub(crate) const SIGNED_IN: &str = "signed-in-account.txt";
/// Shown when the platform credential store refused the refresh token.
pub(crate) const NOT_REMEMBERED: &str = "This device could not store the sign-in securely, so this session will not be remembered: you will sign in again after the app closes.";

impl Trial {
    /// The authority commands and pulls go to.
    pub(crate) fn sales_authority(&mut self) -> &mut dyn SalesAuthority {
        match &mut self.rest {
            Some(rest) => rest,
            None => &mut self.authority,
        }
    }

    /// This device works with the built-in simulation: only then do screens carry the lines meant
    /// for development.
    pub(crate) const fn simulated(&self) -> bool {
        self.rest.is_none() && self.rest_config.is_none()
    }

    /// This device uses a REST authority and nobody is signed in: only the sign-in screen.
    pub(crate) const fn signed_out(&self) -> bool {
        self.rest_config.is_some() && self.session.is_none()
    }

    /// The signed-in account's email and role, if a person signed in.
    pub(crate) fn signed_in(&self) -> Option<(&str, Role)> {
        self.session.as_ref().map(|s| (s.email(), self.role()))
    }

    /// Before talking to the REST authority: refuses while signed out, and presents a fresh
    /// token (refreshed near expiry). A refresh the auth service refuses ends the session.
    pub(crate) fn session_token(&mut self) -> Result<(), String> {
        self.update_session_token(false)
    }

    pub(crate) fn renew_session_token(&mut self) -> Result<(), String> {
        self.update_session_token(true)
    }

    fn update_session_token(&mut self, renew: bool) -> Result<(), String> {
        if self.signed_out() {
            return Err("Sign in first.".into());
        }
        let role = self.role();
        let renewing = self.renewal_active();
        let Some(session) = self.session.as_mut() else {
            return if renew {
                Err("Sign in first.".into())
            } else {
                Ok(())
            };
        };
        if renewing {
            // While a background renewal runs early, foreground commands keep using the present
            // access token until it expires; never start a second concurrent refresh.
            return if !renew && !session.is_expired() {
                let token = session.current_access_token().to_owned();
                if let Some(rest) = self.rest.as_mut() {
                    rest.set_token(role, &token);
                }
                Ok(())
            } else {
                Err(RENEWAL_IN_PROGRESS.into())
            };
        }
        if !renew && !session.needs_refresh() {
            let token = session.current_access_token().to_owned();
            if let Some(rest) = self.rest.as_mut() {
                rest.set_token(role, &token);
            }
            return Ok(());
        }
        let was_expired = session.is_expired();
        let answer = session.renew_access_token();
        match answer {
            Ok(token) => {
                let token = token.to_owned();
                let role = self.role();
                if let Some(rest) = self.rest.as_mut() {
                    rest.set_token(role, &token);
                }
                self.keep_refresh_token()
            }
            // An unexpected/transient reply is not a refusal. A still-valid access token may
            // proceed; an expired one refuses before writing anything to the outbox.
            Err(AuthError::Unavailable | AuthError::Invalid) if !renew && !was_expired => Ok(()),
            Err(AuthError::Unavailable) => {
                self.mark_offline();
                Err(if renew {
                    "No answer from the sign-in service. Try again when it answers.".into()
                } else {
                    crate::device::NOT_SENT_MSG.into()
                })
            }
            Err(AuthError::Invalid) => {
                self.mark_sync_problem();
                Err("No answer from the sign-in service. Try again when it answers.".into())
            }
            Err(AuthError::Refused(_)) => {
                self.end_session(SESSION_ENDED);
                Err(self.message.clone())
            }
        }
    }

    /// Switches authorities: the stored projection belongs to the previous one, so it is
    /// rebuilt from the new one.
    fn use_authority(&mut self, rest: Option<RestAuthority>, message: &str) -> Result<(), String> {
        self.sync.reset_session();
        self.rest = rest;
        self.projection.clear().map_err(text)?;
        self.posted = crate::device::Posted::empty()?;
        self.message = message.into();
        if self.refresh().is_err() {
            self.mark_sync_problem();
        }
        Ok(())
    }

    pub(crate) fn settings_rest(&mut self, form: &RestForm) -> Result<(), String> {
        if self.rehearsal.is_some() {
            return Err("The shop-day rehearsal is offline only.".into());
        }
        self.require_owner()?;
        let url = form.url.trim();
        let auth = form.auth.trim();
        checked_base(url)?;
        checked_base(auth)?;
        let fields = [url, auth, form.apikey.trim()];
        if fields.iter().any(|f| f.contains(['\n', '\r'])) {
            return Err("Enter each value on one line.".into());
        }
        std::fs::write(self.device_root.join(FILE), fields.join("\n") + "\n").map_err(text)?;
        self.end_session("This device now uses this server: sign in.");
        self.sync.reset_session();
        self.rest_config = read(&self.device_root)?;
        self.rest = None;
        self.projection.clear().map_err(text)?;
        self.posted = crate::device::Posted::empty()?;
        Ok(())
    }

    pub(crate) fn settings_rest_off(&mut self) -> Result<(), String> {
        if self.rehearsal.is_some() {
            return Err("The shop-day rehearsal is offline only.".into());
        }
        self.require_owner()?;
        match std::fs::remove_file(self.device_root.join(FILE)) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(text(error)),
        }
        self.end_session("");
        let cleanup_message = self.message.clone();
        self.rest_config = None;
        if self.account != crate::trial::ACCOUNT {
            self.switch_account(crate::trial::ACCOUNT)
                .map_err(|error| format!("{error} {cleanup_message}"))?;
        }
        self.owner = true;
        let result = self.use_authority(None, "This device uses the built-in simulation.");
        self.message = format!("{} {}", self.message, cleanup_message.trim());
        result.map_err(|error| format!("{error} {cleanup_message}"))
    }

    /// Signs a person in: their token's role decides what this device may do, and their
    /// account's own device tables open (another account's stay closed).
    pub(crate) fn rest_login(&mut self, form: &LoginForm) -> Result<(), String> {
        let config = self
            .rest_config
            .clone()
            .ok_or("This device uses the built-in simulation.")?;
        let session = GoTrueSession::sign_in(
            &config.auth,
            &config.apikey,
            form.email.trim(),
            &form.password,
        )
        .map_err(|error| match error {
            AuthError::Refused(reason) => format!("Sign-in refused: {reason}."),
            AuthError::Unavailable => "No answer from the sign-in service.".to_owned(),
            AuthError::Invalid => "The sign-in service sent no session.".to_owned(),
        })?;
        self.start_session(session)
    }

    /// The session's token decides the role; the account's own device tables open and its
    /// refresh token is kept in the platform credential store for the next launch.
    fn start_session(&mut self, mut session: GoTrueSession) -> Result<(), String> {
        let config = self
            .rest_config
            .clone()
            .ok_or("This device uses the built-in simulation.")?;
        let Some(role) = session.role() else {
            let _ = session.sign_out();
            return Err("This account has no role yet: ask the Owner.".into());
        };
        let token = session
            .access_token()
            .map_err(|_| SESSION_ENDED)?
            .to_owned();
        let device = device_id(&self.device_root)?;
        let account = session.user_id().to_owned();
        // Open this account's files before switching session state so a broken file leaves the
        // device signed out instead of pairing the new account with another account's stores.
        self.open_account_stores(&account, role)?;
        self.rest = Some(
            RestAuthority::new(&config.url, &config.apikey)
                .with_token(role, &token)
                .with_device(&device),
        );
        self.owner = role == Role::Owner;
        self.session = Some(session);
        self.sync.reset_session();
        self.sync.last_answered_ms = Some(self.now_ms());
        self.sync.need_outbox_lookup = true;
        // Persist the rotated refresh token and sign-in metadata before the first pull so closing
        // the app during a slow pull cannot leave a used-up token behind.
        self.saved_refresh = Some(String::new());
        self.not_remembered = false;
        self.keep_refresh_token()?;
        if self.saved_refresh.is_some() {
            self.write_signed_in_record(true)?;
        }
        self.reconnect_within(std::time::Duration::from_secs(180))?;
        self.migrate_gst_tables()?;
        if !self.signed_out() && !self.revoked {
            self.message = format!(
                "Signed in as {} ({}).",
                self.session.as_ref().map_or("", |s| s.email()),
                role_name(role)
            );
            if self.not_remembered {
                self.message.push(' ');
                self.message.push_str(NOT_REMEMBERED);
            }
        }
        Ok(())
    }

    /// Writes the non-secret session metadata file atomically, throttled unless `force` is true.
    pub(crate) fn write_signed_in_record(&mut self, force: bool) -> Result<(), String> {
        if self.saved_refresh.is_none() {
            return Ok(());
        }
        let Some(session) = self.session.as_ref() else {
            return Ok(());
        };
        let now = self.now_ms();
        if !force && !self.marker_write_due(now) {
            return Ok(());
        }
        let record = SignedInRecord {
            account: session.user_id().to_owned(),
            role: alm_sync::wire::role_claim(self.role()).to_owned(),
            email: session.email().to_owned(),
            last_answered_ms: self.sync.last_answered_ms.unwrap_or(0),
        };
        let encoded = record.encode()?;
        write_atomic(
            &self.device_root.join(SIGNED_IN),
            &self.device_root.join(SIGNED_IN_TMP),
            encoded.as_bytes(),
        )?;
        self.sync.marker_written_at_ms = Some(now);
        Ok(())
    }

    /// At launch: opens the last signed-in account from disk without touching the network. The
    /// session starts with no access token yet so the first background check renews it, checks
    /// access, resolves unknown requests and pulls updates. Earlier-build or unreadable files
    /// ask for the password once.
    pub(crate) fn open_saved_session(&mut self) -> Result<(), String> {
        let Some(config) = self.rest_config.clone() else {
            return Ok(());
        };
        let raw = match std::fs::read_to_string(self.device_root.join(SIGNED_IN)) {
            Ok(raw) => raw,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(_) => {
                let _ = self.remove_sign_in_marker();
                return Ok(());
            }
        };
        let Some(record) = SignedInRecord::decode(&raw) else {
            let trimmed = raw.trim();
            if !trimmed.is_empty() && !trimmed.contains(['\n', '\r']) {
                let _ = self.remove_sign_in_marker();
                if self.credentials.delete(trimmed).is_err() {
                    self.not_remembered = true;
                    "This device's credential store could not be read: sign in again."
                        .clone_into(&mut self.message);
                }
                return Ok(());
            }
            return self.remove_sign_in_marker();
        };
        let role = match record.role.as_str() {
            "owner" => Role::Owner,
            "manager" => Role::Manager,
            _ => return self.forget_credentials(&record.account),
        };
        let token = match self.credentials.load(&record.account) {
            Ok(Some(token)) => token,
            Ok(None) => return self.forget_credentials(&record.account),
            Err(_) => {
                self.not_remembered = true;
                "This device's credential store could not be read: sign in again."
                    .clone_into(&mut self.message);
                return self.forget_credentials(&record.account);
            }
        };
        let device = device_id(&self.device_root)?;
        // Open this account's files and projection before setting session state so a broken file
        // keeps the device signed out and preserves the stored sign-in for the next attempt.
        self.open_account_stores(&record.account, role)?;
        self.reload_from_disk()?;
        let session = GoTrueSession::from_stored(
            &config.auth,
            &config.apikey,
            &token,
            &record.account,
            &record.email,
            role,
        );
        self.rest = Some(RestAuthority::new(&config.url, &config.apikey).with_device(&device));
        self.owner = role == Role::Owner;
        self.session = Some(session);
        self.saved_refresh = Some(token);
        self.not_remembered = false;
        self.sync.reset_session();
        self.sync.last_answered_ms =
            (record.last_answered_ms > 0).then_some(record.last_answered_ms);
        self.sync.marker_written_at_ms = self.sync.last_answered_ms;
        self.sync.need_outbox_lookup = true;
        Ok(())
    }

    /// Writes the session's refresh token to the credential store when it changed. A store that
    /// refuses it (no default keychain, a locked or missing credential service) does not end
    /// the session: it continues with its tokens in memory, nothing is written anywhere else,
    /// and the next launch asks for the password again.
    pub(crate) fn keep_refresh_token(&mut self) -> Result<(), String> {
        let (Some(session), Some(saved)) = (self.session.as_ref(), self.saved_refresh.as_mut())
        else {
            return Ok(());
        };
        if session.refresh_token() != saved {
            if self
                .credentials
                .save(session.user_id(), session.refresh_token())
                .is_err()
            {
                let account = session.user_id().to_owned();
                self.not_remembered = true;
                self.saved_refresh = None;
                let _ = self.credentials.delete(&account);
                let _ = std::fs::remove_file(self.device_root.join(SIGNED_IN_TMP));
                return match std::fs::remove_file(self.device_root.join(SIGNED_IN)) {
                    Ok(()) => Ok(()),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
                    Err(error) => Err(text(error)),
                };
            }
            session.refresh_token().clone_into(saved);
        }
        Ok(())
    }

    /// Deletes `account`'s stored refresh token and the signed-in marker. When this session's
    /// token never reached the store, a store that cannot be reached is not an error.
    pub(crate) fn forget_credentials(&mut self, account: &str) -> Result<(), String> {
        let marker = self.remove_sign_in_marker();
        let token = self.credentials.delete(account).or_else(|error| {
            if self.not_remembered {
                Ok(())
            } else {
                Err(format!("remove stored refresh token: {error}"))
            }
        });
        match (marker, token) {
            (Err(a), Err(b)) => Err(format!("remove sign-in marker: {a}; {b}")),
            (Err(error), Ok(())) => Err(format!("remove sign-in marker: {error}")),
            (Ok(()), result) => result,
        }
    }

    /// Signs out (the auth service ends the session) and removes the account's posted data
    /// from this device, as a revocation does; its drafts and queued actions stay in its own
    /// tables for its next sign-in.
    pub(crate) fn rest_logout(&mut self) -> Result<(), String> {
        if self.rest_config.is_none() && self.session.is_none() && self.rest.is_none() {
            return Err("This device uses the built-in simulation.".into());
        }
        self.end_session("Signed out. Sign in to continue.");
        Ok(())
    }

    pub(crate) fn end_session(&mut self, message: &str) {
        if self.rehearsal.is_none()
            || self.session.is_some()
            || self.rest_config.is_some()
            || self.rest.is_some()
        {
            self.leave_session(message, false);
        } else {
            message.clone_into(&mut self.message);
        }
    }
}

#[tauri::command(async)]
pub fn settings_rest(state: State<'_, AppState>, terms: RestForm) -> Result<String, String> {
    with(&state, "settings", |trial| trial.settings_rest(&terms))
}

#[tauri::command(async)]
pub fn settings_rest_off(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "settings", Trial::settings_rest_off)
}

#[tauri::command(async)]
pub fn rest_login(state: State<'_, AppState>, terms: LoginForm) -> Result<String, String> {
    with(&state, "review", |trial| trial.rest_login(&terms))
}

#[tauri::command(async)]
pub fn rest_logout(state: State<'_, AppState>) -> Result<String, String> {
    crate::with_screen(&state, |trial| trial.bill_leave("review", Next::SignOut))
}
