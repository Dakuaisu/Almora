//! The device data layer: actions become intents stored in the outbox before they are sent to
//! the `SalesAuthority`; posted data shown on screens comes from the account's projection.
//! A stored intent is only ever sent again under its original request ID: by an explicit retry,
//! or by pressing the same button again once the server says that it does not hold it.
use alm_core::confirmation::ConfirmationFixture;
use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::confirmation::owner_billing::DirectoryCustomer;
use alm_core::projection::{ProjectionBatch, ProjectionSnapshot};
use alm_core::{Money, ProductId, Role};
use alm_store::{OutboxEntry, OutboxStatus, ProjectionStore, StoredProjection};
use alm_sync::{
    AuthorityError, Intent, Lookup, Outcome, PullSince, RequestId, SalesAuthority as _,
};

use crate::{Trial, refusal, text};

/// How long a device may keep showing its saved copy without a server answer.
pub(crate) const OFFLINE_LIMIT_MS: u64 = 7 * 24 * 60 * 60 * 1000;
/// Clock rollback beyond this locks the device until the server answers again.
const CLOCK_BACK_LIMIT_MS: u64 = 10 * 60 * 1000;
/// Minimum interval between routine writes of the session metadata file.
const MARKER_WRITE_INTERVAL_MS: u64 = 10 * 60 * 1000;
/// Plain refusal shown when a brand-new command cannot reach the server and nothing left the device.
pub(crate) const NOT_SENT_MSG: &str =
    "No connection: nothing was saved. Press again when it is back.";
/// Plain refusal shown when a retry cannot reach the server (the first attempt may have been saved).
pub(crate) const RETRY_NOT_SENT_MSG: &str =
    "No connection: it is still not known whether this was saved. Press again when it is back.";
/// Outcome marker prefix for a request confirmed by a lookup before the user was told.
pub(crate) const UNSEEN_CONFIRMED_PREFIX: &str = "unseen:";
/// Shown when pressing again could not find out whether the first request was saved.
pub(crate) const NOT_CHECKED_MSG: &str = "The server could not say whether this was saved, so it is still not known. Press again in a moment.";
/// Outcome marker stored for a brand-new `send` rejected by PostgREST due to a refused token
/// before the RPC executed, distinguishing it from a refusal by the server's business rules.
pub(crate) const TOKEN_NOT_RUN: &str = "not_run:token";
/// Outcome marker stored for a brand-new `send` that failed before leaving the device.
pub(crate) const OFFLINE_NOT_RUN: &str = "not_run:offline";

pub(crate) fn is_not_run(outcome: Option<&str>) -> bool {
    outcome.is_some_and(|s| s.starts_with("not_run:"))
}

/// Canonical outcome text stored for a confirmed request, stripping the unseen-lookup marker.
#[cfg(test)]
pub(crate) fn confirmed_outcome(outcome: Option<&str>) -> Option<&str> {
    outcome.map(|s| s.strip_prefix(UNSEEN_CONFIRMED_PREFIX).unwrap_or(s))
}

/// The stored answer of a request a check found saved, while nobody was told.
fn unseen(entry: &OutboxEntry) -> Option<&str> {
    entry
        .outcome
        .as_deref()
        .filter(|_| entry.status == OutboxStatus::Confirmed)?
        .strip_prefix(UNSEEN_CONFIRMED_PREFIX)
}

/// `error` as told for a request that was sent before (`asked`) and may have been saved then.
pub(crate) fn still_unknown(asked: bool, error: String) -> String {
    if asked && error == NOT_SENT_MSG {
        RETRY_NOT_SENT_MSG.into()
    } else {
        error
    }
}

/// What pressing a button again means once the server holds the first request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Again {
    /// There can be only one: the stored answer is the answer.
    Once,
    /// It sets a state that may have changed since: only a new request sets it now.
    State,
    /// Every request adds one more: nothing is sent, and the press says so.
    Another,
}

