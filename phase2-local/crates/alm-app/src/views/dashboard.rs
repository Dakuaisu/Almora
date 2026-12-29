//! Dashboard: ALM_Business_Manager.html L2457–2500 (dashRange), L2689–2984 (VIEWS.dashboard),
//! L2574–2579 (AGE_BANDS). Windows and totals come from `ConfirmationFixture::dashboard`, deltas,
//! rates, packets, top lists and chart geometry from `dashboard_insights`, receivables/top debtors
//! from `customer_book`, bands and their bars from `customer_ageing`. Charts are inline SVG (no JS
//! charting).
use std::fmt::Write as _;

use alm_core::confirmation::owner_billing::{BillingDirectory, CustomerFilter};
use alm_core::confirmation::{
    AgeingBucket, ConfirmationFixture, CustomerLedgerKind, DashboardError, DashboardPeriod, Delta,
    OpeningLedgerKind,
};
use alm_core::{BillDate, Role};

use super::{denied, money_r};
use crate::gst_print::esc;
use crate::quantity_display::packet_ratio;
use crate::refusal;

mod breakdown;
mod charts;

pub use breakdown::{collected_list, sales_detail};

fn chip(delta: Delta) -> String {
    let (class, text) = delta.chip();
    let arrow = match class {
        "up" => "▲ ",
        "dn" => "▼ ",
        _ => "",
    };
    format!(r#"<span class="delta {class}">{arrow}{text}</span>"#)
}

/// What is open over the Dashboard: the list a card opens (HTML `profitBreakdown` L3042,
/// `collectedBreakdown` L3151, `udhaarBreakdown` L3252, `udhaarAgeDetail` L2581), or the ledger
/// of the customer with this ID. Sales opens the first two.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DashDetail {
    Profit,
    Collected,
    Receivables,
    Band(AgeingBucket),
    Ledger(String),
}

const BANDS: [(AgeingBucket, &str, &str, &str); 4] = [
    (AgeingBucket::D15, "d15", "0–15 days", "good"),
    (AgeingBucket::D30, "d30", "16–30 days", "brand"),
    (AgeingBucket::D60, "d60", "31–60 days", "warn"),
    (AgeingBucket::Old, "old", "60+ days", "bad"),
];

impl DashDetail {
    /// The list a card names; a ledger opens by its customer (`customer_open`).
    pub fn parse(q: &str) -> Option<Self> {
        match q {
            "profit" => Some(Self::Profit),
            "collected" => Some(Self::Collected),
            "receivables" => Some(Self::Receivables),
            _ => BANDS
                .iter()
                .find(|(_, key, ..)| *key == q)
                .map(|(bucket, ..)| Self::Band(*bucket)),
        }
    }
}

/// `dashRange`'s names for the period and for the one before it.
pub const fn period_labels(period: DashboardPeriod) -> (&'static str, &'static str) {
    match period {
        DashboardPeriod::Today => ("today", "yesterday"),
        DashboardPeriod::Week => ("last 7 days", "previous 7 days"),
        DashboardPeriod::Month => ("this month", "last month"),
    }
}

/// `tableWrap`'s row for a table with nothing in it (L2287).
fn empty_row(columns: u8, text: &str) -> String {
    format!(
        r#"<tr><td colspan="{columns}"><div class="empty"><div class="big">📭</div>{text}</div></td></tr>"#
    )
}

fn whatsapp(id: &str, mobile: &str) -> String {
    if mobile.is_empty() {
        return String::new();
    }
    format!(
        r#"<button class="btn wa sm" type="button" data-action="open_url" data-command="customer_reminder_url" data-id="{}">WA</button>"#,
        esc(id)
    )
}

