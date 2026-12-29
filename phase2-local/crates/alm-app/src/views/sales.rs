//! Sales history: ALM_Business_Manager.html L5975–6239; table and KPI helpers L2270–2300, L2986–3001.
use std::collections::BTreeSet;
use std::fmt::Write as _;

use alm_core::confirmation::owner_billing::BalanceSide;
use alm_core::confirmation::{ConfirmationError, ConfirmationFixture, PacketRatio, SalesPeriod};
use alm_core::projection::{ProjectedSale, ProjectionSnapshot, SalesView};
use alm_core::{BillDate, DraftCustomer, Role};

use super::widgets::{kpi_tap, live_search};
use super::{denied, kpi, money_r};
use crate::gst_print::esc;
use crate::quantity_display::{indian_digits, packet_ratio};

#[cfg(test)]
#[path = "dec035_report_tests.rs"]
mod dec035_report_tests;
#[cfg(test)]
#[path = "sales_test.rs"]
mod tests;

#[derive(serde::Deserialize)]
pub struct SalesFilter {
    q: String,
    from: String,
    to: String,
    #[serde(default)]
    period: String,
}

impl SalesFilter {
    pub fn checked(self) -> Result<Filter, alm_core::InvalidBillDate> {
        let date = |text: &str| {
            if text.is_empty() {
                Ok(None)
            } else {
                text.parse().map(Some)
            }
        };
        let period = match self.period.as_str() {
            "Today" => SalesPeriod::Today,
            "This Month" => SalesPeriod::ThisMonth,
            "All" => SalesPeriod::All,
            _ => SalesPeriod::Custom((date(&self.from)?, date(&self.to)?)),
        };
        Ok(Filter {
            period,
            q: if self.period.is_empty() {
                self.q
            } else {
                String::new()
            },
        })
    }
}

pub struct Filter {
    pub(super) period: SalesPeriod,
    pub(crate) q: String,
}

impl Default for Filter {
    fn default() -> Self {
        Self {
            period: SalesPeriod::All,
            q: String::new(),
        }
    }
}

impl Filter {
    /// The dates in the From and To boxes.
    pub(super) const fn dates(&self, today: BillDate) -> (Option<BillDate>, Option<BillDate>) {
        match self.period {
            SalesPeriod::All => (None, None),
            SalesPeriod::Today => (Some(today), Some(today)),
            SalesPeriod::ThisMonth => (Some(today.first_of_month()), None),
            SalesPeriod::Custom(dates) => dates,
        }
    }

    /// Names the list shown: another one starts at its top.
    fn key(&self, today: BillDate) -> String {
        let (from, to) = self.dates(today);
        format!("{} {} {}", shown(from), shown(to), self.q)
    }
}

fn shown(date: Option<BillDate>) -> String {
    date.map_or_else(String::new, |date| date.to_string())
}

#[cfg(test)]
pub fn sales_screen(
    projected: &ProjectionSnapshot,
    role: Role,
    filter: &Filter,
    today: BillDate,
) -> Result<String, ConfirmationError> {
    screen(projected, None, role, filter, today)
}

pub fn sales_screen_with_inventory(
    projected: &ProjectionSnapshot,
    fixture: &ConfirmationFixture,
    role: Role,
    filter: &Filter,
    today: BillDate,
) -> Result<String, ConfirmationError> {
    screen(projected, Some(fixture), role, filter, today)
}

/// The cards and the list, drawn again alone as the search is typed or a date is changed.
pub fn sales_list(
    projected: &ProjectionSnapshot,
    fixture: &ConfirmationFixture,
    role: Role,
    filter: &Filter,
    today: BillDate,
) -> Result<String, ConfirmationError> {
    let history = projected.sales_view(role, today, filter.period, &filter.q)?;
    list(projected, Some(fixture), role, history, &filter.key(today))
}

fn screen(
    projected: &ProjectionSnapshot,
    fixture: Option<&ConfirmationFixture>,
    role: Role,
    filter: &Filter,
    today: BillDate,
) -> Result<String, ConfirmationError> {
    let history = match projected.sales_view(role, today, filter.period, &filter.q) {
        Ok(history) => history,
        Err(ConfirmationError::AccessDenied) => return Ok(denied("Sales")),
        Err(error) => return Err(error),
    };
    Ok(filters(filter, today) + &list(projected, fixture, role, history, &filter.key(today))?)
}

