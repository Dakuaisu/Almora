//! The lists behind the Dashboard's Profit and Collected cards (HTML L3042–3114
//! profitBreakdown, L3151–3250 collectedBreakdown), over the same bills and payments as the
//! cards, so each list adds up to its card.
use std::cmp::Reverse;

use super::{
    DashboardDetail, DashboardError, DashboardPeriod, DashboardReceiptId, DashboardSource,
    DashboardWindow, windows,
};
use crate::confirmation::{
    ConfirmationError, ConfirmationFixture, CreationKey, PaymentMode, ReceiptMode, SalesPeriod,
    SalesProfit,
};
use crate::{BillDate, DraftCustomer, DraftId, Money, Role};

/// One item of the Profit Breakdown, or one crate.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProfitRow {
    /// The name as billed; empty for an item without one.
    pub name: String,
    pub is_crate: bool,
    /// Units as billed (`li.qty`), packets and pieces alike.
    pub quantity: u64,
    pub revenue: Money,
    pub cost: Money,
    pub profit: Money,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProfitBreakdown {
    /// Most profitable first.
    pub rows: Vec<ProfitRow>,
    /// The card's own figures: what the rows add up to.
    pub total: SalesProfit,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CollectedNote {
    FullBill,
    /// Money taken on a bill of this total, the rest still owed.
    PartOf(Money),
    /// An udhaar payment and what was typed with it, blank without a note.
    Payment(String),
}

/// One line of the Collected list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CollectedRow {
    pub source: DashboardSource,
    pub date: BillDate,
    /// When the authority saved it, in milliseconds.
    pub created_ms: Option<u64>,
    pub customer: String,
    /// A Credit bill's part payment is counted as cash.
    pub mode: PaymentMode,
    pub amount: Money,
    pub note: CollectedNote,
}

fn plus(a: Money, b: Money) -> Result<Money, ConfirmationError> {
    a.minor_units()
        .checked_add(b.minor_units())
        .map(Money::from_minor_units)
        .ok_or(ConfirmationError::Overflow)
}

impl ProfitRow {
    fn line(
        (name, is_crate): (String, bool),
        quantity: u32,
        rate: Money,
        cost: i64,
    ) -> Result<Self, ConfirmationError> {
        let revenue = rate
            .minor_units()
            .checked_mul(i64::from(quantity))
            .ok_or(ConfirmationError::Overflow)?;
        let profit = revenue
            .checked_sub(cost)
            .ok_or(ConfirmationError::Overflow)?;
        Ok(Self {
            name,
            is_crate,
            quantity: u64::from(quantity),
            revenue: Money::from_minor_units(revenue),
            cost: Money::from_minor_units(cost),
            profit: Money::from_minor_units(profit),
        })
    }

    fn add(&mut self, line: &Self) -> Result<(), ConfirmationError> {
        self.quantity = self
            .quantity
            .checked_add(line.quantity)
            .ok_or(ConfirmationError::Overflow)?;
        self.revenue = plus(self.revenue, line.revenue)?;
        self.cost = plus(self.cost, line.cost)?;
        self.profit = plus(self.profit, line.profit)?;
        Ok(())
    }
}

impl ConfirmationFixture {
    /// The profit of a window's bills; `None` while a bill's cost is not known.
    pub(super) fn window_profit(
        &self,
        role: Role,
        today: BillDate,
        window: DashboardWindow,
    ) -> Option<SalesProfit> {
        self.sales_history_for_reports(
            role,
            today,
            SalesPeriod::Custom((Some(window.start), Some(window.end))),
            "",
        )
        .ok()
        .and_then(|history| history.profit.ok())
    }

    /// The Profit card by item; `None` when the period's profit is not known.
    ///
    /// # Errors
    /// Denies Managers and rejects bills whose lines do not match their terms.
    pub fn profit_breakdown(
        &self,
        role: Role,
        today: BillDate,
        period: DashboardPeriod,
    ) -> Result<Option<ProfitBreakdown>, DashboardError> {
        if role != Role::Owner {
            return Err(DashboardError::AccessDenied);
        }
        let [window, _] = windows::windows(today, period)?;
        let Some(total) = self.window_profit(role, today, window) else {
            return Ok(None);
        };
        let mut rows: Vec<ProfitRow> = Vec::new();
        for id in &total.bill_ids {
            let lines = self
                .profit_lines(*id)
                .map_err(|_| DashboardError::UnsupportedRecord)?;
            for line in lines {
                match rows
                    .iter_mut()
                    .find(|row| row.is_crate == line.is_crate && row.name == line.name)
                {
                    Some(row) => row.add(&line).map_err(|_| DashboardError::Overflow)?,
                    None => rows.push(line),
                }
            }
        }
        rows.sort_by_key(|row| Reverse(row.profit.minor_units()));
        Ok(Some(ProfitBreakdown { rows, total }))
    }

