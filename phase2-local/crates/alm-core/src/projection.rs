//! Read-only projections the sales authority sends to a device: the posted rows each screen
//! shows, filtered by role before they leave the authority. The device stores them and builds
//! screen models from them with the functions here; it never posts from them.
use crate::confirmation::manual_cashbook::{CashBookAmounts, ManualCashBook};
use crate::confirmation::owner_billing::{BalanceSide, BillingDirectory, CustomerFilter};
use crate::confirmation::{
    ConfirmationError, ConfirmationFixture, ReceiptMode, SalesPeriod, StockStatus,
};
use crate::{BillDate, DraftCustomer, Money, Quantity, Role};

pub mod book;
pub mod rows;
mod shop;
pub mod stored;
pub use shop::{ShopDetails, ShopDetailsError};
pub use stored::StoredRows;

/// A posted bill as the Sales screen lists it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedSale {
    pub draft_id: crate::DraftId,
    pub invoice: u64,
    pub date: BillDate,
    pub customer: String,
    /// Item names, for the Sales search.
    pub items: Vec<String>,
    pub lines: u32,
    /// The bill's whole packets, below zero when more came back than went out.
    pub packets: i64,
    pub total: Money,
    pub paid: Money,
    /// `online`, and `credit` on a Credit bill, in the rows; cash in rows from before them.
    pub mode: crate::confirmation::PaymentMode,
    pub cancelled: bool,
    /// The Reason the bill was cancelled with (the CANCELLED tag's title, HTML L6121).
    pub cancel_reason: Option<String>,
    /// The customer's balance shown on the row (zero when cancelled).
    pub balance: Money,
}

impl ProjectedSale {
    /// The HTML's Credit tag: the bill's Payment Mode is Credit (L6131), whatever is due.
    pub const fn is_credit(&self) -> bool {
        matches!(self.mode, crate::confirmation::PaymentMode::Credit)
    }
}

/// A separately dated customer receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedReceipt {
    pub slot: u64,
    pub date: BillDate,
    pub customer: String,
    pub amount: Money,
    pub online: bool,
}

/// A customer a Manager may pick on New Bill: the name only, no balance or contact (OPEN-004).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedCustomerName {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedCustomer {
    pub id: String,
    pub name: String,
    pub balance: Money,
    pub mobile: String,
    pub addr1: String,
    pub addr2: String,
    /// The Owner's rows only, and sent only when set (DEC-042).
    pub gstin: String,
}

