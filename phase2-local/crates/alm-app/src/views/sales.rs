//! Sales history: ALM_Business_Manager.html L5975–6239; table and KPI helpers L2270–2300, L2986–3001.
use std::fmt::Write as _;

use alm_core::confirmation::owner_billing::BalanceSide;
use alm_core::confirmation::{ConfirmationError, ConfirmationFixture, PacketRatio, SalesPeriod};
use alm_core::projection::ProjectionSnapshot;
use alm_core::{BillDate, Role};

use super::{denied, money_r};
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
    period: SalesPeriod,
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

#[cfg(test)]
pub fn sales_screen(
    projected: &ProjectionSnapshot,
    role: Role,
    filter: &Filter,
    today: BillDate,
) -> Result<String, ConfirmationError> {
    sales_screen_inner(projected, None, role, filter, today)
}

pub fn sales_screen_with_inventory(
    projected: &ProjectionSnapshot,
    fixture: &ConfirmationFixture,
    role: Role,
    filter: &Filter,
    today: BillDate,
) -> Result<String, ConfirmationError> {
    sales_screen_inner(projected, Some(fixture), role, filter, today)
}

fn sales_screen_inner(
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
    let mut html = filters(filter, today);
    let (bills, cancelled) = (history.bills, history.cancelled);
    let note = if cancelled > 0 {
        format!("{cancelled} cancelled in view")
    } else {
        "in view".into()
    };
    let collected = format!(
        "({} bills · {} received)",
        money_r(history.bill_paid),
        money_r(history.receipt_paid)
    );
    let profit = history.profit.map_or_else(|| "Unavailable".into(), money_r);
    let exact_total = match fixture {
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
    html += r#"<div class="kpis" style="margin-bottom:14px">"#;
    for (class, label, value, sub) in [
        ("b", "Bills", bills.to_string(), note.as_str()),
        ("g privcard", "Sales Value", money_r(history.sales), ""),
        (
            "a",
            "Packets Sold",
            format!("{} pkt", exact_total),
            "in view",
        ),
        (
            "a privcard",
            "Collected",
            money_r(history.total_collected),
            collected.as_str(),
        ),
        ("w privcard", "Est. Profit", profit, ""),
    ]
    .into_iter()
    // DEC-034: profit is the Owner's.
    .filter(|(_, label, _, _)| role == Role::Owner || *label != "Est. Profit")
    {
        let _ = write!(
            html,
            r#"<div class="kpi {class}"><div class="label">{label}</div><div class="val">{value}</div><div class="sub">{sub}</div></div>"#
        );
    }
    html += r#"</div><div class="tbl-wrap" style="max-height:58vh"><table><thead><tr><th>Date</th><th>Bill</th><th>Customer</th><th>Details</th><th>Mode</th><th class="num">Amount</th><th class="num">Balance</th><th class="num">Actions</th></tr></thead><tbody>"#;
    if history.rows.is_empty() {
        html += r#"<tr><td colspan="8"><div class="empty">No sales in this range</div></td></tr>"#;
    }
    for row in history.rows {
        let id = row.draft_id;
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
                format!(
                    r#"<button class="btn sm" data-action="print_open" data-q="estimate" data-id="{id}" data-from="sales">View</button>{}"#,
                    if role == Role::Owner {
                        format!(
                            r#" <button class="btn sm" data-action="sale_restore_open" data-id="{id}">↩ Undo</button>"#
                        )
                    } else {
                        String::new()
                    }
                ),
            )
        } else {
            // The core edits named bills only: a walk-in keeps its full payment.
            let walk_in = fixture
                .and_then(|fixture| fixture.current_sale(role, id).ok())
                .is_some_and(|(review, _)| {
                    alm_core::confirmation::is_walk_in(review.draft().customer())
                });
            let edit = if walk_in {
                String::new()
            } else {
                format!(
                    r#" <button class="btn sm" data-action="sale_edit_open" data-id="{id}">Edit</button>"#
                )
            };
            (
                "",
                String::new(),
                format!(
                    r#"<button class="btn sm" data-action="print_open" data-q="estimate" data-id="{id}" data-from="sales">View</button> <button class="btn sm" data-action="share_file" data-command="bill_image_share" data-id="{id}">🖼 Image</button> <button class="btn sm wa" type="button" data-action="share_file" data-command="bill_image_share" data-id="{id}" data-chat="bill_chat_url" data-fallback="bill_whatsapp_url">WA</button>{edit} <button class="btn sm danger" data-action="sale_cancel_open" data-id="{id}">🚫 Cancel</button>"#
                ),
            )
        };
        // The bill's Payment Mode as the HTML tags it (L6131), whatever is still due.
        let (mode, mode_class) = (
            row.mode.label(),
            if row.is_credit() { "credit" } else { "cash" },
        );
        // A listed customer's balance is whole rupees (`bm[s.customerId]`, L6112-6115); any
        // other bill shows its own exact balance.
        let listed = fixture
            .and_then(|f| f.current_sale(role, row.draft_id).ok())
            .is_some_and(|(review, _)| {
                matches!(
                    review.draft().customer(),
                    alm_core::DraftCustomer::Selected { .. }
                )
            });
        let side = if listed {
            BalanceSide::whole(row.balance)?
        } else {
            BalanceSide::of(row.balance)?
        };
        let (balance_class, balance) = match side {
            BalanceSide::Advance(amount) => ("pos", format!("{} adv", money_r(amount))),
            BalanceSide::Settled => ("", "—".into()),
            BalanceSide::Due(amount) => ("neg", money_r(amount)),
        };
        let _ = write!(
            html,
            r#"<tr style="{style}"><td>{}</td><td><b>#{}</b>{tag}</td><td><button class="list-link" type="button" data-action="print_open" data-q="estimate" data-id="{id}" data-from="sales">{}</button></td><td class="muted">{} items · {} pkt</td><td><span class="tag {mode_class}">{mode}</span></td><td class="num">{}</td><td class="num {balance_class}">{balance}</td><td class="num">{action}</td></tr>"#,
            row.date.display(),
            row.invoice,
            esc(&row.customer),
            row.lines,
            match fixture {
                Some(fixture) => fixture
                    .sale_packet_quantity(role, row.draft_id)?
                    .map_or_else(|| "—".to_owned(), packet_ratio),
                None => indian_digits(u64::from(row.packets)),
            },
            money_r(row.total)
        );
    }
    Ok(html + "</tbody></table></div>")
}

