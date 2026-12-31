//! Account switching, the freshness line with unresolved intents, and their commands.
use crate::ipc::State;
use alm_core::Role;
use alm_core::projection::as_of_text;
use alm_store::{Outbox, ProjectionStore, StoredProjection};
use alm_sync::{Intent, Outcome};

use super::{Again, again};
use crate::bill_entry::question::Next;
use crate::{AppState, Trial, text, with};

impl Trial {
    /// Switches the synthetic account: the previous account's drafts, GST bills, outbox and
    /// projection are closed and every in-memory screen state is cleared.
    pub(crate) fn switch_account(&mut self, account: &str) -> Result<(), String> {
        self.switch_account_as(account, self.role())
    }

    /// Opens `account`'s device stores without touching the network.
    pub(crate) fn open_account_stores(&mut self, account: &str, role: Role) -> Result<(), String> {
        use alm_store::SqliteSales as _;
        let drafts =
            alm_core::LocalSales::open_manager_account(&self.device_root, account).map_err(text)?;
        let gst =
            alm_store::GstBillDatabase::open_scoped(&self.device_root, account).map_err(text)?;
        let outbox = Outbox::open_scoped(&self.device_root, account).map_err(text)?;
        let projection =
            ProjectionStore::open_scoped(&self.device_root, account, role).map_err(text)?;
        let posted = super::Posted::empty()?;
        self.drafts = drafts;
        self.gst_db = gst;
        self.outbox = outbox;
        self.projection = projection;
        self.account = account.to_owned();
        self.owner = role == Role::Owner;
        self.revoked = false;
        self.reset_screen_state();
        self.directory = if self.rehearsal.is_some() {
            self.authority.directory().clone()
        } else {
            alm_core::confirmation::demo_fixture::directory()
        };
        if self.rest_config.is_some() {
            self.directory.customers.clear();
        }
        self.posted = posted;
        Ok(())
    }

    pub(crate) fn switch_account_as(&mut self, account: &str, role: Role) -> Result<(), String> {
        self.open_account_stores(account, role)?;
        self.sync.reset_session();
        self.message = format!("Switched to account {account}.");
        self.reconnect()?;
        self.migrate_gst_tables()
    }

    /// Transient data belongs to the session and role that opened the screen.
    pub(crate) fn reset_screen_state(&mut self) {
        self.current = None;
        self.bill_focus_line = None;
        self.bill_auto_date = None;
        self.shown_post_prices = None;
        self.bill_payment = Default::default();
        self.reviewed = None;
        self.posting.invalidate();
        self.sale_edit = None;
        self.bill_edit = None;
        self.sale_cancel = None;
        self.sale_restore = None;
        self.cash_form = None;
        self.cash_delete = None;
        self.gst_form = None;
        self.gst_typed = crate::views::GstTyped::default();
        self.gst_question = None;
        self.bill_question = None;
        self.payment_dialog = None;
        self.customers = crate::views::CustomersState::default();
        self.suppliers = crate::views::SuppliersState::default();
        self.cash_notes = Default::default();
        self.dash_detail = None;
        self.crate_builder = None;
        self.sales_filter = crate::views::Filter::default();
        self.restored = None;
        self.print_view = None;
        self.invoice_fresh = false;
        self.invoice_from = None;
        self.invoice_pending = false;
        self.invoice_stale = None;
        self.awaited = None;
        self.entered = None;
        self.legacy = None;
        self.fill = None;
        self.stock = Default::default();
        self.order = Default::default();
        self.products = Default::default();
        self.compare = None;
        self.crate_delete = None;
        self.close_order_dialogs();
        self.rates = Default::default();
        self.reports = Default::default();
        self.godown_query.clear();
        self.godown = Default::default();
        self.dash_period = alm_core::confirmation::DashboardPeriod::Month;
        self.gst_view = crate::trial::TRIAL_BILL;
    }