/// A figure and its words; one that opens a list (`opens`) is a button.
fn stat(label: &str, value: &str, sub: &str, delta: &str, opens: Option<&str>) -> String {
    let private = if value.starts_with('₹') { "priv" } else { "" };
    let (tag, tap) = opens.map_or_else(
        || ("div", String::new()),
        |list| {
            (
                "button",
                format!(r#" tapme" type="button" data-action="dash_detail" data-q="{list}"#),
            )
        },
    );
    format!(
        r#"<{tag} class="stat{tap}"><div class="sl">{label}</div><div class="sv"><span class="{private}">{value}</span>{delta}</div><div class="ss">{}</div></{tag}>"#,
        esc(sub)
    )
}

/// A customer's name that opens the ledger over the Dashboard.
fn ledger_link(id: &str, name: &str) -> String {
    format!(
        r#"<button class="list-link" type="button" data-action="customer_open" data-id="{}" data-from="dashboard">{}</button>"#,
        esc(id),
        esc(name)
    )
}

pub fn dashboard_screen(
    fixture: &ConfirmationFixture,
    directory: &BillingDirectory,
    role: Role,
    today: BillDate,
    period: DashboardPeriod,
    detail: Option<&DashDetail>,
) -> Result<String, String> {
    let dashboard = match fixture.dashboard(role, today, period) {
        Ok(dashboard) => dashboard,
        Err(DashboardError::AccessDenied) => return Ok(denied("Dashboard")),
        Err(error) => return Err(refusal(error)),
    };
    let (label, prior_label) = period_labels(period);
    let cur = &dashboard.current;
    let insights = fixture
        .dashboard_insights(role, today, period)
        .map_err(refusal)?;
    let book = directory
        .customer_book(fixture, role, &CustomerFilter::All)
        .map_err(refusal)?;
    let mut html = String::from(r#"<div id="dash"><div class="seg">"#);
    for (key, value, text) in [
        (DashboardPeriod::Today, "today", "Today"),
        (DashboardPeriod::Week, "week", "7 days"),
        (DashboardPeriod::Month, "month", "This month"),
    ] {
        let on = if key == period { "on" } else { "" };
        let _ = write!(
            html,
            r#"<button class="{on}" type="button" data-action="dash_period" data-period="{value}">{text}</button>"#
        );
    }
    let bills = if cur.bill_count == 1 { "bill" } else { "bills" };
    let _ = write!(
        html,
        r#"</div><div class="hero"><div class="hl">Sales · {label}</div><div class="hv"><span class="priv">{}</span>{}</div><div class="hm">{} {bills} · {} pkt · avg <span class="priv">{}</span> per bill · {prior_label} <span class="priv">{}</span></div><div class="help">{} to {}</div></div><div class="stat3">"#,
        money_r(cur.sales),
        chip(insights.sales_delta),
        cur.bill_count,
        packet_ratio(insights.exact_packets),
        money_r(insights.average),
        money_r(dashboard.prior.sales),
        cur.window.start.display(),
        cur.window.end.display(),
    );
    html += &match &insights.profit {
        Some((profit, delta, margin)) => stat(
            "Profit",
            &money_r(*profit),
            &format!("{margin}% margin · tap for breakdown"),
            &chip(*delta),
            Some("profit"),
        ),
        None => stat(
            "Profit",
            "Unavailable",
            "estimated from FIFO cost",
            "",
            None,
        ),
    };
    html += &stat(
        "Collected",
        &money_r(cur.collected),
        &format!(
            "{}% of what you billed · tap for detail",
            insights.collection_rate
        ),
        &chip(insights.collected_delta),
        Some("collected"),
    );
    html += &stat(
        "Receivables",
        &money_r(book.receivable),
        &format!("{} customers owe · tap for the list", book.debtors),
        "",
        Some("receivables"),
    );
    html += &stat(
        "Packets Sold",
        &format!("{} pkt", packet_ratio(insights.exact_packets)),
        &format!("packets billed · {label}"),
        &chip(insights.packets_delta),
        None,
    );
    let mix = insights.pay_mix.as_ref().map_or_else(
        || r#"<div class="empty" style="height:230px;display:grid;place-items:center">No sales in this period</div>"#.to_owned(),
        |donut| charts::donut(donut, "Payment mix"),
    );
    let _ = write!(
        html,
        r#"</div><div class="split" style="margin-top:16px"><div class="card"><div class="sectit">Sales — last 14 days</div>{}</div><div class="card"><div class="sectit">Payment mix · {label}</div>{mix}<div class="mini"><span>Cash</span><b class="priv">{}</b></div><div class="mini"><span>Online</span><b class="priv">{}</b></div></div></div><div class="split" style="margin-top:16px;grid-template-columns:1fr 1fr"><div class="card"><div class="sectit">Top products · {label}</div>"#,
        charts::line_chart(&insights.trend, "Sales — last 14 days"),
        money_r(cur.cash),
        money_r(cur.online)
    );
    if insights.top_products.is_empty() {
        html += r#"<div class="empty">No sales in this period</div>"#;
    }
    for row in &insights.top_products {
        let _ = write!(
            html,
            r#"<div style="margin-bottom:11px"><div class="row" style="justify-content:space-between;margin-bottom:4px"><span>{}</span><span class="muted">{} pkt · <span class="priv">{}</span></span></div><div class="minibar"><span style="width:{}%"></span></div></div>"#,
            esc(&row.item),
            packet_ratio(row.exact_packets),
            money_r(row.amount),
            row.bar_percent
        );
    }
    html += r#"</div><div class="card"><div class="sectit">Top debtors</div>"#;
    let top = book.top_debtors(6);
    if top.is_empty() {
        html += r#"<div class="empty">No pending dues 🎉</div>"#;
    }
    for row in top {
        let _ = write!(
            html,
            r#"<div class="mini">{}<span class="row" style="gap:8px"><b class="neg priv">{}</b>{}</span></div>"#,
            ledger_link(&row.customer.id, &row.customer.name),
            money_r(row.balance),
            whatsapp(&row.customer.id, &row.customer.mobile)
        );
    }
    html += r#"</div></div><div class="split" style="margin-top:16px;grid-template-columns:1fr 1fr"><div class="card"><div class="sectit">How old is the udhaar</div>"#;
    let ageing = fixture.customer_ageing(role, today).map_err(refusal)?;
    if ageing.rows.is_empty() {
        html += r#"<div class="empty">Nothing outstanding 🎉</div>"#;
    } else {
        let values = [ageing.d15, ageing.d30, ageing.d60, ageing.old];
        for ((_, key, band, color), value) in BANDS.iter().zip(values) {
            let share = ageing.share(value);
            let row = format!(
                r#"<span class="al">{band}</span><span class="ab"><span style="width:{}.{:02}%;background:var(--{color})"></span></span><span class="av priv">{}</span>"#,
                share / 100,
                share % 100,
                money_r(value)
            );
            // An empty band has nothing to open (`val > 0.5`).
            html += &if value.minor_units() > 50 {
                format!(
                    r#"<button class="agerow tapme" type="button" title="See who owes this — {band}" data-action="dash_detail" data-q="{key}">{row}</button>"#
                )
            } else {
                format!(r#"<div class="agerow">{row}</div>"#)
            };
        }
        html += r#"<div class="help" style="margin-top:12px">Tap a band to see exactly who owes it, from which bill and when. Payments clear the oldest bill first, so anything sitting in 60+ days has genuinely been outstanding that long.</div>"#;
    }
    let _ = write!(
        html,
        r#"</div><div class="card"><div class="sectit">Top customers · {label}</div>"#
    );
    if insights.top_customers.is_empty() {
        html += r#"<div class="empty">No sales in this period</div>"#;
    }
    for (name, total) in &insights.top_customers {
        let link = book
            .rows
            .iter()
            .find(|row| row.customer.name == name.as_str());
        let name_html = link.map_or_else(
            || format!("<span>{}</span>", esc(name)),
            |row| ledger_link(&row.customer.id, name),
        );
        let _ = write!(
            html,
            r#"<div class="mini">{name_html}<b class="priv">{}</b></div>"#,
            money_r(*total)
        );
    }
    html += "</div></div></div>";
    html += &match detail {
        Some(DashDetail::Profit) => breakdown::profit(fixture, role, today, period)?,
        Some(DashDetail::Receivables) => receivables(fixture, &book)?,
        Some(DashDetail::Band(bucket)) => band(fixture, directory, &ageing, *bucket)?,
        // The caller draws these: they need the device's clock and the customer's contact.
        Some(DashDetail::Collected | DashDetail::Ledger(_)) | None => String::new(),
    };
    Ok(html)
}

fn last_payment(fixture: &ConfirmationFixture, id: &str) -> Result<Option<BillDate>, String> {
    let ledger = fixture
        .customer_ledger_with_opening(Role::Owner, &alm_core::DraftCustomerId::new(id.into()))
        .map_err(refusal)?;
    Ok(ledger
        .entries
        .iter()
        .filter(|e| {
            matches!(
                e.kind,
                OpeningLedgerKind::Transaction(CustomerLedgerKind::Receipt { .. })
            )
        })
        .filter_map(|e| e.date)
        .max_by_key(BillDate::to_string))
}

/// `udhaarBreakdown`: everyone with a running balance, largest first.
fn receivables(
    fixture: &ConfirmationFixture,
    book: &alm_core::confirmation::owner_billing::CustomerBook,
) -> Result<String, String> {
    let rows = book.running();
    let mut html = String::from(
        r#"<div class="help" style="margin-bottom:8px">Everyone with a running balance — tap a name for the full ledger, WA to send a reminder.</div><div class="tbl-wrap" style="max-height:56vh"><table><thead><tr><th>Customer</th><th>Mobile</th><th>Last payment</th><th class="num">Balance</th><th class="num">Actions</th></tr></thead><tbody>"#,
    );
    if rows.is_empty() {
        html += &empty_row(5, "No pending udhaar 🎉");
    }
    let (mut owe, mut receivable, mut advances) = (0, 0_i64, 0_i64);
    for row in &rows {
        // Whole rupees, as `custBalanceMap` (L1125): ₹0.30 due is no udhaar.
        let paise = row.balance.rounded_rupees().saturating_mul(100);
        let balance = if paise > 0 {
            owe += 1;
            receivable += paise;
            format!(
                r#"<span class="neg">{}</span>"#,
                money_r(alm_core::Money::from_minor_units(paise))
            )
        } else {
            advances -= paise;
            format!(
                r#"<span class="pos">{} adv</span>"#,
                money_r(alm_core::Money::from_minor_units(-paise))
            )
        };
        let paid = last_payment(fixture, &row.customer.id)?
            .map_or_else(|| "never".to_owned(), BillDate::display);
        let _ = write!(
            html,
            r#"<tr><td><button class="list-link" type="button" data-action="customer_open" data-id="{}">{}</button></td><td class="muted">{}</td><td class="muted">{paid}</td><td class="num" style="font-weight:800">{balance}</td><td class="num">{}</td></tr>"#,
            esc(&row.customer.id),
            esc(&row.customer.name),
            esc(&row.customer.mobile),
            if paise > 0 {
                whatsapp(&row.customer.id, &row.customer.mobile)
            } else {
                String::new()
            }
        );
    }
    let _ = write!(
        html,
        r#"</tbody></table></div><div class="row" style="justify-content:flex-end;gap:18px;margin-top:12px;font-weight:800;font-size:15px"><span class="muted">{owe} customers owe</span>{}<span class="neg">Total udhaar {}</span></div>"#,
        if advances > 0 {
            format!(
                r#"<span class="pos">Advances {}</span>"#,
                money_r(alm_core::Money::from_minor_units(advances))
            )
        } else {
            String::new()
        },
        money_r(alm_core::Money::from_minor_units(receivable))
    );
    Ok(super::modal(
        "⏳",
        "Udhaar — full list",
        "dash_detail_close",
        true,
        &html,
    ))
}

/// `udhaarAgeDetail`: the open amounts of one age band, oldest first.
fn band(
    fixture: &ConfirmationFixture,
    directory: &BillingDirectory,
    ageing: &alm_core::confirmation::AgeingReport,
    bucket: AgeingBucket,
) -> Result<String, String> {
    let label = BANDS
        .iter()
        .find(|(b, ..)| *b == bucket)
        .map_or("", |(_, _, label, _)| *label);
    let mut rows: Vec<_> = ageing.rows.iter().filter(|r| r.bucket == bucket).collect();
    rows.sort_by_key(|r| {
        (
            std::cmp::Reverse(r.age),
            std::cmp::Reverse(r.due.minor_units()),
        )
    });
    let mut html = format!(
        r#"<div class="help" style="margin-bottom:9px">Every unpaid amount that has been outstanding {}. Payments always clear the oldest bill first, so these are what is genuinely still open. Tap a name for the ledger, a bill number to reprint it, or WA to send a reminder.</div><div class="tbl-wrap" style="max-height:54vh"><table><thead><tr><th>Customer</th><th>Mobile</th><th>From</th><th>Dated</th><th class="num">Age</th><th class="num">Amount</th><th class="num">Remind</th></tr></thead><tbody>"#,
        label.to_lowercase()
    );
    if rows.is_empty() {
        html += &empty_row(7, "Nothing in this band");
    }
    let mut total = 0_i64;
    for row in &rows {
        total += row.due.minor_units();
        let customer = directory
            .customer(fixture, row.customer_id.value())
            .map_err(refusal)?;
        let from = match (row.draft_id, row.invoice) {
            (Some(draft), invoice) => format!(
                r#"<button class="list-link" type="button" data-action="print_open" data-q="estimate" data-id="{draft}" data-from="dashboard">#{}</button>"#,
                invoice.map_or_else(String::new, |n| n.to_string())
            ),
            (None, _) => r#"<span class="muted">Opening balance</span>"#.to_owned(),
        };
        let _ = write!(
            html,
            r#"<tr><td><button class="list-link" type="button" data-action="customer_open" data-id="{}">{}</button></td><td class="muted">{}</td><td>{from}</td><td class="muted">{}</td><td class="num muted">{}</td><td class="num" style="font-weight:700">{}</td><td class="num">{}</td></tr>"#,
            esc(&customer.id),
            esc(&customer.name),
            if customer.mobile.is_empty() {
                "—".to_owned()
            } else {
                esc(&customer.mobile)
            },
            row.date
                .map_or_else(|| "before this app".to_owned(), BillDate::display),
            if row.date.is_some() {
                format!("{} days", row.age)
            } else {
                String::new()
            },
            money_r(row.due),
            whatsapp(&customer.id, &customer.mobile)
        );
    }
    let _ = write!(
        html,
        r#"</tbody></table></div><div class="row" style="justify-content:flex-end;gap:18px;margin-top:12px;font-weight:800;font-size:15px"><span class="muted">{} {}</span><span class="neg">Total {}</span></div>"#,
        rows.len(),
        if rows.len() == 1 { "item" } else { "items" },
        money_r(alm_core::Money::from_minor_units(total))
    );
    Ok(super::modal(
        "⏳",
        &format!("Udhaar — {label}"),
        "dash_detail_close",
        true,
        &html,
    ))
}
