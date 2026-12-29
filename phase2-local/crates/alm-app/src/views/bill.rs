//! ALM_Business_Manager.html L3452–3600 (cards), L3611–3753 (items), L3819–3942 (totals), L3946–3986 (actions).
use std::fmt::Write as _;

use alm_core::confirmation::ConfirmationFixture;
use alm_core::confirmation::owner_billing::{
    BalanceSide, BillingDirectory, NewBillCrate, NewBillItem, NewBillPricing,
};
use alm_core::{DraftCustomer, Money, ProvisionalDraft, Role};

use crate::bill_entry::blank_rows::BlankRow;
use crate::bill_entry::question::Next;
use crate::gst_print::{esc, inr};

use super::icons::icon;
use super::money_r;
use super::widgets::{pack_label, search_popup};

pub struct BillCustomerNote {
    pub mobile: String,
    pub balance: Money,
    pub twins: usize,
}

pub struct BillView<'a> {
    pub authority: &'a ConfirmationFixture,
    pub directory: &'a BillingDirectory,
    pub draft: &'a ProvisionalDraft,
    pub saved: bool,
    pub saved_ids: &'a [alm_core::DraftId],
    pub role: Role,
    /// Saved crate templates New Bill may add (`(id, name)`).
    pub crates: &'a [(u64, String)],
    /// A Manager's pulled catalog (names and sale prices), which its preview prices from.
    pub catalog: Option<&'a [alm_core::projection::ProjectedProduct]>,
    /// A Manager's saved bill as the authority will price it (selling rates), for its Post form.
    pub posts_at: Option<Money>,
    /// The saved bill's payment (its Post form's totals and balances), if it could be priced.
    pub payment: Option<super::PaymentView>,
    /// Selected customer's contact and prior balance (`showCustBal`).
    pub customer_note: Option<BillCustomerNote>,
    pub entered: Option<super::EnteredPayment>,
    /// 1-based line number whose quantity box takes focus on this draw only (`data-focus`).
    pub focus_line: Option<usize>,
    /// The rows without an item, below the bill's lines, and the one whose item box takes focus.
    pub rows: &'a [BlankRow],
    pub focus_row: Option<u64>,
}

/// The walk-in suggestion's hidden `customer` value; a listed customer with this ID still wins.
pub const WALK_IN_CHOICE: &str = "walk-in";

pub fn bill_screen(view: &BillView<'_>) -> String {
    let mut html = String::from(
        r#"<div class="bill-form" style="max-width:1050px;margin:0 auto"><div class="grid" style="grid-template-columns:1fr">"#,
    );
    header(&mut html, view);
    html += &bill_body(view);
    html += r#"<div class="row" style="justify-content:flex-end;gap:10px"><button class="btn" type="button" data-drop data-action="bill_fresh">Clear</button><button class="btn primary" data-once type="submit" form="bill-header" name="intent" value="save" style="padding:11px 22px">Save Bill as Draft</button>"#;
    if view.role == Role::Owner && view.saved && !single_crate(view) {
        html += r#"<button class="btn" type="button" data-action="screen" data-tab="review">Owner review</button>"#;
    }
    html += "</div>";
    // DEC-034: a Manager posts its saved bill itself; the authority re-checks it.
    if let (Role::Manager, true, false, Some(total)) =
        (view.role, view.saved, single_crate(view), view.posts_at)
    {
        let _ = write!(
            html,
            r#"<form class="card pay-form" style="margin-top:10px" data-action="bill_post" data-payload="terms"{}>{}<div class="row" style="justify-content:flex-end;gap:8px;margin-top:10px"><span class="help">Posts at today's rates: <b>₹{}</b></span><button class="btn primary" data-once type="submit">Post bill</button></div></form>"#,
            super::drafts::live_totals(view.payment.as_ref()),
            post_payment(view, total),
            inr(total),
        );
    }
    html + "</div></div>"
}