    /// The "as of" line for projected screens and any unresolved intents, with their actions.
    pub(crate) fn freshness(&self, stored: &StoredProjection) -> Result<String, String> {
        let as_of = if stored.as_of_ms == 0 {
            "not received yet".to_owned()
        } else {
            as_of_text(stored.as_of_ms)
        };
        let line = if self.simulated() {
            format!(
                "Posted data {as_of} · checkpoint {} · account {}",
                stored.checkpoint, self.account
            )
        } else {
            format!("Data {as_of}")
        };
        let mut html = format!(
            r#"<div class="help no-print" data-freshness="{}">{}</div>"#,
            stored.checkpoint,
            crate::gst_print::esc(&line)
        );
        // DEC-034: the Owner and a Manager check and retry this account's own requests.
        if alm_core::permissions::allows(
            self.role(),
            alm_core::permissions::Capability::RequestStatus,
        ) {
            for entry in self.outbox.unresolved().map_err(text)? {
                if let Some(card) = self.filled_card(&entry) {
                    html += &card;
                    continue;
                }
                let what = Intent::parse(&entry.intent).map_or("last action", |i| again(&i).1);
                html += &format!(
                    r#"<div class="card" role="status" style="margin:8px 0;border-left:3px solid var(--warn)"><b>Outcome unknown: the {what} may or may not be saved</b><div class="help">The connection was lost before the server answered. Check its status, or send it again: it is saved only once.</div><div class="row" style="margin-top:6px"><button class="btn sm" data-action="outbox_check">Check status</button><button class="btn sm" data-once data-action="outbox_retry" data-q="{0}">Send again</button></div></div>"#,
                    crate::gst_print::esc(&entry.request_id)
                );
            }
        }
        Ok(html)
    }
}

#[tauri::command(async)]
pub fn outbox_check(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "review", Trial::check_outbox_status)
}

#[tauri::command(async)]
pub fn outbox_retry(state: State<'_, AppState>, q: String) -> Result<String, String> {
    with(&state, "review", |trial| {
        let outcome = trial.retry(&q)?;
        let entry = trial.outbox.get(&q).map_err(text)?;
        let asked = entry.and_then(|entry| Intent::parse(&entry.intent));
        trial.message = match (outcome, asked.as_ref().map(again)) {
            (Outcome::Sale(receipt), _) => format!("Bill #{} confirmed.", receipt.invoice),
            // The answer may be the one kept from the first time, and the state set again since.
            (_, Some((Again::State, name))) => {
                format!("Confirmed: the {name} was saved. A change made after it stays.")
            }
            (_, Some((_, name))) => format!("Confirmed: the {name} was saved."),
            (_, None) => "Confirmed.".into(),
        };
        Ok(())
    })
}

#[tauri::command(async)]
pub fn outbox_remove(state: State<'_, AppState>, q: String) -> Result<String, String> {
    with(&state, "review", |trial| trial.outbox_remove(&q))
}

#[tauri::command(async)]
pub fn outbox_another(state: State<'_, AppState>, q: String) -> Result<String, String> {
    with(&state, "review", |trial| trial.outbox_another(&q))
}

#[tauri::command(async)]
pub fn account_switch(state: State<'_, AppState>, q: String) -> Result<String, String> {
    // Allowed after a revocation too: it is how the device leaves the revoked account.
    crate::with_screen(&state, |trial| trial.bill_leave("review", Next::Account(q)))
}

impl Trial {
    pub(crate) fn switch_simulation_account(&mut self, account: &str) -> Result<(), String> {
        if self.rehearsal.is_some() {
            return Err("Use the rehearsal role controls.".into());
        }
        if self.rest_config.is_some() || self.session.is_some() {
            return Err("Sign out to switch accounts.".into());
        }
        if !crate::trial::ACCOUNTS.contains(&account) {
            return Err("Unknown simulation account.".into());
        }
        self.switch_account(account)
    }

    pub(crate) fn account_pills(&self) -> String {
        if self.rehearsal.is_some() {
            return "<p>Offline shop-day rehearsal. Synthetic data only.</p>".into();
        }
        if let Some(session) = &self.session {
            return format!(
                r#"<div class="row no-print" style="gap:6px;margin:8px 0"><span class="help">Signed in as <b>{}</b></span><button class="pill" data-action="rest_logout">Sign out / switch account</button></div>"#,
                crate::gst_print::esc(session.email())
            );
        }
        if !self.simulated() {
            return String::new();
        }
        let mut html = r#"<div class="row no-print" style="gap:6px;margin:8px 0"><span class="help">Development simulation only: synthetic account (not a login):</span>"#.to_owned();
        for account in crate::trial::ACCOUNTS {
            let on = if *account == self.account {
                "pill on"
            } else {
                "pill"
            };
            html += &format!(
                r#"<button class="{on}" data-action="account_switch" data-q="{account}">{account}</button>"#
            );
        }
        html + "</div>"
    }
}