/// What pressing again means for `intent`, and what a person calls it ("the payment").
pub(crate) fn again(intent: &Intent) -> (Again, &'static str) {
    use Again::{Another, Once, State};
    match intent {
        // One bill per draft, and a bill is never deleted.
        Intent::PostSale(_) => (Once, "bill"),
        Intent::SellCrate(_) => (Once, "crate bill"),
        // Each names the version or the remaining quantities it was made from. Those only move
        // on, so the server takes the same terms once.
        Intent::EditBill { .. } => (Once, "change to the bill"),
        Intent::EditPurchaseOrder { .. } => (Once, "change to the purchase order"),
        Intent::ReceivePurchaseOrder { .. } | Intent::ReceiveGoods { .. } => {
            (Once, "receipt of the goods")
        }
        Intent::ClosePurchaseOrder { .. } => (Once, "closing of the purchase order"),
        Intent::SaveGstBill { .. }
        | Intent::SaveReviewedGstBill { .. }
        | Intent::ImportGstBill { .. } => (Once, "GST invoice"),
        Intent::SaveShopDetails(_) => (Once, "change to the shop's details"),
        Intent::ImportLegacy(_) => (Once, "legacy import"),
        // Only an empty server takes it.
        Intent::FillFromBackup(_) => (Once, "filling of the server from the backup"),
        Intent::ResolveLegacyQuarantine(_) => (Once, "decision on the held record"),
        // These IDs are never given out again, so what was deleted stays deleted.
        Intent::DeletePurchaseOrder { .. } => (Once, "deletion of the purchase order"),
        Intent::DeleteCashDay { .. } => (Once, "deletion of the Cash Book day"),
        Intent::DeleteCustomer { .. } => (Once, "deletion of the customer"),
        Intent::DeleteGstBill { .. } => (Once, "deletion of the GST invoice"),
        // A new product or crate can take the ID of a deleted one, and a deleted supplier is
        // listed again under its own when an order names it.
        Intent::DeleteProduct { .. } => (State, "deletion of the product"),
        Intent::DeleteCrate { .. } => (State, "deletion of the crate template"),
        Intent::DeleteSupplier { .. } => (State, "deletion of the supplier"),
        // Undone, or set to something else and back: the same terms again are a new wish.
        Intent::CancelSale { .. } => (State, "cancellation of the bill"),
        Intent::RestoreSale { .. } => (State, "undo of the bill's cancellation"),
        Intent::CancelGstBill { .. } => (State, "cancellation of the GST invoice"),
        Intent::EditSale { .. } => (State, "change to the bill"),
        Intent::EditSupplier { .. } => (State, "change to the supplier"),
        Intent::SetSupplierPrices { .. } => (State, "row of supplier prices"),
        Intent::SetReorderDefault { .. } => (State, "default reorder level"),
        Intent::SetLoadingDefault { .. } => (State, "default loading charge"),
        Intent::SaveOpening { .. } => (State, "opening balance"),
        Intent::SaveGodown { .. } => (State, "godown row"),
        Intent::DeleteGodown { .. } => (State, "removal of the godown row"),
        // The same count can be due again once the stock is back at the figure it started from.
        Intent::CountStock { .. } => (State, "stock count"),
        // With an ID the form sets what is there; without one it adds a row.
        Intent::SaveCashDay { id: Some(_), .. } => (State, "change to the Cash Book day"),
        Intent::SaveCashDay { id: None, .. } => (Another, "Cash Book day"),
        Intent::SaveCrate(terms) if terms.id.is_some() => (State, "change to the crate template"),
        Intent::SaveCrate(_) => (Another, "crate template"),
        // A name or product ID is taken only while its row is there. It may be deleted by now, so
        // "saved the first time" is all that can be said.
        Intent::SaveCustomer(contact) if contact.id.is_some() => (State, "change to the customer"),
        Intent::SaveCustomer(_) => (Another, "customer"),
        Intent::SaveProduct(terms) if !terms.new => (State, "change to the product"),
        Intent::SaveProduct(_) => (Another, "product"),
        Intent::AddSupplier { .. } => (Another, "supplier"),
        Intent::RecordReceipt { .. } => (Another, "payment"),
        Intent::SavePurchaseOrder(_) => (Another, "purchase order"),
        // Each adds a line to the activity log.
        Intent::RecordRestore => (Another, "restore of the backup"),
    }
}

/// Why the device is showing the offline lock screen.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum OfflineLock {
    Empty,
    Expired { since_ms: u64 },
    ClockBack,
}

/// Summary of applying lookup results against the local outbox.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct LookupSummary {
    pub(crate) changed: bool,
    /// Each request found saved, as [`again`] names it.
    pub(crate) confirmed: Vec<&'static str>,
    pub(crate) rejected: usize,
    pub(crate) still_unknown: usize,
    /// Of those, the ones a server filled from a backup knows nothing of.
    pub(crate) filled: usize,
}

/// All background-sync, session-generation and offline-access state kept on `Trial`.
pub(crate) struct SyncState {
    /// Launch still needs to open the saved session metadata and refresh token from disk.
    pub(crate) open_saved_pending: bool,
    /// Bumped on every sign-in, sign-out, account switch, role switch, authority switch or panic
    /// recovery so late background answers from an earlier session are dropped.
    pub(crate) session_gen: u64,
    /// Truthful footer status: when the server last answered, or offline and since when.
    pub(crate) status: SyncStatus,
    /// The single in-flight token renewal, with a lease so a hung one cannot block forever.
    pub(crate) renewing: Option<RenewInFlight>,
    pub(crate) next_renew_id: u64,
    pub(crate) renewal_lease: std::time::Duration,
    /// Time limit for pulls triggered inside a foreground press (saves, stale checks, counts).
    pub(crate) press_pull_timeout: std::time::Duration,
    /// When the server last answered, by this device's own clock.
    pub(crate) last_answered_ms: Option<u64>,
    /// When the session metadata file was last written, to throttle routine writes.
    pub(crate) marker_written_at_ms: Option<u64>,
    /// Whether the most recently drawn screen was the offline lock screen.
    pub(crate) drawn_locked: bool,
    /// Consecutive failed background checks (HTML L9654-9661, `_sbErrN === 3`).
    pub(crate) consecutive_failures: u32,
    /// True after opening or a failed check, so the next good answer looks up unresolved requests.
    pub(crate) need_outbox_lookup: bool,
}

