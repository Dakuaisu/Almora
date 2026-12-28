//! The device data layer: actions become intents stored in the outbox before they are sent to
//! the `SalesAuthority`; posted data shown on screens comes from the account's projection.
//! A stored intent is only ever re-sent by an explicit retry with its original request ID.
use alm_core::confirmation::ConfirmationFixture;
use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::projection::ProjectionBatch;
use alm_core::{Money, ProductId, Role};
use alm_store::{OutboxStatus, ProjectionStore, StoredProjection};
use alm_sync::{AuthorityError, Intent, Lookup, Outcome, RequestId};

use crate::{Trial, refusal, text};

/// Outcome marker stored for a brand-new `send` rejected by PostgREST due to a refused token
/// before the RPC executed, distinguishing it from a refusal by the server's business rules.
pub(crate) const TOKEN_NOT_RUN: &str = "not_run:token";

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum SyncStatus {
    #[default]
    Idle,
    Synced {
        at_ms: u64,
    },
    Offline {
        since_ms: u64,
    },
    Problem {
        since_ms: u64,
    },
}

pub(crate) struct RenewInFlight {
    pub(crate) id: u64,
    pub(crate) started: std::time::Instant,
}

/// Completed outcome of a pull answer after access checks and disk storage.
pub(crate) enum PullDone {
    AccessChanged,
    Changed,
    Unchanged,
    Dropped,
    Offline,
    Problem { auth: bool, message: Option<String> },
}

/// Outcome of the first pull answer; a mismatch requests one fresh full snapshot.
pub(crate) enum InitialPull {
    Done(PullDone),
    NeedsFresh { prior_checkpoint: u64 },
}

pub(crate) fn refused(error: &AuthorityError) -> String {
    match error {
        AuthorityError::Conflict => "This request was already used for a different action.".into(),
        AuthorityError::AlreadyPosted => "This draft is already posted.".into(),
        AuthorityError::StaleReview => {
            "The terms changed since your review (prices, stock or the order): review again.".into()
        }
        AuthorityError::Denied => crate::refusals::OWNER_ONLY.into(),
        AuthorityError::Invalid => "The request was not valid.".into(),
        AuthorityError::Rejected(reason) => crate::refusals::user_message(&format!("{reason:?}")),
        AuthorityError::Unavailable => {
            "No answer from the authority: the outcome is unknown. Check status, or retry with the same request.".into()
        }
        AuthorityError::GatewayAuth => {
            "The authority connection was refused by the gateway. Check the connection settings and try again.".into()
        }
        AuthorityError::SignedOut => {
            "The authority could not accept this session token. Try again.".into()
        }
    }
}

/// The posted data screens read: rebuilt by the core from this account's stored projection
/// (the Owner's book rows, or a Manager's book without costs, DEC-034), never from the
/// authority.
pub(crate) struct Posted {
    pub(crate) fixture: ConfirmationFixture,
    cashbook: ManualCashBook,
    /// A Manager's screen lists, computed by the core from its book; empty for the Owner, whose
    /// lists come with the projection.
    pub(crate) lists: alm_core::projection::ProjectionSnapshot,
    /// The stored projection currently held in memory, kept in sync with `fixture`.
    stored: Option<StoredProjection>,
    /// Precomputed customer balances by ID, populated once per book rebuild.
    balances: std::collections::BTreeMap<String, Money>,
    /// The role and checkpoint this view was built for.
    built: Option<(Role, u64, Option<alm_core::BillDate>)>,
}

impl Posted {
    pub(crate) fn empty() -> Result<Self, String> {
        Ok(Self {
            fixture: ConfirmationFixture::new(ProductId::new(0), 0, Money::from_minor_units(0))
                .map_err(refusal)?,
            cashbook: ManualCashBook::default(),
            lists: alm_core::projection::ProjectionSnapshot::default(),
            stored: None,
            balances: std::collections::BTreeMap::new(),
            built: None,
        })
    }

    pub(crate) const fn cashbook(&self) -> &ManualCashBook {
        &self.cashbook
    }

    pub(crate) fn customer_balance(&self, id: &str) -> Money {
        self.balances
            .get(id)
            .copied()
            .unwrap_or_else(|| Money::from_minor_units(0))
    }

    #[cfg(test)]
    pub(crate) const fn stored(&self) -> Option<&StoredProjection> {
        self.stored.as_ref()
    }

    #[cfg(test)]
    pub(crate) const fn balances(&self) -> &std::collections::BTreeMap<String, Money> {
        &self.balances
    }
}

impl std::ops::Deref for Posted {
    type Target = ConfirmationFixture;

