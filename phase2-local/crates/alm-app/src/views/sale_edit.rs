//! Edit Bill: ALM_Business_Manager.html L4137-4198 (`editBill`) over `buildBillForm` L3440-3940:
//! customer, date and Payment Mode (L3452-3539), the lines and crate rows (L3611-3818), Loading,
//! Paid Now and its buttons and the balances (L3819-3939). Cancel Bill L6190-6226 and Undo's
//! `confirmDialog` L6228-6239, L7069-7088.
use std::fmt::Write as _;

use alm_core::confirmation::owner_billing::BillingDirectory;
use alm_core::confirmation::{ConfirmationFixture, PaymentMode, full_and_old};
use alm_core::{DraftCustomer, DraftId, Money, ProductId, Role};

use super::money_r;
use super::widgets::{pack_label, search_popup};
use crate::gst_print::{esc, inr};
use crate::sale_edit::{CancelDialog, SaleEdit};

pub struct SaleEditView<'a> {
    pub fixture: &'a ConfirmationFixture,
    pub directory: &'a BillingDirectory,
    /// A Manager's pulled catalog, when it holds no book.
    pub catalog: Option<&'a [alm_core::projection::ProjectedProduct]>,
    pub role: Role,
    pub copy: &'a SaleEdit,
    /// The chosen customer's balance without this bill; `None` on a device holding none.
    pub old: Option<Money>,
    /// The chosen customer's mobile, that balance and namesakes; `None` as `old`.
    pub note: Option<super::BillCustomerNote>,
    /// Saved crate templates (`(id, name)`).
    pub crates: &'a [(u64, String)],
    /// 0-based line number whose quantity box takes focus on this draw only (`data-focus`).
    pub focus_line: Option<usize>,
}

impl SaleEditView<'_> {
    fn name(&self, product: ProductId, keep: Option<usize>) -> String {
        let frozen = keep.and_then(|keep| {
            self.fixture
                .sale_line_items(self.role, self.copy.id)
                .ok()?
                .get(keep)?
                .item
                .clone()
        });
        frozen
            .or_else(|| {
                self.catalog?
                    .iter()
                    .find(|row| row.id == product.value())
                    .map(|row| row.name.clone())
            })
            .or_else(|| {
                self.directory
                    .products(self.fixture)
                    .find(|(id, _)| *id == product)
                    .map(|(_, name)| name.to_owned())
            })
            .unwrap_or_else(|| product.to_string())
    }

    fn mrp(&self, product: ProductId, keep: Option<usize>) -> Option<Money> {
        match keep {
            Some(keep) => {
                self.fixture
                    .sale_line_items(self.role, self.copy.id)
                    .ok()?
                    .get(keep)?
                    .label
                    .as_ref()?
                    .mrp
            }
            None => match self.catalog {
                Some(catalog) => {
                    catalog
                        .iter()
                        .find(|row| row.id == product.value())?
                        .label
                        .mrp
                }
                None => self.fixture.product_label(product)?.mrp,
            },
        }
    }

    fn pack(&self, product: ProductId, keep: Option<usize>) -> u32 {
        let frozen = keep.and_then(|keep| {
            let (review, _) = self.fixture.current_sale(self.role, self.copy.id).ok()?;
            review.line_packs()?.get(keep).map(|pack| pack.get())
        });
        frozen
            .or_else(|| {
                self.catalog?
                    .iter()
                    .find(|row| row.id == product.value())
                    .map(|row| row.pack)
            })
            .or_else(|| {
                self.fixture
                    .product_pack(product)
                    .map(std::num::NonZeroU32::get)
            })
            .unwrap_or(1)
    }
}

/// The Edit Bill dialog, guarded on the page so "Keep editing" keeps every box as typed.
pub fn sale_edit_form(view: &SaleEditView<'_>) -> String {
    let copy = view.copy;
    let body = format!(
        r#"<div class="help" style="margin-bottom:10px">Editing bill #{} — {}. Saving replaces it and recalculates stock and the customer's balance. Any bill you were building on the New Bill tab is untouched.</div><form id="edit-form" data-action="sale_edit_save" data-payload="terms" data-live="sale_edit_live" data-target="edit-items" data-flush novalidate><input type="hidden" name="id" value="{}"><button type="submit" disabled hidden aria-hidden="true" tabindex="-1"></button>{}<div class="row" style="justify-content:flex-end;gap:10px;margin-top:10px"><button class="btn" type="button" data-drop data-action="sale_edit_close">Cancel</button><button class="btn primary" data-once type="submit" name="intent" value="save">Save Changes</button></div></form>"#,
        copy.invoice,
        copy.opened.date.display(),
        copy.id,
        {
            let mut fields = String::new();
            header(&mut fields, view);
            fields + &items_and_totals(view)
        },
    );
    super::widgets::guarded_modal_dirty(
        "🧾",
        &format!("Edit Bill #{}", copy.invoice),
        "sale_edit_close",
        true,
        &body,
        "sale_edit",
        copy.unsaved(),
    )
}

