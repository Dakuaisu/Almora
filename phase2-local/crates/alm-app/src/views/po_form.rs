//! "New Purchase Order" / "Edit Purchase Order" (HTML `poForm` L6521-6776).
use std::fmt::Write as _;

use crate::gst_print::{esc, indian_digits};
use crate::po_form::{Pasted, PoForm};

use super::widgets::search_popup;

/// The Item, Buy Rate, Order (cases) and × columns; × is as wide as a touch target.
const GRID: &str =
    "display:grid;grid-template-columns:minmax(0,2.4fr) minmax(0,1fr) minmax(0,1.1fr) 48px;gap:7px";

pub fn po_form(form: &PoForm) -> String {
    let (title, number) = match form.order.and_then(|(id, _)| id.number()) {
        Some(number) => (
            "Edit Purchase Order",
            format!("PO No: <b>PO-{number:03}</b>"),
        ),
        None => (
            "New Purchase Order",
            "The PO No is given when it is saved.".to_owned(),
        ),
    };
    // The HTML's boxes are in no form, so Enter presses nothing: the first submit button is a
    // disabled one.
    let mut html = format!(
        r#"<form data-action="po_form" data-payload="terms"><button type="submit" disabled hidden aria-hidden="true" tabindex="-1"></button><div class="help" style="margin-bottom:8px">This is an <b>order</b> — stock does NOT change now; you receive the goods later. {number}</div><div class="f2"><div class="autobox"><label for="po-supplier">Supplier *</label><input id="po-supplier" class="inp" role="combobox" aria-autocomplete="list" aria-expanded="false" aria-controls="po-supplier-list" name="supplier" data-search="po_supplier_search" placeholder="Supplier…" autocomplete="off" value="{}">{}</div><div><label for="po-date">Date</label><input id="po-date" class="inp" type="date" name="date" value="{}"></div></div><button class="btn sm" type="submit" name="intent" value="paste_box" aria-expanded="{}" style="margin:8px 0">📋 Paste from Excel / Sheet</button>"#,
        esc(&form.supplier),
        search_popup("po-supplier-list", "Supplier"),
        esc(&form.date),
        form.paste_open,
    );
    if form.paste_open {
        let _ = write!(
            html,
            r#"<div style="margin:2px 0 10px;background:var(--bg2);border:1px solid var(--line);border-radius:8px;padding:10px"><textarea class="inp" name="paste" rows="5" aria-label="Rows from Excel or Sheet" placeholder="Copy the purchase rows from the Excel / Google Sheet (header row optional) and paste here — Date, Party, Item, …, Rate, Packet, Total">{}</textarea><div class="row" style="margin-top:6px"><button class="btn sm primary" type="submit" name="intent" value="paste">→ Parse &amp; Fill</button></div>{}</div>"#,
            esc(&form.paste),
            form.pasted.as_ref().map_or_else(String::new, pasted),
        );
    }
    let _ = write!(
        html,
        r#"<div style="{GRID};margin-top:6px;font-size:11px;color:var(--mut2);font-weight:700;text-transform:uppercase;padding-bottom:5px"><div>Item</div><div class="num">Buy Rate</div><div class="num">Order (cases)</div><div></div></div>"#
    );
    for (i, row) in form.rows.iter().enumerate() {
        let (n, list) = (i + 1, format!("po-item-list-{i}"));
        let product = row.product.map_or_else(String::new, |id| id.to_string());
        let _ = write!(
            html,
            r#"<div style="{GRID};margin-bottom:6px;align-items:center"><div class="autobox"><input id="po-item-{i}" class="inp" role="combobox" aria-autocomplete="list" aria-expanded="false" aria-controls="{list}" name="item_{i}" data-search="po_item_search" placeholder="Item…" autocomplete="off" aria-label="Item {n}" value="{}"><input type="hidden" name="product_{i}" value="{product}">{}</div><input id="po-rate-{i}" class="inp num" name="rate_{i}" inputmode="decimal" aria-label="Buy Rate, item {n}" value="{}"><input id="po-ordered-{i}" class="inp num" name="ordered_{i}" inputmode="numeric" placeholder="cases" aria-label="Order (cases), item {n}" value="{}"><button class="x" type="submit" name="intent" value="remove:{i}" aria-label="Remove item {n}">×</button></div>"#,
            esc(&row.item),
            search_popup(&list, &format!("Item {n}")),
            esc(&row.rate),
            esc(&row.ordered),
        );
    }
    let _ = write!(
        html,
        r#"<button class="btn sm" type="submit" name="intent" value="add" style="margin-top:8px">＋ Add Item</button><div class="field" style="margin-top:12px"><label>Note <input class="inp" name="note" value="{}"></label></div><div class="row" style="justify-content:flex-end;margin-top:12px"><button class="btn primary" data-once type="submit" name="intent" value="save"><span class="bi">{}</span>Save Purchase Order</button></div></form>"#,
        esc(&form.note),
        super::icons::icon("save", 15),
    );
    super::guarded_modal("📦", title, "po_form_close", true, &html, "po_form")
}

/// `impStatus` (L6589-6619), with the toast's advice.
fn pasted(pasted: &Pasted) -> String {
    const NEG: &str = r#"<b class="neg">"#;
    let list = |items: &[String]| {
        let items: Vec<_> = items.iter().map(|item| esc(item)).collect();
        items.join(", ")
    };
    let said = match pasted {
        Pasted::Nothing => format!(
            "{NEG}Nothing usable found</b> — select the rows in the sheet, copy, and paste them here unchanged."
        ),
        Pasted::Filled {
            items,
            date,
            party,
            warnings,
        } => {
            let mut said = format!("Filled <b>{items}</b> item(s)");
            if let Some(date) = date {
                let _ = write!(said, " · {}", date.display());
            }
            match party {
                Some(name) => {
                    let _ = write!(said, " · <b>{}</b>", esc(name));
                }
                None => {
                    let _ = write!(said, " · {NEG}no party found</b>");
                }
            }
            if !warnings.unmatched.is_empty() {
                let _ = write!(
                    said,
                    "<br>{NEG}⚠ Not in your product list:</b> {} — pick the right name from suggestions before saving",
                    list(&warnings.unmatched)
                );
            }
            if !warnings.total_mismatches.is_empty() {
                let _ = write!(
                    said,
                    "<br>{NEG}⚠ Rate × Packet ≠ Total:</b> {} — check those lines",
                    list(&warnings.total_mismatches)
                );
            }
            if let Some(mixed) = warnings.mixed_party_warning_text() {
                let _ = write!(said, "<br>{}", esc(&mixed));
            }
            if warnings.skipped_rows > 0 {
                let skipped = u64::try_from(warnings.skipped_rows).unwrap_or(u64::MAX);
                let _ = write!(
                    said,
                    "<br>{} row(s) skipped (no item/qty)",
                    indian_digits(skipped)
                );
            }
            said + "<br>Filled from paste — cross-check, then save"
        }
    };
    format!(r#"<div class="help" role="status" style="margin-top:6px">{said}</div>"#)
}
