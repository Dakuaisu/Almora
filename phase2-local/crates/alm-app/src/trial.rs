//! The trial's app state: one synthetic account's drafts, fixture, stores and screen state.
use std::path::Path;
use std::sync::Mutex;

use alm_core::confirmation::demo_fixture;
use alm_core::confirmation::manual_cashbook::ManualCashBookDraft;
use alm_core::confirmation::owner_billing::{BillingDirectory, OwnerPosting};
use alm_core::confirmation::{GstBillDraft, GstBillId, GstBillLineInput, GstUnit};
use alm_core::{BillDate, DraftId, LocalSales, Money, ProvisionalDraft, Quantity, Role};
use alm_store::{GstBillDatabase, ManagerDraftStore, Outbox, ProjectionStore, SqliteSales};
use alm_sync::{LocalAuthority, SaleIntent};

use crate::{refusal, text, views};

/// The synthetic account a fresh start uses; `switch_account` selects another.
pub(crate) const ACCOUNT: &str = "trial";
/// The synthetic accounts the development switcher offers.
pub(crate) const ACCOUNTS: &[&str] = &[ACCOUNT, "trial-b"];
/// The development authority simulation's journal, shared by every account on this device
/// (it stands in for the hosted server, not for any account's device tables).
const AUTHORITY_JOURNAL: &str = "simulated-authority/journal.txt";
/// The tests' shop; the app itself names only the shop in Settings.
#[cfg(test)]
pub(crate) const SELLER: crate::gst_print::Seller<'static> = crate::gst_print::Seller {
    name: "ALM Enterprises (synthetic)",
    address: "Synthetic Market Road, Lucknow",
    fssai: "",
    gstin: "09ABCDE1234F1Z5",
};
pub(crate) const TRIAL_BILL: GstBillId = GstBillId(1);
const GST_LINES: [GstBillLineInput<'static>; 2] = [
    GstBillLineInput {
        item: "Synthetic Cola 600 ml",
        hsn: "22029090",
        quantity: Quantity::from_thousandths(2_000),
        inclusive_rate: Money::from_minor_units(14_000),
        gst_basis_points: 4_000,
        packet_qty: 24,
        ..GstBillLineInput::BLANK
    },
    GstBillLineInput {
        item: "Synthetic Water 1 L",
        unit: GstUnit::Piece,
        quantity: Quantity::ONE,
        inclusive_rate: Money::from_minor_units(10_500),
        gst_basis_points: 500,
        ..GstBillLineInput::BLANK
    },
];