impl ProjectedCustomer {
    /// The Customers list's address cell: `addr1`, then `, addr2` when present.
    pub fn address(&self) -> String {
        if self.addr2.is_empty() {
            self.addr1.clone()
        } else {
            format!("{}, {}", self.addr1, self.addr2)
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedStock {
    pub product: u64,
    pub item: String,
    pub brand: String,
    pub on_hand: i64,
    pub reorder_level: u32,
}

/// A product a bill may select, with its provisional (Manager-visible) rate.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedProduct {
    pub id: u64,
    pub name: String,
    pub rate: Money,
    /// Pack Size, Unit and MRP (DEC-039; blank in projections from before them).
    pub label: crate::confirmation::ProductLabel,
    /// Pieces per packet (1 in projections from before DEC-039).
    pub pack: u32,
}

/// A saved Cash Book day (the manual day-close figures).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedCashDay {
    pub id: u64,
    pub date: BillDate,
    pub amounts: CashBookAmounts,
    /// Goods Purchase and Misc Expense notes; sent only when set.
    pub notes: crate::confirmation::manual_cashbook::CashDayNotes,
}

/// A product's selling terms as the Products and Rate List screens show them (no buy rate).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedProductTerms {
    pub id: u64,
    pub item: String,
    pub brand: String,
    pub sell: Money,
    pub reorder_level: u32,
    /// Pack Size, Unit and MRP (DEC-039; blank in projections from before them).
    pub label: crate::confirmation::ProductLabel,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedSupplier {
    pub id: u64,
    pub name: String,
    /// Mobile and Note / Area; sent only when either is set.
    pub mobile: String,
    pub note: String,
    /// Deleted from Suppliers; sent only when it is.
    pub deleted: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedCrate {
    pub id: u64,
    pub name: String,
    pub price: Money,
    pub components: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedGodownRow {
    pub item: String,
    pub cases: Quantity,
    pub note: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedGstBill {
    pub id: u64,
    pub number: u64,
    pub date: BillDate,
    pub customer: String,
    pub cancelled: bool,
}

/// A purchase order line; its rate is a buy rate, so orders are owner values.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedPurchaseLine {
    pub item: String,
    pub product: Option<u64>,
    pub ordered: Quantity,
    pub received: Quantity,
    pub remaining: Quantity,
    pub rate: Money,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedPurchaseOrder {
    pub id: u64,
    pub supplier: String,
    pub date: BillDate,
    pub status: String,
    pub lines: Vec<ProjectedPurchaseLine>,
}

/// Owner-only values: never sent to a Manager device.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct OwnerValues {
    /// Per active bill: its revenue and frozen FIFO cost; `None` when a cost is unknown.
    pub sale_costs: Vec<(crate::DraftId, Money, Option<Money>)>,
    /// Total FIFO stock value; `None` when any lot cost is unknown.
    pub stock_value: Option<Money>,
    /// `(product, buy rate)`.
    pub buy_rates: Vec<(u64, Money)>,
    /// `(product, supplier, quoted rate)`.
    pub supplier_prices: Vec<(u64, u64, Money)>,
    pub purchase_orders: Vec<ProjectedPurchaseOrder>,
    /// The book rows every other Owner screen is computed from.
    pub book: book::OwnerBook,
}

/// A Manager's rows beside the lists (DEC-034): the book without costs ([`book::manager_json`],
/// read back with zero or no costs) and the shop's New Bill loading charge.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ManagerValues {
    pub book: book::OwnerBook,
    pub loading: Money,
}

/// Everything one account may see, as of one authority checkpoint.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ProjectionSnapshot {
    /// A posted bill the sales list cannot represent yet (a checkout bill other than a named
    /// crate bill); the Sales screen reports it instead of listing a partial history.
    pub sales_unsupported: Option<crate::DraftId>,
    pub sales: Vec<ProjectedSale>,
    pub receipts: Vec<ProjectedReceipt>,
    pub customers: Vec<ProjectedCustomer>,
    /// Manager only, by name: the customers its New Bill may select.
    pub customer_names: Vec<ProjectedCustomerName>,
    pub stock: Vec<ProjectedStock>,
    pub catalog: Vec<ProjectedProduct>,
    pub cash_days: Vec<ProjectedCashDay>,
    pub products: Vec<ProjectedProductTerms>,
    pub suppliers: Vec<ProjectedSupplier>,
    pub crates: Vec<ProjectedCrate>,
    pub godown: Vec<ProjectedGodownRow>,
    pub gst_bills: Vec<ProjectedGstBill>,
    pub owner: Option<OwnerValues>,
    pub manager: Option<ManagerValues>,
    /// The shop's details, kept by the authority beside the core state; `None` in rows from
    /// before it kept them.
    pub shop: Option<ShopDetails>,
}

/// What the device applies in one transaction: the checkpoint reached and, when anything
/// changed since the device's checkpoint, the full replacement for its projection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectionBatch {
    pub role: Role,
    pub checkpoint: u64,
    /// Milliseconds since the Unix epoch at the authority when the checkpoint was read.
    pub as_of_ms: u64,
    pub snapshot: Option<ProjectionSnapshot>,
    /// The rows as sent, so a device can take later pulls as changes only: the full rows with
    /// a snapshot, or the changes since the device's checkpoint (then `snapshot` is `None` and
    /// the device rebuilds it from what it holds).
    pub rows: Option<PulledRows>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PulledRows {
    /// The rows, and the authority's name (hash) for each row by list, which later changes use.
    Full {
        /// [`stored::NAMED_LISTS`] or [`stored::LIST_EDITS`].
        format: u64,
        rows: serde_json::Value,
        hashes: serde_json::Value,
    },
    /// The changes since the device's checkpoint; `format` in them names theirs.
    Changes(serde_json::Value),
}

impl ConfirmationFixture {
    /// The role-filtered snapshot for a device: the Owner gets every projected screen and the
    /// owner values; a Manager gets the catalog and customer names it drafts with and its
    /// cost-free book, without a Cash Book day.
    ///
    /// # Errors
    /// Propagates read failures from the underlying screens.
    pub fn projection(
        &self,
        role: Role,
        directory: &BillingDirectory,
        cashbook: &ManualCashBook,
    ) -> Result<ProjectionSnapshot, ConfirmationError> {
        self.projection_snapshot(role, directory, cashbook, None)
    }

