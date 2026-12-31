//! Purchase Orders' dialogs and commands (HTML L6297-6420, L6848-7065): View, Receive Goods with
//! Close Remaining, and Delete's question. One is open at a time, over Purchases.
use std::collections::HashMap;

use alm_core::confirmation::{PurchaseOrderId, ReceiveLine};
use alm_core::permissions::Capability;
use alm_core::{Quantity, Role};
use alm_sync::{Intent, Outcome};

use crate::ipc::State;
use crate::views::plain_rupees;
use crate::{AppState, Trial, ipc::IpcId, refusal, with};

/// Another device changed, received or deleted the order since it was opened here.
pub(crate) const CHANGED: &str = "This purchase order changed — open it again.";

/// Receive Goods was pressed while its dialog is not the one open.
const NOT_OPEN: &str = "Receive Goods is closed — nothing was saved. Open it again.";

/// Receive Goods as it is open: the order as it showed it, and what is typed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Receiving {
    pub id: PurchaseOrderId,
    pub edits: u64,
    pub remaining: Vec<Quantity>,
    pub date: String,
    /// `(Receive now, Rate ₹)` of each line.
    pub rows: Vec<(String, String)>,
    /// Close Remaining's question is asked.
    pub closing: bool,
}

impl Trial {
    pub(crate) fn purchase_id(&self, index: u64) -> Result<PurchaseOrderId, String> {
        let role = self.require(Capability::Purchases)?;
        self.posted
            .purchase_order_list(role)
            .map_err(refusal)?
            .rows
            .iter()
            .map(|order| order.id)
            .find(|id| u64::try_from(id.index()).is_ok_and(|i| i == index))
            .ok_or_else(|| "Purchase order not found".into())
    }

    /// Every purchase order dialog closes: with its screen, its session, or for another one.
    pub(crate) fn close_order_dialogs(&mut self) {
        self.po_form = None;
        self.po_view = None;
        self.receiving = None;
        self.po_delete = None;
    }

    /// Sends a change to order `id` as it was at `edits`. Refused because the order changed
    /// first, it says so once this device has pulled it; a lost answer keeps its own words.
    pub(crate) fn send_order_change(
        &mut self,
        id: PurchaseOrderId,
        edits: u64,
        intent: &Intent,
    ) -> Result<Outcome, String> {
        self.send(intent).or_else(|error| {
            let known = self.refused_last(intent)? && self.refresh().is_ok();
            let changed = known && self.posted.purchase_order_edits(id) != Some(edits);
            Err(if changed { CHANGED.into() } else { error })
        })
    }

    /// `showPO` (L6848).
    pub(crate) fn po_view_open(&mut self, index: u64) -> Result<(), String> {
        let id = self.purchase_id(index)?;
        self.close_order_dialogs();
        self.po_view = Some(id);
        Ok(())
    }

    /// `receiveGoods` (L6924): every line's remaining cases, at the order's rates, today.
    pub(crate) fn po_receive_open(&mut self, index: u64) -> Result<(), String> {
        let role = self.require(Capability::Purchases)?;
        let id = self.purchase_id(index)?;
        let form = (self.posted)
            .open_purchase_receive_form(role, id, self.today()?)
            .map_err(|error| error.to_string())?;
        let edits = self.posted.purchase_order_edits(id).unwrap_or(0);
        self.close_order_dialogs();
        self.receiving = Some(Receiving {
            id,
            edits,
            remaining: form.rows.iter().map(|row| row.remaining).collect(),
            date: form.received_on.to_string(),
            rows: (form.rows.iter())
                .map(|row| (row.receive_now.to_string(), plain_rupees(row.rate)))
                .collect(),
            closing: false,
        });
        Ok(())
    }