fn filters(filter: &Filter, today: BillDate) -> String {
    let (from, to) = match filter.period {
        SalesPeriod::All => (String::new(), String::new()),
        SalesPeriod::Today => (today.to_string(), today.to_string()),
        SalesPeriod::ThisMonth => (today.first_of_month().to_string(), String::new()),
        SalesPeriod::Custom((from, to)) => (
            from.map_or_else(String::new, |d| d.to_string()),
            to.map_or_else(String::new, |d| d.to_string()),
        ),
    };
    format!(
        r#"<div class="row no-print"><button class="btn primary" data-action="screen" data-tab="draft">New Bill</button><button class="btn" data-action="screen" data-tab="review">Owner review</button></div>
    <p class="help">Synthetic development records · posted data from this device's projection · today: {}</p>
    <div class="card" style="margin-bottom:14px"><form class="row" data-action="sales_filter" data-payload="terms">
    <div class="search" style="flex:1;min-width:200px"><input class="inp" name="q" placeholder="Search customer or item…" aria-label="Search customer or item" value="{}"></div>
    <label class="muted">From <input class="inp" type="date" name="from" value="{from}"></label>
    <label class="muted">To <input class="inp" type="date" name="to" value="{to}"></label>
    <button class="btn" type="submit" name="period" value="">Filter</button><button class="pill" name="period" value="Today">Today</button><button class="pill" name="period" value="This Month">This Month</button><button class="pill" name="period" value="All">All</button></form></div>"#,
        today.display(),
        esc(&filter.q)
    )
}