    /// [`Self::projection`] on the shop's day `today`: a Manager's book holds that day's Cash
    /// Book row, if it is closed, and no other.
    ///
    /// # Errors
    /// Propagates read failures from the underlying screens.
    pub fn projection_on(
        &self,
        role: Role,
        directory: &BillingDirectory,
        cashbook: &ManualCashBook,
        today: BillDate,
    ) -> Result<ProjectionSnapshot, ConfirmationError> {
        self.projection_snapshot(role, directory, cashbook, Some(today))
    }
}

/// The Sales screen model over projected rows (`sales_history` semantics).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SalesView<'a> {
    pub rows: Vec<&'a ProjectedSale>,
    pub bills: usize,
    pub cancelled: usize,
    pub sales: Money,
    pub packets: i64,
    pub bill_paid: Money,
    pub receipt_paid: Money,
    pub total_collected: Money,
    /// Owner-only estimated profit; `None` without owner values or with an unknown cost.
    pub profit: Option<Money>,
}

fn add(a: Money, b: Money) -> Result<Money, ConfirmationError> {
    a.minor_units()
        .checked_add(b.minor_units())
        .map(Money::from_minor_units)
        .ok_or(ConfirmationError::Overflow)
}

impl ProjectionSnapshot {
    /// Filters the projected sales by period and customer/item search and totals them.
    ///
    /// # Errors
    /// Denies a role the matrix keeps from Sales; rejects total overflow. The profit needs owner
    /// values, which a Manager never holds.
    pub fn sales_view(
        &self,
        role: Role,
        today: BillDate,
        period: SalesPeriod,
        search: &str,
    ) -> Result<SalesView<'_>, ConfirmationError> {
        crate::permissions::require(role, crate::permissions::Capability::Sales)
            .map_err(|_| ConfirmationError::AccessDenied)?;
        if let Some(id) = self.sales_unsupported {
            return Err(ConfirmationError::UnsupportedSalesRecord(id));
        }
        let bounds = match period {
            SalesPeriod::Today => (Some(today), Some(today)),
            SalesPeriod::ThisMonth => (Some(today.first_of_month()), None),
            SalesPeriod::All => (None, None),
            SalesPeriod::Custom(bounds) => bounds,
        };
        let in_range = |d: BillDate| {
            bounds.0.is_none_or(|a| d.parts() >= a.parts())
                && bounds.1.is_none_or(|b| d.parts() <= b.parts())
        };
        let query = search.to_lowercase();
        let matches = |s: &str| s.to_lowercase().contains(&query);
        let zero = Money::from_minor_units(0);
        let mut view = SalesView {
            rows: Vec::new(),
            bills: 0,
            cancelled: 0,
            sales: zero,
            packets: 0,
            bill_paid: zero,
            receipt_paid: zero,
            total_collected: zero,
            profit: None,
        };
        let (mut revenue, mut cost, mut known) = (zero, zero, true);
        for sale in &self.sales {
            if !in_range(sale.date)
                || !(matches(&sale.customer) || sale.items.iter().any(|i| matches(i)))
            {
                continue;
            }
            view.rows.push(sale);
            if sale.cancelled {
                view.cancelled += 1;
                continue;
            }
            view.bills += 1;
            view.sales = add(view.sales, sale.total)?;
            view.bill_paid = add(view.bill_paid, sale.paid)?;
            view.packets = view
                .packets
                .checked_add(sale.packets)
                .ok_or(ConfirmationError::Overflow)?;
            match self.owner.as_ref().and_then(|owner| {
                owner
                    .sale_costs
                    .iter()
                    .find(|(id, _, _)| *id == sale.draft_id)
            }) {
                Some((_, sale_revenue, Some(sale_cost))) => {
                    revenue = add(revenue, *sale_revenue)?;
                    cost = add(cost, *sale_cost)?;
                }
                _ => known = false,
            }
        }
        for receipt in &self.receipts {
            let party = self
                .sales
                .iter()
                .any(|sale| sale.customer == receipt.customer && matches(&sale.customer))
                || matches(&receipt.customer);
            if in_range(receipt.date) && (query.is_empty() || party) {
                view.receipt_paid = add(view.receipt_paid, receipt.amount)?;
            }
        }
        view.total_collected = add(view.bill_paid, view.receipt_paid)?;
        if self.owner.is_some() && known && role == Role::Owner {
            view.profit = Some(Money::from_minor_units(
                revenue
                    .minor_units()
                    .checked_sub(cost.minor_units())
                    .ok_or(ConfirmationError::Overflow)?,
            ));
        }
        Ok(view)
    }

    /// The Customers screen over projected balances (`customer_book` semantics).
    ///
    /// # Errors
    /// Denies a role the matrix keeps from Customers; rejects total overflow.
    pub fn customer_view(
        &self,
        role: Role,
        filter: &CustomerFilter,
    ) -> Result<CustomerView<'_>, ConfirmationError> {
        crate::permissions::require(role, crate::permissions::Capability::Customers)
            .map_err(|_| ConfirmationError::AccessDenied)?;
        let needle = match filter {
            CustomerFilter::Name(text) => text.to_lowercase(),
            CustomerFilter::All | CustomerFilter::Due => String::new(),
        };
        let zero = Money::from_minor_units(0);
        let mut view = CustomerView {
            rows: Vec::new(),
            receivable: zero,
            advances: zero,
            debtors: 0,
            customers: self.customers.len(),
        };
        for customer in &self.customers {
            let side = BalanceSide::whole(customer.balance)?;
            match side {
                BalanceSide::Due(amount) => view.receivable = add(view.receivable, amount)?,
                BalanceSide::Advance(amount) => view.advances = add(view.advances, amount)?,
                BalanceSide::Settled => {}
            }
            if crate::confirmation::owner_billing::is_debtor(customer.balance) {
                view.debtors += 1;
            }
            let keep = match filter {
                CustomerFilter::All => true,
                CustomerFilter::Due => matches!(side, BalanceSide::Due(_)),
                // `c.name.toLowerCase().includes(q) || (c.mobile || "").includes(custQ)`.
                CustomerFilter::Name(text) => {
                    customer.name.to_lowercase().contains(&needle)
                        || customer.mobile.contains(text.as_str())
                }
            };
            if keep {
                view.rows.push((customer, side));
            }
        }
        view.rows
            .sort_by(|a, b| crate::compare_names(&a.0.name, &b.0.name));
        Ok(view)
    }

    /// The Stock screen over projected quantities (`stock_list` semantics) with the owner
    /// FIFO value.
    ///
    /// # Errors
    /// Denies a role the matrix keeps from Stock. DEC-034: a Manager's view has no value.
    pub fn stock_view(
        &self,
        role: Role,
        query: &str,
        low_only: bool,
    ) -> Result<StockView<'_>, ConfirmationError> {
        crate::permissions::require(role, crate::permissions::Capability::Stock)
            .map_err(|_| ConfirmationError::AccessDenied)?;
        let needle = query.to_lowercase();
        let mut view = StockView {
            rows: Vec::new(),
            skus: self.stock.len(),
            in_stock: 0,
            low: 0,
            out: 0,
            value: self
                .owner
                .as_ref()
                .filter(|_| role == Role::Owner)
                .and_then(|owner| owner.stock_value),
        };
        for row in &self.stock {
            let status = if row.on_hand <= 0 {
                StockStatus::Out
            } else if row.on_hand <= i64::from(row.reorder_level) {
                StockStatus::Low
            } else {
                StockStatus::Ok
            };
            match status {
                StockStatus::Out => view.out += 1,
                StockStatus::Low => view.low += 1,
                StockStatus::Ok => {}
            }
            if row.on_hand > 0 {
                view.in_stock += 1;
            }
            if row.item.to_lowercase().contains(&needle)
                && !(low_only && row.on_hand > i64::from(row.reorder_level))
            {
                view.rows.push((row, status));
            }
        }
        view.rows.sort_by_key(|(row, _)| row.on_hand);
        Ok(view)
    }

    /// Combines checkpointed stock rows with the cost-free inventory book from that checkpoint.
    pub fn stock_view_with_inventory(
        &self,
        fixture: &ConfirmationFixture,
        role: Role,
        query: &str,
        low_only: bool,
    ) -> Result<StockView<'_>, ConfirmationError> {
        let mut view = self.stock_view(role, "", false)?;
        view.in_stock = 0;
        view.low = 0;
        view.out = 0;
        let needle = query.to_lowercase();
        view.rows.retain_mut(|(row, status)| {
            if let Some(stock) =
                fixture.product_stock_quantity(role, crate::ProductId::new(row.product))
            {
                *status = if stock.is_out() {
                    StockStatus::Out
                } else if stock.is_low(row.reorder_level) {
                    StockStatus::Low
                } else {
                    StockStatus::Ok
                };
            }
            match status {
                StockStatus::Out => view.out += 1,
                StockStatus::Low => {
                    view.low += 1;
                    view.in_stock += 1;
                }
                StockStatus::Ok => view.in_stock += 1,
            }
            row.item.to_lowercase().contains(&needle) && (!low_only || *status != StockStatus::Ok)
        });
        view.rows.sort_by(|(a, _), (b, _)| {
            let quantity = |row: &ProjectedStock| {
                fixture
                    .product_stock_quantity(role, crate::ProductId::new(row.product))
                    .unwrap_or(crate::confirmation::StockQuantity {
                        pieces: row.on_hand,
                        pack: std::num::NonZeroU32::MIN,
                    })
            };
            quantity(a).cmp_packets(quantity(b))
        });
        Ok(view)
    }
}