    /// The dialog's buttons: "Receive Goods", or "Close Remaining", which asks first. `po` is
    /// the order the page showed.
    pub(crate) fn po_receive_save(
        &mut self,
        mut terms: HashMap<String, String>,
    ) -> Result<(), String> {
        let role = self.require(Capability::ReceiveGoods)?;
        let po = (terms.remove("po"))
            .and_then(|text| text.parse().ok())
            .ok_or("Purchase order not found")?;
        let id = self.purchase_id(po)?;
        let close = (terms.get("intent")).is_some_and(|intent| intent == "close");
        // Only the dialog on screen saves: not one that is closed, nor one under its question.
        let open = (self.receiving.as_mut())
            .filter(|open| open.id == id && (close || !open.closing))
            .ok_or(NOT_OPEN)?;
        if let Some(date) = terms.remove("date") {
            open.date = date;
        }
        for (i, (quantity, rate)) in open.rows.iter_mut().enumerate() {
            if let Some(text) = terms.remove(&format!("qty_{i}")) {
                *quantity = text;
            }
            if let Some(text) = terms.remove(&format!("rate_{i}")) {
                *rate = text;
            }
        }
        if close {
            self.require(Capability::ClosePurchaseOrder)?;
            self.receiving.as_mut().ok_or(CHANGED)?.closing = true;
            return Ok(());
        }
        let open = open.clone();
        let today = self.today()?;
        // A cleared date is today (L7040).
        let date = open.date.trim().parse().ok();
        // DEC-034: a Manager receives quantities only, at the order's own rates.
        let lines = (open.rows.iter())
            .map(|(quantity, rate)| {
                ReceiveLine::from_text(quantity, if role == Role::Owner { rate } else { "" })
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?;
        let cases: Vec<_> = lines.iter().map(|line| line.quantity).collect();
        self.posted
            .check_receipt(id, &cases)
            .map_err(|error| crate::refusals::purchase(&self.posted, error))?;
        let remaining = open.remaining;
        let (intent, said) = match role {
            Role::Owner => (
                Intent::ReceivePurchaseOrder {
                    po,
                    date,
                    today,
                    lines: lines.iter().map(|l| (l.quantity, l.rate)).collect(),
                    remaining,
                },
                "Goods received ✓ stock & supplier rates updated",
            ),
            Role::Manager => (
                Intent::ReceiveGoods {
                    po,
                    date,
                    today,
                    lines: cases,
                    remaining,
                },
                "Goods received ✓ stock updated",
            ),
        };
        self.send_order_change(id, open.edits, &intent)?;
        self.receiving = None;
        self.message = said.into();
        Ok(())
    }

    /// "Yes, continue" (L7011-7020).
    pub(crate) fn po_close(&mut self) -> Result<(), String> {
        self.require(Capability::ClosePurchaseOrder)?;
        let open = (self.receiving.clone())
            .filter(|open| open.closing)
            .ok_or("Purchase order not found")?;
        let intent = Intent::ClosePurchaseOrder {
            po: u64::try_from(open.id.index()).map_err(refusal)?,
            remaining: open.remaining,
        };
        self.send_order_change(open.id, open.edits, &intent)?;
        self.receiving = None;
        self.message = "Remaining closed — PO completed".into();
        Ok(())
    }

    /// The ✕'s question (L6342), asked about the order as it is now.
    pub(crate) fn po_delete_open(&mut self, index: u64) -> Result<(), String> {
        self.require(Capability::DeletePurchaseOrder)?;
        let id = self.purchase_id(index)?;
        let edits = self.posted.purchase_order_edits(id);
        self.close_order_dialogs();
        self.po_delete = Some((id, edits.unwrap_or(0)));
        Ok(())
    }

    /// "Yes, continue": deletes the order the question was asked about, at the count it was
    /// asked at. Refused, the question stays.
    pub(crate) fn po_delete(&mut self) -> Result<(), String> {
        let (id, edits) = self.po_delete.ok_or("Purchase order not found")?;
        let po = u64::try_from(id.index()).map_err(refusal)?;
        self.send_order_change(id, edits, &Intent::DeletePurchaseOrder { po, edits })?;
        self.po_delete = None;
        Ok(())
    }
}

#[tauri::command(async)]
pub fn po_view(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    with(&state, "purchases", |trial| trial.po_view_open(id.value()))
}

/// Close, on View, Receive Goods and Delete's question.
#[tauri::command(async)]
pub fn po_dialog_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "purchases", |trial| {
        trial.close_order_dialogs();
        Ok(())
    })
}

#[tauri::command(async)]
pub fn po_receive(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    with(&state, "purchases", |trial| {
        trial.po_receive_open(id.value())
    })
}

#[tauri::command(async)]
pub fn po_receive_save(
    state: State<'_, AppState>,
    terms: HashMap<String, String>,
) -> Result<String, String> {
    with(&state, "purchases", |trial| trial.po_receive_save(terms))
}

#[tauri::command(async)]
pub fn po_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "purchases", Trial::po_close)
}

/// Close Remaining's question, Cancel: Receive Goods comes back as it was typed.
#[tauri::command(async)]
pub fn po_close_keep(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "purchases", |trial| {
        if let Some(open) = trial.receiving.as_mut() {
            open.closing = false;
        }
        Ok(())
    })
}

#[tauri::command(async)]
pub fn po_delete_open(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    with(&state, "purchases", |trial| {
        trial.po_delete_open(id.value())
    })
}

#[tauri::command(async)]
pub fn po_delete(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "purchases", Trial::po_delete)
}