    fn deref(&self) -> &ConfirmationFixture {
        &self.fixture
    }
}

impl Trial {
    /// What New Bill drafts against: the Owner's projected view. A Manager projection holds
    /// only the catalog, so Manager drafting still reads the simulation's catalog (OPEN-004).
    /// A Manager drafts from the catalog its device pulled (names and sale prices only), from
    /// whichever authority it uses; `None` for the Owner, who drafts from the book rows.
    pub(crate) fn manager_catalog(&self) -> Option<&[alm_core::projection::ProjectedProduct]> {
        (self.role() == Role::Manager && !self.manager_book()).then(|| {
            self.posted
                .stored
                .as_ref()
                .map_or(&[][..], |stored| stored.snapshot.catalog.as_slice())
        })
    }

    /// The Manager's customer names as its device pulled them (names only); `None` for the
    /// Owner.
    pub(crate) fn manager_customers(
        &self,
    ) -> Option<&[alm_core::projection::ProjectedCustomerName]> {
        (self.role() == Role::Manager && !self.manager_book()).then(|| {
            self.posted
                .stored
                .as_ref()
                .map_or(&[][..], |stored| stored.snapshot.customer_names.as_slice())
        })
    }

    /// DEC-034: a Manager with its book drafts, prices and posts from it like the Owner.
    pub(crate) fn manager_book(&self) -> bool {
        self.role() == Role::Manager
            && self
                .posted
                .stored
                .as_ref()
                .is_some_and(|stored| stored.snapshot.manager.is_some())
    }

    pub(crate) fn drafting(&self) -> &ConfirmationFixture {
        match self.role() {
            Role::Manager if !self.manager_book() => self.authority.fixture(),
            Role::Owner | Role::Manager => &self.posted.fixture,
        }
    }

    /// The shop's New Bill loading charge a Manager's drafts start with (DEC-034).
    pub(crate) fn manager_loading(&self) -> Money {
        self.posted
            .stored
            .as_ref()
            .and_then(|stored| stored.snapshot.manager.as_ref().map(|m| m.loading))
            .unwrap_or(Money::from_minor_units(0))
    }