/// The freshness label for projected screens: "as of 24-Nov-2026 10:42 UTC".
pub fn as_of_text(ms: u64) -> String {
    let seconds = ms / 1000;
    let days = i64::try_from(seconds / 86_400).unwrap_or(0);
    let minute = seconds % 86_400 / 60;
    let date = civil_date(days).map_or_else(|| "?".to_owned(), BillDate::display);
    format!("as of {date} {:02}:{:02} UTC", minute / 60, minute % 60)
}

/// The activity log's "When" at the device's offset from UTC, as the HTML shows it:
/// `toLocaleString("en-IN", {day: "2-digit", month: "short", hour: "2-digit",
/// minute: "2-digit"})`, e.g. "24 Nov, 03:15 pm".
pub fn activity_time(ms: u64, utc_offset_minutes: i32) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let Some(date) = local_date(ms, utc_offset_minutes) else {
        return "?".to_owned();
    };
    let (_, month, day) = date.parts();
    format!(
        "{day:02} {}, {}",
        MONTHS[usize::from(month) - 1],
        time_of_day(ms, utc_offset_minutes)
    )
}

/// `toLocaleTimeString("en-IN", {hour: "2-digit", minute: "2-digit"})` at the device's offset
/// from UTC, e.g. "03:15 pm".
pub fn time_of_day(ms: u64, utc_offset_minutes: i32) -> String {
    let minute = local_minute(ms, utc_offset_minutes);
    let (hour, period) = match minute / 60 {
        0 => (12, "am"),
        h @ 1..=11 => (h, "am"),
        12 => (12, "pm"),
        h => (h - 12, "pm"),
    };
    format!("{hour:02}:{:02} {period}", minute % 60)
}

