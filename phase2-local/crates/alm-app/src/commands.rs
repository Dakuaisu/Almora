//! Small commands: screen switch, start, role switch, Dashboard period, Rate List, print, share.
use crate::ipc::State;

use crate::bill_entry::question::Next;
use crate::{AppState, gst_print, ipc, refusal, with};

// Commands run off the UI thread (`async`): a SQLite fsync on a slow device disk
// otherwise blocks Android's input thread and triggers an ANR.
#[tauri::command(async)]
pub fn screen(state: State<'_, AppState>, tab: String) -> Result<String, String> {
    with(&state, &tab, |trial| {
        // Going to another screen closes a Dashboard list, as the HTML's `go` closes a modal, and
        // the dialogs over the screen left, so none opens again, emptied, when it is next drawn.
        trial.dash_detail = None;
        trial.gst_question = None;
        trial.payment_dialog = None;
        trial.bill_question = None;
        trial.customers.form = None;
        trial.customers.delete = None;
        trial.products.close();
        trial.compare = None;
        trial.crate_builder = None;
        trial.crate_delete = None;
        trial.cash_delete = None;
        trial.godown = Default::default();
        trial.close_order_dialogs();
        // `VIEWS.gstsales` drops the GST form: the list always shows (L5233).
        if tab == "gstsales" {
            trial.gst_form = None;
            trial.gst_typed = crate::views::GstTyped::default();
        }
        Ok(())
    })
}

#[tauri::command(async)]
pub fn sync_pull(
    state: State<'_, AppState>,
    tab: String,
) -> Result<crate::device::SyncReply, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match state.lock() {
        Ok(trial) => {
            let mut reply = crate::device::background_pull(trial, &state, &tab)?;
            if tab == "bill" && !reply.force {
                let trial = state.relock()?;
                reply.subtitle = (!trial.offline_locked()).then(|| trial.bill_subtitle());
            }
            let mut trial = state.relock()?;
            if reply.toast.is_none() {
                reply.toast = trial.folder_news();
            }
            reply.changed |= trial.updates.take_changed();
            Ok(reply)
        }
        Err(error) => {
            let mut trial = state.relock()?;
            if trial.signed_out() || trial.revoked {
                let html = trial.draw(&tab)?;
                return Ok(trial.sync_reply(true, true, Some(html)));
            }
            Err(error)
        }
    }))
    .unwrap_or_else(|_| Err("The sync check stopped unexpectedly.".into()))
}

