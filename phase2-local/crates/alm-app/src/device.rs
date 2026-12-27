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
        let prefix = alm_sync::request_prefix(&self.account, &self.device_id);
        let request = self.outbox.next_request_id(&prefix).map_err(text)?;
        self.outbox
            .record(&request, &intent.canonical())
            .map_err(refusal)?;
        self.deliver(role, &request, intent)
    }

    pub(crate) fn deliver(
        &mut self,
        role: Role,
        request: &str,
        intent: &Intent,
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
                self.outbox
                    .mark(request, OutboxStatus::Unknown, None)
                    .map_err(refusal)?;
                return Err(error);
            }
            result = self.sales_authority().submit(role, &id, intent);
        }
        match result {
            Ok(outcome) => {
                self.outbox
                    .mark(request, OutboxStatus::Confirmed, Some(&outcome.canonical()))
                    .map_err(refusal)?;
                self.refresh()?;
                Ok(outcome)
            }
            Err(
                error @ (AuthorityError::Unavailable
                | AuthorityError::GatewayAuth
                | AuthorityError::SignedOut),
            ) => {
                self.outbox
                    .mark(request, OutboxStatus::Unknown, None)
                    .map_err(refusal)?;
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
        self.refresh()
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

    /// Pulls from the stored checkpoint and applies it; opens the projection of the current
    /// role first if the role changed.
    pub(crate) fn refresh(&mut self) -> Result<(), String> {
        // Signed out of the REST authority: nothing to pull until someone signs in.
        if self.signed_out() || self.revoked {
            return Ok(());
        }
        if let Err(error) = self.session_token() {
            self.message = error;
            return Ok(());
        }
        let role = self.role();
        if self.projection.role() != role {
            self.projection = ProjectionStore::open_scoped(&self.device_root, &self.account, role)
                .map_err(text)?;
            self.posted = Posted::empty()?;
        }
        let since = self.projection.checkpoint().map_err(text)?.map(|(c, _)| c);
        if since.is_none() && self.posted.built.is_some() {
            self.posted = Posted::empty()?;
        }
        let Some(pull) = self.pull_once(role, since) else {
            return Ok(());
        };
        let mut changed = false;
        let mut as_of_only = None;
        match pull {
            // The authority grants less than this device holds: drop it before anything else.
            Ok(batch) if batch.role != role => return self.downgrade(batch.role),
            Err(AuthorityError::Denied) => return self.revoke(),
            Ok(batch) => match self.store_batch(&batch) {
                Ok(wrote) => {
                    changed = wrote;
                    if !wrote {
                        as_of_only = Some((batch.checkpoint, batch.as_of_ms));
                    }
                }
                // The authority's checkpoint is behind ours (its history was reset), or its
                // changes do not fit what this device holds: ask for a full snapshot before
                // replacing the held copy.
                Err(alm_store::ProjectionError::Rejected) if batch.role == role => {
                    let Some(second) = self.pull_once(role, None) else {
                        return Ok(());
                    };
                    match second {
                        Ok(fresh) if fresh.role != role => return self.downgrade(fresh.role),
                        Err(AuthorityError::Denied) => return self.revoke(),
                        Ok(fresh) => {
                            let prepared = if fresh.rows.is_some() {
                                let decoded = alm_sync::delta::device_view(None, &fresh)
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
                                    self.projection.apply(&fresh).map_err(refusal)?;
                                }
                            }
                            changed = true;
                            // The HTML's "Rebuilt from cloud snapshot": logged when the authority's
                            // history restarted behind this device, not for changes that only did not
                            // fit (those rebuild quietly).
                            if since.is_some_and(|since| batch.checkpoint < since) {
                                crate::device_log::record(
                                    &self.device_root,
                                    "sync",
                                    &format!(
                                        "Rebuilt from the authority snapshot (checkpoint {})",
                                        fresh.checkpoint
                                    ),
                                );
                            }
                        }
                        Err(AuthorityError::Unavailable) => {}
                        Err(error @ (AuthorityError::SignedOut | AuthorityError::GatewayAuth)) => {
                            self.message = refused(&error);
                        }
                        Err(error) => return Err(refused(&error)),
                    }
                }
                Err(error) => return Err(refusal(error)),
            },
            // Offline: keep showing the stored projection with its "as of" time.
            Err(AuthorityError::Unavailable) => {}
            Err(error @ (AuthorityError::SignedOut | AuthorityError::GatewayAuth)) => {
                self.message = refused(&error);
            }
            Err(error) => return Err(refused(&error)),
        }
        if !changed {
            if let Some((checkpoint, as_of_ms)) = as_of_only
                && self
                    .posted
                    .built
                    .is_some_and(|(r, c, _)| r == role && c == checkpoint)
                && let Some(stored) = self.posted.stored.as_mut()
            {
                stored.as_of_ms = as_of_ms;
                return Ok(());
            }
            if as_of_only.is_none() && self.posted.built.is_some_and(|(r, _, _)| r == role) {
                return Ok(());
            }
        }
        self.rebuild_posted()
    }

    /// Applies a pulled batch with its checkpoint in one transaction: full rows replace what the
    /// device holds; changes are merged into the rows it holds first. Returns `true` when rows
    /// or a snapshot were written (`false` when only the checkpoint time moved on).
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
            let wrote = batch.snapshot.is_some();
            self.projection.apply(batch)?;
            return Ok(wrote);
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
mod revoke;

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
        page.map(|html| match html.find("data-freshness") {
            Some(i) => {
                let end = html[i..].find("</div>").map_or(html.len(), |e| i + e);
                format!("{}{}", &html[..i], &html[end..])
            }
            None => html,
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