/// `greetNow` (L2310) at the device's offset from UTC.
pub fn greeting(ms: u64, utc_offset_minutes: i32) -> &'static str {
    match local_minute(ms, utc_offset_minutes) / 60 {
        0..=11 => "Good morning",
        12..=16 => "Good afternoon",
        _ => "Good evening",
    }
}

/// Minutes since the device's local midnight.
fn local_minute(ms: u64, utc_offset_minutes: i32) -> i64 {
    let local = i64::try_from(ms / 1000).unwrap_or(0) + i64::from(utc_offset_minutes) * 60;
    local.rem_euclid(86_400) / 60
}

/// The device's local calendar day at `ms` since the Unix epoch for `utc_offset_minutes`
/// (east positive).
pub fn local_date(ms: u64, utc_offset_minutes: i32) -> Option<BillDate> {
    let seconds = i64::try_from(ms / 1000).ok()? + i64::from(utc_offset_minutes) * 60;
    civil_date(seconds.div_euclid(86_400))
}

/// The shop's calendar day (Asia/Kolkata, UTC+05:30) at `ms` since the Unix epoch: the day a
/// Manager's Cash Book close must be for (DEC-034), as the SQL `alm_private.shop_today()`.
pub fn shop_today(ms: u64) -> Option<BillDate> {
    local_date(ms, 330)
}