fn list(
    projected: &ProjectionSnapshot,
    fixture: Option<&ConfirmationFixture>,
    role: Role,
    history: SalesView<'_>,
    key: &str,
) -> Result<String, ConfirmationError> {
    let mut html = cards(&history, fixture, role)?;
    let _ = write!(
        html,
        r#"<div id="sales-list"><div class="tbl-wrap" style="max-height:58vh" data-list="{}"><table><thead><tr><th>Date</th><th>Bill</th><th>Customer</th><th>Details</th><th>Mode</th><th class="num">Amount</th><th class="num">Balance</th><th class="num">Actions</th></tr></thead><tbody>"#,
        esc(key)
    );
    if history.rows.is_empty() {
        html += r#"<tr><td colspan="8"><div class="empty">No sales in this range</div></td></tr>"#;
    }
    let on_file: BTreeSet<&str> = projected.customers.iter().map(|c| c.id.as_str()).collect();
    for row in history.rows {
        html += &bill(row, fixture, role, &on_file)?;
    }
    Ok(html + "</tbody></table></div></div>")
}

fn cards(
    history: &SalesView<'_>,
    fixture: Option<&ConfirmationFixture>,
    role: Role,
) -> Result<String, ConfirmationError> {
    let note = if history.cancelled > 0 {
        format!("{} cancelled in view", history.cancelled)
    } else {
        "in view".into()
    };
    let packets = match fixture {
        Some(fixture) => {
            let mut total = Some(PacketRatio::ZERO);
            for row in history.rows.iter().filter(|row| !row.cancelled) {
                total = match (total, fixture.sale_packet_quantity(role, row.draft_id)?) {
                    (Some(total), Some(quantity)) => Some(total.checked_add(quantity)?),
                    _ => None,
                };
            }
            total.map_or_else(|| "—".to_owned(), packet_ratio)
        }
        None => indian_digits(u64::from(history.packets)),
    };
    let collected = money_r(history.total_collected);
    let parts = format!(
        "({} bills · {} received)",
        money_r(history.bill_paid),
        money_r(history.receipt_paid)
    );
    let mut html = String::from(r#"<div class="kpis" id="sales-kpis" style="margin-bottom:14px">"#);
    html += &kpi("b", "Bills", &history.bills.to_string(), &note, "🧾");
    html += &kpi("g", "Sales Value", &money_r(history.sales), "", "💰");
    html += &kpi(
        "a",
        "Packets Sold",
        &format!("{packets} pkt"),
        "in view",
        "📦",
    );
    // DEC-034: the lists behind the cards, and profit, are the Owner's.
    html += &if role == Role::Owner {
        kpi_tap(
            "a",
            ("Collected", &collected, &format!("{parts} ▸"), "💵"),
            "Tap: every bill & payment behind this number",
            r#"data-action="sales_detail" data-q="collected""#,
        )
    } else {
        kpi("a", "Collected", &collected, &parts, "💵")
    };
    // A profit that is not known opens no list.
    if role == Role::Owner {
        html += &history.profit.map_or_else(
            || kpi("w", "Est. Profit", "Unavailable", "", "📈"),
            |profit| {
                kpi_tap(
                    "w",
                    ("Est. Profit", &money_r(profit), "tap for breakdown ▸", "📈"),
                    "Click to see how profit is calculated",
                    r#"data-action="sales_detail" data-q="profit""#,
                )
            },
        );
    }
    Ok(html + "</div>")
}

fn bill(
    row: &ProjectedSale,
    fixture: Option<&ConfirmationFixture>,
    role: Role,
    on_file: &BTreeSet<&str>,
) -> Result<String, ConfirmationError> {
    let id = row.draft_id;
    let review = fixture.and_then(|fixture| fixture.current_sale(role, id).ok());
    let customer = review.as_ref().map(|(review, _)| review.draft().customer());
    let view = format!(
        r#"<button class="btn sm" data-action="print_open" data-q="estimate" data-id="{id}" data-from="sales">View</button>"#
    );
    let (style, tag, action) = if row.cancelled {
        // The Reason is the tag's title (HTML L6121).
        let reason = row.cancel_reason.as_deref().unwrap_or_default();
        (
            "opacity:.55",
            if reason.is_empty() {
                r#" <span class="tag out">CANCELLED</span>"#.to_owned()
            } else {
                format!(
                    r#" <span class="tag out" title="{0}" aria-label="CANCELLED: {0}">CANCELLED</span>"#,
                    esc(reason)
                )
            },
            // View, then the Owner's Undo (HTML L6141-6149).
            if role == Role::Owner {
                format!(
                    r#"{view} <button class="btn sm" data-action="sale_restore_open" data-id="{id}">↩ Undo</button>"#
                )
            } else {
                view
            },
        )
    } else {
        // The core edits named bills only: a walk-in keeps its full payment.
        let edit = if customer.is_some_and(alm_core::confirmation::is_walk_in) {
            String::new()
        } else {
            format!(
                r#" <button class="btn sm" data-action="sale_edit_open" data-id="{id}">✎ Edit</button>"#
            )
        };
        (
            "",
            String::new(),
            format!(
                r#"{view}{edit} <button class="btn sm wa" type="button" data-action="share_file" data-command="bill_image_share" data-id="{id}" data-chat="bill_chat_url" data-fallback="bill_whatsapp_url">WA</button> <button class="btn sm danger" data-action="sale_cancel_open" data-id="{id}">🚫 Cancel</button>"#
            ),
        )
    };
    // The bill's Payment Mode as the HTML tags it (L6131), whatever is still due.
    let (mode, mode_class) = (
        row.mode.label(),
        if row.is_credit() { "credit" } else { "cash" },
    );
    // The balance in whole rupees of a customer on file (`bm[s.customerId]`, L6112-6115); any
    // other bill shows its own exact balance.
    let listed = matches!(customer, Some(DraftCustomer::Selected { id, .. }) if on_file.contains(id.value()));
    let (side, whose) = if listed {
        (
            BalanceSide::whole(row.balance)?,
            "Customer's current balance (all bills & payments)",
        )
    } else {
        (
            BalanceSide::of(row.balance)?,
            "This bill's balance (guest / not in customer list)",
        )
    };
    let (balance_class, balance) = match side {
        BalanceSide::Advance(amount) => ("pos", format!("{} adv", money_r(amount))),
        BalanceSide::Settled => ("", "—".into()),
        BalanceSide::Due(amount) => ("neg", money_r(amount)),
    };
    let packets = match fixture {
        Some(fixture) => fixture
            .sale_packet_quantity(role, id)?
            .map_or_else(|| "—".to_owned(), packet_ratio),
        None => indian_digits(u64::from(row.packets)),
    };
    Ok(format!(
        r#"<tr style="{style}"><td>{}</td><td><b>#{}</b>{tag}</td><td><button class="list-link" type="button" data-action="print_open" data-q="estimate" data-id="{id}" data-from="sales">{}</button></td><td class="muted">{} items · {packets} pkt</td><td><span class="tag {mode_class}">{mode}</span></td><td class="num">{}</td><td class="num {balance_class}" title="{}">{balance}</td><td class="num">{action}</td></tr>"#,
        row.date.display(),
        row.invoice,
        esc(&row.customer),
        row.lines,
        money_r(row.total),
        esc(whose)
    ))
}

fn filters(filter: &Filter, today: BillDate) -> String {
    let (from, to) = filter.dates(today);
    format!(
        r#"<div class="row no-print"><button class="btn" data-action="screen" data-tab="review">Owner review</button></div>
    <p class="help">Synthetic development records · posted data from this device's projection · today: {}</p>
    <div class="card" style="margin-bottom:14px">{}
    <label class="muted">From <input id="sales-from" class="inp" type="date" name="from" value="{}" style="width:150px"></label>
    <label class="muted">To <input id="sales-to" class="inp" type="date" name="to" value="{}" style="width:150px"></label>
    <button class="pill" name="period" value="Today">Today</button><button class="pill" name="period" value="This Month">This Month</button><button class="pill" name="period" value="All">All</button></form></div>"#,
        today.display(),
        live_search(
            "sales",
            ["", "flex:1;min-width:200px"],
            "Search customer or item…",
            "Search customer or item",
            &filter.q
        ),
        shown(from),
        shown(to)
    )
}