pub(crate) struct Trial {
    pub(crate) drafts: ManagerDraftStore,
    pub(crate) directory: BillingDirectory,
    /// The device's local date, sent by the page at start; tests pass a fixed date.
    pub(crate) today: Option<BillDate>,
    /// True once `start` ran without a fixed test date, so `today()` follows the device clock
    /// across midnight.
    pub(crate) live_date: bool,
    /// Optional movable clock (ms since epoch) used in tests to cross midnight.
    #[cfg(test)]
    pub(crate) clock: Option<std::sync::Arc<dyn Fn() -> u64 + Send + Sync>>,
    /// The local date used on the last `draw`, to notice midnight rollover without a connection.
    pub(crate) drawn_today: Option<BillDate>,
    /// The date given to the open empty New Bill automatically; cleared once a date is chosen.
    pub(crate) bill_auto_date: Option<BillDate>,
    /// The prices New Bill was drawn with: a bill whose prices moved since is not posted unseen.
    pub(crate) shown_post_prices: Option<(DraftId, Vec<Money>)>,
    /// The open bill's payment.
    pub(crate) bill_payment: crate::bill_entry::payment::BillPayment,
    /// The device's offset from UTC in minutes (east positive), sent by the page at start.
    pub(crate) utc_offset_minutes: i32,
    /// DEVELOPMENT SIMULATION of the sales authority (journaled); screens not yet projected
    /// read its fixture directly.
    pub(crate) authority: LocalAuthority,
    pub(crate) account: String,
    /// Confirmation intents, written before sending (this account's device database).
    pub(crate) outbox: Outbox,
    /// Read-only posted data for this account and role, received from the authority.
    pub(crate) projection: ProjectionStore,
    /// Held by a backup while it has the projection's file open too, which leaving the session
    /// waits for before it empties and removes files.
    pub(crate) device_file_reading: std::sync::Arc<Mutex<()>>,
    /// This account's backup folder.
    pub(crate) folder: crate::folder_backup::FolderBackup,
    /// This app's own version, and the newer one that waits.
    pub(crate) updates: crate::updates::Updates,
    /// The screens' view of the stored projection.
    pub(crate) posted: crate::device::Posted,
    /// The sale as reviewed by `sale_prepare`, sent on confirm.
    pub(crate) reviewed: Option<SaleIntent>,
    pub(crate) current: Option<(ProvisionalDraft, bool)>,
    /// 1-based line number on New Bill whose quantity box takes focus on the next draw only.
    pub(crate) bill_focus_line: Option<usize>,
    /// New Bill's rows without an item.
    pub(crate) bill_rows: crate::bill_entry::blank_rows::BlankRows,
    pub(crate) owner: bool,
    /// Development only: the REST authority this device sends to while a person is signed in
    /// to it; the local simulation otherwise.
    pub(crate) rest: Option<alm_sync::RestAuthority>,
    /// The REST authority (and its sign-in service) the Owner chose in Settings, if any.
    pub(crate) rest_config: Option<crate::dev_authority::RestConfig>,
    /// The signed-in person's session (access token in memory; the refresh token is kept in the
    /// platform credential store so the next launch signs in silently).
    pub(crate) session: Option<alm_sync::GoTrueSession>,
    /// Where the session's refresh token is kept between launches.
    pub(crate) credentials: Box<dyn crate::credentials::CredentialStore>,
    /// The refresh token last written to `credentials` (it changes on every refresh); `None`
    /// once a downgrade or revocation deleted it, so later refreshes are not written back.
    pub(crate) saved_refresh: Option<String>,
    /// The credential store refused the refresh token: this session lives in memory only and
    /// is not remembered after the app closes.
    pub(crate) not_remembered: bool,
    /// The authority revoked this account: every command is blocked.
    pub(crate) revoked: bool,
    /// Background sync, session generation and offline-access state.
    pub(crate) sync: crate::device::SyncState,
    /// What the next page says once, as a toast.
    pub(crate) message: String,
    /// `message` is a warning.
    pub(crate) warns: bool,
    /// A bill or invoice was saved while the connection dropped: the line every page shows until
    /// the server answers again.
    pub(crate) awaited: Option<&'static str>,
    pub(crate) posting: OwnerPosting,
    pub(crate) sales_filter: views::Filter,
    pub(crate) customers: views::CustomersState,
    pub(crate) suppliers: views::SuppliersState,
    pub(crate) cash_form: Option<(ManualCashBookDraft, Option<u64>)>,
    /// The Cash Book entry Delete asks about.
    pub(crate) cash_delete: Option<u64>,
    /// The open Cash Book form's notes, as last typed.
    pub(crate) cash_notes: alm_core::confirmation::manual_cashbook::CashDayNotes,
    pub(crate) dash_period: alm_core::confirmation::DashboardPeriod,
    /// The list a card of the Dashboard or of Sales opened over its screen, if any.
    pub(crate) dash_detail: Option<views::DashDetail>,
    pub(crate) reports: views::ReportsState,
    pub(crate) stock: views::StockState,
    pub(crate) godown_query: String,
    pub(crate) godown: views::GodownState,
    pub(crate) gst_db: GstBillDatabase,
    pub(crate) gst_form: Option<alm_core::confirmation::GstBillFields>,
    /// Which of the open form's header notes read as typed in.
    pub(crate) gst_typed: views::GstTyped,
    /// The GST Sales list's open question, if any.
    pub(crate) gst_question: Option<views::GstQuestion>,
    /// The bill shown on the invoice view.
    pub(crate) gst_view: GstBillId,
    pub(crate) products: views::ProductsState,
    pub(crate) order: views::OrderState,
    /// The PO form, over the screen it was opened from.
    pub(crate) po_form: Option<crate::po_form::PoForm>,
    /// The order open in View.
    pub(crate) po_view: Option<alm_core::confirmation::PurchaseOrderId>,
    pub(crate) receiving: Option<crate::purchases::Receiving>,
    /// The order whose Delete question is open, and its edits count when it was asked.
    pub(crate) po_delete: Option<(alm_core::confirmation::PurchaseOrderId, u64)>,
    /// The supplier price comparison, over the screen it was opened from.
    pub(crate) compare: Option<crate::compare::Compare>,
    /// The saved crate Delete asks about.
    pub(crate) crate_delete: Option<u64>,
    /// The crate builder of New Bill, Edit Bill or Crates, when open.
    pub(crate) crate_builder: Option<crate::bill_entry::crate_builder::CrateBuilder>,
    pub(crate) rates: alm_core::confirmation::rate_list::RateListSelection,
    /// The posted bill open in Edit Bill, and the dialog's own copy of it.
    pub(crate) sale_edit: Option<DraftId>,
    pub(crate) bill_edit: Option<crate::sale_edit::SaleEdit>,
    /// The bill open in Cancel Bill, with its Reason as typed.
    pub(crate) sale_cancel: Option<crate::sale_edit::CancelDialog>,
    /// The cancelled bill Undo asks about.
    pub(crate) sale_restore: Option<DraftId>,
    /// The "Unsaved bill" question, while it is asked.
    pub(crate) bill_question: Option<crate::bill_entry::question::BillQuestion>,
    /// Receive Payment, over the screen it was opened from.
    pub(crate) payment_dialog: Option<views::PaymentDialog>,
    /// Generated files (bill images); on Android the cache dir, shareable via FileProvider.
    pub(crate) outputs: std::path::PathBuf,
    /// Device-local presentation preferences (one file per key).
    pub(crate) prefs: alm_store::preferences::Preferences,
    /// The settings file from before the server kept the shop's details, still what a restored
    /// backup writes: used until an Owner saves them on the server.
    pub(crate) shop: alm_store::synthetic_read_model::Store,
    pub(crate) device_root: std::path::PathBuf,
    pub(crate) rehearsal: Option<crate::shop_day::Run>,
    /// This device's identity in the authority's activity log.
    pub(crate) device_id: String,
    /// The last restored backup, opened read-only at a fresh path.
    pub(crate) restored: Option<(String, alm_store::synthetic_read_model::Store)>,
    /// The bill or PO number shown on the estimate / PO print views.
    pub(crate) print_view: Option<String>,
    /// The estimate view was opened by posting its bill: Next Bill is offered.
    pub(crate) invoice_fresh: bool,
    /// The screen the saved bill was opened from, which Close returns to.
    pub(crate) invoice_from: Option<&'static str>,
    /// A command just saved a bill: its saved bill opens once this device holds it.
    pub(crate) invoice_pending: bool,
    /// The revision an edit was saved from: a held bill still at it is not the saved one yet.
    pub(crate) invoice_stale: Option<u64>,
    /// The payment entered for a bill whose post was refused as stale.
    pub(crate) entered: Option<views::EnteredPayment>,
    /// The legacy backup under review (dry run or imported).
    pub(crate) legacy: Option<crate::legacy_import::Review>,
    /// The backup an empty server is filled from.
    pub(crate) fill: Option<crate::backup::fill::Fill>,
    #[cfg(test)]
    pub(crate) pull_count: std::sync::atomic::AtomicUsize,
    #[cfg(test)]
    pub(crate) load_count: std::sync::atomic::AtomicUsize,
    #[cfg(test)]
    pub(crate) rebuild_count: std::sync::atomic::AtomicUsize,
}