    /// The lists the screens show: the projection's for the Owner, the ones the core computed
    /// from the Manager's book for a Manager.
    pub(crate) fn screen_rows<'a>(
        &'a self,
        stored: &'a StoredProjection,
    ) -> &'a alm_core::projection::ProjectionSnapshot {
        match self.role() {
            Role::Owner => &stored.snapshot,
            Role::Manager => &self.posted.lists,
        }
    }

    #[cfg(test)]
    pub(crate) fn reload_projection(&mut self) -> Result<(), String> {
        self.posted = Posted::empty()?;
        self.rebuild_posted()
    }

    /// Rebuilds the screens' view when the stored projection moved on.
    fn rebuild_posted(&mut self) -> Result<(), String> {
        let role = self.role();
        #[cfg(test)]
        self.load_count
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let Some(stored) = self.projection.load().map_err(text)? else {
            if self.posted.built.is_some() || self.posted.stored.is_some() {
                self.posted = Posted::empty()?;
            }
            return Ok(());
        };
        let cash_day = stored
            .snapshot
            .manager
            .as_ref()
            .and_then(|m| m.book.cash_days.first())
            .map(|day| day.date);
        let built = (role, stored.checkpoint, cash_day);
        if self.posted.built == Some(built) {
            self.posted.stored = Some(stored);
            return Ok(());
        }
        #[cfg(test)]
        self.rebuild_count
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // The customers the authority holds (added ones too, with their contacts) are the ones
        // every picker and form offers.
        if !stored.snapshot.customers.is_empty() {
            self.directory.customers = stored
                .snapshot
                .customers
                .iter()
                .map(
                    |c| alm_core::confirmation::owner_billing::DirectoryCustomer {
                        id: c.id.clone(),
                        name: c.name.clone(),
                        mobile: c.mobile.clone(),
                        addr1: c.addr1.clone(),
                        addr2: c.addr2.clone(),
                        gstin: c.gstin.clone(),
                    },
                )
                .collect();
        }
        let balances: std::collections::BTreeMap<String, Money> = stored
            .snapshot
            .customers
            .iter()
            .map(|c| (c.id.clone(), c.balance))
            .collect();
        self.posted = match (&stored.snapshot.owner, &stored.snapshot.manager, role) {
            (Some(owner), _, Role::Owner) => {
                let (fixture, cashbook) =
                    ConfirmationFixture::from_owner_book(&owner.book).map_err(refusal)?;
                Posted {
                    fixture,
                    cashbook,
                    lists: alm_core::projection::ProjectionSnapshot::default(),
                    stored: Some(stored),
                    balances,
                    built: None,
                }
            }
            (_, Some(manager), Role::Manager) => {
                let (fixture, cashbook) =
                    ConfirmationFixture::from_owner_book(&manager.book).map_err(refusal)?;
                let mut lists = fixture
                    .manager_lists(&self.directory, &cashbook)
                    .map_err(refusal)?;
                lists.customers.clone_from(&stored.snapshot.customers);
                Posted {
                    fixture,
                    cashbook,
                    lists,
                    stored: Some(stored),
                    balances,
                    built: None,
                }
            }
            (None, None, Role::Manager) => {
                let mut posted = Posted::empty()?;
                posted.stored = Some(stored);
                posted
            }
            _ => Posted::empty()?,
        };
        self.posted.built = Some(built);
        if role == Role::Owner
            && let Some(planner) = self.order.planner.as_mut()
        {
            planner.refresh_rows(self.posted.open_order_planner(role).map_err(refusal)?);
        }
        Ok(())
    }

    /// Stores `intent` with a new request ID, then sends it. An intent already waiting with an
    /// unknown outcome is never sent again under a new ID: it is checked or retried as it is.
    pub(crate) fn send(&mut self, intent: &Intent) -> Result<Outcome, String> {
        let role = self.require(intent.capability())?;
        let canonical = intent.canonical();
        if let Some(entry) = self
            .outbox
            .unresolved()
            .map_err(text)?
            .into_iter()
            .find(|e| e.intent == canonical)
        {
            return Err(format!(
                "Outcome unknown for request {}: check status / retry with the same request.",
                entry.request_id
            ));
        }
        self.session_token()?;
        let prefix = alm_sync::request_prefix(&self.account, &self.device_id);
        let request = self.outbox.next_request_id(&prefix).map_err(text)?;
        self.outbox
            .record(&request, &intent.canonical())
            .map_err(refusal)?;
        self.deliver_with(role, &request, intent, true)
    }

    pub(crate) fn deliver(
        &mut self,
        role: Role,
        request: &str,
        intent: &Intent,
    ) -> Result<Outcome, String> {
        self.deliver_with(role, request, intent, false)
    }

    /// Marks a brand-new request whose token was refused before execution. If the session ended
    /// or was revoked, scrubs resolved outbox payloads immediately and reports any failure.
    fn mark_token_not_run(&mut self, request: &str) -> Result<(), String> {
        self.outbox
            .mark(request, OutboxStatus::Rejected, Some(TOKEN_NOT_RUN))
            .map_err(refusal)?;
        if (self.signed_out() || self.revoked)
            && let Err(error) = self.outbox.scrub_resolved()
        {
            let note = format!("scrub resolved requests: {error}");
            if let Some(prefix) = self.message.strip_suffix('.')
                && prefix.contains("Cleanup incomplete:")
            {
                self.message = format!("{prefix}; {note}.");
            } else {
                self.message += &format!(" Cleanup incomplete: {note}.");
            }
        }
        Ok(())
    }

    fn deliver_with(
        &mut self,
        role: Role,
        request: &str,
        intent: &Intent,
        fresh: bool,
    ) -> Result<Outcome, String> {
        let id = RequestId::new(request).map_err(refusal)?;
        self.session_token()?;
        // DEC-034: the activity log names the account by its login identity.
        let account = self
            .session
            .as_ref()
            .map_or_else(|| self.account.clone(), |s| s.email().to_owned());
        let device = self.device_id.clone();
        self.authority.set_caller(&device, &account);
        let mut result = self.sales_authority().submit(role, &id, intent);
        if result == Err(AuthorityError::SignedOut) {
            // PostgREST rejected the token before executing the RPC; reuse the same request ID.
            if let Err(error) = self.renew_session_token() {
                if fresh {
                    self.mark_token_not_run(request)?;
                    if self.signed_out() || self.revoked {
                        return Err(self.message.clone());
                    }
                } else {
                    // Retries and fixed-ID moves stay unresolved until the authority answers.
                    self.outbox
                        .mark(request, OutboxStatus::Unknown, None)
                        .map_err(refusal)?;
                }
                return Err(error);
            }
            result = self.sales_authority().submit(role, &id, intent);
        }
        match result {
            Ok(outcome) => {
                self.outbox
                    .mark(request, OutboxStatus::Confirmed, Some(&outcome.canonical()))
                    .map_err(refusal)?;
                // Once confirmed, the press must report success even if the follow-up pull fails.
                if self.refresh().is_err() {
                    self.mark_sync_problem();
                }
                Ok(outcome)
            }
            Err(error @ (AuthorityError::Unavailable | AuthorityError::GatewayAuth)) => {
                self.outbox
                    .mark(request, OutboxStatus::Unknown, None)
                    .map_err(refusal)?;
                Err(refused(&error))
            }
            Err(error @ AuthorityError::SignedOut) => {
                if fresh {
                    // PostgREST rejects an expired token before executing the RPC.
                    self.mark_token_not_run(request)?;
                } else {
                    self.outbox
                        .mark(request, OutboxStatus::Unknown, None)
                        .map_err(refusal)?;
                }
                Err(refused(&error))
            }
            Err(error) => {
                self.outbox
                    .mark(request, OutboxStatus::Rejected, Some(&refused(&error)))
                    .map_err(refusal)?;
                Err(refused(&error))
            }
        }
    }

    /// An explicit retry of an unresolved intent, with its original request ID and intent.
    pub(crate) fn retry(&mut self, request: &str) -> Result<Outcome, String> {
        let role = self.require(alm_core::permissions::Capability::RequestStatus)?;
        self.require(
            Intent::parse(
                &self
                    .outbox
                    .get(request)
                    .map_err(text)?
                    .ok_or("Nothing to retry.")?
                    .intent,
            )
            .ok_or("The stored intent is unreadable.")?
            .capability(),
        )?;
        let entry = self
            .outbox
            .get(request)
            .map_err(text)?
            .filter(|e| matches!(e.status, OutboxStatus::Unknown | OutboxStatus::Pending))
            .ok_or("Nothing to retry.")?;
        let intent = Intent::parse(&entry.intent).ok_or("The stored intent is unreadable.")?;
        self.deliver(role, request, &intent)
    }

    /// On reconnect: resolves every unresolved intent by a status lookup against its stored
    /// intent (never re-sends one, and never posts a saved draft), then refreshes the projection.
    pub(crate) fn reconnect(&mut self) -> Result<(), String> {
        // DEC-034: the Owner and a Manager resolve this account's own requests.
        if let Ok(role) = self.require(alm_core::permissions::Capability::RequestLookup) {
            let (device, account) = (self.device_id.clone(), self.account.clone());
            self.authority.set_caller(&device, &account);
            for entry in self.outbox.unresolved().map_err(text)? {
                let id = RequestId::new(&entry.request_id).map_err(refusal)?;
                let Some(intent) = Intent::parse(&entry.intent) else {
                    continue;
                };
                let (status, note) = match self.sales_authority().lookup(role, &id, &intent) {
                    Ok(Lookup::Committed(outcome)) => {
                        (OutboxStatus::Confirmed, Some(outcome.canonical()))
                    }
                    Ok(Lookup::NotCommitted) => (OutboxStatus::Unknown, None),
                    Ok(Lookup::OtherIntent) => (
                        OutboxStatus::Rejected,
                        Some(refused(&AuthorityError::Conflict)),
                    ),
                    Err(_) => continue,
                };
                self.outbox
                    .mark(&entry.request_id, status, note.as_deref())
                    .map_err(refusal)?;
            }
        }
        if self.refresh().is_err() {
            self.mark_sync_problem();
        }
        Ok(())
    }

    pub(crate) fn now_ms(&self) -> u64 {
        if self.rehearsal.is_some() {
            return alm_sync::shop_day::clock();
        }
        #[cfg(test)]
        if let Some(clock) = &self.clock {
            return clock();
        }
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
    }

    pub(crate) fn mark_synced(&mut self, as_of_ms: u64) {
        let at_ms = if as_of_ms > 0 {
            as_of_ms
        } else {
            self.now_ms()
        };
        self.sync_status = SyncStatus::Synced { at_ms };
    }

    pub(crate) fn mark_offline(&mut self) {
        self.sync_status = match self.sync_status {
            offline @ SyncStatus::Offline { .. } => offline,
            SyncStatus::Synced { .. } | SyncStatus::Idle | SyncStatus::Problem { .. } => {
                SyncStatus::Offline {
                    since_ms: self.now_ms(),
                }
            }
        };
    }

    pub(crate) fn mark_sync_problem(&mut self) {
        self.sync_status = match self.sync_status {
            problem @ SyncStatus::Problem { .. } => problem,
            SyncStatus::Synced { .. } | SyncStatus::Idle | SyncStatus::Offline { .. } => {
                SyncStatus::Problem {
                    since_ms: self.now_ms(),
                }
            }
        };
    }

    pub(crate) fn renewal_active(&self) -> bool {
        self.renewing
            .as_ref()
            .is_some_and(|r| r.started.elapsed() < self.renewal_lease)
    }

    pub(crate) fn claim_renewal(&mut self) -> u64 {
        self.next_renew_id = self.next_renew_id.wrapping_add(1).max(1);
        let id = self.next_renew_id;
        self.renewing = Some(RenewInFlight {
            id,
            started: std::time::Instant::now(),
        });
        id
    }

    pub(crate) fn clear_renewal(&mut self, id: u64) {
        if self.renewing.as_ref().is_some_and(|r| r.id == id) {
            self.renewing = None;
        }
    }

    pub(crate) fn footer(&self) -> (String, String) {
        let rest = self
            .rest
            .as_ref()
            .map(alm_sync::RestAuthority::base)
            .or_else(|| self.rest_config.as_ref().map(|c| c.url.as_str()));
        let (authority, dot) =
            crate::views::footer_status(rest, self.sync_status, self.utc_offset_minutes);
        (authority, dot.to_owned())
    }

    fn apply_fresh_snapshot(
        &mut self,
        fresh: &ProjectionBatch,
        since: Option<u64>,
        prior_checkpoint: u64,
    ) -> Result<(), String> {
        let prepared = if fresh.rows.is_some() {
            let decoded = alm_sync::delta::device_view(None, fresh)
                .map_err(|_| refusal(alm_store::ProjectionError::Rejected))?;
            Some(decoded)
        } else {
            None
        };
        self.projection.clear().map_err(text)?;
        self.posted = Posted::empty()?;
        match prepared {
            Some(Some((snapshot, rows, full))) => {
                let merged = ProjectionBatch {
                    role: fresh.role,
                    checkpoint: fresh.checkpoint,
                    as_of_ms: fresh.as_of_ms,
                    snapshot: Some(snapshot),
                    rows: None,
                };
                self.projection
                    .apply_with_rows(&merged, &rows, full)
                    .map_err(refusal)?;
            }
            Some(None) | None => {
                self.projection.apply(fresh).map_err(refusal)?;
            }
        }
        // The HTML's "Rebuilt from cloud snapshot": logged when the authority's history restarted
        // behind this device, not for changes that only did not fit (those rebuild quietly).
        if since.is_some_and(|since| prior_checkpoint < since) {
            crate::device_log::record(
                &self.device_root,
                "sync",
                &format!(
                    "Rebuilt from the authority snapshot (checkpoint {})",
                    fresh.checkpoint
                ),
            );
        }
        Ok(())
    }

    /// Sends one pull request, renewing the session token once if the authority reports
    /// `SignedOut`. Returns `None` when renewal itself failed (message is already set).
    fn pull_once(
        &mut self,
        role: Role,
        since: Option<u64>,
    ) -> Option<Result<ProjectionBatch, AuthorityError>> {
        #[cfg(test)]
        self.pull_count
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut pull = self.sales_authority().pull(role, since);
        if matches!(pull, Err(AuthorityError::SignedOut)) {
            if let Err(error) = self.renew_session_token() {
                self.message = error;
                return None;
            }
            #[cfg(test)]
            self.pull_count
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            pull = self.sales_authority().pull(role, since);
        }
        Some(pull)
    }

    /// Ensures the in-memory view matches whatever checkpoint is stored on disk, so screens show
    /// the local copy even when a pull fails or a previous rebuild failed. Returns `true` when it
    /// rebuilt from disk.
    pub(crate) fn ensure_posted_loaded(&mut self, role: Role) -> Result<bool, String> {
        let disk_cp = self.projection.checkpoint().map_err(text)?.map(|(c, _)| c);
        if disk_cp.is_some()
            && !self
                .posted
                .built
                .is_some_and(|(r, cp, _)| r == role && Some(cp) == disk_cp)
        {
            self.rebuild_posted()?;
            return Ok(true);
        }
        Ok(false)
    }

    /// Keeps the in-memory view without rebuilding only when it was already built from
    /// `prior_cp` (the checkpoint on disk before this pull). Returns `true` when a rebuild ran.
    pub(crate) fn keep_built_at(
        &mut self,
        role: Role,
        prior_cp: Option<u64>,
        checkpoint: u64,
        as_of_ms: u64,
    ) -> Result<bool, String> {
        if let Some((r, cp, cash_day)) = self.posted.built
            && r == role
            && Some(cp) == prior_cp
        {
            self.posted.built = Some((r, checkpoint.max(cp), cash_day));
            if let Some(stored) = self.posted.stored.as_mut() {
                stored.checkpoint = checkpoint.max(stored.checkpoint);
                stored.as_of_ms = as_of_ms;
            }
            return Ok(false);
        }
        self.rebuild_posted()?;
        Ok(true)
    }

    /// Single shared decision function for every pull answer (foreground refresh, simulation
    /// background check, and REST background check). Losing access always wins over a stale
    /// checkpoint check.
    pub(crate) fn apply_pull_answer(
        &mut self,
        role: Role,
        since: Option<u64>,
        answer: Result<ProjectionBatch, AuthorityError>,
        expected_cp: Option<Option<u64>>,
    ) -> InitialPull {
        match answer {
            Ok(batch) if batch.role != role => {
                if let Err(error) = self.downgrade(batch.role) {
                    self.mark_sync_problem();
                    return InitialPull::Done(PullDone::Problem {
                        auth: false,
                        message: Some(error),
                    });
                }
                return InitialPull::Done(PullDone::AccessChanged);
            }
            Err(AuthorityError::Denied) => {
                if let Err(error) = self.revoke() {
                    self.mark_sync_problem();
                    return InitialPull::Done(PullDone::Problem {
                        auth: false,
                        message: Some(error),
                    });
                }
                return InitialPull::Done(PullDone::AccessChanged);
            }
            _ => {}
        }
        if let Some(want) = expected_cp {
            let current = match self.projection.checkpoint() {
                Ok(cp) => cp.map(|(c, _)| c),
                Err(error) => {
                    self.mark_sync_problem();
                    return InitialPull::Done(PullDone::Problem {
                        auth: false,
                        message: Some(text(error)),
                    });
                }
            };
            if current != want {
                return match self.ensure_posted_loaded(role) {
                    Ok(true) => InitialPull::Done(PullDone::Changed),
                    Ok(false) => InitialPull::Done(PullDone::Dropped),
                    Err(error) => {
                        self.mark_sync_problem();
                        InitialPull::Done(PullDone::Problem {
                            auth: false,
                            message: Some(error),
                        })
                    }
                };
            }
        }
        match answer {
            Ok(batch) => match self.store_batch(&batch) {
                Ok(wrote) => {
                    let result = if wrote {
                        self.rebuild_posted().map(|()| true)
                    } else {
                        self.keep_built_at(role, since, batch.checkpoint, batch.as_of_ms)
                    };
                    match result {
                        Ok(rebuilt) => {
                            self.mark_synced(batch.as_of_ms);
                            InitialPull::Done(if rebuilt {
                                PullDone::Changed
                            } else {
                                PullDone::Unchanged
                            })
                        }
                        Err(error) => {
                            self.mark_sync_problem();
                            InitialPull::Done(PullDone::Problem {
                                auth: false,
                                message: Some(error),
                            })
                        }
                    }
                }
                Err(alm_store::ProjectionError::Rejected) if batch.role == role => {
                    InitialPull::NeedsFresh {
                        prior_checkpoint: batch.checkpoint,
                    }
                }
                Err(error) => {
                    self.mark_sync_problem();
                    let _ = self.ensure_posted_loaded(role);
                    InitialPull::Done(PullDone::Problem {
                        auth: false,
                        message: Some(refusal(error)),
                    })
                }
            },
            Err(AuthorityError::Unavailable) => {
                self.mark_offline();
                match self.ensure_posted_loaded(role) {
                    Ok(true) => InitialPull::Done(PullDone::Changed),
                    Ok(false) => InitialPull::Done(PullDone::Offline),
                    Err(error) => {
                        self.mark_sync_problem();
                        InitialPull::Done(PullDone::Problem {
                            auth: false,
                            message: Some(error),
                        })
                    }
                }
            }
            Err(error @ (AuthorityError::SignedOut | AuthorityError::GatewayAuth)) => {
                self.mark_sync_problem();
                let _ = self.ensure_posted_loaded(role);
                InitialPull::Done(PullDone::Problem {
                    auth: true,
                    message: Some(refused(&error)),
                })
            }
            Err(error) => {
                self.mark_sync_problem();
                let _ = self.ensure_posted_loaded(role);
                InitialPull::Done(PullDone::Problem {
                    auth: false,
                    message: Some(refused(&error)),
                })
            }
        }
    }

    /// Applies the full snapshot answer requested after a delta or checkpoint mismatch.
    pub(crate) fn apply_fresh_answer(
        &mut self,
        role: Role,
        answer: Result<ProjectionBatch, AuthorityError>,
        since: Option<u64>,
        prior_checkpoint: u64,
        expected_cp: Option<Option<u64>>,
    ) -> PullDone {
        match answer {
            Ok(fresh) if fresh.role != role => {
                if let Err(error) = self.downgrade(fresh.role) {
                    self.mark_sync_problem();
                    return PullDone::Problem {
                        auth: false,
                        message: Some(error),
                    };
                }
                return PullDone::AccessChanged;
            }
            Err(AuthorityError::Denied) => {
                if let Err(error) = self.revoke() {
                    self.mark_sync_problem();
                    return PullDone::Problem {
                        auth: false,
                        message: Some(error),
                    };
                }
                return PullDone::AccessChanged;
            }
            _ => {}
        }
        if let Some(want) = expected_cp {
            let current = match self.projection.checkpoint() {
                Ok(cp) => cp.map(|(c, _)| c),
                Err(error) => {
                    self.mark_sync_problem();
                    return PullDone::Problem {
                        auth: false,
                        message: Some(text(error)),
                    };
                }
            };
            if current != want {
                return match self.ensure_posted_loaded(role) {
                    Ok(true) => PullDone::Changed,
                    Ok(false) => PullDone::Dropped,
                    Err(error) => {
                        self.mark_sync_problem();
                        PullDone::Problem {
                            auth: false,
                            message: Some(error),
                        }
                    }
                };
            }
        }
        match answer {
            Ok(fresh) => match self
                .apply_fresh_snapshot(&fresh, since, prior_checkpoint)
                .and_then(|()| self.rebuild_posted())
            {
                Ok(()) => {
                    self.mark_synced(fresh.as_of_ms);
                    PullDone::Changed
                }
                Err(error) => {
                    self.mark_sync_problem();
                    PullDone::Problem {
                        auth: false,
                        message: Some(error),
                    }
                }
            },
            Err(AuthorityError::Unavailable) => {
                self.mark_offline();
                match self.ensure_posted_loaded(role) {
                    Ok(true) => PullDone::Changed,
                    Ok(false) => PullDone::Offline,
                    Err(error) => {
                        self.mark_sync_problem();
                        PullDone::Problem {
                            auth: false,
                            message: Some(error),
                        }
                    }
                }
            }
            Err(error @ (AuthorityError::SignedOut | AuthorityError::GatewayAuth)) => {
                self.mark_sync_problem();
                let _ = self.ensure_posted_loaded(role);
                PullDone::Problem {
                    auth: true,
                    message: Some(refused(&error)),
                }
            }
            Err(error) => {
                self.mark_sync_problem();
                let _ = self.ensure_posted_loaded(role);
                PullDone::Problem {
                    auth: false,
                    message: Some(refused(&error)),
                }
            }
        }
    }

    /// Pulls from the stored checkpoint and applies it; opens the projection of the current
    /// role first if the role changed.
    pub(crate) fn refresh(&mut self) -> Result<(), String> {
        // Signed out of the REST authority: nothing to pull until someone signs in.
        if self.signed_out() || self.revoked {
            return Ok(());
        }
        let role = self.role();
        if self.projection.role() != role {
            self.projection = ProjectionStore::open_scoped(&self.device_root, &self.account, role)
                .map_err(text)?;
            self.posted = Posted::empty()?;
        }
        if let Err(error) = self.session_token() {
            self.message = error;
            let _ = self.ensure_posted_loaded(role);
            return Ok(());
        }
        let since = self.projection.checkpoint().map_err(text)?.map(|(c, _)| c);
        if since.is_none() && self.posted.built.is_some() {
            self.posted = Posted::empty()?;
        }
        let Some(pull) = self.pull_once(role, since) else {
            let _ = self.ensure_posted_loaded(role);
            return Ok(());
        };
        let done = match self.apply_pull_answer(role, since, pull, None) {
            InitialPull::Done(done) => done,
            InitialPull::NeedsFresh { prior_checkpoint } => {
                let Some(second) = self.pull_once(role, None) else {
                    let _ = self.ensure_posted_loaded(role);
                    return Ok(());
                };
                self.apply_fresh_answer(role, second, since, prior_checkpoint, None)
            }
        };
        match done {
            PullDone::Problem {
                auth: true,
                message: Some(error),
            } => {
                self.message = error;
                Ok(())
            }
            PullDone::Problem {
                auth: false,
                message: Some(error),
            } => Err(error),
            _ => Ok(()),
        }
    }

    /// Applies a pulled batch with its checkpoint in one transaction: full rows replace what the
    /// device holds; changes are merged into the rows it holds first. Returns `true` when rows
    /// or a snapshot were written (`false` when only the checkpoint or its time moved on).
    pub(crate) fn store_batch(
        &mut self,
        batch: &ProjectionBatch,
    ) -> Result<bool, alm_store::ProjectionError> {
        use alm_store::ProjectionError::Rejected;
        if batch.rows.is_none() {
            let wrote = batch.snapshot.is_some();
            self.projection.apply(batch)?;
            return Ok(wrote);
        }
        let held = self.projection.stored_rows()?;
        let Some((snapshot, rows, full)) =
            alm_sync::delta::device_view(held.as_ref(), batch).map_err(|_| Rejected)?
        else {
            // Identical rows: advance only the checkpoint and timestamp, never rewrite rows.
            let meta = ProjectionBatch {
                role: batch.role,
                checkpoint: batch.checkpoint,
                as_of_ms: batch.as_of_ms,
                snapshot: None,
                rows: None,
            };
            self.projection.apply(&meta)?;
            return Ok(false);
        };
        let merged = ProjectionBatch {
            role: batch.role,
            checkpoint: batch.checkpoint,
            as_of_ms: batch.as_of_ms,
            snapshot: Some(snapshot),
            rows: None,
        };
        self.projection.apply_with_rows(&merged, &rows, full)?;
        Ok(true)
    }

    /// The stored projection for the current role (refreshed first).
    pub(crate) fn projected(&mut self) -> Result<StoredProjection, String> {
        self.refresh()?;
        self.held_projection()
    }

    /// Borrows the in-memory copy of the stored projection (empty before the first load).
    pub(crate) fn held_stored(&self) -> &StoredProjection {
        static EMPTY: std::sync::OnceLock<StoredProjection> = std::sync::OnceLock::new();
        self.posted.stored.as_ref().unwrap_or_else(|| {
            EMPTY.get_or_init(|| StoredProjection {
                checkpoint: 0,
                as_of_ms: 0,
                snapshot: Default::default(),
            })
        })
    }

    /// Rendering already refreshed before it checked the session and role. Do not pull again
    /// after that check; the rows and access decision must describe the same session.
    pub(crate) fn held_projection(&self) -> Result<StoredProjection, String> {
        Ok(self.held_stored().clone())
    }
}

