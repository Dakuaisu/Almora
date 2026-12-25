use std::fmt::Write as _;

use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::confirmation::{ConfirmationFixture, DailyPieceMovementRow, PieceMovementError};
use alm_core::{BillDate, Role};

use super::report_movement_state::{MovementMode, ReportsState};
use super::{denied, reports_screen};
use crate::gst_print::esc;
use crate::quantity_display::magnitude_label;

pub struct ReportsView<'a> {
    pub fixture: &'a ConfirmationFixture,
    pub book: &'a ManualCashBook,
    pub role: Role,
    pub today: BillDate,
    pub state: &'a ReportsState,
}

pub fn reports_page(view: &ReportsView<'_>) -> Result<String, String> {
    if view.role != Role::Owner {
        return Ok(denied("Reports"));
    }
    let mut html = String::from(
        r#"<div class="row" role="group" aria-label="Report view" style="margin-bottom:12px">"#,
    );
    for (mode, action, label) in [
        (MovementMode::Overview, "overview", "Overview"),
        (MovementMode::Daily, "daily", "Daily Movement"),
        (MovementMode::Monthly, "monthly", "Monthly Movement"),
        (MovementMode::Register, "register", "Movement Register"),
    ] {
        let active = view.state.mode == mode;
        let class = if active { "pill on" } else { "pill" };
        let _ = write!(
            html,
            r#"<button type="button" class="{class}" aria-pressed="{active}" data-action="reports_movement" data-q="{action}">{label}</button>"#
        );
    }
    html.push_str("</div>");
    if view.state.mode == MovementMode::Overview {
        match reports_screen(view.fixture, view.book, view.role, view.today) {
            Ok(content) => html.push_str(&content),
            Err(error) => {
                let _ = write!(
                    html,
                    r#"<div class="card help" role="alert">{}</div>"#,
                    esc(&error)
                );
            }
        }
        return Ok(html);
    }
    html.push_str(&movement(view)?);
    Ok(html)
}

fn movement(view: &ReportsView<'_>) -> Result<String, String> {
    let selected = view.state.selected(view.today);
    let monthly = view.state.mode == MovementMode::Monthly;
    let register = view.state.mode == MovementMode::Register;
    let (year, month, _) = selected.parts();
    let (kind, value, label) = if monthly {
        ("month", format!("{year:04}-{month:02}"), "Month")
    } else {
        ("date", selected.to_string(), "Date")
    };
    let title = match view.state.mode {
        MovementMode::Daily => "Daily Movement",
        MovementMode::Monthly => "Monthly Movement",
        MovementMode::Register => "Movement Register",
        MovementMode::Overview => return Err("Choose a movement report first.".into()),
    };
    let mut html = format!(
        r#"<div class="card"><div class="sectit">{title}</div><div class="help">Billing stock movements; quantities use each product's current pack size.</div><div class="row" style="margin:12px 0"><button class="btn" type="button" data-action="reports_movement" data-q="prev">← Prev</button><form class="row" data-action="reports_date" data-payload="terms"><label>{label} <input class="inp" type="{kind}" name="date" value="{value}" required></label><button class="btn" type="submit">Show</button></form><button class="btn" type="button" data-action="reports_movement" data-q="next">Next →</button><button class="btn" type="button" data-action="reports_movement" data-q="today">Today</button></div>"#
    );
    let range = view.state.range(view.today)?;
    let mut rows = match view.fixture.open_piece_movement_range(view.role, range) {
        Ok(rows) => rows,
        Err(error) => {
            let message = match error {
                PieceMovementError::AccessDenied => "Only Owner can open Reports.",
                PieceMovementError::InvalidRange => "Pick a valid date range.",
                PieceMovementError::MissingSaleDate => {
                    "Movement is unavailable because a sale has no date."
                }
                PieceMovementError::MissingSaleSnapshot
                | PieceMovementError::MissingReceiptSnapshot
                | PieceMovementError::MissingCountSnapshot
                | PieceMovementError::MissingOpeningPack => {
                    "Movement is unavailable because older records lack exact piece or pack history."
                }
                PieceMovementError::Overflow => "Movement quantities are too large to display.",
            };
            let _ = write!(
                html,
                r#"<div class="help" role="alert">{message}</div></div>"#
            );
            return Ok(html);
        }
    };
    let order = view
        .fixture
        .product_list(view.role, "", None)
        .map_err(crate::refusal)?;
    let positions: std::collections::BTreeMap<_, _> = order
        .rows
        .iter()
        .enumerate()
        .map(|(index, row)| (row.product.value(), index))
        .collect();
    rows.sort_by_key(|row| {
        positions
            .get(&row.product.value())
            .copied()
            .unwrap_or(usize::MAX)
    });
    let period = if monthly {
        alm_core::month_label(year, month).unwrap_or(value)
    } else {
        selected.display()
    };
    let _ = write!(
        html,
        r#"<div class="tbl-wrap" style="max-height:56vh"><table><caption>{title} — {period}</caption><thead><tr><th scope="col">Item</th><th scope="col" class="num">Opening</th><th scope="col" class="num">Received</th><th scope="col" class="num">Dispatched</th>"#
    );
    if !register {
        html.push_str(r#"<th scope="col" class="num">Adjustment</th>"#);
    }
    html.push_str(r#"<th scope="col" class="num">Closing</th></tr></thead><tbody>"#);
    if rows.is_empty() {
        let columns = if register { 5 } else { 6 };
        let _ = write!(
            html,
            r#"<tr><td colspan="{columns}"><div class="empty">No movement in this period</div></td></tr>"#
        );
    }
    for row in &rows {
        render_row(&mut html, row, register);
    }
    let totals = super::report_movement_totals::totals(&rows, register).map_err(crate::refusal)?;
    let _ = write!(
        html,
        r#"<tr><td><b>TOTAL (pkt)</b></td><td class="num">{}</td><td class="num">{}</td><td class="num">{}</td>"#,
        totals[0], totals[1], totals[2]
    );
    if !register {
        let _ = write!(html, r#"<td class="num">{}</td>"#, totals[3]);
    }
    let _ = write!(
        html,
        r#"<td class="num"><b>{}</b></td></tr></tbody></table></div><div class="help">Totals are packet equivalents, summed before rounding.</div></div>"#,
        totals[4]
    );
    Ok(html)
}

fn signed(pieces: i64, pack: std::num::NonZeroU32) -> String {
    let value = magnitude_label(pieces.unsigned_abs(), pack.into());
    if pieces < 0 {
        format!("−{value}")
    } else {
        value
    }
}

fn render_row(html: &mut String, row: &DailyPieceMovementRow<'_>, register: bool) {
    let (received, dispatched) = if register {
        (row.display_received, row.display_dispatched)
    } else {
        (row.received, row.dispatched)
    };
    let received = if received == 0 {
        "—".into()
    } else {
        format!("+{}", signed(received, row.pack))
    };
    let dispatched = if dispatched == 0 {
        "—".into()
    } else {
        format!("−{}", signed(dispatched, row.pack))
    };
    let _ = write!(
        html,
        r#"<tr><td>{}</td><td class="num">{}</td><td class="num pos">{received}</td><td class="num neg">{dispatched}</td>"#,
        esc(row.item.unwrap_or("—")),
        signed(row.opening, row.pack)
    );
    if !register {
        let _ = write!(
            html,
            r#"<td class="num">{}</td>"#,
            signed(row.adjustment, row.pack)
        );
    }
    let _ = write!(
        html,
        r#"<td class="num"><b>{}</b></td></tr>"#,
        signed(row.closing, row.pack)
    );
}