pub(crate) type AppState = Mutex<Trial>;

pub(crate) const REVOKED: &str = "This account's access was removed. Ask the Owner.";

impl Trial {
    pub(crate) fn open(device_root: &Path, today: Option<BillDate>) -> Result<Self, String> {
        Self::open_inner(device_root, today, None)
    }

    pub(crate) fn open_shop_day(
        device_root: &Path,
        run: crate::shop_day::Run,
    ) -> Result<Self, String> {
        let trial = Self::open_inner(device_root, alm_sync::shop_day::day(), Some(run))?;
        if let Some(run) = &trial.rehearsal {
            run.ready().map_err(text)?;
        }
        Ok(trial)
    }

    fn open_inner(
        device_root: &Path,
        today: Option<BillDate>,
        rehearsal: Option<crate::shop_day::Run>,
    ) -> Result<Self, String> {
        let account = if rehearsal.is_some() {
            crate::shop_day::MANAGER
        } else {
            ACCOUNT
        };
        let role = if rehearsal.is_some() {
            Role::Manager
        } else {
            Role::Owner
        };
        let drafts = LocalSales::open_manager_account(device_root, account).map_err(text)?;
        let gst = GstBillDatabase::open_scoped(device_root, account).map_err(text)?;
        let outbox = Outbox::open_scoped(device_root, account).map_err(text)?;
        let projection = ProjectionStore::open_scoped(device_root, account, role).map_err(text)?;
        let (mut authority, directory) = if rehearsal.is_some() {
            let seed = alm_sync::shop_day::opening()?;
            (seed.shop, seed.directory)
        } else {
            normal_seed()?
        };
        let prefs_dir = device_root.join("preferences");
        std::fs::create_dir_all(&prefs_dir).map_err(text)?;
        let shop_path = device_root.join("shop.json");
        let shop = if shop_path.exists() {
            alm_store::synthetic_read_model::Store::open(&shop_path, Role::Owner)
                .map_err(refusal)?
        } else {
            let records = alm_core::synthetic_read_model::Records {
                reorder_default: alm_core::projection::book::BookSettings::default()
                    .reorder_default,
                products: Vec::new(),
                customers: Vec::new(),
                sales: Vec::new(),
                receipts: Vec::new(),
            };
            alm_store::synthetic_read_model::Store::create(&shop_path, Role::Owner, records)
                .map_err(refusal)?
        };
        shop.apply_product_settings(Role::Owner, &mut authority)
            .map_err(refusal)?;
        let journal = device_root.join(AUTHORITY_JOURNAL);
        if let Some(parent) = journal.parent() {
            std::fs::create_dir_all(parent).map_err(text)?;
        }
        let mut authority =
            LocalAuthority::open(&journal, authority, directory.clone()).map_err(refusal)?;
        let rest_config = if rehearsal.is_some() {
            authority = authority.with_clock(alm_sync::shop_day::clock);
            None
        } else {
            crate::dev_authority::startup_config(device_root)?
        };
        let mut trial = Self {
            drafts,
            directory,
            today,
            live_date: false,
            #[cfg(test)]
            clock: None,
            drawn_today: None,
            bill_auto_date: None,
            shown_post_prices: None,
            bill_payment: Default::default(),
            utc_offset_minutes: if rehearsal.is_some() { 330 } else { 0 },
            authority,
            account: account.to_owned(),
            outbox,
            projection,
            device_file_reading: Default::default(),
            folder: Default::default(),
            updates: Default::default(),
            posted: crate::device::Posted::empty()?,
            reviewed: None,
            current: None,
            bill_focus_line: None,
            bill_rows: Default::default(),
            owner: role == Role::Owner,
            revoked: false,
            sync: crate::device::SyncState::new(),
            rest: None,
            rest_config,
            session: None,
            credentials: Box::new(crate::credentials::MemoryStore::default()),
            saved_refresh: None,
            not_remembered: false,
            message: String::new(),
            warns: false,
            awaited: None,
            posting: Default::default(),
            sales_filter: views::Filter::default(),
            customers: views::CustomersState::default(),
            suppliers: views::SuppliersState::default(),
            cash_form: None,
            cash_delete: None,
            cash_notes: Default::default(),
            dash_period: alm_core::confirmation::DashboardPeriod::Month,
            dash_detail: None,
            reports: views::ReportsState::default(),
            stock: views::StockState::default(),
            godown_query: String::new(),
            godown: views::GodownState::default(),
            gst_db: gst,
            gst_form: None,
            gst_typed: views::GstTyped::default(),
            gst_question: None,
            gst_view: TRIAL_BILL,
            products: views::ProductsState::default(),
            order: views::OrderState::default(),
            po_form: None,
            po_view: None,
            receiving: None,
            po_delete: None,
            compare: None,
            crate_delete: None,
            crate_builder: None,
            rates: Default::default(),
            sale_edit: None,
            bill_edit: None,
            sale_cancel: None,
            sale_restore: None,
            bill_question: None,
            payment_dialog: None,
            outputs: device_root.join("outputs"),
            prefs: alm_store::preferences::Preferences::load(&prefs_dir),
            shop,
            device_root: device_root.to_path_buf(),
            rehearsal,
            device_id: crate::dev_authority::device_id(device_root)?,
            restored: None,
            print_view: None,
            invoice_fresh: false,
            invoice_from: None,
            invoice_pending: false,
            invoice_stale: None,
            entered: None,
            legacy: None,
            fill: None,
            #[cfg(test)]
            pull_count: std::sync::atomic::AtomicUsize::new(0),
            #[cfg(test)]
            load_count: std::sync::atomic::AtomicUsize::new(0),
            #[cfg(test)]
            rebuild_count: std::sync::atomic::AtomicUsize::new(0),
        };
        trial.reconnect()?;
        if !trial.signed_out() {
            trial.migrate_gst_tables()?;
        }
        Ok(trial)
    }