impl SyncState {
    pub(crate) fn new() -> Self {
        Self {
            open_saved_pending: false,
            session_gen: 0,
            status: SyncStatus::Idle,
            renewing: None,
            next_renew_id: 0,
            renewal_lease: std::time::Duration::from_secs(25),
            press_pull_timeout: std::time::Duration::from_secs(20),
            last_answered_ms: None,
            marker_written_at_ms: None,
            drawn_locked: false,
            consecutive_failures: 0,
            need_outbox_lookup: false,
        }
    }

    pub(crate) fn reset_session(&mut self) {
        self.session_gen = self.session_gen.wrapping_add(1);
        self.status = SyncStatus::Idle;
        self.renewing = None;
        self.last_answered_ms = None;
        self.marker_written_at_ms = None;
        self.drawn_locked = false;
        self.consecutive_failures = 0;
        self.need_outbox_lookup = false;
        self.open_saved_pending = false;
    }
}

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
            "No answer from the server: it may or may not have been saved. Press again: it will not be saved twice.".into()
        }
        AuthorityError::NotSent => NOT_SENT_MSG.into(),
        AuthorityError::GatewayAuth => {
            "The server's gateway refused the connection. Check the connection settings and try again.".into()
        }
        AuthorityError::SignedOut => "The server did not accept this sign-in. Try again.".into(),
    }
}