pub mod account;
mod background;
mod revoke;
pub use background::SyncReply;
pub(crate) use background::background_pull;

/// Every Owner screen rendered from the book rows equals the same screen rendered from the
/// simulation's own state.
#[cfg(test)]
pub(crate) fn assert_book_view(trial: &mut Trial) {
    const SCREENS: [&str; 16] = [
        "customers",
        "expenses",
        "dashboard",
        "reorder",
        "stock",
        "godown",
        "gstsales",
        "products",
        "suppliers",
        "order",
        "purchases",
        "crates",
        "ratelist",
        "reports",
        "counter",
        "sales",
    ];
    trial.set_owner(true).unwrap();
    // A screen the core cannot build fails the same way from both.
    let render = |trial: &mut Trial, screen: &str| {
        trial.message.clear();
        trial.render(screen)
    };
    let from_book: Vec<Result<String, String>> = SCREENS.iter().map(|s| render(trial, s)).collect();
    trial.posted.fixture = trial.authority.fixture().clone();
    trial.posted.cashbook = trial.authority.cashbook().clone();
    // Each render pulls first, and the "Posted data as of" time is the pull's: compare the
    // screens without that line (its minute can turn between the two renders).
    let unstamped = |page: Result<String, String>| {
        page.map(|html| {
            let strip = |html: String, marker: &str, close: &str| match html.find(marker) {
                Some(i) => {
                    let end = html[i..].find(close).map_or(html.len(), |e| i + e);
                    format!("{}{}", &html[..i], &html[end..])
                }
                None => html,
            };
            strip(
                strip(html, "data-freshness", "</div>"),
                r#"<template id="screen-session""#,
                "</template>",
            )
        })
    };
    for (screen, book) in SCREENS.iter().zip(from_book) {
        let (sim, book) = (unstamped(render(trial, screen)), unstamped(book));
        if sim != book {
            let (a, b) = (format!("{book:?}"), format!("{sim:?}"));
            let at = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
            let (a, b): (String, String) = (
                a.chars().skip(at.saturating_sub(200)).take(500).collect(),
                b.chars().skip(at.saturating_sub(200)).take(500).collect(),
            );
            panic!("{screen} differs:\nbook {a}\nsim  {b}");
        }
    }
    trial.posted = Posted::empty().unwrap();
    trial.refresh().unwrap();
}
