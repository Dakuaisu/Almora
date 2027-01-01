//! Reports: ALM_Business_Manager.html L8719–8800 (Profit & Loss by Month), L8801–8903 (top
//! customers and products, outstanding customers, supplier-wise purchases) and L8905–8945
//! (Slow-moving / Dead Stock). Every figure comes from the core: `monthly_profit_report`,
//! `customer_ranking`, `top_products_ever`, the Customers screen's `customer_book`,
//! `supplier_purchases`, `dead_stock_cutoff` and `dead_stock_report`.
use std::fmt::Write as _;

use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::confirmation::owner_billing::{BillingDirectory, CustomerFilter};
use alm_core::confirmation::{
    ConfirmationError, ConfirmationFixture, ReportsError, dead_stock_cutoff,
};
use alm_core::{BillDate, Role};

use super::{denied, empty_row, money_r};
use crate::gst_print::esc;
use crate::quantity_display::{packet_ratio, stock_label};

/// Two cards side by side, stacking to one column on narrow screens. Privacy blurs whole cards
/// here, names and counts too: "the whole screen is money" (L8727).
const SPLIT: &str = r#"<div class="split split-even priv" style="margin-top:16px">"#;

const NOTHING: &str = "Nothing here yet";

/// One card's table: a name, then its `figures`; `rows` drawn, or the words for none of them.
fn card(
    (title, help): (&str, &str),
    name: &str,
    figures: &[&str],
    rows: &[String],
    empty: &str,
) -> String {
    let mut html = format!(
        r#"<div class="card"><div class="sectit">{title}</div>{help}<div class="tbl-wrap"><table><thead><tr><th>{name}</th>"#
    );
    for figure in figures {
        let _ = write!(html, r#"<th class="num">{figure}</th>"#);
    }
    html += "</tr></thead><tbody>";
    html += &if rows.is_empty() {
        empty_row(1 + figures.len(), empty)
    } else {
        rows.concat()
    };
    html + "</tbody></table></div></div>"
}

/// The best customers and products of all time, who owes, and what was bought from whom.
fn lists(
    fixture: &ConfirmationFixture,
    directory: &BillingDirectory,
    role: Role,
) -> Result<String, String> {
    let customers: Vec<_> = fixture
        .customer_ranking(role)
        .map_err(crate::refusal)?
        .iter()
        .map(|row| {
            let name = if row.name.is_empty() {
                "—"
            } else {
                &row.name
            };
            format!(
                r#"<tr><td>{}</td><td class="num">{}</td></tr>"#,
                esc(name),
                money_r(row.total)
            )
        })
        .collect();
    let products: Vec<_> = fixture
        .top_products_ever(role)
        .map_err(crate::refusal)?
        .iter()
        .map(|row| {
            format!(
                r#"<tr><td>{}</td><td class="num">{}</td><td class="num">{}</td></tr>"#,
                esc(&row.item),
                packet_ratio(row.exact_packets),
                money_r(row.amount)
            )
        })
        .collect();
    let book = directory
        .customer_book(fixture, role, &CustomerFilter::All)
        .map_err(crate::refusal)?;
    let due: Vec<_> = book
        .top_debtors(12)
        .iter()
        .map(|row| {
            format!(
                r#"<tr><td>{}</td><td class="num neg">{}</td></tr>"#,
                esc(&row.customer.name),
                money_r(row.balance)
            )
        })
        .collect();
    let receivable = format!(
        r#"<div class="help" style="margin-bottom:8px">Total receivable: <b class="neg">{}</b> from {} customers</div>"#,
        money_r(book.receivable),
        book.debtors
    );
    let suppliers: Vec<_> = fixture
        .supplier_purchases(role)
        .map_err(crate::refusal)?
        .iter()
        .map(|(name, total)| {
            format!(
                r#"<tr><td>{}</td><td class="num">{}</td></tr>"#,
                esc(name),
                money_r(*total)
            )
        })
        .collect();
    Ok([
        SPLIT,
        &card(
            ("Top Customers (all time)", ""),
            "Customer",
            &["Total"],
            &customers,
            NOTHING,
        ),
        &card(
            ("Top Products (all time)", ""),
            "Product",
            &["Pkt", "Value"],
            &products,
            NOTHING,
        ),
        "</div>",
        SPLIT,
        &card(
            ("Outstanding Customers", &receivable),
            "Customer",
            &["Due"],
            &due,
            "All clear 🎉",
        ),
        &card(
            ("Supplier-wise Purchases", ""),
            "Supplier",
            &["Total Bought"],
            &suppliers,
            "No purchases yet",
        ),
        "</div>",
    ]
    .concat())
}

pub fn reports_screen(
    fixture: &ConfirmationFixture,
    directory: &BillingDirectory,
    book: &ManualCashBook,
    role: Role,
    today: BillDate,
) -> Result<String, String> {
    let months = match fixture.monthly_profit_report(role, book, today) {
        Ok(months) => months,
        Err(ReportsError::Confirmation(ConfirmationError::AccessDenied)) => {
            return Ok(denied("Reports"));
        }
        Err(error) => return Err(crate::refusal(error)),
    };
    let mut html = String::from(
        r#"<div class="card priv"><div class="sectit">Profit &amp; Loss by Month</div><div class="help" style="margin-bottom:8px"><b>Net = Gross Profit − Other Expenses.</b> Gross Profit already has cost of goods deducted (FIFO), so Cash Book Goods (cash) is listed separately.</div><div class="tbl-wrap"><table><thead><tr><th>Month</th><th class="num">Bills</th><th class="num">Sales</th><th class="num">Gross Profit</th><th class="num">Goods (cash)</th><th class="num">Other Expenses</th><th class="num">Net</th></tr></thead><tbody>"#,
    );
    for month in &months {
        let goods = if month.goods.is_zero() {
            "—".to_owned()
        } else {
            money_r(month.goods)
        };
        let other = month.other_expenses().map_err(crate::refusal)?;
        let _ = write!(
            html,
            r#"<tr><td>{}</td><td class="num">{}</td><td class="num">{}</td><td class="num pos">{}</td><td class="num muted" title="Cash Book goods purchases — already inside Gross Profit if they came through a Purchase Order">{goods}</td><td class="num neg">{}</td><td class="num" style="font-weight:700">{}</td></tr>"#,
            alm_core::month_label(month.year, month.month).unwrap_or_default(),
            month.bills.len(),
            money_r(month.revenue),
            money_r(month.gross),
            money_r(other),
            money_r(month.net)
        );
    }
    let cutoff = dead_stock_cutoff(today).map_err(crate::refusal)?;
    let dead = fixture
        .dead_stock_report(role, cutoff)
        .map_err(crate::refusal)?;
    html += "</tbody></table></div></div>";
    html += &lists(fixture, directory, role)?;
    html += r#"<div class="card priv" style="margin-top:16px"><div class="sectit">Slow-moving / Dead Stock (in stock, not sold in 30+ days)</div><div class="tbl-wrap"><table><thead><tr><th>Item</th><th class="num">In Stock</th><th>Last Sold</th><th class="num">Locked Value</th></tr></thead><tbody>"#;
    if dead.is_empty() {
        html += &empty_row(4, "No dead stock 👍");
    }
    for row in dead {
        let _ = write!(
            html,
            r#"<tr><td>{}</td><td class="num">{}</td><td class="muted">{}</td><td class="num">{}</td></tr>"#,
            esc(row.item.as_deref().unwrap_or("—")),
            fixture
                .product_stock_quantity(role, row.product)
                .map_or_else(
                    || "—".to_owned(),
                    |stock| stock_label(stock.pieces, stock.pack.into()),
                ),
            row.last_sale
                .map_or_else(|| "never".to_owned(), alm_core::BillDate::display),
            money_r(row.locked_value)
        );
    }
    Ok(html + "</tbody></table></div></div>")
}
