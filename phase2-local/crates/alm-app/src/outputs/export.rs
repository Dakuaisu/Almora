//! Structured exports and the estimate / PO print views.
use crate::ipc::State;

use super::platform::{ShareFile, ShareOutput, handoff};
use crate::{AppState, Trial, refusal};

/// The structured exports (`exportSalesCSV`, `exportExcel`) over the live archive records.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Export {
    SalesCsv,
    Workbook,
}

impl Trial {
    pub(crate) fn export(&self, kind: Export) -> Result<(String, String), String> {
        let role = self.require_owner()?;
        let records = self
            .posted
            .archive_records(role, &self.directory)
            .map_err(refusal)?;
        let model = alm_core::synthetic_read_model::ReadModel::create(role, records, |_| Ok(()))
            .map_err(refusal)?;
        let today = self.today()?;
        Ok(match kind {
            Export::SalesCsv => (
                format!("ALM_sales_{today}.csv"),
                model.sales_csv(role).map_err(refusal)?,
            ),
            Export::Workbook => (
                format!("ALM_export_{today}.xls"),
                model.workbook(role).map_err(refusal)?,
            ),
        })
    }
}

/// Opens the estimate (`tab` "estimate", bill draft ID) or PO print (`tab` "poprint", PO number).
#[tauri::command(async)]
pub fn print_open(
    state: State<'_, AppState>,
    id: String,
    q: String,
    from: Option<String>,
) -> Result<String, String> {
    // The screens a saved bill opens from, which Close returns to (HTML `showInvoice`).
    let from = match from.as_deref() {
        Some("counter") => Some("counter"),
        Some("dashboard") => Some("dashboard"),
        Some("customers") => Some("customers"),
        Some("sales") => Some("sales"),
        _ => None,
    };
    let valid = match q.as_str() {
        "estimate" => alm_core::DraftId::parse(&id).is_ok(),
        "poprint" => !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()),
        _ => return Err("Unknown print view.".into()),
    };
    if !valid {
        return Err("Unknown print view.".into());
    }
    crate::with(&state, &q, |trial| {
        trial.require(if q == "poprint" {
            alm_core::permissions::Capability::PrintPurchaseOrder
        } else {
            alm_core::permissions::Capability::PrintEstimate
        })?;
        trial.print_view = Some(id);
        trial.invoice_fresh = false;
        trial.invoice_from = from;
        // A bill opened from a list closes the list's dialog (`closeModal(); showInvoice(…)`).
        trial.dash_detail = None;
        if from == Some("customers") {
            trial.customers.open = None;
        }
        Ok(())
    })
}

/// "Balance to print" on the saved bill: this device's balance preference, as the HTML's
/// `setInvLive` keeps it.
#[tauri::command(async)]
pub fn invoice_balance(state: State<'_, AppState>, q: String) -> Result<String, String> {
    let mode = match q.as_str() {
        "latest" => alm_core::confirmation::BalanceMode::Latest,
        "bill" => alm_core::confirmation::BalanceMode::AsOnBillDate,
        _ => return Err("Unknown balance.".into()),
    };
    crate::with(&state, "estimate", |trial| {
        trial.settings_preference(alm_core::preferences::Preference::Balance(mode))
    })
}

/// Close on the saved bill: back to New Bill after posting it, else to the screen it was
/// opened from (Sales when none is known).
#[tauri::command(async)]
pub fn invoice_close(state: State<'_, AppState>) -> Result<String, String> {
    let tab = state.lock()?.invoice_close_tab();
    crate::with(&state, tab, |trial| {
        trial.invoice_fresh = false;
        trial.invoice_from = None;
        Ok(())
    })
}

impl crate::Trial {
    pub(crate) fn invoice_close_tab(&self) -> &'static str {
        if self.invoice_fresh {
            "bill"
        } else {
            self.invoice_from.unwrap_or("sales")
        }
    }
}

/// Generates an export for sharing, or saves and reveals it on desktop.
#[tauri::command(async)]
pub fn export_file(
    state: State<'_, AppState>,
    q: String,
    web_share: Option<bool>,
) -> Result<ShareOutput, String> {
    let (kind, mime) = match q.as_str() {
        "csv" => (Export::SalesCsv, "text/csv"),
        "xls" => (Export::Workbook, "application/vnd.ms-excel"),
        _ => return Err("Unknown export.".into()),
    };
    let trial = state.lock()?;
    let (name, text) = trial.export(kind)?;
    handoff(
        &trial,
        ShareFile {
            name,
            mime,
            bytes: text.into_bytes(),
            title: None,
            text: None,
        },
        web_share,
    )
}
