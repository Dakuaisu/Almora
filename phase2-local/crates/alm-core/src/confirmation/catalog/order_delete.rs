//! E5 (L6342-6356): a deleted purchase order's goods leave stock as if they were never received.
//! Each receipt's lot gives up what it holds; the pieces live bills took from it become those
//! lines' short pieces at the cost they were sold at, the line frozen as a cancel's restore
//! freezes one it moves, so every bill keeps its cost and profit; the pieces a lower count took
//! go to the count's shortage; then the other lots cover the shortages. The lot stays, empty and
//! without a cost, for the cancelled bills that point at it: no shortage is priced at its rate,
//! as the HTML's order takes its lots with it.
use super::{Catalog, ConfirmationError, LotSource};
use crate::DraftId;

impl Catalog {
    /// The product and lot a receipt made.
    pub(in crate::confirmation) fn lot_from(&self, source: LotSource) -> Option<(u64, usize)> {
        self.products.iter().find_map(|(&id, product)| {
            (product.lots.iter())
                .position(|lot| lot.source == Some(source))
                .map(|index| (id, index))
        })
    }

    /// `lots` in the order's line and receipt order; `posted` gives a live bill its place in
    /// posting order, and a cancelled one `None`.
    pub(in crate::confirmation) fn stage_order_delete(
        &self,
        lots: &[(u64, usize)],
        posted: impl Fn(DraftId) -> Option<u64>,
    ) -> Result<Self, ConfirmationError> {
        let mut staged = self.clone();
        for &(product, index) in lots {
            let lot = (staged.products.get(&product))
                .and_then(|item| item.lots.get(index))
                .ok_or(ConfirmationError::InvalidDraft)?;
            let (remaining, unit) = (lot.remaining, lot.unit_cost.unwrap_or(0));
            let first = lot.first.ok_or(ConfirmationError::InvalidDraft)?;
            let mut held: Vec<_> = (staged.allocations.records.iter())
                .filter(|&(&(_, _, p, l), _)| p == product && l == index)
                .filter_map(|(&(sale, line, ..), &(pieces, _))| {
                    posted(sale).map(|place| (place, line, sale, pieces))
                })
                .collect();
            held.sort_unstable();
            let live = (held.iter())
                .try_fold(0_u32, |sum, held| sum.checked_add(held.3))
                .ok_or(ConfirmationError::Overflow)?;
            let counted = (first.checked_sub(remaining))
                .and_then(|left| left.checked_sub(live))
                .ok_or(ConfirmationError::InvalidDraft)?;
            for (_, line, sale, pieces) in held {
                staged
                    .allocations
                    .records
                    .remove(&(sale, line, product, index));
                (staged.allocations.line_units.entry((sale, line)))
                    .or_insert_with(|| self.first_frozen_unit(sale, line));
                staged.add_short((sale, line, product), pieces, unit)?;
            }
            let item =
                (staged.products.get_mut(&product)).ok_or(ConfirmationError::InvalidDraft)?;
            item.stock =
                (item.stock.checked_sub(i64::from(first))).ok_or(ConfirmationError::Overflow)?;
            item.lots[index].remaining = 0;
            item.lots[index].unit_cost = None;
            item.count_short =
                (item.count_short.checked_add(counted)).ok_or(ConfirmationError::Overflow)?;
        }
        staged.settle_all(lots.iter().map(|&(product, _)| product))?;
        Ok(staged)
    }
}
