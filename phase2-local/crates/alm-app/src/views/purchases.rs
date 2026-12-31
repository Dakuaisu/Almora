//! Purchase Orders: ALM_Business_Manager.html L6285-6420 (VIEWS.purchases), L6848-6922 (showPO)
//! and L6924-7065 (receiveGoods). Rows, status and progress come from `purchase_order_list` and
//! `view_purchase_order`; receive rows from `open_purchase_receive_form`.
use std::fmt::Write as _;

use alm_core::confirmation::{
    ConfirmationFixture, PurchaseError, PurchaseOrderId, PurchaseOrderRow, PurchaseOrderStatus,
    PurchaseProductDisplay,
};
use alm_core::{Quantity, Role};

use super::{confirm_dialog, denied, guarded_modal, kpi, modal};
use crate::gst_print::{esc, fmt_rupees};
use crate::purchases::Receiving;

/// The dialog open over Purchases, if any.
#[derive(Default)]
pub struct PurchasesView<'a> {
    pub viewing: Option<PurchaseOrderId>,
    pub receiving: Option<&'a Receiving>,
    pub deleting: Option<PurchaseOrderId>,
    /// Pack and MRP by item name, for View.
    pub products: &'a [PurchaseProductDisplay<'a>],
}

const fn status_name(status: PurchaseOrderStatus) -> &'static str {
    match status {
        PurchaseOrderStatus::Pending => "Pending",
        PurchaseOrderStatus::PartiallyReceived => "Partially Received",
        PurchaseOrderStatus::Completed => "Completed",
        PurchaseOrderStatus::Cancelled => "Cancelled",
    }
}

/// `poBadge` (L6285).
fn badge(status: PurchaseOrderStatus) -> String {
    let colours = match status {
        PurchaseOrderStatus::Pending => "background:#fef3c7;color:#92400e",
        PurchaseOrderStatus::PartiallyReceived => "background:#dbeafe;color:#1e40af",
        PurchaseOrderStatus::Completed => "background:#dcfce7;color:#166534",
        PurchaseOrderStatus::Cancelled => "background:#fde8e8;color:#b91c1c",
    };
    format!(
        r#"<span class="tag" style="{colours};font-size:10px">{}</span>"#,
        status_name(status)
    )
}

