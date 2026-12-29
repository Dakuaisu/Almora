//! The list behind the Profit card of the Dashboard and Sales (HTML L3042–3114
//! profitBreakdown), over the same bills as the card, so it adds up to it.
use std::cmp::Reverse;

use super::{DashboardError, DashboardPeriod, DashboardWindow, windows};
use crate::confirmation::{ConfirmationError, ConfirmationFixture, SalesPeriod, SalesProfit};
use crate::{BillDate, DraftId, Money, Role};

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
        self.window_profit(role, today, window)
            .map(|total| self.profit_by_item(total))
            .transpose()
    }

    /// The Sales screen's Profit card by item, over the bills its dates and search show; `None`
    /// when their profit is not known.
    ///
    /// # Errors
    /// As [`Self::profit_breakdown`].
    pub fn sales_profit_breakdown(
        &self,
        role: Role,
        today: BillDate,
        period: SalesPeriod,
        search: &str,
    ) -> Result<Option<ProfitBreakdown>, DashboardError> {
        if role != Role::Owner {
            return Err(DashboardError::AccessDenied);
        }
        self.sales_history_for_reports(role, today, period, search)
            .map_err(|_| DashboardError::UnsupportedRecord)?
            .profit
            .ok()
            .map(|total| self.profit_by_item(total))
            .transpose()
    }

    fn profit_by_item(&self, total: SalesProfit) -> Result<ProfitBreakdown, DashboardError> {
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
        Ok(ProfitBreakdown { rows, total })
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
}
