use std::collections::BTreeMap;

use super::{ConfirmationError, ConfirmationFixture, Money, Role};
use crate::{BillDate, ProductId};

/// Current catalog stock valued at the current buy rate, not FIFO cost.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeadStockRow {
    pub product: ProductId,
    pub item: Option<String>,
    pub on_hand: i64,
    pub last_sale: Option<BillDate>,
    pub buy_rate: Money,
    pub locked_value: Money,
}

/// The Reports screen cutoff: `shiftDate(today, -30)`; stock last sold before it is dead.
///
/// # Errors
/// Rejects dates whose cutoff would fall before the representable calendar.
pub fn dead_stock_cutoff(today: BillDate) -> Result<BillDate, ConfirmationError> {
    crate::confirmation::dashboard::windows::before(today, 30)
        .map_err(|_| ConfirmationError::InvalidDraft)
}

impl ConfirmationFixture {
    /// Projects stock last sold strictly before an already-resolved calendar cutoff.
    /// No clock or timezone conversion is performed. Ties preserve catalog order.
    ///
    /// # Errors
    /// Denies Managers and rejects inconsistent sale state or overflowing values.
    pub fn dead_stock_report(
        &self,
        role: Role,
        cutoff: BillDate,
    ) -> Result<Vec<DeadStockRow>, ConfirmationError> {
        if role != Role::Owner {
            return Err(ConfirmationError::AccessDenied);
        }
        let mut dates = BTreeMap::new();
        for (id, (review, _, _)) in &self.current_sales {
            if self
                .lifecycle
                .get(id)
                .ok_or(ConfirmationError::InvalidDraft)?
                .0
            {
                continue;
            }
            let Some(date) = review.draft.bill_date() else {
                continue;
            };
            let items = self
                .posted_sale_items
                .get(id)
                .ok_or(ConfirmationError::InvalidDraft)?;
            for item in items {
                dates
                    .entry(item.product_id.value())
                    .and_modify(|prior: &mut BillDate| {
                        if date.parts() > prior.parts() {
                            *prior = date;
                        }
                    })
                    .or_insert(date);
            }
        }
        let mut rows = Vec::new();
        for (product, stock, item, buy_rate) in self.catalog.dead_stock_catalog() {
            let last_sale = dates.get(&product.value()).copied();
            // `onHand > 0`: stock below zero is not dead stock.
            if stock.is_out() || last_sale.is_some_and(|date| date.parts() >= cutoff.parts()) {
                continue;
            }
            let numerator = i128::from(buy_rate.minor_units()) * i128::from(stock.pieces);
            let pack = i128::from(stock.pack.get());
            let value = i64::try_from((numerator + pack / 2) / pack)
                .map_err(|_| ConfirmationError::Overflow)?;
            rows.push(DeadStockRow {
                product,
                item: item.map(str::to_owned),
                on_hand: stock.packets(),
                last_sale,
                buy_rate,
                locked_value: Money::from_minor_units(value),
            });
        }
        rows.sort_by_key(|row| std::cmp::Reverse(row.locked_value.minor_units()));
        rows.truncate(15);
        Ok(rows)
    }
}

#[cfg(test)]
mod cutoff_tests {
    use super::dead_stock_cutoff;
    use crate::BillDate;

    #[test]
    fn cutoff_is_thirty_calendar_days_back() {
        let day = |y, m, d| BillDate::new(y, m, d).unwrap();
        assert_eq!(dead_stock_cutoff(day(2025, 3, 1)), Ok(day(2025, 1, 30)));
        assert_eq!(dead_stock_cutoff(day(2024, 3, 30)), Ok(day(2024, 2, 29)));
        assert_eq!(dead_stock_cutoff(day(2025, 1, 15)), Ok(day(2024, 12, 16)));
    }
}
