//! The lists the Profit and Collected cards open: HTML L3042–3114 (profitBreakdown) and
//! L3151–3250 (collectedBreakdown), over the rows of `ConfirmationFixture`'s own breakdowns.
use std::fmt::Write as _;

use alm_core::confirmation::{
    CollectedNote, ConfirmationFixture, DashboardPeriod, DashboardSource, PaymentMode,
};
use alm_core::projection::time_of_day;
use alm_core::{BillDate, Role};

use super::{empty_row, period_labels};
use crate::gst_print::{esc, indian_digits};
use crate::refusal;
use crate::views::{modal, money_r};

const fn sign(paise: i64) -> &'static str {
    if paise >= 0 { "pos" } else { "neg" }
}

/// Nothing while the profit is not known: the card then opens no list.
pub(super) fn profit(
    fixture: &ConfirmationFixture,
    role: Role,
    today: BillDate,
    period: DashboardPeriod,
) -> Result<String, String> {
    let Some(list) = fixture
        .profit_breakdown(role, today, period)
        .map_err(refusal)?
    else {
        return Ok(String::new());
    };
    let mut html = String::from(
        r#"<div class="help" style="margin-bottom:10px">Est. Profit = (Selling Price − Cost) × Qty. Cost is frozen on the bill at billing time using FIFO — oldest purchase lot sells first (buy 10 @ ₹480, then 10 @ ₹460: the first 10 sold cost ₹480 each, the next ones ₹460). Older bills saved before FIFO use the latest buy price. See 📅 Lots on the Stock tab.</div><div class="tbl-wrap" style="max-height:48vh"><table><thead><tr><th>Item</th><th class="num">Qty</th><th class="num">Revenue</th><th class="num">Cost</th><th class="num">Profit</th></tr></thead><tbody>"#,
    );
    if list.rows.is_empty() {
        html += &empty_row(5, "No sales in view");
    }
    for row in &list.rows {
        let _ = write!(
            html,
            r#"<tr><td>{}{}</td><td class="num">{}</td><td class="num">{}</td><td class="num">{}</td><td class="num {}">{}</td></tr>"#,
            if row.is_crate { "📦 " } else { "" },
            if row.name.is_empty() {
                "—".to_owned()
            } else {
                esc(&row.name)
            },
            indian_digits(row.quantity),
            money_r(row.revenue),
            money_r(row.cost),
            sign(row.profit.minor_units()),
            money_r(row.profit)
        );
    }
    let total = &list.total;
    let _ = write!(
        html,
        r#"</tbody></table></div><div class="row" style="justify-content:flex-end;gap:20px;margin-top:12px;font-weight:800;font-size:15px"><span class="muted">Revenue {}</span><span class="muted">Cost {}</span><span class="{}">Profit {}</span></div>"#,
        money_r(total.revenue),
        money_r(total.cost),
        sign(total.profit.minor_units()),
        money_r(total.profit)
    );
    Ok(modal(
        "📈",
        "Profit Breakdown",
        "dash_detail_close",
        true,
        &html,
    ))
}

/// Everything the Collected card counts; times are on the device's clock.
pub fn collected_list(
    fixture: &ConfirmationFixture,
    role: Role,
    today: BillDate,
    period: DashboardPeriod,
    utc_offset_minutes: i32,
) -> Result<String, String> {
    let rows = fixture
        .collected_breakdown(role, today, period)
        .map_err(refusal)?;
    let card = fixture
        .dashboard(role, today, period)
        .map_err(refusal)?
        .current;
    let mut html = String::from(
        r#"<div class="help" style="margin-bottom:8px">Every rupee collected — money taken on bills plus udhaar payments received. Part-payments on Credit bills count as cash (same rule as the Cash Book).</div><div class="tbl-wrap" style="max-height:52vh"><table><thead><tr><th>When</th><th>Source</th><th>Customer</th><th>Mode</th><th>Note</th><th class="num">Amount</th></tr></thead><tbody>"#,
    );
    if rows.is_empty() {
        html += &empty_row(6, "Nothing collected in this view");
    }
    for row in &rows {
        let time = row.created_ms.map_or_else(String::new, |ms| {
            format!(" {}", time_of_day(ms, utc_offset_minutes))
        });
        let source = match row.source {
            DashboardSource::Bill { draft_id, invoice } => format!(
                r#"<button class="list-link" type="button" data-action="print_open" data-q="estimate" data-id="{draft_id}" data-from="dashboard">Bill #{invoice}</button>"#
            ),
            DashboardSource::Receipt(_) => "Payment received".to_owned(),
        };
        let mode = match row.mode {
            PaymentMode::Cash => "Cash",
            PaymentMode::Online => "Online",
            PaymentMode::Credit => "Credit — part paid",
        };
        let note = match &row.note {
            CollectedNote::FullBill => "full bill".to_owned(),
            CollectedNote::PartOf(total) => format!("of {}", money_r(*total)),
            CollectedNote::Payment(note) if note.is_empty() => "udhaar collection".to_owned(),
            CollectedNote::Payment(note) => esc(note),
        };
        let _ = write!(
            html,
            r#"<tr><td class="muted">{}{time}</td><td>{source}</td><td>{}</td><td>{mode}</td><td class="muted">{note}</td><td class="num" style="font-weight:700">{}</td></tr>"#,
            row.date.display(),
            esc(&row.customer),
            money_r(row.amount)
        );
    }
    let _ = write!(
        html,
        r#"</tbody></table></div><div class="row" style="justify-content:flex-end;gap:18px;margin-top:12px;font-weight:800;font-size:15px"><span class="muted">Cash {}</span><span class="muted">Online {}</span><span class="pos">Total {}</span></div>"#,
        money_r(card.cash),
        money_r(card.online),
        money_r(card.collected)
    );
    Ok(modal(
        "💵",
        &format!("Collected — {}", period_labels(period).0),
        "dash_detail_close",
        true,
        &html,
    ))
}