/// The civil date `days` after 1970-01-01 (proleptic Gregorian).
pub(crate) fn civil_date(days: i64) -> Option<BillDate> {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    u16::try_from(year)
        .ok()
        .zip(u8::try_from(month).ok())
        .zip(u8::try_from(day).ok())
        .and_then(|((y, m), d)| BillDate::new(y, m, d).ok())
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CustomerView<'a> {
    pub rows: Vec<(&'a ProjectedCustomer, BalanceSide)>,
    pub receivable: Money,
    pub advances: Money,
    pub debtors: usize,
    pub customers: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StockView<'a> {
    pub rows: Vec<(&'a ProjectedStock, StockStatus)>,
    pub skus: usize,
    pub in_stock: usize,
    pub low: usize,
    pub out: usize,
    pub value: Option<Money>,
}

pub(crate) fn customer_name(customer: &DraftCustomer) -> String {
    match customer {
        DraftCustomer::Selected { name, .. } | DraftCustomer::Typed(name) => name.clone(),
        DraftCustomer::Unassigned => String::new(),
    }
}

pub(crate) const fn online(mode: ReceiptMode) -> bool {
    matches!(mode, ReceiptMode::Online)
}

#[cfg(test)]
mod tests {
    #[test]
    fn as_of_text_reads_utc_wall_time() {
        assert_eq!(super::as_of_text(0), "as of 01-Jan-1970 00:00 UTC");
        assert_eq!(
            super::as_of_text(1_795_999_320_000),
            "as of 30-Nov-2026 00:42 UTC"
        );
    }

    #[test]
    fn activity_time_is_device_local_en_in() {
        let t = 1_795_999_320_000;
        assert_eq!(super::activity_time(t, 330), "30 Nov, 06:12 am");
        assert_eq!(super::activity_time(t, -300), "29 Nov, 07:42 pm");
        assert_eq!(super::activity_time(0, 0), "01 Jan, 12:00 am");
        assert_eq!(super::activity_time(t + 40_680_000, 0), "30 Nov, 12:00 pm");
    }

    #[test]
    fn the_greeting_and_the_time_of_day_follow_the_device_clock() {
        let hour = |hour: u64, minute: u64| (hour * 60 + minute) * 60_000;
        for (ms, greeting, time) in [
            (hour(0, 0), "Good morning", "12:00 am"),
            (hour(11, 59), "Good morning", "11:59 am"),
            (hour(12, 0), "Good afternoon", "12:00 pm"),
            (hour(16, 59), "Good afternoon", "04:59 pm"),
            (hour(17, 0), "Good evening", "05:00 pm"),
            (hour(23, 5), "Good evening", "11:05 pm"),
        ] {
            assert_eq!(super::greeting(ms, 0), greeting);
            assert_eq!(super::time_of_day(ms, 0), time);
        }
        // 06:29 UTC is 11:59 in the shop; a minute later it is noon there.
        assert_eq!(super::greeting(hour(6, 29), 330), "Good morning");
        assert_eq!(super::greeting(hour(6, 30), 330), "Good afternoon");
        assert_eq!(super::time_of_day(hour(20, 0), 330), "01:30 am");
    }
}