    /// The saved drafts as this install's drafts: a draft file is one account on one install,
    /// so a draft saved before drafts carried their origin becomes this device's draft too.
    pub(crate) fn saved_ids(&self) -> Result<Vec<DraftId>, String> {
        let origin = self.draft_origin();
        self.drafts
            .draft_ids()
            .map_err(text)?
            .into_iter()
            .map(|id| DraftId::scoped(&origin, id.value()).map_err(|_| "Invalid draft.".to_owned()))
            .collect()
    }

    /// This install's draft `n` (tests name the drafts the app made by their local number).
    #[cfg(test)]
    pub(crate) fn local_draft(&self, n: u64) -> DraftId {
        DraftId::scoped(&self.draft_origin(), n).unwrap()
    }

    /// `<account>:<device>`: the origin this install gives its drafts, as its request IDs.
    pub(crate) fn draft_origin(&self) -> String {
        alm_sync::request_prefix(&self.account, &self.device_id)
    }

    #[cfg(test)]
    pub(crate) fn pulls(&self) -> usize {
        self.pull_count.load(std::sync::atomic::Ordering::Relaxed)
    }

    #[cfg(test)]
    pub(crate) fn loads(&self) -> usize {
        self.load_count.load(std::sync::atomic::Ordering::Relaxed)
    }

