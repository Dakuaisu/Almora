//! GST Sales list: ALM_Business_Manager.html L5232–5330 (VIEWS.gstsales). Rows, order, numbers and
//! totals come from `gst_bill_list`; the form lives in `gst_sales/form.rs`.
use std::fmt::Write as _;

use alm_core::Role;
use alm_core::confirmation::{ConfirmationFixture, GstBillError, GstBillFields, GstBillId};

use super::{denied, money_r};
use crate::gst_print::esc;

mod form;
pub(crate) use form::gst_parts;
pub use form::{GstTyped, gst_form_number};

/// The list's questions (`confirmDialog`, L5275-5297).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GstQuestion {
    Cancel(GstBillId),
    Delete(GstBillId),
}

pub fn gst_sales_screen(
    fixture: &ConfirmationFixture,
    role: Role,
    form: Option<(&GstBillFields, GstTyped)>,
    question: Option<GstQuestion>,
) -> Result<String, GstBillError> {
    if role != Role::Owner {
        return Ok(denied("GST Sales"));
    }
    if let Some((fields, typed)) = form {
        return form::gst_form(fixture, role, fields, typed);
    }
    let rows = fixture.gst_bill_list(role)?;
    let mut html = String::from(
        r#"<div style="max-width:1050px;margin:0 auto"><div class="help" style="margin-bottom:12px">Manual GST tax invoices for customers who need a GST bill (e.g. combining several estimates). These are SEPARATE from your normal Sales — creating one here never changes stock, dues, or the dashboard. Day-to-day billing stays in New Bill / Sales.</div>"#,
    );
    html += &match question {
        Some(GstQuestion::Cancel(id)) => super::confirm_dialog(
            "Cancel this GST invoice?",
            "It will be marked CANCELLED but kept in the list (the invoice number stays used, for a clean sequence). Stock and dues are not affected.",
            "gst_ask_close",
            &format!(r#"data-action="gst_cancel" data-id="{}""#, id.0),
        ),
        Some(GstQuestion::Delete(id)) => super::confirm_dialog(
            "Delete this GST invoice permanently?",
            "This removes it completely from the list and cannot be undone. Use Cancel instead if you just want to void it but keep the record.",
            "gst_ask_close",
            &format!(r#"data-action="gst_delete" data-id="{}""#, id.0),
        ),
        None => String::new(),
    };
    if rows.is_empty() {
        return Ok(
            html + r#"<div class="card" style="text-align:center;color:var(--mut2);padding:42px">No GST invoices yet — click ＋ New GST Invoice to create one.</div></div>"#
        );
    }
    html += r#"<div class="tbl-wrap" style="max-height:64vh"><table><thead><tr><th>Date</th><th>GST Invoice No</th><th>Customer</th><th class="num">Items</th><th class="num">Total</th><th>Actions</th></tr></thead><tbody>"#;
    for row in rows {
        let id = row.id.0;
        let (style, tag, edit) = if row.cancelled {
            (
                "opacity:.5",
                r#"<span class="tag" style="background:#fde8e8;color:#b91c1c;margin-left:6px;font-size:10px">CANCELLED</span>"#,
                String::new(),
            )
        } else {
            (
                "",
                "",
                format!(
                    r#" <button class="btn sm" data-action="gst_edit" data-id="{id}">Edit</button> <button class="btn sm" data-action="gst_cancel_open" data-id="{id}">Cancel</button>"#
                ),
            )
        };
        let _ = write!(
            html,
            r#"<tr style="{style}"><td>{}</td><td><b>{}</b>{tag}</td><td>{}</td><td class="num">{}</td><td class="num">{}</td><td class="num"><button class="btn sm" data-action="gst_view" data-id="{id}">View</button>{edit} <button class="btn sm danger" data-action="gst_delete_open" data-id="{id}">Delete</button></td></tr>"#,
            row.date.display(),
            esc(&row.number),
            esc(&row.customer),
            row.items,
            money_r(row.total)
        );
    }
    Ok(html + "</tbody></table></div></div>")
}