/// A Post form's payment: unpaid in cash (`newDraft`), a walk-in paid in full; after a post
/// refused as stale, as entered.
fn post_payment(view: &BillView<'_>, total: Money) -> String {
    let walk_in = alm_core::confirmation::is_walk_in(view.draft.customer());
    let entered = view
        .entered
        .filter(|entered| entered.draft == view.draft.id());
    let paid = match entered {
        _ if walk_in => total.to_rupee_text(),
        Some(entered) => entered.paid.to_rupee_text(),
        None => "0".to_owned(),
    };
    super::drafts::payment_block(
        "",
        view.payment.as_ref(),
        walk_in,
        entered.map_or(alm_core::confirmation::PaymentMode::Cash, |entered| {
            entered.mode
        }),
        &paid,
    )
}

/// A bill of one saved crate (as it is saved) and no items, posted through the crate-sale
/// command. A crate built or changed on the bill goes the way of any other bill.
fn single_crate(view: &BillView<'_>) -> bool {
    match (view.draft.crate_rows(), view.draft.lines().is_empty()) {
        ([row], true) => view.authority.crate_template_of(view.role, row).is_ok(),
        _ => false,
    }
}

/// Items and totals, returned alone for live quantity updates (`#bill-body`).
pub fn bill_body(view: &BillView<'_>) -> String {
    if let ([row], true) = (view.draft.crate_rows(), view.draft.lines().is_empty())
        && single_crate(view)
    {
        return crate_body(view, row);
    }
    let mut html = String::from(r#"<div id="bill-body">"#);
    // One pricing result for every row, the loading charge and the bill amount (`lineAmt`).
    let pricing = view
        .directory
        .new_bill_pricing(view.authority, view.catalog, view.draft);
    let busy = if crate::bill_entry::has_work(view.draft) {
        " data-busy"
    } else {
        ""
    };
    items_top(&mut html, busy);
    match &pricing {
        Ok(pricing) => {
            for (index, line) in pricing.items.iter().enumerate() {
                item_row(
                    &mut html,
                    view,
                    index + 1,
                    line,
                    (Some(line.inclusive_unit_price), true),
                );
            }
        }
        Err(_) => {
            // Without a total, rows show no amount; names come from core and each rate is the
            // typed one, else blank (a Piece without an MRP has no default rate).
            for (index, line) in view.draft.lines().iter().enumerate() {
                let id = line.product_id();
                let catalog_row = view
                    .catalog
                    .and_then(|c| c.iter().find(|row| row.id == id.value()));
                let name = match catalog_row {
                    Some(row) => row.name.clone(),
                    None => view
                        .directory
                        .products(view.authority)
                        .find(|(product, _)| *product == id)
                        .map_or_else(|| id.to_string(), |(_, name)| name.to_owned()),
                };
                let item = NewBillItem {
                    product_id: id,
                    name,
                    quantity: line.quantity(),
                    inclusive_unit_price: Money::from_minor_units(0),
                    amount: Money::from_minor_units(0),
                    unit: line.unit(),
                    typed: line.rate().is_some(),
                    pack: catalog_row
                        .and_then(|row| std::num::NonZeroU32::new(row.pack))
                        .or_else(|| view.authority.product_pack(id))
                        .unwrap_or(std::num::NonZeroU32::MIN),
                };
                item_row(&mut html, view, index + 1, &item, (line.rate(), false));
            }
        }
    }
    for (index, row) in view.draft.crate_rows().iter().enumerate() {
        let priced = pricing
            .as_ref()
            .ok()
            .and_then(|pricing| pricing.crates.get(index));
        crate_line(&mut html, view, index, row, priced);
    }
    items_end(&mut html, view);
    match pricing {
        Ok(pricing) => totals(&mut html, view.draft, &pricing),
        Err(error) => {
            let _ = write!(
                html,
                r#"<div class="card" role="alert">Totals unavailable: {}</div>"#,
                esc(&crate::refusals::pricing(&error))
            );
        }
    }
    html + "</div>"
}

/// The items card up to its first line; the buttons are above and below the lines (L3553-3592).
fn items_top(html: &mut String, busy: &str) {
    let _ = write!(
        html,
        r#"<div class="card"{busy}><div class="row" style="justify-content:space-between"><div class="sectit" style="margin:0">Items</div><div class="row" style="gap:8px">{BUILD_CRATE}<button type="button" class="btn sm" data-action="bill_row_add">＋ Add Item</button></div></div><div class="bill-items" style="margin-top:12px"><div class="bill-line bill-labels"><div>Item</div><div class="num">MRP</div><div class="num">Pcs/Pkt</div><div>Unit</div><div class="num">Rate ₹</div><div class="num">Qty</div><div class="num">Amount</div><div></div></div>"#
    );
}

const BUILD_CRATE: &str = r#"<button type="button" class="btn sm" data-action="bill_crate_build" aria-label="Build a crate">📦 Add Crate</button>"#;

/// The blank rows, the saved crates and the lower buttons, whose new row takes the focus.
fn items_end(html: &mut String, view: &BillView<'_>) {
    for row in view.rows {
        blank_row(html, row, view.focus_row == Some(row.number));
    }
    add_crate(html, view.crates);
    let _ = write!(
        html,
        r#"</div><div class="row" style="margin-top:8px"><button type="button" class="btn sm" data-action="bill_row_add" data-q="focus">＋ Add Item</button> {BUILD_CRATE}</div></div>"#
    );
}

/// "📦 Add Crate": a saved template and its number of crates.
fn add_crate(html: &mut String, crates: &[(u64, String)]) {
    if crates.is_empty() {
        return;
    }
    let mut options = String::new();
    for (id, name) in crates {
        let _ = write!(options, r#"<option value="{id}">{}</option>"#, esc(name));
    }
    let _ = write!(
        html,
        r#"<form class="bill-line" data-action="bill_crate_add" data-payload="line"><select class="inp" id="bill-crate-template" name="template" aria-label="Crate template" required><option value="">📦 Choose a crate…</option>{options}</select><span></span><span class="num muted">—</span><span class="muted">Crate</span><span class="num muted">—</span><input class="inp num" id="bill-crate-qty" name="quantity" inputmode="numeric" value="1" aria-label="Crates" required><span class="num muted">—</span><button class="btn sm" type="submit">📦 Add Crate</button></form>"#
    );
}

/// One crate row (`crateRow`, HTML L3755-3818): name, contents, Crate, editable rate, crates,
/// amount and ×. Both rate and crates update totals live without Set.
fn crate_line(
    html: &mut String,
    view: &BillView<'_>,
    index: usize,
    row: &alm_core::CrateRow,
    priced: Option<&NewBillCrate>,
) {
    let name = row.name().unwrap_or("Crate");
    let rate = priced
        .map(|p| p.rate)
        .or(row.rate())
        .map_or_else(String::new, Money::to_rupee_text);
    let line = priced.map_or_else(|| "—".to_owned(), |p| format!("<b>₹{}</b>", inr(p.amount)));
    let _ = write!(
        html,
        r#"<form class="bill-line" style="background:var(--bg2);border-radius:9px;padding:6px 4px" data-action="bill_crate_quantity" data-payload="terms" data-line="{index}" data-product="crate:{}" data-live="bill_crate_row_live" data-target="bill-body" data-flush><input type="hidden" name="line" value="{index}"><div style="padding-left:6px"><b>📦 {}</b><button class="list-link muted" type="button" style="display:block;font-size:11px;text-align:left" data-action="bill_crate_build" data-line="{index}" aria-label="Edit crate {}">{} · ✎ edit</button></div><span></span><span class="num muted">—</span><span class="muted">Crate</span><input class="inp num" id="bill-crate-rate-{index}" name="rate" inputmode="decimal" value="{rate}" aria-label="Rate for crate {}" data-select><input class="inp num" id="bill-crates-{index}" name="quantity" inputmode="numeric" value="{}" aria-label="Crates for {}" data-select required><span class="num">{line}</span><span class="row" style="gap:4px"><button class="x" type="button" data-drop="self" data-action="bill_crate_remove" data-line="{index}" aria-label="Remove crate {}">×</button></span></form>"#,
        esc(name),
        esc(name),
        esc(name),
        esc(&view.authority.crate_row_contents(row)),
        esc(name),
        row.quantity(),
        esc(name),
        esc(name)
    );
}

/// A bill of one crate row: the crate row (`crateRow`) and, once the draft is saved, the Owner's
/// post form.
fn crate_body(view: &BillView<'_>, row: &alm_core::CrateRow) -> String {
    let mut html = String::from(r#"<div id="bill-body">"#);
    items_top(&mut html, " data-busy");
    let amounts = view.authority.crate_line_amounts(view.role, row);
    let priced = amounts.as_ref().ok().map(|a| NewBillCrate {
        rate: row.rate().unwrap_or_else(|| {
            alm_core::Money::from_minor_units(
                a.subtotal.minor_units() / i64::from(row.quantity().get()),
            )
        }),
        amount: a.subtotal,
    });
    crate_line(&mut html, view, 0, row, priced.as_ref());
    items_end(&mut html, view);
    match amounts {
        Ok(amounts) => {
            html.push_str(r#"<div class="card"><div class="row" style="align-items:flex-start;gap:24px"><div style="flex:1"><div class="sectit">Totals</div><div class="help">The crate sells as one line at its rate; stock reduces item by item. Loading is charged per packet of its contents.</div>"#);
            html.push_str(&note_box(view.draft));
            html.push_str(r#"</div><div class="bill-totals">"#);
            let loading = (!amounts.loading.is_zero()).then_some(("Loading", amounts.loading));
            for (label, amount) in [
                Some(("Items total", amounts.subtotal)),
                loading,
                Some(("Bill Amount", amounts.total)),
            ]
            .into_iter()
            .flatten()
            {
                if label == "Bill Amount" {
                    html.push_str(r#"<hr class="sep" style="margin:7px 0">"#);
                }
                let _ = write!(
                    html,
                    r#"<div class="row" style="justify-content:space-between;padding:5px 0;gap:12px"><span class="muted">{label}</span><b>₹{}</b></div>"#,
                    inr(amount)
                );
            }
            html.push_str("</div></div></div>");
            if view.saved {
                let _ = write!(
                    html,
                    r#"<form class="card pay-form" data-action="bill_crate_post" data-payload="terms"{}>{}<div class="row" style="justify-content:flex-end;margin-top:10px"><button class="btn primary" data-once type="submit">Post crate bill</button></div></form>"#,
                    super::drafts::live_totals(view.payment.as_ref()),
                    post_payment(view, amounts.total),
                );
            }
        }
        Err(error) => {
            let _ = write!(
                html,
                r#"<div class="card" role="alert">Crate totals unavailable: {}</div>"#,
                esc(&crate::refusals::crate_pricing(&error))
            );
        }
    }
    html + "</div>"
}

/// A row without an item (`lineRow` of a `blankLine`): a picked item becomes a line in its place.
/// The hidden button lets Enter add an item picked before its quantity could be read; the row
/// is drawn again as typed, and typing over that item's name drops the pick (`data-picked`).
fn blank_row(html: &mut String, row: &BlankRow, focus: bool) {
    let n = row.number;
    let _ = write!(
        html,
        r#"<form id="bill-item-{n}" class="bill-line" data-action="bill_add" data-payload="line" data-live="bill_row_typed" data-target="bill-status" data-flush{}><input type="hidden" name="row" value="{n}"><div class="autobox"><input class="inp" role="combobox" aria-autocomplete="list" aria-expanded="false" aria-controls="bill-item-list-{n}" id="bill-item-q-{n}" name="product_q" data-search="bill_item_search" placeholder="Type item…" aria-label="Item" autocomplete="off" value="{}"{}{}><input type="hidden" name="product" value="{}">{}</div><span class="num muted">—</span><span class="num muted">—</span><span class="muted">Packet</span><span class="num muted">—</span><input class="inp num" id="bill-item-qty-{n}" name="quantity" inputmode="numeric" value="{}" placeholder="crates" aria-label="New item quantity" data-select><span class="num muted">—</span><span class="row" style="gap:4px"><button type="submit" hidden aria-hidden="true" tabindex="-1"></button><button class="x" type="button" data-drop="self" data-action="bill_row_remove" data-id="{n}" aria-label="Remove blank row">×</button></span></form>"#,
        if row.leaving { " data-leaving" } else { "" },
        esc(&row.item),
        if row.product.is_empty() {
            ""
        } else {
            r#" data-picked="product""#
        },
        if focus { " data-focus" } else { "" },
        esc(&row.product),
        search_popup(&format!("bill-item-list-{n}"), "Item"),
        esc(&row.quantity),
    );
}

/// The SAVED / UNSAVED tag beside "Draft #N", also sent with live replies to replace in place.
pub fn bill_status(saved: bool) -> &'static str {
    if saved {
        r#"<span class="tag" id="bill-status">SAVED</span>"#
    } else {
        r#"<span class="tag" id="bill-status">UNSAVED</span>"#
    }
}

fn header(html: &mut String, view: &BillView<'_>) {
    let id = view.draft.id().value();
    let date = view
        .draft
        .bill_date()
        .map_or_else(String::new, |date| date.to_string());
    let (selected, name) = match view.draft.customer() {
        DraftCustomer::Selected { id, name } => (id.value(), name.as_str()),
        DraftCustomer::Typed(name) if alm_core::confirmation::is_walk_in(view.draft.customer()) => {
            (WALK_IN_CHOICE, name.as_str())
        }
        DraftCustomer::Typed(name) => ("", name.as_str()),
        DraftCustomer::Unassigned => ("", ""),
    };
    let _ = write!(
        html,
        r#"<div class="card"><form id="bill-header" class="f3" data-action="bill_header" data-payload="header" data-live="bill_header_live" data-target="bill-body" data-flush><div class="autobox"><label for="bill-customer">Customer / Party</label><input id="bill-customer" class="inp" role="combobox" aria-autocomplete="list" aria-expanded="false" aria-controls="bill-customer-list" name="customer_q" data-search="bill_customer_search" placeholder="Search customer…" autocomplete="off" value="{}"><input type="hidden" name="customer" value="{}">{}{}</div>"#,
        esc(name),
        esc(selected),
        search_popup("bill-customer-list", "Customer"),
        customer_balance_note(view.customer_note.as_ref(), view.draft.customer()),
    );
    // The Owner reviews a bill's payment; a Manager, and a bill of one crate, post it below.
    let posting = if view.role == Role::Owner && !single_crate(view) {
        "Set during Owner review"
    } else {
        "Set below, when the bill is posted"
    };
    let _ = write!(
        html,
        r#"<div><label for="bill-date">Date</label><input id="bill-date" class="inp" type="date" name="date" value="{date}" required></div><div><label>Payment Mode</label><div class="help">{posting}</div></div><div><button class="btn sm" type="submit" name="intent" value="select">Set customer and date</button></div></form><div class="row" style="margin-top:12px;gap:8px"><b>Draft #{id}</b>{}<span class="help">Not posted yet</span></div>"#,
        bill_status(view.saved)
    );
    if !view.saved_ids.is_empty() {
        html.push_str(r#"<div class="row" style="margin-top:8px;gap:6px"><span class="help">Saved drafts:</span>"#);
        for id in view.saved_ids {
            let _ = write!(
                html,
                r#"<button class="btn sm" type="button" data-action="bill_open" data-id="{id}">Open #{}</button>"#,
                id.value()
            );
        }
        html.push_str("</div>");
    }
    html.push_str("</div>");
}

fn customer_balance_note(note: Option<&BillCustomerNote>, customer: &DraftCustomer) -> String {
    match (note, customer) {
        (None, DraftCustomer::Selected { .. }) => String::new(),
        _ => format!(r#"<div class="help">{}</div>"#, customer_note(note)),
    }
}

/// The customer's phone, old balance or advance and namesakes (`showCustBal`, L3506-3515);
/// `None` is a name not on file.
pub(super) fn customer_note(note: Option<&BillCustomerNote>) -> String {
    let Some(note) = note else {
        return "New / cash customer (not in list)".to_owned();
    };
    let phone = if note.mobile.is_empty() {
        String::new()
    } else {
        format!("{} {} · ", icon("phone", 13), esc(&note.mobile))
    };
    // `custBalance`, whole rupees (L3510).
    let balance = match BalanceSide::whole(note.balance) {
        Ok(BalanceSide::Due(due)) => format!(r#"<b class="neg">Old balance: {}</b>"#, money_r(due)),
        Ok(BalanceSide::Advance(adv)) => {
            format!(r#"<span class="pos">Advance: {}</span>"#, money_r(adv))
        }
        Ok(BalanceSide::Settled) | Err(_) => "No old balance".to_owned(),
    };
    let twins = if note.twins > 1 {
        format!(
            r#" · <b class="neg">{} customers have this name — check the mobile</b>"#,
            note.twins
        )
    } else {
        String::new()
    };
    phone + &balance + &twins
}

/// One ordinary row (`lineRow`): item, MRP, Pcs/Pkt, Packet/Piece, the rate (typed, or the
/// unit's default: the sell rate for a Packet, the MRP for a Piece), quantity and amount.
/// `(rate, priced)`: the rate shown and whether the bill could be priced (else no amount).
fn item_row(
    html: &mut String,
    view: &BillView<'_>,
    index: usize,
    line: &NewBillItem,
    (rate, priced): (Option<Money>, bool),
) {
    let amount = if priced {
        format!("<b>₹{}</b>", inr(line.amount))
    } else {
        "—".to_owned()
    };
    let label = match view.catalog {
        Some(catalog) => catalog
            .iter()
            .find(|row| row.id == line.product_id.value())
            .map(|row| row.label.clone()),
        None => view.authority.product_label(line.product_id).cloned(),
    }
    .unwrap_or_default();
    let mrp = label
        .piece_rate()
        .map_or_else(String::new, crate::gst_print::fmt_rupees);
    let piece = line.unit == alm_core::SaleUnit::Piece;
    let option = |value: &str, on: bool| {
        format!(
            r#"<option value="{value}"{}>{value}</option>"#,
            if on { " selected" } else { "" }
        )
    };
    let shown = rate.map_or_else(String::new, Money::to_rupee_text);
    let focus = if view.focus_line == Some(index) {
        " data-focus"
    } else {
        ""
    };
    let _ = write!(
        html,
        r#"<form class="bill-line" data-action="bill_quantity" data-payload="terms" data-line="{index}" data-product="{}" data-live="bill_live" data-target="bill-body"><input type="hidden" name="line" value="{index}"><b>{}</b><input class="inp num" value="{mrp}" readonly tabindex="-1" aria-label="MRP for item {index}" style="color:var(--mut2)"><span class="num muted" style="font-size:12px">{}</span><select class="inp" id="bill-unit-{index}" name="unit" aria-label="Unit for item {index}" style="padding:9px 4px">{}{}</select><input class="inp num" id="bill-rate-{index}" name="rate" inputmode="decimal" value="{shown}" aria-label="Rate for item {index}"{} data-select><input class="inp num" id="bill-qty-{index}" name="qty" inputmode="numeric" value="{}" aria-label="Quantity for item {index}" placeholder="{}" required data-select{focus}><span class="num">{amount}</span><span class="row" style="gap:4px"><button class="btn sm" type="submit">Set</button><button class="x" type="button" data-drop="self" data-action="bill_remove" data-id="{index}" aria-label="Remove item {index}">×</button></span></form>"#,
        line.product_id,
        esc(&line.name),
        pack_label(line.pack.get()),
        option("Packet", !piece),
        option("Piece", piece),
        if line.typed { r#" data-typed="1""# } else { "" },
        line.quantity,
        if piece { "pcs" } else { "crates" },
    );
}

/// "Note (optional)" (L3834-3840), sent with `#bill-header` as the loading charge is.
fn note_box(draft: &ProvisionalDraft) -> String {
    format!(
        r#"<div style="margin-top:12px"><label for="bill-note">Note (optional)</label><input id="bill-note" class="inp" form="bill-header" name="note" placeholder="e.g. delivered by …" value="{}"></div>"#,
        esc(draft.note())
    )
}

fn totals(html: &mut String, draft: &ProvisionalDraft, pricing: &NewBillPricing) {
    let mixed = !pricing.crates.is_empty();
    html.push_str(r#"<div class="card"><div class="row" style="align-items:flex-start;gap:24px"><div style="flex:1"><div class="sectit">Totals</div><div class="help">Saving a draft does not post a sale or record payment."#);
    if mixed {
        html.push_str(" Each crate sells as one line at its rate; stock reduces item by item and loading is charged per packet of its contents.");
    }
    html.push_str("</div>");
    let rate = draft.loading_rate();
    let _ = write!(
        html,
        r#"{}<div style="margin-top:12px;max-width:220px"><label for="bill-loading">Loading/Delivery ₹ per packet</label><input id="bill-loading" class="inp num" form="bill-header" name="loading" inputmode="decimal" value="{}"></div></div><div class="bill-totals">"#,
        note_box(draft),
        if rate.is_zero() {
            "0".to_owned()
        } else {
            rate.to_rupee_text()
        }
    );
    let gst = pricing.gst.as_ref().map(|preview| &preview.totals);
    let loading_row = (!pricing.loading.is_zero()).then_some(("Loading", pricing.loading));
    for (label, amount) in [
        Some(("Items total", pricing.items_total)),
        gst.filter(|_| !mixed).map(|gst| ("Taxable", gst.taxable)),
        gst.filter(|_| !mixed).map(|gst| ("CGST", gst.cgst)),
        gst.filter(|_| !mixed).map(|gst| ("SGST", gst.sgst)),
        loading_row,
        Some(("Bill Amount", pricing.total)),
    ]
    .into_iter()
    .flatten()
    {
        if label == "Bill Amount" {
            html.push_str(r#"<hr class="sep" style="margin:7px 0">"#);
        }
        let _ = write!(
            html,
            r#"<div class="row" style="justify-content:space-between;padding:5px 0;gap:12px"><span class="muted">{label}</span><b>₹{}</b></div>"#,
            inr(amount)
        );
    }
    html.push_str("</div></div></div>");
}

/// The open bill, as the "Unsaved bill" question names it.
pub(crate) struct UnsavedBill<'a> {
    pub number: u64,
    pub customer: &'a str,
    pub items: usize,
    /// It is among the saved drafts: only the changes made since would go.
    pub kept: bool,
}

/// `openNewBill`'s question (L3380-3407), reading "Draft #N" where the HTML has "Estimate #N",
/// before `next`. `None`: on the locked page, which names no bill and cannot show it.
pub(crate) fn unsaved_bill(bill: Option<&UnsavedBill<'_>>, next: &Next) -> String {
    let (press, then) = match next {
        Next::Fresh(_) => ("A new bill".to_owned(), "start new".to_owned()),
        Next::Open(id) => (
            format!("Opening draft #{}", id.value()),
            format!("open #{}", id.value()),
        ),
        Next::SignOut => ("Signing out".to_owned(), "sign out".to_owned()),
        Next::Role { .. } => ("Changing the role".to_owned(), "switch".to_owned()),
        Next::Account(_) => ("Switching the account".to_owned(), "switch".to_owned()),
    };
    let named = bill.map_or_else(
        || "The open bill".to_owned(),
        |bill| {
            format!(
                "Draft #{}{} ({})",
                bill.number,
                if bill.customer.is_empty() {
                    String::new()
                } else {
                    format!(" for {}", bill.customer)
                },
                if bill.items == 1 {
                    "1 item".to_owned()
                } else {
                    format!("{} items", bill.items)
                }
            )
        },
    );
    let (question, discard) = if bill.is_some_and(|bill| !bill.kept) {
        (
            format!("{named} was started but not saved. {press} would throw it away."),
            "Discard it",
        )
    } else {
        (
            format!("{named} has changes that are not saved. {press} would throw them away."),
            "Discard changes",
        )
    };
    let body = format!(
        r#"<p class="help" style="line-height:1.6">{}</p><div class="row" style="justify-content:flex-end;gap:10px"><button class="btn" type="button" data-drop data-action="bill_new_close" data-dismiss>Cancel</button><button class="btn danger" type="button" data-action="bill_new_discard">{discard} &amp; {then}</button>{}</div>"#,
        esc(&question),
        if bill.is_some() {
            r#"<button class="btn primary" type="button" data-action="bill_new_continue">Continue that bill</button>"#
        } else {
            ""
        }
    );
    super::modal("🧾", "Unsaved bill", "bill_new_close", false, &body)
}