    #[cfg(test)]
    pub(crate) fn rebuilds(&self) -> usize {
        self.rebuild_count
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    #[cfg(test)]
    pub(crate) fn reset_counts(&self) {
        use std::sync::atomic::Ordering::Relaxed;
        self.pull_count.store(0, Relaxed);
        self.load_count.store(0, Relaxed);
        self.rebuild_count.store(0, Relaxed);
    }

    pub(crate) fn today(&self) -> Result<BillDate, String> {
        if self.rehearsal.is_some() {
            return alm_sync::shop_day::day()
                .ok_or_else(|| "The device date has not been received.".to_owned());
        }
        #[cfg(test)]
        if self.clock.is_some() {
            return alm_core::projection::local_date(self.now_ms(), self.utc_offset_minutes)
                .ok_or_else(|| "The device date is not valid.".to_owned());
        }
        if self.live_date {
            return alm_core::projection::local_date(self.now_ms(), self.utc_offset_minutes)
                .ok_or_else(|| "The device date is not valid.".to_owned());
        }
        self.today
            .ok_or_else(|| "The device date has not been received.".to_owned())
    }

    pub(crate) const fn role(&self) -> Role {
        if self.owner {
            Role::Owner
        } else {
            Role::Manager
        }
    }

    /// Switches the reviewing role and opens that role's projection.
    pub(crate) fn set_owner(&mut self, owner: bool) -> Result<(), String> {
        if self.owner != owner {
            if self.rehearsal.is_some() {
                let (account, role) = if owner {
                    (crate::shop_day::OWNER, Role::Owner)
                } else {
                    (crate::shop_day::MANAGER, Role::Manager)
                };
                return self.switch_account_as(account, role);
            }
            self.owner = owner;
            self.sync.reset_session();
            self.reset_screen_state();
            if self.rest_config.is_some() {
                self.directory.customers.clear();
            } else if !owner {
                for customer in &mut self.directory.customers {
                    customer.gstin.clear();
                }
            }
            self.posted = crate::device::Posted::empty()?;
        }
        if self.refresh().is_err() {
            self.mark_sync_problem();
        }
        Ok(())
    }

    /// Says `text` with the next page as a warning.
    pub(crate) fn warn(&mut self, text: impl Into<String>) {
        self.message = text.into();
        self.warns = true;
    }

    /// The line about what is still awaited, until the server answers again.
    pub(crate) fn awaited_line(&mut self) -> &'static str {
        if matches!(self.sync.status, crate::device::SyncStatus::Synced { .. }) {
            self.awaited = None;
        }
        self.awaited.unwrap_or_default()
    }

    pub(crate) fn require_owner(&self) -> Result<Role, String> {
        if self.revoked {
            return Err(REVOKED.into());
        }
        if self.signed_out() {
            return Err("Sign in first.".into());
        }
        if self.offline_locked() {
            return Err(crate::session_policy::OFFLINE_LOCKED.into());
        }
        match self.role() {
            Role::Owner => Ok(Role::Owner),
            Role::Manager => Err(crate::refusals::OWNER_ONLY.into()),
        }
    }
}

fn normal_seed() -> Result<
    (
        alm_core::confirmation::ConfirmationFixture,
        BillingDirectory,
    ),
    String,
> {
    let mut authority = demo_fixture::fixture().map_err(refusal)?;
    demo_fixture::seed_purchasing(&mut authority).map_err(refusal)?;
    let draft = GstBillDraft {
        customer: "Synthetic GST Buyer",
        cust_addr: "12 Synthetic Lane, Kanpur",
        transporter: "Synthetic Roadways",
        lines: &GST_LINES,
        ..authority
            .new_gst_bill_draft(
                Role::Owner,
                TRIAL_BILL,
                BillDate::new(2025, 4, 2).map_err(refusal)?,
            )
            .map_err(refusal)?
    };
    authority
        .save_gst_bill(Role::Owner, &draft, &mut |_| {})
        .map_err(refusal)?;
    Ok((authority, demo_fixture::directory()))
}