    /// A bill's lines at their frozen costs; a crate line costs what its components do.
    fn profit_lines(&self, id: DraftId) -> Result<Vec<ProfitRow>, ConfirmationError> {
        let (review, _, _) = self
            .current_sales
            .get(&id)
            .ok_or(ConfirmationError::InvalidDraft)?;
        let items = self
            .posted_sale_items
            .get(&id)
            .ok_or(ConfirmationError::InvalidDraft)?;
        let (lines, crates) = (review.draft.lines(), review.draft.crate_rows());
        let components: usize = crates.iter().map(|row| row.components().len()).sum();
        let costs = self
            .catalog
            .frozen_line_costs(id, lines.len() + components)?
            .ok_or(ConfirmationError::InvalidDraft)?;
        let (line_costs, mut crate_costs) = costs.split_at(lines.len());
        let mut out = Vec::with_capacity(lines.len() + crates.len());
        for (index, (line, cost)) in lines.iter().zip(line_costs).enumerate() {
            let name = items
                .get(index)
                .and_then(|item| item.item.clone())
                .unwrap_or_default();
            out.push(ProfitRow::line(
                (name, false),
                line.quantity().get(),
                review.line_price(index)?,
                *cost,
            )?);
        }
        for (index, row) in crates.iter().enumerate() {
            let (own, rest) = crate_costs.split_at(row.components().len());
            crate_costs = rest;
            let cost = own
                .iter()
                .try_fold(0_i64, |sum, cost| sum.checked_add(*cost))
                .ok_or(ConfirmationError::Overflow)?;
            let name = row.name().filter(|name| !name.is_empty());
            out.push(ProfitRow::line(
                (name.unwrap_or("Crate").to_owned(), true),
                row.quantity().get(),
                review.crate_rate(index)?,
                cost,
            )?);
        }
        Ok(out)
    }

    /// The Collected card's money, newest first: what was taken on bills, and payments received.
    ///
    /// # Errors
    /// As [`Self::dashboard`].
    pub fn collected_breakdown(
        &self,
        role: Role,
        today: BillDate,
        period: DashboardPeriod,
    ) -> Result<Vec<CollectedRow>, DashboardError> {
        // At the same moment, bills come before payments (L3155, L3172).
        let (bills, payments): (Vec<_>, Vec<_>) = self
            .dashboard(role, today, period)?
            .collected_detail
            .into_iter()
            .partition(|detail| matches!(detail.source, DashboardSource::Bill { .. }));
        let mut rows = bills
            .into_iter()
            .chain(payments)
            .map(|detail| self.collected_row(detail))
            .collect::<Result<Vec<_>, _>>()?;
        rows.sort_by_key(|row| Reverse((row.date.parts(), row.created_ms)));
        Ok(rows)
    }

    fn collected_row(&self, detail: DashboardDetail) -> Result<CollectedRow, DashboardError> {
        let (key, customer, mode, note) = match detail.source {
            DashboardSource::Bill { draft_id, .. } => {
                let (review, receipt, _) = self
                    .current_sales
                    .get(&draft_id)
                    .ok_or(DashboardError::UnsupportedRecord)?;
                let customer = match review.draft.customer() {
                    DraftCustomer::Selected { name, .. } | DraftCustomer::Typed(name) => {
                        name.clone()
                    }
                    DraftCustomer::Unassigned => String::new(),
                };
                let owed = receipt
                    .total
                    .minor_units()
                    .checked_sub(detail.amount.minor_units())
                    .ok_or(DashboardError::Overflow)?;
                let note = if owed > 50 {
                    CollectedNote::PartOf(receipt.total)
                } else {
                    CollectedNote::FullBill
                };
                (
                    self.bill_creation_key(draft_id),
                    customer,
                    review.payment_mode,
                    note,
                )
            }
            DashboardSource::Receipt(DashboardReceiptId(slot)) => {
                let saved = self
                    .preview_payments
                    .get(slot)
                    .ok_or(DashboardError::UnsupportedRecord)?
                    .metadata
                    .as_ref();
                let text = |of: fn(&super::super::CustomerReceiptMetadata) -> &String| {
                    saved.map(of).cloned().unwrap_or_default()
                };
                (
                    saved.map(|saved| saved.creation_key),
                    text(|saved| &saved.selected_name),
                    match detail.mode {
                        ReceiptMode::Cash => PaymentMode::Cash,
                        ReceiptMode::Online => PaymentMode::Online,
                    },
                    CollectedNote::Payment(text(|saved| &saved.note)),
                )
            }
        };
        Ok(CollectedRow {
            source: detail.source,
            date: detail.date,
            created_ms: key.map(CreationKey::value).filter(|ms| *ms > 0),
            customer,
            mode,
            amount: detail.amount,
            note,
        })
    }
}
