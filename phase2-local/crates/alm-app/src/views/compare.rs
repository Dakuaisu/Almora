//! Supplier Price Comparison: ALM_Business_Manager.html L7835–7920 (priceCompareModal). Rates, the
//! best supplier and the cheapest cells come from `compare_supplier_prices`. Each cell is a form
//! of its own, sent when it is left (`data-leave`).
use std::fmt::Write as _;

use alm_core::ProductId;
use alm_core::confirmation::{PurchaseSupplierId, SupplierPriceComparison, SupplierPriceRow};

use super::{modal, money_r, plain_rupees};
use crate::gst_print::{esc, fmt_rupees};

const EMPTY: &str = "No supplier price data — add prices via a product's edit screen";

/// The ID of the box that holds a product's rate at a supplier.
pub fn price_box(product: ProductId, supplier: PurchaseSupplierId) -> String {
    format!("price-{product}-{}", supplier.index())
}

pub fn compare_dialog(held: &SupplierPriceComparison, one: bool) -> String {
    let mut html = format!(
        r#"<div class="row" style="justify-content:space-between;margin-bottom:10px"><p class="help" style="margin:0">Edit any supplier's buy rate — saved automatically. Green = cheapest.</p>{NEW_SUPPLIER}</div>{}<div class="tbl-wrap" style="max-height:62vh"><table><thead><tr><th>Product</th><th class="num">Our Buy</th>"#,
        said_line("")
    );
    for supplier in &held.suppliers {
        let _ = write!(html, r#"<th class="num">{}</th>"#, esc(&supplier.name));
    }
    html += r#"<th class="num">Best</th></tr></thead><tbody>"#;
    if held.rows.is_empty() {
        let _ = write!(
            html,
            r#"<tr><td colspan="{}"><div class="empty">{EMPTY}</div></td></tr>"#,
            held.suppliers.len() + 3
        );
    }
    for row in &held.rows {
        let our_buy = if row.our_buy.is_zero() {
            "—".to_owned()
        } else {
            money_r(row.our_buy)
        };
        let _ = write!(
            html,
            r#"<tr><td><b>{}</b></td><td class="num muted">{our_buy}</td>"#,
            esc(&row.item)
        );
        for column in 0..held.suppliers.len() {
            let _ = write!(html, r#"<td class="num">{}</td>"#, cell(held, row, column));
        }
        let _ = write!(html, r#"<td class="num">{}</td></tr>"#, best(held, row));
    }
    html += "</tbody></table></div>";
    let title = match held.rows.first().filter(|_| one) {
        Some(row) => format!("Supplier Prices — {}", row.item),
        None => "Supplier Price Comparison".to_owned(),
    };
    modal("⚖️", &title, "compare_close", true, &html)
}

/// "＋ Supplier" of this dialog and of the product form.
pub const NEW_SUPPLIER: &str =
    r#"<button class="btn sm" type="button" data-action="price_supplier_ask">＋ Supplier</button>"#;

/// What the HTML asks with `prompt("New supplier name:")`.
pub fn supplier_name_dialog() -> String {
    modal(
        "🏭",
        "New supplier",
        "price_supplier_close",
        false,
        r#"<form data-action="price_supplier_add" data-payload="terms"><div class="field"><label>New supplier name: <input class="inp" id="price-supplier" name="name" data-focus autocomplete="off"></label></div><div class="row" style="justify-content:flex-end;gap:10px;margin-top:10px"><button class="btn" type="button" data-drop data-action="price_supplier_close">Cancel</button><button class="btn primary" data-once type="submit">＋ Supplier</button></div></form>"#,
    )
}

/// The answer to a cell that was left: the cells and the best supplier of its row, and what was
/// saved, each in the place of the one shown.
pub fn compare_row(held: &SupplierPriceComparison, said: &str) -> Option<String> {
    let row = held.rows.first()?;
    let mut html = said_line(said);
    for column in 0..held.suppliers.len() {
        html += &cell(held, row, column);
    }
    Some(html + &best(held, row))
}

fn said_line(said: &str) -> String {
    format!(
        r#"<div id="compare-said" class="help pos" role="status" style="margin-bottom:8px">{}</div>"#,
        esc(said)
    )
}

fn cell(held: &SupplierPriceComparison, row: &SupplierPriceRow, column: usize) -> String {
    let supplier = &held.suppliers[column];
    let id = price_box(row.product, supplier.id);
    let rate = row.prices[column].map_or_else(String::new, plain_rupees);
    let cheapest = if row.is_highlighted(column) {
        ";color:var(--good);font-weight:800"
    } else {
        ""
    };
    format!(
        r#"<form id="{id}-form" data-live="supplier_quotes" data-payload="terms" data-target="compare-said" data-leave data-flush><input type="hidden" name="product" value="{}"><input type="hidden" name="was_s{index}" value="{rate}"><input class="inp num" id="{id}" name="s{index}" inputmode="decimal" style="width:72px;padding:5px 6px{cheapest}" value="{rate}" placeholder="·" aria-label="{}, {}" autocomplete="off"></form>"#,
        row.product,
        esc(&row.item),
        esc(&supplier.name),
        index = supplier.id.index(),
    )
}

fn best(held: &SupplierPriceComparison, row: &SupplierPriceRow) -> String {
    let best = row.best.and_then(|(id, rate)| {
        let supplier = held.suppliers.iter().find(|supplier| supplier.id == id)?;
        Some(format!(
            r#"<span class="tag ok">{} ₹{}</span>"#,
            esc(&supplier.name),
            fmt_rupees(rate)
        ))
    });
    format!(
        r#"<span id="price-{}-best">{}</span>"#,
        row.product,
        best.unwrap_or_else(|| "—".to_owned())
    )
}