/// Opens the list a Dashboard card or age band shows.
#[tauri::command(async)]
pub fn dash_detail(state: State<'_, AppState>, q: String) -> Result<String, String> {
    let detail = crate::views::DashDetail::parse(&q).ok_or("Unknown list.")?;
    with(&state, "dashboard", |trial| {
        trial.require_owner()?;
        trial.dash_detail = Some(detail);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn dash_detail_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "dashboard", |trial| {
        trial.dash_detail = None;
        Ok(())
    })
}

/// Opens the list a card of Sales shows; both are the Owner's (DEC-034).
#[tauri::command(async)]
pub fn sales_detail(state: State<'_, AppState>, q: String) -> Result<String, String> {
    use crate::views::DashDetail;
    let detail = DashDetail::parse(&q)
        .filter(|detail| matches!(detail, DashDetail::Profit | DashDetail::Collected))
        .ok_or("Unknown list.")?;
    with(&state, "sales", |trial| {
        trial.require_owner()?;
        trial.dash_detail = Some(detail);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn sales_detail_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "sales", |trial| {
        trial.dash_detail = None;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn dash_period(state: State<'_, AppState>, period: String) -> Result<String, String> {
    use alm_core::confirmation::DashboardPeriod;
    let period = match period.as_str() {
        "today" => DashboardPeriod::Today,
        "week" => DashboardPeriod::Week,
        "month" => DashboardPeriod::Month,
        _ => return Err("Unknown period.".into()),
    };
    with(&state, "dashboard", |trial| {
        trial.require_owner()?;
        trial.dash_period = period;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn reports_movement(state: State<'_, AppState>, q: String) -> Result<String, String> {
    with(&state, "reports", |trial| {
        trial.require(alm_core::permissions::Capability::Reports)?;
        let today = trial.today()?;
        trial.reports.change(&q, today)
    })
}

#[derive(serde::Deserialize)]
pub struct ReportDate {
    pub(crate) date: String,
}

#[tauri::command(async)]
pub fn reports_date(state: State<'_, AppState>, terms: ReportDate) -> Result<String, String> {
    with(&state, "reports", |trial| {
        trial.require(alm_core::permissions::Capability::Reports)?;
        trial.reports.set_date(&terms.date)
    })
}

/// The date as it is picked: the movements below it alone.
#[tauri::command(async)]
pub fn reports_date_live(state: State<'_, AppState>, terms: ReportDate) -> Result<String, String> {
    crate::with_html(&state, |trial| {
        let role = trial.require(alm_core::permissions::Capability::Reports)?;
        trial.reports.set_date(&terms.date)?;
        crate::views::movement(&trial.reports_view(role)?)
    })
}

#[tauri::command(async)]
pub fn rate_brand(state: State<'_, AppState>, q: String) -> Result<String, String> {
    with(&state, "ratelist", |trial| {
        trial.require(alm_core::permissions::Capability::RateList)?;
        // "All Brands" clears the filter.
        if q.is_empty() {
            trial.rates.brands.clear();
        } else {
            trial.rates.toggle_brand_filter(&q);
        }
        Ok(())
    })
}

/// "✓ Select shown" (`on`) and "✕ Clear shown".
#[tauri::command(async)]
pub fn rate_shown(state: State<'_, AppState>, q: String) -> Result<String, String> {
    with(&state, "ratelist", |trial| {
        let role = trial.require(alm_core::permissions::Capability::RateList)?;
        trial
            .posted
            .rate_list_select_shown(role, &mut trial.rates, q == "on")
            .map_err(refusal)
    })
}

#[tauri::command(async)]
pub fn rate_group(state: State<'_, AppState>, q: String) -> Result<String, String> {
    with(&state, "ratelist", |trial| {
        let role = trial.require(alm_core::permissions::Capability::RateList)?;
        trial
            .posted
            .rate_list_group_toggle(role, &mut trial.rates, &q)
            .map_err(refusal)
    })
}

#[derive(serde::Deserialize)]
pub struct RateSearch {
    q: String,
}

#[tauri::command(async)]
pub fn rate_search(state: State<'_, AppState>, terms: RateSearch) -> Result<String, String> {
    with(&state, "ratelist", |trial| {
        trial.require(alm_core::permissions::Capability::RateList)?;
        trial.rates.query = terms.q;
        Ok(())
    })
}

/// The search as it is typed: only the ticks list is drawn again (`renderPicker`).
#[tauri::command(async)]
pub fn rate_search_live(state: State<'_, AppState>, terms: RateSearch) -> Result<String, String> {
    crate::with_html(&state, |trial| {
        let role = trial.require(alm_core::permissions::Capability::RateList)?;
        trial.rates.query = terms.q;
        crate::views::rate_picker(&trial.posted, role, &mut trial.rates).map_err(refusal)
    })
}

#[tauri::command(async)]
pub fn rate_toggle(state: State<'_, AppState>, id: ipc::IpcId) -> Result<String, String> {
    with(&state, "ratelist", |trial| {
        trial.require(alm_core::permissions::Capability::RateList)?;
        trial.rates.toggle(alm_core::ProductId::new(id.value()));
        Ok(())
    })
}

/// The page sends the device's local calendar date once at start.
#[tauri::command(async)]
pub fn start(
    state: State<'_, AppState>,
    today: String,
    offset: Option<i32>,
) -> Result<String, String> {
    with(&state, "bill", |trial| {
        if trial.rehearsal.is_none() {
            let today = today
                .parse()
                .map_err(|_| "The device date is not a valid date.".to_owned())?;
            let offset = offset.unwrap_or(0);
            if !(-14 * 60..=14 * 60).contains(&offset) {
                return Err("The device time zone is not valid.".into());
            }
            if trial.today.is_none() {
                trial.live_date = true;
            }
            trial.today = Some(today);
            trial.utc_offset_minutes = offset;
        }
        if trial.rest_config.is_some() {
            if std::mem::take(&mut trial.sync.open_saved_pending)
                && let Err(error) = trial.open_saved_session()
            {
                trial.message = error;
            }
        } else if trial.refresh().is_err() {
            trial.mark_sync_problem();
        }
        trial.update_at_opening();
        Ok(())
    })
}

#[tauri::command(async)]
pub fn review_role(state: State<'_, AppState>, owner: bool) -> Result<String, String> {
    crate::with_screen(&state, |trial| {
        if trial.session.is_some() {
            return Err(
                "The role comes from your account: sign in as another account to change it.".into(),
            );
        }
        // The role already shown keeps the open bill.
        if trial.owner == owner {
            trial.set_owner(owner)?;
            return Ok("review");
        }
        trial.bill_leave("review", Next::Role { owner })
    })
}

/// Opens the platform print dialog for the current page; its print CSS keeps only the invoice.
#[tauri::command(async)]
pub fn print_page(window: tauri::WebviewWindow, state: State<'_, AppState>) -> Result<(), String> {
    let trial = state.lock()?;
    trial.updates.handed_out(trial.now_ms());
    drop(trial);
    #[cfg(desktop)]
    return window.print().map_err(crate::text);
    #[cfg(mobile)]
    {
        let _ = window;
        Err("Printing on mobile goes through the platform print bridge.".into())
    }
}

/// Plain-text summary for the platform share sheet.
#[tauri::command(async)]
pub fn share_text(state: State<'_, AppState>) -> Result<String, String> {
    let trial = state.lock()?;
    let role = trial.require_owner()?;
    let mut summary = Err("GST bill missing".to_owned());
    trial
        .posted
        .emit_gst_bill(role, trial.gst_view, &mut |invoice| {
            summary = Ok(format!(
                "GST Invoice {} dated {} for {}: ₹{}",
                invoice.invoice_number(),
                invoice.dated(),
                invoice.record.customer,
                gst_print::inr(invoice.totals.total)
            ));
        })
        .map_err(refusal)?;
    summary
}