/// What typing in the dialog draws again, each part replacing the one with its id: the
/// customer's balance note, the items and the totals. Customer, Date and Payment Mode stay as
/// they are typed.
pub fn sale_edit_body(view: &SaleEditView<'_>) -> String {
    note_part(view) + &items_and_totals(view)
}

/// The items and the totals.
fn items_and_totals(view: &SaleEditView<'_>) -> String {
    let copy = view.copy;
    let mut html = String::new();
    let mut shown = copy.edit.clone();
    if let Ok(rate) = Money::parse_rupees(copy.loading.trim()) {
        shown.loading_rate = rate;
    }
    let amounts = view
        .fixture
        .bill_edit_amounts(view.role, copy.id, &shown)
        .map_err(|error| crate::refusals::bill(view.fixture, error));
    html += r#"<div class="card" id="edit-items"><div class="sectit" style="margin:0">Items</div><div class="bill-items" style="margin-top:12px"><div class="bill-line bill-labels"><div>Item</div><div class="num">MRP</div><div class="num">Pcs/Pkt</div><div>Unit</div><div class="num">Rate ₹</div><div class="num">Qty</div><div class="num">Amount</div><div></div></div>"#;
    for (index, edited) in copy.edit.lines.iter().enumerate() {
        let line = edited.line;
        let product = line.product_id();
        let amount = amounts
            .as_ref()
            .ok()
            .and_then(|a| a.lines.get(index))
            .map_or_else(|| "—".to_owned(), |a| format!("<b>₹{}</b>", inr(*a)));
        let piece = line.unit() == alm_core::SaleUnit::Piece;
        let option = |value: &str, on: bool| {
            format!(
                r#"<option value="{value}"{}>{value}</option>"#,
                if on { " selected" } else { "" }
            )
        };
        let n = index + 1;
        let focus = if view.focus_line == Some(index) {
            " data-focus"
        } else {
            ""
        };
        let _ = write!(
            html,
            r#"<div class="bill-line"><b>{}</b><div class="cell" data-label="MRP"><input class="inp num" value="{}" readonly tabindex="-1" aria-label="MRP for item {n}" style="color:var(--mut2)"></div><div class="cell" data-label="Pcs/Pkt"><span class="num muted" style="font-size:12px">{}</span></div><div class="cell" data-label="Unit"><select class="inp" id="edit-unit-{index}" name="unit_{index}" aria-label="Unit for item {n}" style="padding:9px 4px">{}{}</select></div><div class="cell" data-label="Rate ₹"><input class="inp num" id="edit-rate-{index}" name="rate_{index}" inputmode="decimal" value="{}" aria-label="Rate for item {n}" data-select></div><div class="cell" data-label="Qty"><input class="inp num" id="edit-qty-{index}" name="qty_{index}" inputmode="decimal" value="{}" aria-label="Quantity for item {n}" placeholder="{}" required data-select{focus}></div><div class="cell" data-label="Amount"><span class="num">{amount}</span></div><span class="row" style="gap:4px"><button class="x" type="submit" name="intent" value="remove:{index}" aria-label="Remove item {n}" formnovalidate>×</button></span></div>"#,
            esc(&view.name(product, edited.keep)),
            view.mrp(product, edited.keep)
                .map_or_else(String::new, crate::gst_print::fmt_rupees),
            pack_label(view.pack(product, edited.keep)),
            option("Packet", !piece),
            option("Piece", piece),
            esc(&copy.rate_text(index)),
            line.quantity(),
            if piece { "pcs" } else { "crates" },
        );
    }
    let ordinary = copy.edit.lines.len();
    for (row, edited) in copy.edit.crates.iter().enumerate() {
        let index = ordinary + row;
        let name = edited.row.name().unwrap_or("Crate");
        let amount = amounts
            .as_ref()
            .ok()
            .and_then(|a| a.crates.get(row))
            .map_or_else(|| "—".to_owned(), |a| format!("<b>₹{}</b>", inr(*a)));
        let _ = write!(
            html,
            r#"<div class="bill-line" style="background:var(--bg2);border-radius:9px;padding:6px 4px"><div style="padding-left:6px"><b>📦 {}</b><button class="list-link muted" type="submit" name="intent" value="edit_crate:{row}" style="display:block;font-size:11px;text-align:left" aria-label="Edit crate {}" formnovalidate>{} · ✎ edit</button></div><span></span><span class="num muted">—</span><span class="muted">Crate</span><div class="cell" data-label="Rate ₹"><input class="inp num" id="edit-rate-{index}" name="rate_{index}" inputmode="decimal" value="{}" aria-label="Rate for crate {}" data-select></div><div class="cell" data-label="Crates"><input class="inp num" id="edit-qty-{index}" name="qty_{index}" inputmode="decimal" value="{}" aria-label="Crates of {}" required data-select></div><div class="cell" data-label="Amount"><span class="num">{amount}</span></div><span class="row" style="gap:4px"><button class="x" type="submit" name="intent" value="remove_crate:{row}" aria-label="Remove crate {}" formnovalidate>×</button></span></div>"#,
            esc(name),
            esc(name),
            esc(&view.fixture.crate_row_contents(&edited.row)),
            edited
                .row
                .rate()
                .map_or_else(String::new, Money::to_rupee_text),
            esc(name),
            edited.row.quantity(),
            esc(name),
            esc(name),
        );
    }
    let _ = write!(
        html,
        r#"<div class="bill-line"><div class="autobox"><input class="inp" role="combobox" aria-autocomplete="list" aria-expanded="false" aria-controls="edit-item-list" id="edit-item-q" name="add_q" data-search="sale_edit_item_search" placeholder="Type item…" aria-label="Add an item" autocomplete="off" data-keep><input type="hidden" name="add_product" value="">{}</div><span class="num muted">—</span><span class="num muted">—</span><span class="muted">Packet</span><span class="num muted">—</span><div class="cell" data-label="Qty"><input class="inp num" id="edit-add-qty" name="add_qty" inputmode="decimal" value="1" aria-label="New item quantity" data-keep></div><span class="num muted">—</span><span></span></div>"#,
        search_popup("edit-item-list", "Item")
    );
    // The same form as New Bill (`buildBillForm`): a crate built here, as there.
    html += r#"<div class="row" style="justify-content:flex-end;margin:4px 0"><button class="btn sm" type="submit" name="intent" value="build_crate" aria-label="Build a crate" formnovalidate>📦 Add Crate</button></div>"#;
    if !view.crates.is_empty() {
        let mut options = String::new();
        for (id, name) in view.crates {
            let _ = write!(options, r#"<option value="{id}">{}</option>"#, esc(name));
        }
        let _ = write!(
            html,
            r#"<div class="bill-line"><select class="inp" id="edit-add-crate" name="add_crate" aria-label="Crate template" data-keep><option value="">📦 Choose a crate…</option>{options}</select><span></span><span class="num muted">—</span><span class="muted">Crate</span><span class="num muted">—</span><div class="cell" data-label="Crates"><input class="inp num" id="edit-add-crates" name="add_crates" inputmode="decimal" value="1" aria-label="Crates" data-keep></div><span class="num muted">—</span><button class="btn sm" type="submit" name="intent" value="crate" formnovalidate>📦 Add Crate</button></div>"#
        );
    }
    html += "</div></div>";
    match amounts {
        Ok(amounts) => totals(&mut html, view, &amounts),
        Err(error) => {
            let _ = write!(
                html,
                r#"<div class="card" id="edit-totals" role="alert">Totals unavailable: {}</div>"#,
                esc(&error)
            );
        }
    }
    html
}

/// The note under the customer box, as New Bill's; empty on a device holding no balances.
fn note_part(view: &SaleEditView<'_>) -> String {
    let note = if view.note.is_none() && view.copy.typed_customer.is_none() {
        String::new()
    } else {
        super::bill::customer_note(view.note.as_ref())
    };
    format!(r#"<div class="help" id="edit-note">{note}</div>"#)
}

fn header(html: &mut String, view: &SaleEditView<'_>) {
    let copy = view.copy;
    let (id, name) = match (&copy.typed_customer, &copy.edit.customer) {
        (Some(typed), _) => ("", typed.as_str()),
        (None, DraftCustomer::Selected { id, name }) => (id.value(), name.as_str()),
        (None, DraftCustomer::Typed(name)) => ("", name.as_str()),
        (None, DraftCustomer::Unassigned) => ("", ""),
    };
    let note = note_part(view);
    let mut modes = String::new();
    for mode in PaymentMode::ALL {
        let _ = write!(
            modes,
            r#"<option value="{0}"{1}>{0}</option>"#,
            mode.label(),
            if mode == copy.edit.mode {
                " selected"
            } else {
                ""
            }
        );
    }
    let _ = write!(
        html,
        r#"<div class="card"><div class="f3 edit-head"><div class="autobox"><label for="edit-customer">Customer / Party</label><input id="edit-customer" class="inp" role="combobox" aria-autocomplete="list" aria-expanded="false" aria-controls="edit-customer-list" name="customer_q" data-search="sale_edit_customer_search" placeholder="Search customer…" autocomplete="off" value="{}"><input type="hidden" name="customer" value="{}">{}{note}</div><div><label for="edit-date">Date</label><input id="edit-date" class="inp" type="date" name="date" value="{}" required></div><div><label for="edit-mode">Payment Mode</label><select id="edit-mode" class="inp" name="mode">{modes}</select></div></div></div>"#,
        esc(name),
        esc(id),
        search_popup("edit-customer-list", "Customer"),
        copy.edit.date,
    );
}

fn totals(
    html: &mut String,
    view: &SaleEditView<'_>,
    amounts: &alm_core::confirmation::BillEditAmounts,
) {
    let copy = view.copy;
    let payment = super::PaymentView {
        total: amounts.total,
        old: view.old,
        walk_in: false,
    };
    let mut buttons = format!(
        r#"<button class="pill" type="button" data-set="paid={}">Paid Full</button>"#,
        amounts.total.to_rupee_text()
    );
    if let Some(both) = view.old.and_then(|old| full_and_old(amounts.total, old)) {
        let _ = write!(
            buttons,
            r#"<button class="pill" type="button" data-set="paid={}">Full + Old</button>"#,
            both.to_rupee_text()
        );
    }
    buttons += r#"<button class="pill" type="button" data-set="paid=0">On Credit</button>"#;
    let packets = crate::quantity_display::packet_ratio(amounts.packets);
    let mut lines = format!(
        r#"<div class="row" style="justify-content:space-between;padding:5px 0;gap:12px"><span class="muted">Items total ({packets} pkt)</span><b>₹{}</b></div>"#,
        inr(amounts.items)
    );
    if !amounts.loading.is_zero() {
        let _ = write!(
            lines,
            r#"<div class="row" style="justify-content:space-between;padding:5px 0;gap:12px"><span class="muted">Loading/Delivery</span><b>₹{}</b></div>"#,
            inr(amounts.loading)
        );
    }
    let _ = write!(
        html,
        r#"<div class="card" id="edit-totals"><div class="row pay-block"><div class="pay-grid"><div><label for="edit-bill-note">Note (optional)</label><input id="edit-bill-note" class="inp" name="note" placeholder="e.g. delivered by …" value="{}"></div><div><label for="edit-loading">Loading/Delivery ₹ per packet</label><input id="edit-loading" class="inp num" name="loading" inputmode="decimal" value="{}"></div><div><label for="edit-paid">Paid Now ₹</label><input id="edit-paid" class="inp num" name="paid" inputmode="decimal" value="{}" placeholder="0"></div><div class="row pay-quick">{buttons}</div></div><div class="bill-totals">{lines}{}</div></div></div>"#,
        esc(copy.edit.note.as_deref().unwrap_or_default()),
        esc(&copy.loading),
        esc(&copy.paid),
        super::payment_totals(&payment, &copy.paid),
    );
}

/// The HTML's Cancel Bill dialog with its optional Reason, guarded on the page.
pub fn sale_cancel_form(
    fixture: &ConfirmationFixture,
    role: Role,
    dialog: &CancelDialog,
) -> Result<String, alm_core::confirmation::ConfirmationError> {
    let (invoice, customer, total, _) = fixture.sale_summary(role, dialog.id)?;
    let body = format!(
        r#"<form data-action="sale_cancel" data-payload="terms"><input type="hidden" name="id" value="{}"><button type="submit" disabled hidden aria-hidden="true" tabindex="-1"></button><p class="help" style="line-height:1.6">Bill #{invoice} ({}, {}) will be marked CANCELLED. It stays in the list for the record, but stock and the customer's balance are restored as if it was never billed. The bill number stays used.</p><div class="field" style="margin-top:10px"><label for="cancel-reason">Reason</label><input id="cancel-reason" class="inp" name="reason" value="{}" placeholder="e.g. entry mistake / order returned" autocomplete="off"></div><div class="row" style="justify-content:flex-end;gap:10px;margin-top:12px"><button class="btn" type="button" data-drop data-action="sale_cancel_close">Close</button><button class="btn danger" data-once type="submit" name="intent" value="cancel">Cancel this bill</button></div></form>"#,
        dialog.id,
        esc(&customer),
        money_r(total),
        esc(&dialog.reason),
    );
    Ok(super::guarded_modal(
        "🚫",
        &format!("Cancel Bill #{invoice}"),
        "sale_cancel_close",
        false,
        &body,
        "sale_cancel",
    ))
}

/// Undo's question (HTML `confirmDialog`).
pub fn sale_restore_form(
    fixture: &ConfirmationFixture,
    role: Role,
    id: DraftId,
) -> Result<String, alm_core::confirmation::ConfirmationError> {
    let (invoice, ..) = fixture.sale_summary(role, id)?;
    Ok(super::confirm_dialog(
        &format!("Restore bill #{invoice}?"),
        "Removes the CANCELLED mark — stock and balance count again.",
        "sale_restore_close",
        &format!(r#"data-action="sale_restore" data-id="{id}""#),
    ))
}