/// [`refused`] in the words of `intent`'s own screen.
fn refused_for(intent: &Intent, error: &AuthorityError) -> String {
    match (intent, error) {
        (Intent::SaveShopDetails(_), AuthorityError::StaleReview) => {
            "The shop's details were changed after this form was opened: nothing was saved. Open Settings again to see them as they are now.".into()
        }
        _ => refused(error),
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
    /// The device's file holds rows that cannot be proved: none are shown, and the next answer
    /// is followed by a full pull.
    unproved: bool,
}

/// The customers the authority holds (added ones too, with their contacts): the ones every picker
/// and form offers.
pub(crate) fn directory_customers(snapshot: &ProjectionSnapshot) -> Vec<DirectoryCustomer> {
    let customers = snapshot.customers.iter();
    customers
        .map(|c| DirectoryCustomer {
            id: c.id.clone(),
            name: c.name.clone(),
            mobile: c.mobile.clone(),
            addr1: c.addr1.clone(),
            addr2: c.addr2.clone(),
            gstin: c.gstin.clone(),
        })
        .collect()
}

impl Posted {
    /// The device's file holds rows that cannot be proved.
    pub(crate) const fn unproved(&self) -> bool {
        self.unproved
    }

    pub(crate) fn empty() -> Result<Self, String> {
        Ok(Self {
            fixture: ConfirmationFixture::new(ProductId::new(0), 0, Money::from_minor_units(0))
                .map_err(refusal)?,
            cashbook: ManualCashBook::default(),
            lists: alm_core::projection::ProjectionSnapshot::default(),
            stored: None,
            balances: std::collections::BTreeMap::new(),
            built: None,
            unproved: false,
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

    /// Loads the stored projection from disk without contacting the server.
    pub(crate) fn reload_from_disk(&mut self) -> Result<(), String> {
        self.rebuild_posted()
    }

    /// Rebuilds the screens' view when the stored projection moved on.
    fn rebuild_posted(&mut self) -> Result<(), String> {
        match self.projection.load() {
            Err(alm_store::DraftStorageError::InvalidOutput) => {
                self.posted = Posted::empty()?;
                self.posted.unproved = true;
                Ok(())
            }
            stored => self.build_posted(stored.map_err(text)?),
        }
    }

    /// Rebuilds the screens' view from what the file holds now.
    fn build_posted(&mut self, stored: Option<StoredProjection>) -> Result<(), String> {
        let role = self.role();
        #[cfg(test)]
        self.load_count
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let Some(stored) = stored else {
            if self.posted.built.is_some() || self.posted.stored.is_some() || self.posted.unproved {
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
        if !stored.snapshot.customers.is_empty() {
            self.directory.customers = directory_customers(&stored.snapshot);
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
                    unproved: false,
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
                    unproved: false,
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

    /// Stores `intent` under a new request ID, then sends it. Pressed again after a lost answer it
    /// goes on as [`Self::press`] says, so nothing is recorded twice.
    pub(crate) fn send(&mut self, intent: &Intent) -> Result<Outcome, String> {
        self.press(intent).map(|(outcome, _)| outcome)
    }

    /// As [`Self::send`], with the words for the page: `said` for what this press saved, or that
    /// the first press had saved it and nothing new was recorded.
    pub(crate) fn send_saying(
        &mut self,
        intent: &Intent,
        said: impl FnOnce(&Outcome) -> String,
    ) -> Result<Outcome, String> {
        let (outcome, before) = self.press(intent)?;
        self.message = if before {
            format!(
                "The {} was saved the first time ✓ Nothing new was recorded. To add a second one, enter it again.",
                again(intent).1
            )
        } else {
            said(&outcome)
        };
        Ok(outcome)
    }

    /// Whether a request with these terms waits in the outbox with an answer nobody has seen.
    /// What it saved may have been pulled since, so a form's own check must not refuse the press.
    pub(crate) fn unanswered(&self, intent: &Intent) -> Result<bool, String> {
        let canonical = intent.canonical();
        Ok(self.outbox.entries().map_err(text)?.iter().any(|entry| {
            entry.intent == canonical
                && (matches!(entry.status, OutboxStatus::Pending | OutboxStatus::Unknown)
                    || unseen(entry).is_some())
        }))
    }

    /// One press of a button. Terms that already wait with an answer nobody has seen are asked
    /// about first: a request the server does not hold goes again under its own ID, and for one
    /// it holds [`again`] decides what the press means. The outcome comes with `true` when the
    /// first press had saved it and this one recorded nothing.
    fn press(&mut self, intent: &Intent) -> Result<(Outcome, bool), String> {
        let role = self.require(intent.capability())?;
        let canonical = intent.canonical();
        let mut saved = Vec::new();
        let mut absent = None;
        for entry in self.outbox.entries().map_err(text)? {
            if entry.intent != canonical {
                continue;
            }
            let lookup = match (entry.status, unseen(&entry)) {
                (_, Some(stored)) => Lookup::Committed(
                    Outcome::parse(stored).ok_or("The stored answer is unreadable.")?,
                ),
                (OutboxStatus::Pending | OutboxStatus::Unknown, None) => {
                    self.ask(role, &entry.request_id, intent)?
                }
                (OutboxStatus::Confirmed | OutboxStatus::Rejected, None) => continue,
            };
            match lookup {
                Lookup::Committed(outcome) => saved.push((entry.request_id, outcome)),
                Lookup::NotCommitted => absent = Some(entry.request_id),
                Lookup::Filled => {
                    self.after_filling(&entry.request_id, intent)?;
                    absent = Some(entry.request_id);
                }
                Lookup::OtherIntent => {
                    let said = refused(&AuthorityError::Conflict);
                    self.outbox
                        .mark(&entry.request_id, OutboxStatus::Rejected, Some(&said))
                        .map_err(refusal)?;
                    return Err(said);
                }
            }
        }
        for (request, outcome) in &saved {
            self.outbox
                .mark(request, OutboxStatus::Confirmed, Some(&outcome.canonical()))
                .map_err(refusal)?;
            self.fill_answered(intent, true);
        }
        let Some((_, first)) = saved.pop() else {
            return self
                .deliver_as(role, absent, intent)
                .map(|outcome| (outcome, false));
        };
        let kind = again(intent).0;
        if kind != Again::State {
            // The screen goes on from what the server holds, as after any save.
            if self.refresh().is_err() {
                self.mark_sync_problem();
            }
            return Ok((first, kind == Again::Another));
        }
        match self.deliver_as(role, absent, intent) {
            Ok(outcome) => Ok((outcome, false)),
            Err(error) => {
                let refused = self.refused_last(intent)? && self.refresh().is_ok();
                if refused && self.already_so(intent) {
                    Ok((first, false))
                } else {
                    Err(still_unknown(true, error))
                }
            }
        }
    }

    /// Whether the data this device holds is already as `intent` asks, for the requests the
    /// server refuses when their first one left nothing to do.
    fn already_so(&self, intent: &Intent) -> bool {
        let role = self.role();
        match intent {
            Intent::DeleteProduct { id } => self
                .posted
                .open_product_entry(role, ProductId::new(*id))
                .is_err(),
            Intent::DeleteCrate { id } => self.posted.crate_template_id(role, *id).is_err(),
            Intent::DeleteSupplier { id } => self.listed_supplier(&id.to_string()).is_err(),
            Intent::DeleteGodown { item } => self.posted.manual_godown_row(role, item).is_err(),
            Intent::CountStock {
                product,
                counted,
                loose,
                fridge,
                ..
            } => self
                .posted
                .open_physical_count(role, ProductId::new(*product))
                .is_ok_and(|held| {
                    let pieces = counted
                        .checked_mul(held.pack.into())
                        .and_then(|pieces| pieces.checked_add(loose.unwrap_or(0).into()));
                    pieces == Some(held.on_hand_pieces)
                        && fridge.is_none_or(|fridge| fridge == held.fridge)
                }),
            _ => false,
        }
    }

    /// Asks the server about one waiting request. Without a usable answer nothing changes and the
    /// error says that it is still not known. Access is judged by pulls and sign-in alone.
    fn ask(&mut self, role: Role, request: &str, intent: &Intent) -> Result<Lookup, String> {
        let id = RequestId::new(request).map_err(refusal)?;
        self.session_token()
            .map_err(|error| still_unknown(true, error))?;
        let (device, account) = (self.device_id.clone(), self.account.clone());
        self.authority.set_caller(&device, &account);
        let mut answer = self.sales_authority().lookup(role, &id, intent);
        if matches!(answer, Err(AuthorityError::SignedOut)) {
            self.renew_session_token()?;
            answer = self.sales_authority().lookup(role, &id, intent);
        }
        answer.map_err(|error| match error {
            AuthorityError::NotSent | AuthorityError::Unavailable => {
                self.mark_offline();
                still_unknown(true, refused(&error))
            }
            _ => NOT_CHECKED_MSG.into(),
        })
    }

    /// Sends `intent` again under the ID of a waiting `request`, or under a new one stored first.
    fn deliver_as(
        &mut self,
        role: Role,
        request: Option<String>,
        intent: &Intent,
    ) -> Result<Outcome, String> {
        if let Some(request) = request {
            return self.deliver_with(role, &request, intent, false);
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

    /// Marks a brand-new request that did not execute on the server (`TOKEN_NOT_RUN` or
    /// `OFFLINE_NOT_RUN`). If the session ended or was revoked, scrubs resolved outbox payloads
    /// immediately and reports any failure.
    fn mark_not_run(&mut self, request: &str, marker: &str) -> Result<(), String> {
        self.outbox
            .mark(request, OutboxStatus::Rejected, Some(marker))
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
        if let Err(error) = self.session_token() {
            return Err(still_unknown(!fresh, error));
        }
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
                    self.mark_not_run(request, TOKEN_NOT_RUN)?;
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
                self.fill_answered(intent, true);
                // Once confirmed, the press must report success even if the follow-up pull fails.
                if self.refresh().is_err() {
                    self.mark_sync_problem();
                }
                Ok(outcome)
            }
            Err(AuthorityError::NotSent) => {
                self.mark_offline();
                if fresh {
                    self.mark_not_run(request, OFFLINE_NOT_RUN)?;
                    Err(NOT_SENT_MSG.into())
                } else {
                    self.outbox
                        .mark(request, OutboxStatus::Unknown, None)
                        .map_err(refusal)?;
                    Err(RETRY_NOT_SENT_MSG.into())
                }
            }
            Err(error @ (AuthorityError::Unavailable | AuthorityError::GatewayAuth)) => {
                if error == AuthorityError::Unavailable {
                    self.mark_offline();
                } else {
                    self.mark_sync_problem();
                }
                self.outbox
                    .mark(request, OutboxStatus::Unknown, None)
                    .map_err(refusal)?;
                Err(refused(&error))
            }
            Err(error @ AuthorityError::SignedOut) => {
                if fresh {
                    // PostgREST rejects an expired token before executing the RPC.
                    self.mark_not_run(request, TOKEN_NOT_RUN)?;
                } else {
                    self.outbox
                        .mark(request, OutboxStatus::Unknown, None)
                        .map_err(refusal)?;
                }
                Err(refused(&error))
            }
            Err(error) => {
                let said = refused_for(intent, &error);
                self.outbox
                    .mark(request, OutboxStatus::Rejected, Some(&said))
                    .map_err(refusal)?;
                self.fill_answered(intent, false);
                Err(said)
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
        match self.clear_to_send(request, &intent)? {
            Some(anew) => self.send_anew(request, &anew),
            None => self.deliver(role, request, &intent),
        }
    }

    /// Applies lookup answers to the outbox, updating only entries that are still unresolved so
    /// a foreground retry confirmed meanwhile is never overwritten. Entries found committed carry
    /// the `UNSEEN_CONFIRMED_PREFIX` until the user is told once.
    pub(crate) fn apply_lookup_results(&mut self, results: &[(String, Lookup)]) -> LookupSummary {
        let mut summary = LookupSummary::default();
        for (req_id, lookup) in results {
            let Ok(Some(current)) = self.outbox.get(req_id) else {
                continue;
            };
            if !matches!(
                current.status,
                OutboxStatus::Pending | OutboxStatus::Unknown
            ) {
                continue;
            }
            let (status, note) = match lookup {
                Lookup::Committed(outcome) => (
                    OutboxStatus::Confirmed,
                    Some(format!("{UNSEEN_CONFIRMED_PREFIX}{}", outcome.canonical())),
                ),
                Lookup::NotCommitted => (OutboxStatus::Unknown, None),
                Lookup::Filled => {
                    summary.filled += 1;
                    (OutboxStatus::Unknown, Some(filled::FILLED.to_owned()))
                }
                Lookup::OtherIntent => (
                    OutboxStatus::Rejected,
                    Some(refused(&AuthorityError::Conflict)),
                ),
            };
            if current.status != status || current.outcome != note {
                if self.outbox.mark(req_id, status, note.as_deref()).is_ok() {
                    summary.changed = true;
                    match status {
                        OutboxStatus::Confirmed => {
                            let intent = Intent::parse(&current.intent);
                            if let Some(intent) = &intent {
                                self.fill_answered(intent, true);
                            }
                            summary
                                .confirmed
                                .push(intent.map_or("waiting action", |intent| again(&intent).1));
                        }
                        OutboxStatus::Rejected => summary.rejected += 1,
                        OutboxStatus::Pending | OutboxStatus::Unknown => summary.still_unknown += 1,
                    }
                }
            } else if status == OutboxStatus::Unknown {
                summary.still_unknown += 1;
            }
        }
        summary
    }

    /// Resolves unresolved outbox entries synchronously against the current authority.
    /// Access is judged by pulls and sign-in alone, so a refused lookup leaves entries unknown.
    pub(crate) fn lookup_unresolved_foreground(&mut self) -> (LookupSummary, bool, bool) {
        if self.require_session().is_err()
            || !alm_core::permissions::allows(
                self.role(),
                alm_core::permissions::Capability::RequestLookup,
            )
        {
            return (LookupSummary::default(), false, false);
        }
        let role = self.role();
        let Ok(entries) = self.outbox.unresolved() else {
            return (LookupSummary::default(), false, true);
        };
        let (device, account) = (self.device_id.clone(), self.account.clone());
        self.authority.set_caller(&device, &account);
        let mut results = Vec::new();
        let mut offline = false;
        let mut failed = false;
        for entry in entries {
            let (Ok(id), Some(intent)) = (
                RequestId::new(&entry.request_id),
                Intent::parse(&entry.intent),
            ) else {
                continue;
            };
            let mut answer = self.sales_authority().lookup(role, &id, &intent);
            if matches!(answer, Err(AuthorityError::SignedOut)) {
                if self.renew_session_token().is_err() {
                    if self.signed_out() || self.revoked {
                        return (LookupSummary::default(), false, true);
                    }
                    offline = true;
                    break;
                }
                answer = self.sales_authority().lookup(role, &id, &intent);
            }
            match answer {
                Ok(lookup) => results.push((entry.request_id, lookup)),
                Err(AuthorityError::NotSent | AuthorityError::Unavailable) => {
                    offline = true;
                    break;
                }
                Err(_) => {
                    failed = true;
                }
            }
        }
        let summary = self.apply_lookup_results(&results);
        if !offline && !failed {
            self.sync.need_outbox_lookup = false;
        }
        (summary, offline, failed)
    }

    /// On reconnect: refreshes first (unlocking a fresh sign-in), then resolves every unresolved
    /// intent by status lookup without re-sending anything.
    pub(crate) fn reconnect(&mut self) -> Result<(), String> {
        self.reconnect_within(self.sync.press_pull_timeout)
    }

    pub(crate) fn reconnect_within(&mut self, timeout: std::time::Duration) -> Result<(), String> {
        if self.refresh_within(timeout).is_err() {
            self.mark_sync_problem();
        }
        let (_, offline, failed) = self.lookup_unresolved_foreground();
        if offline || failed {
            self.sync.need_outbox_lookup = true;
        }
        Ok(())
    }

    /// Explicit "Check status" press: gets a token first, asks the server about waiting requests,
    /// and reports honestly what happened (saved, not known yet, or no connection).
    pub(crate) fn check_outbox_status(&mut self) -> Result<(), String> {
        self.require(alm_core::permissions::Capability::RequestStatus)?;
        if self.rest.is_some()
            && let Err(error) = self.session_token()
        {
            if error == NOT_SENT_MSG {
                return Err(
                    "No connection: could not check status. Try again when it is back.".into(),
                );
            }
            return Err(error);
        }
        let had_waiting = !self.outbox.unresolved().map_err(text)?.is_empty();
        let (summary, offline, failed) = self.lookup_unresolved_foreground();
        let none_saved = summary.confirmed.is_empty();
        if offline && none_saved && summary.rejected == 0 {
            self.mark_offline();
            return Err("No connection: could not check status. Try again when it is back.".into());
        }
        if failed && none_saved && summary.rejected == 0 && summary.still_unknown == 0 {
            return Err(
                "Could not check status with the server right now. Try again in a moment.".into(),
            );
        }
        if self.refresh().is_err() {
            self.mark_sync_problem();
        } else if !had_waiting && matches!(self.sync.status, SyncStatus::Offline { .. }) {
            return Err("No connection: could not check status. Try again when it is back.".into());
        }
        if !none_saved && summary.still_unknown == 0 {
            self.message = "Confirmed: the waiting action was already saved ✓".into();
        } else if !none_saved {
            self.warn("Some waiting actions were saved; others are still not known yet.");
        } else if summary.filled > 0 {
            self.warn("The server was filled from a backup since, so it cannot say whether this was saved. See what the card says.");
        } else if summary.still_unknown > 0 {
            self.warn("Not known yet: the server has no record of this request yet.");
        } else if summary.rejected > 0 {
            self.warn("A waiting request conflicted with another action on the server.");
        } else if had_waiting {
            self.warn(
                "Some waiting requests could not be checked right now. Try again in a moment.",
            );
        } else {
            self.message = "No waiting requests to check.".into();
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

    pub(crate) fn offline_lock(&self) -> Option<OfflineLock> {
        if self.rest_config.is_none() || self.session.is_none() || self.revoked {
            return None;
        }
        if self.projection.checkpoint().ok().flatten().is_none() {
            return Some(OfflineLock::Empty);
        }
        let Some(last) = self.sync.last_answered_ms else {
            return Some(OfflineLock::Empty);
        };
        let now = self.now_ms();
        if last.saturating_sub(now) > CLOCK_BACK_LIMIT_MS {
            Some(OfflineLock::ClockBack)
        } else if now.saturating_sub(last) > OFFLINE_LIMIT_MS {
            Some(OfflineLock::Expired { since_ms: last })
        } else {
            None
        }
    }

    pub(crate) fn offline_locked(&self) -> bool {
        self.offline_lock().is_some()
    }

    pub(crate) fn mark_synced(&mut self, as_of_ms: u64) {
        let now = self.now_ms();
        let at_ms = if as_of_ms > 0 { as_of_ms } else { now };
        self.sync.status = SyncStatus::Synced { at_ms };
        self.sync.consecutive_failures = 0;
        self.sync.last_answered_ms = Some(now);
        let _ = self.write_signed_in_record(false);
    }

    pub(crate) fn mark_offline(&mut self) {
        self.sync.need_outbox_lookup = true;
        let since_ms = self
            .sync
            .last_answered_ms
            .filter(|&ms| ms > 0)
            .unwrap_or_else(|| self.now_ms());
        self.sync.status = match self.sync.status {
            offline @ SyncStatus::Offline { .. } => offline,
            SyncStatus::Synced { .. } | SyncStatus::Idle | SyncStatus::Problem { .. } => {
                SyncStatus::Offline { since_ms }
            }
        };
    }

    pub(crate) fn mark_sync_problem(&mut self) {
        self.sync.need_outbox_lookup = true;
        let since_ms = self
            .sync
            .last_answered_ms
            .filter(|&ms| ms > 0)
            .unwrap_or_else(|| self.now_ms());
        self.sync.status = match self.sync.status {
            problem @ SyncStatus::Problem { .. } => problem,
            SyncStatus::Synced { .. } | SyncStatus::Idle | SyncStatus::Offline { .. } => {
                SyncStatus::Problem { since_ms }
            }
        };
    }

    /// Counts consecutive failed background checks; on the third in a row returns the one plain
    /// message shown on narrow screens until a check succeeds again (HTML L9654-9661).
    pub(crate) fn record_sync_failure(&mut self, offline: bool) -> Option<String> {
        self.sync.consecutive_failures = self.sync.consecutive_failures.saturating_add(1);
        (self.sync.consecutive_failures == 3).then(|| {
            if offline {
                "Sync problem: will retry (no connection)".to_owned()
            } else {
                "Sync problem: will retry (the server's answer could not be used)".to_owned()
            }
        })
    }

    pub(crate) fn marker_write_due(&self, now: u64) -> bool {
        !self
            .sync
            .marker_written_at_ms
            .is_some_and(|w| now >= w && now - w < MARKER_WRITE_INTERVAL_MS)
    }

    pub(crate) fn renewal_active(&self) -> bool {
        self.sync
            .renewing
            .as_ref()
            .is_some_and(|r| r.started.elapsed() < self.sync.renewal_lease)
    }

    pub(crate) fn claim_renewal(&mut self) -> u64 {
        self.sync.next_renew_id = self.sync.next_renew_id.wrapping_add(1).max(1);
        let id = self.sync.next_renew_id;
        self.sync.renewing = Some(RenewInFlight {
            id,
            started: std::time::Instant::now(),
        });
        id
    }

    pub(crate) fn clear_renewal(&mut self, id: u64) {
        if self.sync.renewing.as_ref().is_some_and(|r| r.id == id) {
            self.sync.renewing = None;
        }
    }

    /// "Estimate #N" above New Bill (`setHead`, L3949): the number the next bill gets, named only
    /// while this device is up to date. The server gives the number when the bill posts.
    pub(crate) fn bill_subtitle(&self) -> String {
        let holds_bills = self.role() == Role::Owner || self.manager_book();
        if holds_bills && matches!(self.sync.status, SyncStatus::Synced { .. }) {
            format!("Estimate #{}", self.posted.next_invoice())
        } else {
            "A draft until it is posted".to_owned()
        }
    }

    pub(crate) fn footer(&self) -> (String, String) {
        let (authority, dot) = crate::views::footer_status(
            self.simulated(),
            self.sync.status,
            self.utc_offset_minutes,
        );
        (authority, dot.to_owned())
    }

    fn apply_fresh_snapshot(
        &mut self,
        fresh: &ProjectionBatch,
        since: Option<u64>,
        prior_checkpoint: u64,
    ) -> Result<(), String> {
        let rows = alm_sync::delta::device_rows(None, fresh)
            .map_err(|_| refusal(alm_store::ProjectionError::Rejected))?;
        self.posted = Posted::empty()?;
        self.projection
            .replace(fresh, rows.as_ref())
            .map_err(refusal)?;
        // The HTML's "Rebuilt from cloud snapshot": logged when the authority's history restarted
        // behind this device, not for changes that only did not fit (those rebuild quietly).
        if since.is_some_and(|since| prior_checkpoint < since) {
            crate::device_log::record(
                &self.device_root,
                "sync",
                "Rebuilt from the server's full copy",
            );
        }
        Ok(())
    }

    /// Sends one pull request, renewing the session token once if the authority reports
    /// `SignedOut`. Returns `None` when renewal itself failed (message is already set).
    fn pull_once(
        &mut self,
        role: Role,
        since: Option<PullSince>,
        timeout: std::time::Duration,
    ) -> Option<Result<ProjectionBatch, AuthorityError>> {
        #[cfg(test)]
        self.pull_count
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut pull = match &self.rest {
            Some(rest) => rest.pull_within(role, since, timeout),
            None => self.authority.pull(role, since),
        };
        if matches!(pull, Err(AuthorityError::SignedOut)) {
            if let Err(error) = self.renew_session_token() {
                self.warn(error);
                return None;
            }
            #[cfg(test)]
            self.pull_count
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            pull = match &self.rest {
                Some(rest) => rest.pull_within(role, since, timeout),
                None => self.authority.pull(role, since),
            };
        }
        Some(pull)
    }

    /// Pulls a full snapshot for backup restore before any local settings or data are changed.
    /// Uses the full-pull timeout (180 s), as a large shop's full copy takes longer than a press.
    pub(crate) fn pull_full_for_restore(&mut self, role: Role) -> Result<ProjectionBatch, String> {
        let Some(answer) = self.pull_once(role, None, std::time::Duration::from_secs(180)) else {
            return Err(self.message.clone());
        };
        match answer {
            Ok(batch) if batch.role != role => {
                self.downgrade(batch.role)?;
                Err(self.message.clone())
            }
            Ok(batch) => Ok(batch),
            Err(AuthorityError::Denied) => {
                self.revoke()?;
                Err(self.message.clone())
            }
            Err(AuthorityError::NotSent | AuthorityError::Unavailable) => {
                self.mark_offline();
                Err(NOT_SENT_MSG.into())
            }
            Err(error) => {
                self.mark_sync_problem();
                Err(refused(&error))
            }
        }
    }

    /// Stores a full snapshot pulled for backup restore and rebuilds the view.
    pub(crate) fn replace_with_pulled_snapshot(
        &mut self,
        fresh: &ProjectionBatch,
    ) -> Result<(), String> {
        self.apply_fresh_snapshot(fresh, None, fresh.checkpoint)?;
        self.rebuild_posted()?;
        self.mark_synced(fresh.as_of_ms);
        Ok(())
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
            return Ok(!self.posted.unproved);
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
                Ok(stored) => {
                    let result = if stored.is_some() {
                        self.build_posted(stored).map(|()| true)
                    } else {
                        self.keep_built_at(role, since, batch.checkpoint, batch.as_of_ms)
                    };
                    match result {
                        Ok(_) if self.posted.unproved => InitialPull::NeedsFresh {
                            prior_checkpoint: batch.checkpoint,
                        },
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
            Err(AuthorityError::Unavailable | AuthorityError::NotSent) => {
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
            Err(AuthorityError::Unavailable | AuthorityError::NotSent) => {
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
        self.refresh_within(self.sync.press_pull_timeout)
    }

    pub(crate) fn refresh_within(&mut self, timeout: std::time::Duration) -> Result<(), String> {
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
        if self.session_token().is_err() {
            // Do not leave a command-save refusal on the next page during a background check.
            let _ = self.ensure_posted_loaded(role);
            return Ok(());
        }
        let held_cp = self.projection.checkpoint().map_err(text)?;
        let since = held_cp.map(|(c, _)| c);
        let pull_since = held_cp.map(|(c, as_of)| PullSince::new(c, as_of));
        if since.is_none() && self.posted.built.is_some() {
            self.posted = Posted::empty()?;
        }
        let Some(pull) = self.pull_once(role, pull_since, timeout) else {
            let _ = self.ensure_posted_loaded(role);
            return Ok(());
        };
        let done = match self.apply_pull_answer(role, since, pull, None) {
            InitialPull::Done(done) => done,
            InitialPull::NeedsFresh { prior_checkpoint } => {
                let Some(second) = self.pull_once(role, None, timeout) else {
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
                self.warn(error);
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
    /// device holds; of changes only the rows that went and came are written. Returns what the
    /// file holds then (`None` when only the checkpoint or its time moved on).
    pub(crate) fn store_batch(
        &mut self,
        batch: &ProjectionBatch,
    ) -> Result<Option<StoredProjection>, alm_store::ProjectionError> {
        use alm_store::ProjectionError::Rejected;
        if let Some(edits) = alm_sync::delta::edits(batch).map_err(|_| Rejected)? {
            return self.projection.apply_edits(batch, &edits);
        }
        if batch.rows.is_none() {
            self.projection.apply(batch)?;
            if batch.snapshot.is_none() {
                return Ok(None);
            }
            return Ok(self.projection.load()?);
        }
        let held = match self.projection.stored_rows() {
            Err(alm_store::DraftStorageError::InvalidOutput) => None,
            held => held?,
        };
        let Some(rows) =
            alm_sync::delta::device_rows(held.as_ref(), batch).map_err(|_| Rejected)?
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
            return Ok(None);
        };
        if batch.snapshot.is_none() {
            rows.snapshot(batch.role).map_err(|_| Rejected)?;
        }
        self.projection.apply_with_rows(batch, &rows)?;
        Ok(self.projection.load()?)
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
mod filled;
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
