//! Suppliers: ALM_Business_Manager.html L10362–10512 (VIEWS.suppliers, editSupplier) and L7835–7950
//! (priceCompareModal, shown inline). Counts and amounts come from `supplier_book`; quotes, best
//! supplier and highlighting from `compare_supplier_prices`.
use std::fmt::Write as _;

use alm_core::Role;
use alm_core::confirmation::{
    ConfirmationFixture, PurchaseError, PurchaseSupplierId, SupplierContact,
};

use super::{denied, money_r};
use crate::gst_print::esc;

/// The Suppliers screen's dialogs: Add / Edit Supplier and Delete's question.
#[derive(Clone, Debug, Default)]
pub struct SuppliersState {
    pub form: Option<SupplierContact>,
    pub delete: Option<PurchaseSupplierId>,
}

pub fn suppliers_screen(
    fixture: &ConfirmationFixture,
    role: Role,
    state: &SuppliersState,
) -> Result<String, String> {
    let book = match fixture.supplier_book(role) {
        Ok(book) => book,
        Err(PurchaseError::AccessDenied) => return Ok(denied("Suppliers")),
        Err(error) => return Err(error.to_string()),
    };
    let mut html = String::from(
        r#"<div class="tbl-wrap" style="max-height:62vh"><table><thead><tr><th>Supplier</th><th>Mobile</th><th>Note / Area</th><th class="num">Purchases</th><th class="num">Total Bought</th><th class="num">Actions</th></tr></thead><tbody>"#,
    );
    if book.is_empty() {
        html += r#"<tr><td colspan="6"><div class="empty">🏭<br>No suppliers yet</div></td></tr>"#;
    }
    for row in &book {
        let dash = |text: &str| {
            if text.is_empty() {
                "—".to_owned()
            } else {
                esc(text)
            }
        };
        let whatsapp = if row.mobile.is_empty() {
            String::new()
        } else {
            format!(
                r#"<button class="btn sm wa" type="button" data-action="open_url" data-command="supplier_whatsapp_url" data-id="{}" aria-label="WhatsApp {}">WA</button> "#,
                row.id.index(),
                esc(&row.name)
            )
        };
        let _ = write!(
            html,
            r#"<tr><td><b>{}</b></td><td class="muted">{}</td><td class="muted">{}</td><td class="num">{}</td><td class="num">{}</td><td class="num">{whatsapp}<button class="btn sm" type="button" data-action="supplier_edit" data-id="{}" aria-label="Edit {}">✎</button></td></tr>"#,
            esc(&row.name),
            dash(&row.mobile),
            dash(&row.note),
            row.purchases,
            money_r(row.bought),
            row.id.index(),
            esc(&row.name),
        );
    }
    html += "</tbody></table></div>";
    if let Some(form) = &state.form {
        html += &supplier_form(form);
    } else if let Some(id) = state.delete
        && let Some(row) = book.iter().find(|row| row.id == id)
    {
        html += &super::confirm_dialog(
            &format!("Delete {}?", row.name),
            "Purchase history stays, and any buy rates recorded under this name stay visible in the price comparison.",
            "supplier_close",
            &format!(r#"data-action="supplier_delete" data-id="{}""#, id.index()),
        );
    }
    let comparison = fixture
        .compare_supplier_prices(role, None)
        .map_err(crate::refusal)?;
    html += r#"<div class="card"><div class="sectit">⚖️ Compare supplier prices</div><div class="help">Buy rate per packet from each supplier. Blank or 0 clears a quote; the cheapest is highlighted.</div><div class="tbl-wrap"><table><thead><tr><th>Product</th><th class="num">Our Buy</th>"#;
    for supplier in &comparison.suppliers {
        let _ = write!(html, r#"<th class="num">{}</th>"#, esc(&supplier.name));
    }
    html += r#"<th>Best</th><th></th></tr></thead><tbody>"#;
    for row in &comparison.rows {
        let form = format!("quote-{}", row.product);
        let _ = write!(
            html,
            r#"<tr><td><b>{}</b></td><td class="num">{}</td>"#,
            esc(&row.item),
            money_r(row.our_buy)
        );
        let mut drawn_quotes = String::new();
        for (column, (supplier, price)) in comparison.suppliers.iter().zip(&row.prices).enumerate()
        {
            let drawn = price.map_or_else(String::new, |p| p.to_rupee_text());
            let _ = write!(
                drawn_quotes,
                r#"<input type="hidden" name="was_s{}" value="{}">"#,
                supplier.id.index(),
                esc(&drawn)
            );
            let style = if row.is_highlighted(column) {
                r#" style="color:var(--good);font-weight:700""#
            } else {
                ""
            };
            let _ = write!(
                html,
                r#"<td class="num"><input class="inp num" form="{form}" name="s{}" inputmode="decimal" aria-label="{} quote for {}" value="{}"{style}></td>"#,
                supplier.id.index(),
                esc(&supplier.name),
                esc(&row.item),
                esc(&drawn)
            );
        }
        let best = row.best.and_then(|(id, rate)| {
            let name = &comparison.suppliers.iter().find(|s| s.id == id)?.name;
            Some(format!(
                "<b class=\"pos\">{}</b> @ {}",
                esc(name),
                money_r(rate)
            ))
        });
        let _ = write!(
            html,
            r#"<td>{}</td><td><form id="{form}" data-action="supplier_quotes" data-payload="terms"><input type="hidden" name="product" value="{product}">{drawn_quotes}<button class="btn sm" data-once="{product}" type="submit">Save</button></form></td></tr>"#,
            best.unwrap_or_else(|| "—".into()),
            product = row.product
        );
    }
    Ok(html + "</tbody></table></div></div>")
}

/// `editSupplier`: Name *, Mobile and Note / Area; an edit also offers Delete.
fn supplier_form(form: &SupplierContact) -> String {
    let id = form
        .id
        .map_or_else(|| "new".to_owned(), |id| id.index().to_string());
    let delete = form.id.map_or_else(String::new, |id| {
        format!(
            r#"<button class="btn danger" type="button" style="margin-right:auto" data-action="supplier_delete_open" data-id="{}">Delete</button>"#,
            id.index()
        )
    });
    let body = format!(
        r#"<form data-action="supplier_save" data-payload="terms"><input type="hidden" name="id" value="{id}"><div class="field"><label>Name * <input class="inp" name="name" value="{}" autocomplete="off"></label></div><div class="f2"><div><label>Mobile <input class="inp" name="mobile" inputmode="numeric" value="{}" autocomplete="off"></label></div><div><label>Note / Area <input class="inp" name="note" value="{}" autocomplete="off"></label></div></div><div class="row" style="justify-content:flex-end;gap:10px;margin-top:10px">{delete}<button class="btn" type="button" data-action="supplier_close">Cancel</button><button class="btn primary" data-once type="submit">Save</button></div></form>"#,
        esc(&form.name),
        esc(&form.mobile),
        esc(&form.note),
    );
    let title = if form.id.is_some() {
        "Edit Supplier"
    } else {
        "Add Supplier"
    };
    super::guarded_modal("🏭", title, "supplier_close", false, &body, "supplier")
}
