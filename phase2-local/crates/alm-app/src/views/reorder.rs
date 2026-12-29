//! Reorder Planner: ALM_Business_Manager.html L8308–8429 (VIEWS.reorder, suggestQty,
//! copyReorder). Rows, suggested quantities, best supplier and estimated cost come from
//! `ConfirmationFixture::open_reorder_planner`; the Copy List text (clipboard) from `copy_reorder_list`.
use std::fmt::Write as _;

use alm_core::Role;
use alm_core::confirmation::{ConfirmationFixture, ReorderError, ReorderStatus};

use super::denied;
use crate::gst_print::{esc, fmt_rupees, indian_digits};
use crate::quantity_display::stock_label;

pub fn reorder_screen(fixture: &ConfirmationFixture, role: Role) -> Result<String, ReorderError> {
    let rows = match fixture.open_reorder_planner(role) {
        Ok(rows) => rows,
        Err(ReorderError::AccessDenied) => return Ok(denied("Reorder")),
        Err(error) => return Err(error),
    };
    let mut html = String::new();
    if rows.is_empty() {
        return Ok(
            html + r#"<div class="card"><div class="empty"><div class="big">✅</div><div>Everything is well stocked! No reorders needed right now.</div></div></div>"#
        );
    }
    // DEC-034: a Manager's list holds quantities only, no supplier or cost.
    let owner = role == Role::Owner;
    let _ = write!(
        html,
        r#"<div class="card" style="margin-bottom:14px;border-left:3px solid var(--warn)"><b>⚠️ {} item(s) at or below reorder level.</b><div class="help" style="margin-top:4px">Suggested quantity brings you back to ~3× reorder level.{}</div></div>"#,
        rows.len(),
        if owner {
            " 'Best Supplier' is the cheapest buy rate from your comparison sheet."
        } else {
            ""
        }
    );
    html += if owner {
        r#"<div class="tbl-wrap" style="max-height:62vh"><table><thead><tr><th>Item</th><th class="num">On Hand</th><th class="num">Reorder</th><th class="num">Suggested Qty</th><th>Best Supplier</th><th class="num">Est. Cost</th><th>Status</th></tr></thead><tbody>"#
    } else {
        r#"<div class="tbl-wrap" style="max-height:62vh"><table><thead><tr><th>Item</th><th class="num">On Hand</th><th class="num">Reorder</th><th class="num">Suggested Qty</th><th>Status</th></tr></thead><tbody>"#
    };
    for row in rows {
        let (out, tag) = match row.status {
            ReorderStatus::Out => (" neg", r#"<span class="tag out">OUT</span>"#),
            ReorderStatus::Low => ("", r#"<span class="tag low">LOW</span>"#),
        };
        let priced = if owner {
            let supplier = match &row.best_supplier {
                Some(name) => format!(
                    r#"<span><b class="pos">{}</b> @ ₹{}</span>"#,
                    esc(name),
                    fmt_rupees(row.unit_rate)
                ),
                None => format!(
                    r#"<span class="muted">buy ₹{}</span>"#,
                    fmt_rupees(row.unit_rate)
                ),
            };
            format!(
                r#"<td>{supplier}</td><td class="num">{}</td>"#,
                row.estimated_cost_display()
            )
        } else {
            String::new()
        };
        let _ = write!(
            html,
            r#"<tr><td><b>{}</b><div class="muted" style="font-size:11px">{}</div></td><td class="num{out}">{}</td><td class="num">{}</td><td class="num" style="font-weight:700;color:var(--accent)">{} pkt</td>{priced}<td>{tag}</td></tr>"#,
            esc(&row.item),
            esc(&row.brand),
            stock_label(row.stock.pieces, row.stock.pack.into()),
            indian_digits(u64::from(row.reorder_level)),
            indian_digits(row.suggested_quantity.get()),
        );
    }
    Ok(html + "</tbody></table></div>")
}
