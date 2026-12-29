//! Suppliers: ALM_Business_Manager.html L10362–10512 (VIEWS.suppliers, editSupplier). Counts and
//! amounts come from `supplier_book`; the price comparison is `compare.rs`.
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
    if let Some(id) = state.delete
        && let Some(row) = book.iter().find(|row| row.id == id)
    {
        html += &super::confirm_dialog(
            &format!("Delete {}?", row.name),
            "Purchase history stays, and any buy rates recorded under this name stay visible in the price comparison.",
            "supplier_delete_close",
            &format!(r#"data-action="supplier_delete" data-id="{}""#, id.index()),
        );
    } else if let Some(form) = &state.form {
        // What was typed before Delete's question still counts as not saved.
        let dirty = book.iter().any(|row| {
            Some(row.id) == form.id
                && (&row.name, &row.mobile, &row.note) != (&form.name, &form.mobile, &form.note)
        });
        html += &supplier_form(form, dirty);
    }
    Ok(html)
}

/// `editSupplier`: Name *, Mobile and Note / Area; an edit also offers Delete. The HTML's boxes
/// are in no form, so Enter presses nothing: the first submit button is a disabled one.
fn supplier_form(form: &SupplierContact, dirty: bool) -> String {
    let id = form
        .id
        .map_or_else(|| "new".to_owned(), |id| id.index().to_string());
    let delete = if form.id.is_some() {
        r#"<button class="btn danger" style="margin-right:auto" type="submit" name="intent" value="delete" formnovalidate>Delete</button>"#
    } else {
        ""
    };
    let body = format!(
        r#"<form data-action="supplier_save" data-payload="terms"><button type="submit" disabled hidden aria-hidden="true" tabindex="-1"></button><input type="hidden" name="id" value="{id}"><div class="field"><label>Name * <input class="inp" name="name" value="{}" autocomplete="off"></label></div><div class="f2"><div><label>Mobile <input class="inp" name="mobile" inputmode="numeric" value="{}" autocomplete="off"></label></div><div><label>Note / Area <input class="inp" name="note" value="{}" autocomplete="off"></label></div></div><div class="row" style="justify-content:flex-end;gap:10px;margin-top:10px">{delete}<button class="btn" type="button" data-action="supplier_close">Cancel</button><button class="btn primary" data-once type="submit" name="intent" value="save">Save</button></div></form>"#,
        esc(&form.name),
        esc(&form.mobile),
        esc(&form.note),
    );
    let title = if form.id.is_some() {
        "Edit Supplier"
    } else {
        "Add Supplier"
    };
    super::widgets::guarded_modal_dirty(
        "🏭",
        title,
        "supplier_close",
        false,
        &body,
        "supplier",
        dirty,
    )
}
