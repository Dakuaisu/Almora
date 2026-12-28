//! Background sync pull and off-lock token renewal. Network calls never hold `State::lock`,
//! late answers from an earlier session or checkpoint are dropped, and access loss always wins.
use alm_core::Role;
use alm_core::projection::ProjectionBatch;
use alm_store::ProjectionStore;
use alm_sync::{AuthError, AuthorityError, SalesAuthority};

use super::{InitialPull, Posted, PullDone};
use crate::Trial;

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct SyncReply {
    pub authority: String,
    pub dot: String,
    pub changed: bool,
    pub force: bool,
    pub html: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct PullKey {
    account: String,
    role: Role,
    authority: Option<String>,
    session_gen: u64,
    checkpoint: Option<u64>,
}

struct ReleaseRenewal<'a, 'b> {
    state: &'a crate::ipc::State<'b, crate::AppState>,
    id: Option<u64>,
}

impl Drop for ReleaseRenewal<'_, '_> {
    fn drop(&mut self) {
        if let Some(id) = self.id.take()
            && let Ok(mut trial) = self.state.relock()
        {
            trial.clear_renewal(id);
        }
    }
}

enum RefreshOutcome {
    Ready(alm_sync::RestAuthority),
    Skip,
    Force(SyncReply),
}

enum PullOutcome {
    Answer(
        Box<Result<ProjectionBatch, AuthorityError>>,
        alm_sync::RestAuthority,
    ),
    Done(SyncReply),
}

impl Trial {
    fn same_session(&self, key: &PullKey) -> bool {
        !self.signed_out()
            && !self.revoked
            && self.account == key.account
            && self.role() == key.role
            && self.session_gen == key.session_gen
            && self.rest.as_ref().map(alm_sync::RestAuthority::base) == key.authority.as_deref()
    }

    fn pull_key(&self, role: Role, checkpoint: Option<u64>) -> PullKey {
        PullKey {
            account: self.account.clone(),
            role,
            authority: self.rest.as_ref().map(|r| r.base().to_owned()),
            session_gen: self.session_gen,
            checkpoint,
        }
    }

    fn day_changed(&self) -> bool {
        self.today()
            .ok()
            .is_some_and(|now| self.drawn_today.is_some_and(|was| was != now))
    }

    pub(crate) fn sync_reply(&self, changed: bool, force: bool, html: Option<String>) -> SyncReply {
        let (authority, dot) = self.footer();
        SyncReply {
            authority,
            dot,
            changed: changed || (!force && self.day_changed()),
            force,
            html,
        }
    }
}

/// Completes a claimed off-lock token refresh, storing the rotated refresh token at once and
/// ending the session immediately on refusal or a role change.
fn run_refresh_off_lock(
    state: &crate::ipc::State<'_, crate::AppState>,
    key: &PullKey,
    tab: &str,
    id: u64,
    call: alm_sync::RefreshCall,
    proactive: bool,
) -> Result<RefreshOutcome, String> {
    let mut guard = ReleaseRenewal {
        state,
        id: Some(id),
    };
    let answer = call.send();
    let mut trial = state.relock()?;
    guard.id = None;
    trial.clear_renewal(id);
    if !trial.same_session(key) {
        return Ok(RefreshOutcome::Skip);
    }
    let matches_token = trial
        .session
        .as_ref()
        .is_some_and(|s| s.refresh_token() == call.refresh_token());
    if !matches_token {
        return Ok(RefreshOutcome::Skip);
    }
    match answer {
        Ok(refreshed) => match refreshed.role() {
            None => {
                trial.revoke()?;
                let html = trial.draw(tab)?;
                Ok(RefreshOutcome::Force(trial.sync_reply(
                    true,
                    true,
                    Some(html),
                )))
            }
            Some(granted) if granted != key.role => {
                trial.downgrade(granted)?;
                let html = trial.draw(tab)?;
                Ok(RefreshOutcome::Force(trial.sync_reply(
                    true,
                    true,
                    Some(html),
                )))
            }
            Some(_) => {
                let token = {
                    let Some(session) = trial.session.as_mut() else {
                        return Ok(RefreshOutcome::Skip);
                    };
                    match session.apply_refresh(refreshed) {
                        Ok(token) => token.to_owned(),
                        Err(_) => {
                            trial.end_session(crate::dev_authority::SESSION_ENDED);
                            let html = trial.draw(tab)?;
                            return Ok(RefreshOutcome::Force(trial.sync_reply(
                                true,
                                true,
                                Some(html),
                            )));
                        }
                    }
                };
                if let Some(rest) = trial.rest.as_mut() {
                    rest.set_token(key.role, &token);
                }
                trial.keep_refresh_token()?;
                let Some(rest) = trial.rest.clone() else {
                    return Ok(RefreshOutcome::Skip);
                };
                Ok(RefreshOutcome::Ready(rest))
            }
        },
        Err(AuthError::Refused(_)) => {
            trial.end_session(crate::dev_authority::SESSION_ENDED);
            let html = trial.draw(tab)?;
            Ok(RefreshOutcome::Force(trial.sync_reply(
                true,
                true,
                Some(html),
            )))
        }
        Err(AuthError::Unavailable) => {
            let expired = trial
                .session
                .as_ref()
                .is_none_or(alm_sync::GoTrueSession::is_expired);
            if !proactive || expired {
                trial.mark_offline();
                return Ok(RefreshOutcome::Skip);
            }
            let Some(rest) = trial.rest.clone() else {
                return Ok(RefreshOutcome::Skip);
            };
            Ok(RefreshOutcome::Ready(rest))
        }
        Err(AuthError::Invalid) => {
            let expired = trial
                .session
                .as_ref()
                .is_none_or(alm_sync::GoTrueSession::is_expired);
            if !proactive || expired {
                trial.mark_sync_problem();
                return Ok(RefreshOutcome::Skip);
            }
            let Some(rest) = trial.rest.clone() else {
                return Ok(RefreshOutcome::Skip);
            };
            Ok(RefreshOutcome::Ready(rest))
        }
    }
}

/// Runs one pull against the cloned `RestAuthority` with the state lock dropped. On `SignedOut`,
/// reuses a fresher token if another thread renewed meanwhile, or renews once and retries once.
fn pull_off_lock(
    state: &crate::ipc::State<'_, crate::AppState>,
    key: &PullKey,
    tab: &str,
    rest: alm_sync::RestAuthority,
    since: Option<u64>,
) -> Result<PullOutcome, String> {
    let answer = rest.pull(key.role, since);
    if !matches!(answer, Err(AuthorityError::SignedOut)) {
        return Ok(PullOutcome::Answer(Box::new(answer), rest));
    }
    let (id, call) = {
        let mut trial = state.relock()?;
        if !trial.same_session(key) {
            return Ok(PullOutcome::Done(trial.sync_reply(false, false, None)));
        }
        let current_token = trial.rest.as_ref().and_then(|r| r.token(key.role));
        if current_token != rest.token(key.role)
            && let Some(fresh_rest) = trial.rest.clone()
        {
            #[cfg(test)]
            trial
                .pull_count
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            drop(trial);
            let retry = fresh_rest.pull(key.role, since);
            return Ok(PullOutcome::Answer(Box::new(retry), fresh_rest));
        }
        if trial.renewal_active() {
            return Ok(PullOutcome::Done(trial.sync_reply(false, false, None)));
        }
        let Some(call) = trial.session.as_ref().map(|s| s.prepare_refresh()) else {
            return Ok(PullOutcome::Done(trial.sync_reply(false, false, None)));
        };
        let id = trial.claim_renewal();
        (id, call)
    };
    let next_rest = match run_refresh_off_lock(state, key, tab, id, call, false)? {
        RefreshOutcome::Ready(r) => r,
        RefreshOutcome::Force(reply) => return Ok(PullOutcome::Done(reply)),
        RefreshOutcome::Skip => {
            let trial = state.relock()?;
            return Ok(PullOutcome::Done(trial.sync_reply(false, false, None)));
        }
    };
    {
        let trial = state.relock()?;
        if !trial.same_session(key) {
            return Ok(PullOutcome::Done(trial.sync_reply(false, false, None)));
        }
        #[cfg(test)]
        trial
            .pull_count
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    let retry = next_rest.pull(key.role, since);
    Ok(PullOutcome::Answer(Box::new(retry), next_rest))
}

fn finish_applied(trial: &mut Trial, tab: &str, done: PullDone) -> Result<SyncReply, String> {
    match done {
        PullDone::AccessChanged => {
            let html = trial.draw(tab)?;
            Ok(trial.sync_reply(true, true, Some(html)))
        }
        PullDone::Changed => Ok(trial.sync_reply(true, false, None)),
        PullDone::Unchanged | PullDone::Dropped | PullDone::Offline | PullDone::Problem { .. } => {
            Ok(trial.sync_reply(false, false, None))
        }
    }
}

/// Runs the background sync pull for `tab`: in-memory under the lock for the built-in simulation,
/// and off-lock during network calls for a REST authority.
pub(crate) fn background_pull(
    mut trial: std::sync::MutexGuard<'_, Trial>,
    state: &crate::ipc::State<'_, crate::AppState>,
    tab: &str,
) -> Result<SyncReply, String> {
    if trial.signed_out() || trial.revoked {
        let html = trial.draw(tab)?;
        return Ok(trial.sync_reply(true, true, Some(html)));
    }
    let role = trial.role();
    if trial.projection.role() != role {
        match ProjectionStore::open_scoped(&trial.device_root, &trial.account, role) {
            Ok(store) => {
                trial.projection = store;
                trial.posted = Posted::empty()?;
            }
            Err(_) => {
                trial.mark_sync_problem();
                return Ok(trial.sync_reply(false, false, None));
            }
        }
    }
    let since = match trial.projection.checkpoint() {
        Ok(cp) => cp.map(|(c, _)| c),
        Err(_) => {
            trial.mark_sync_problem();
            return Ok(trial.sync_reply(false, false, None));
        }
    };
    if since.is_none() && trial.posted.built.is_some() {
        trial.posted = Posted::empty()?;
    }

    // Built-in simulation: instant, in-memory, same decision rules as REST.
    let Some(mut rest) = trial.rest.clone() else {
        let Some(pull) = trial.pull_once(role, since) else {
            let rebuilt = trial.ensure_posted_loaded(role).unwrap_or(false);
            return Ok(trial.sync_reply(rebuilt, false, None));
        };
        let done = match trial.apply_pull_answer(role, since, pull, None) {
            InitialPull::Done(done) => done,
            InitialPull::NeedsFresh { prior_checkpoint } => {
                let Some(second) = trial.pull_once(role, None) else {
                    let rebuilt = trial.ensure_posted_loaded(role).unwrap_or(false);
                    return Ok(trial.sync_reply(rebuilt, false, None));
                };
                trial.apply_fresh_answer(role, second, since, prior_checkpoint, None)
            }
        };
        return finish_applied(&mut trial, tab, done);
    };

    // REST authority: drop the lock before any token refresh or HTTP pull.
    let mut key = trial.pull_key(role, since);
    let proactive = match trial.session.as_ref() {
        Some(session) if session.needs_refresh() => {
            if trial.renewal_active() {
                if session.is_expired() {
                    let rebuilt = trial.ensure_posted_loaded(role).unwrap_or(false);
                    return Ok(trial.sync_reply(rebuilt, false, None));
                }
                None
            } else {
                let call = session.prepare_refresh();
                let id = trial.claim_renewal();
                Some((id, call))
            }
        }
        _ => None,
    };
    if proactive.is_none() {
        #[cfg(test)]
        trial
            .pull_count
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    drop(trial);

    if let Some((id, call)) = proactive {
        rest = match run_refresh_off_lock(state, &key, tab, id, call, true)? {
            RefreshOutcome::Ready(r) => r,
            RefreshOutcome::Force(reply) => return Ok(reply),
            RefreshOutcome::Skip => {
                let mut trial = state.relock()?;
                if !trial.same_session(&key) {
                    return Ok(trial.sync_reply(false, false, None));
                }
                let rebuilt = trial.ensure_posted_loaded(key.role).unwrap_or(false);
                return Ok(trial.sync_reply(rebuilt, false, None));
            }
        };
        let mut trial = state.relock()?;
        if !trial.same_session(&key) {
            return Ok(trial.sync_reply(false, false, None));
        }
        key.checkpoint = match trial.projection.checkpoint() {
            Ok(cp) => cp.map(|(c, _)| c),
            Err(_) => {
                trial.mark_sync_problem();
                return Ok(trial.sync_reply(false, false, None));
            }
        };
        #[cfg(test)]
        trial
            .pull_count
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    let since = key.checkpoint;
    let (answer, rest) = match pull_off_lock(state, &key, tab, rest, since)? {
        PullOutcome::Answer(answer, rest) => (*answer, rest),
        PullOutcome::Done(reply) => return Ok(reply),
    };

    let mut trial = state.relock()?;
    if !trial.same_session(&key) {
        return Ok(trial.sync_reply(false, false, None));
    }
    let done = match trial.apply_pull_answer(key.role, since, answer, Some(key.checkpoint)) {
        InitialPull::Done(done) => done,
        InitialPull::NeedsFresh { prior_checkpoint } => {
            #[cfg(test)]
            trial
                .pull_count
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            drop(trial);
            let (second, _) = match pull_off_lock(state, &key, tab, rest, None)? {
                PullOutcome::Answer(answer, rest) => (*answer, rest),
                PullOutcome::Done(reply) => return Ok(reply),
            };
            let mut trial = state.relock()?;
            if !trial.same_session(&key) {
                return Ok(trial.sync_reply(false, false, None));
            }
            let done = trial.apply_fresh_answer(
                key.role,
                second,
                since,
                prior_checkpoint,
                Some(key.checkpoint),
            );
            return finish_applied(&mut trial, tab, done);
        }
    };
    finish_applied(&mut trial, tab, done)
}