pub fn purchases_screen(
    fixture: &ConfirmationFixture,
    role: Role,
    view: &PurchasesView<'_>,
) -> Result<String, String> {
    let list = match fixture.purchase_order_list(role) {
        Ok(list) => list,
        Err(PurchaseError::AccessDenied) => return Ok(denied("Purchase Orders")),
        Err(error) => return Err(error.to_string()),
    };
    // DEC-034: suppliers, ordering, printing, closing and deleting are the Owner's; a Manager
    // receives quantities only.
    let owner = role == Role::Owner;
    let mut html = String::from(r#"<div class="kpis" style="margin-bottom:14px">"#);
    let (open, all) = (list.open.to_string(), list.rows.len().to_string());
    html += &kpi("b", "Open POs", &open, "awaiting goods", "📦");
    html += &kpi("a", "All POs", &all, "on file", "🧾");
    if owner {
        let suppliers = list.suppliers.to_string();
        html += &kpi("w", "Suppliers", &suppliers, "on file", "🏭");
    }
    html += "</div>";
    if list.rows.is_empty() {
        let place = if owner {
            " — click ＋ New Purchase Order to place one"
        } else {
            ""
        };
        let _ = write!(
            html,
            r#"<div class="card" style="text-align:center;color:var(--mut2);padding:42px">No purchase orders yet{place}. Stock increases only when you receive the goods.</div>"#
        );
        return Ok(html);
    }
    html += r#"<div class="tbl-wrap" style="max-height:62vh"><table><thead><tr><th>Date</th><th>PO No</th><th>Supplier</th><th>Status</th><th class="num">Recv / Ordered</th><th class="num">Actions</th></tr></thead><tbody>"#;
    for row in &list.rows {
        let left = if row.remaining > Quantity::ZERO {
            format!(" · {} left", row.remaining.grouped())
        } else {
            String::new()
        };
        let _ = write!(
            html,
            r#"<tr><td>{}</td><td><b>{}</b></td><td>{}</td><td>{}</td><td class="num">{} / {}{left}</td><td class="num">{}</td></tr>"#,
            row.date.display(),
            esc(&row.number),
            esc(&row.supplier),
            badge(row.status),
            row.received.grouped(),
            row.ordered.grouped(),
            actions(row, owner),
        );
    }
    html += "</tbody></table></div>";
    let row = |id| list.rows.iter().find(|row| row.id == id);
    if let Some(row) = view.deleting.filter(|_| owner).and_then(row) {
        html += &delete_question(row);
    } else if let Some(open) = view.receiving
        && let Some(row) = row(open.id)
    {
        html += &receive_goods(fixture, role, row, open)?;
    } else if let Some(row) = view.viewing.and_then(row) {
        html += &order_view(fixture, role, row, view.products)?;
    }
    Ok(html)
}

/// View, Receive, Edit and ✕ (L6330-6361).
fn actions(row: &PurchaseOrderRow, owner: bool) -> String {
    let (id, number) = (row.id.index(), esc(&row.number));
    let mut html =
        format!(r#"<button class="btn sm" data-action="po_view" data-id="{id}">View</button>"#);
    if row.status.can_receive() {
        let _ = write!(
            html,
            r#" <button class="btn sm primary" data-action="po_receive" data-id="{id}">Receive</button>"#
        );
    }
    if owner && row.status.can_edit() {
        let _ = write!(
            html,
            r#" <button class="btn sm" data-action="po_edit" data-id="{id}">Edit</button>"#
        );
    }
    if owner {
        let _ = write!(
            html,
            r#" <button class="btn sm danger" data-action="po_delete_open" data-id="{id}" aria-label="Delete {number}">✕</button>"#
        );
    }
    html
}

/// Cases still to come are shown in red.
fn outstanding(remaining: Quantity) -> &'static str {
    if remaining > Quantity::ZERO {
        " neg"
    } else {
        ""
    }
}

fn delete_question(row: &PurchaseOrderRow) -> String {
    let message = if row.received > Quantity::ZERO {
        let cases = row.received.grouped();
        format!(
            "⚠ {cases} case(s) were received on this PO. Deleting it removes those receipts from the records, so stock goes back DOWN by {cases} case(s) — as if the goods were never received. Only delete a PO that was entered by mistake."
        )
    } else {
        "Removes this purchase order. Nothing was received on it, so stock is not affected."
            .to_owned()
    };
    confirm_dialog(
        &format!("Delete {}?", row.number),
        &message,
        "po_dialog_close",
        r#"data-action="po_delete""#,
    )
}

/// `showPO` (L6848-6922). A Manager's has Close and Receive Goods alone.
fn order_view(
    fixture: &ConfirmationFixture,
    role: Role,
    row: &PurchaseOrderRow,
    products: &[PurchaseProductDisplay<'_>],
) -> Result<String, String> {
    let view = fixture
        .view_purchase_order(row.selection, products)
        .map_err(|error| error.to_string())?;
    let mut html = format!(
        r#"<div class="help" style="margin-bottom:8px">{} · <b>{}</b> · {} · Status: <b>{}</b></div><div class="tbl-wrap" style="max-height:50vh"><table><thead><tr><th>Item</th><th>Pack</th><th class="num">MRP</th><th class="num">Ordered</th><th class="num">Received</th><th class="num">Cancelled</th><th class="num">Remaining</th></tr></thead><tbody>"#,
        esc(&view.number),
        esc(&view.supplier),
        view.date.display(),
        status_name(view.status),
    );
    for line in &view.lines {
        let _ = write!(
            html,
            r#"<tr><td>{}</td><td class="muted">{}</td><td class="num">{}</td><td class="num">{}</td><td class="num">{}</td><td class="num">{}</td><td class="num{}">{}</td></tr>"#,
            esc(&line.item),
            esc(line.pack.as_deref().unwrap_or("—")),
            (line.mrp).map_or_else(|| "—".to_owned(), |mrp| format!("₹{}", fmt_rupees(mrp))),
            line.ordered,
            line.received,
            line.cancelled,
            outstanding(line.remaining),
            line.remaining,
        );
    }
    html += r#"</tbody></table></div><div class="row" style="justify-content:flex-end;margin-top:12px"><button class="btn" type="button" data-action="po_dialog_close">Close</button>"#;
    if role == Role::Owner {
        let _ = write!(
            html,
            r#"<button class="btn" type="button" data-action="print_open" data-q="poprint" data-id="{0}">📄 Save PDF / Print</button><button class="btn wa" type="button" data-action="share_file" data-command="po_image_share" data-id="{0}" data-chat="po_chat_url" data-fallback="po_whatsapp_url" data-saved="Order image saved">💬 WhatsApp</button>"#,
            row.selection.number
        );
    }
    if row.status.can_receive() {
        let _ = write!(
            html,
            r#"<button class="btn primary" type="button" data-action="po_receive" data-id="{}">📥 Receive Goods</button>"#,
            row.id.index()
        );
    }
    html += "</div>";
    let title = format!("Purchase Order {}", view.number);
    Ok(modal("📦", &title, "po_dialog_close", true, &html))
}

/// `receiveGoods` (L6924-7065), and Close Remaining's question over it.
fn receive_goods(
    fixture: &ConfirmationFixture,
    role: Role,
    row: &PurchaseOrderRow,
    open: &Receiving,
) -> Result<String, String> {
    let owner = role == Role::Owner;
    if open.closing && owner {
        return Ok(confirm_dialog(
            "Close remaining quantity?",
            "Marks all not-yet-received cases as Cancelled (supplier won't supply them). The PO becomes Completed. Stock is not changed.",
            "po_close_keep",
            r#"data-action="po_close""#,
        ));
    }
    let form = fixture
        .open_purchase_receive_form(role, open.id, row.date)
        .map_err(|error| error.to_string())?;
    // DEC-034: a Manager receives quantities only, at the order's own rates.
    let (grid, rate_head, rate_help, fifo) = if owner {
        (
            "display:grid;grid-template-columns:minmax(0,2fr) .6fr .6fr .8fr minmax(0,1fr) minmax(0,1fr);gap:8px;align-items:center",
            r#"<div class="num">Rate ₹</div>"#,
            " Check the <b>Rate ₹</b> column if the delivered price changed: it is saved back to the PO line, to the product's last buy price, and as this supplier's price in the comparison list.",
            " — keeps FIFO order right",
        )
    } else {
        (
            "display:grid;grid-template-columns:minmax(0,2fr) .6fr .6fr .8fr minmax(0,1fr);gap:8px;align-items:center",
            "",
            "",
            "",
        )
    };
    let mut html = format!(
        r#"<form data-action="po_receive_save" data-payload="terms"><button type="submit" disabled hidden aria-hidden="true" tabindex="-1"></button><input type="hidden" name="po" value="{}"><div class="help" style="margin-bottom:8px">Enter <b>cases received now</b> per item — stock increases by that amount.{rate_help} Leave 0 for items that didn't arrive. {} · <b>{}</b></div><div class="row" style="margin-bottom:8px"><label for="po-received-on" style="margin:0">Received on</label><input id="po-received-on" class="inp" type="date" name="date" value="{}" style="width:150px"><span class="help" style="margin:0">(backdate if the truck came earlier{fifo})</span></div><div style="{grid};font-size:11px;color:var(--mut2);font-weight:700;text-transform:uppercase;padding-bottom:6px"><div>Item</div><div class="num">Ord</div><div class="num">Recvd</div><div class="num">Remaining</div>{rate_head}<div class="num">Receive now</div></div>"#,
        open.id.index(),
        esc(&row.number),
        esc(&row.supplier),
        esc(&open.date),
    );
    for (i, (line, (quantity, rate))) in form.rows.iter().zip(&open.rows).enumerate() {
        let item = esc(&line.item);
        let done = if line.remaining == 0 { " disabled" } else { "" };
        let rate = if owner {
            format!(
                r#"<input class="inp num" name="rate_{i}" inputmode="decimal" aria-label="Rate ₹, {item}" value="{}"{done}>"#,
                esc(rate)
            )
        } else {
            String::new()
        };
        let _ = write!(
            html,
            r#"<div style="{grid};margin-bottom:6px"><div><b>{item}</b></div><div class="num">{}</div><div class="num">{}</div><div class="num{}">{}</div>{rate}<input class="inp num" name="qty_{i}" inputmode="decimal" aria-label="Receive now, {item}" value="{}"{done}></div>"#,
            line.ordered,
            line.received,
            outstanding(line.remaining),
            line.remaining,
            esc(quantity),
        );
    }
    html += r#"<div class="row" style="justify-content:flex-end;margin-top:12px"><button class="btn" type="button" data-action="po_dialog_close">Close</button>"#;
    if owner {
        html += r#"<button class="btn" type="submit" name="intent" value="close">Close Remaining</button>"#;
    }
    let _ = write!(
        html,
        r#"<button class="btn primary" data-once type="submit" name="intent" value="receive"><span class="bi">{}</span>Receive Goods</button></div></form>"#,
        super::icons::icon("save", 15)
    );
    let title = format!("Receive Goods — {}", row.number);
    Ok(guarded_modal(
        "📥",
        &title,
        "po_dialog_close",
        true,
        &html,
        "po_receive",
    ))
}
