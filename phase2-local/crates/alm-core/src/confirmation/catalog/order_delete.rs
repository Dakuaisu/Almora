//! E5 (L6342-6356): a deleted purchase order's goods leave stock as if they were never received.
//! Each receipt's lot gives up what it holds; the pieces live bills took from it become those
//! lines' short pieces at the cost they were sold at, the line frozen as a cancel's restore
//! freezes one it moves, so every bill keeps its cost and profit; what customers returned into it
//! is theirs, not the order's, and moves to a lot of its own (DEC-044); the pieces a lower count
//! took go to the count's shortage; then the other lots cover the shortages. The lot stays, empty
//! and without a cost, for the cancelled bills that point at it: no shortage is priced at its
//! rate, as the HTML's order takes its lots with it.
use super::{Catalog, ConfirmationError, DraftId, Lot, LotSource};

impl Catalog {
    /// The product and lot a receipt made.
    pub(in crate::confirmation) fn lot_from(&self, source: LotSource) -> Option<(u64, usize)> {
        self.products.iter().find_map(|(&id, product)| {
            (product.lots.iter())
                .position(|lot| lot.source == Some(source))
                .map(|index| (id, index))
        })
    }

    /// `lots` in the order's line and receipt order; `place` is a bill's place in posting order
    /// and whether it is live.
    pub(in crate::confirmation) fn stage_order_delete(
        &self,
        lots: &[(u64, usize)],
        place: &dyn Fn(DraftId) -> Option<(u64, bool)>,
    ) -> Result<Self, ConfirmationError> {
        let mut staged = self.clone();
        for &(product, index) in lots {
            let lot = (staged.products.get(&product))
                .and_then(|item| item.lots.get(index))
                .cloned()
                .ok_or(ConfirmationError::InvalidDraft)?;
            let first = lot.first.ok_or(ConfirmationError::InvalidDraft)?;
            let mut on_lot = Vec::new();
            for (&(sale, line, p, l), &(pieces, cost)) in &staged.allocations.records {
                if p == product && l == index {
                    let (invoice, live) = place(sale).ok_or(ConfirmationError::InvalidDraft)?;
                    on_lot.push((invoice, line, sale, live, pieces, cost));
                }
            }
            on_lot.sort_unstable();
            let live = (on_lot.iter())
                .filter(|(_, _, _, live, ..)| *live)
                .try_fold(0_i64, |sum, held| sum.checked_add(held.4))
                .ok_or(ConfirmationError::Overflow)?;
            let counted = u32::try_from(i64::from(first) - i64::from(lot.remaining) - live)
                .map_err(|_| ConfirmationError::InvalidDraft)?;
            for &(_, line, sale, live, pieces, _) in &on_lot {
                if pieces <= 0 || !live {
                    continue;
                }
                staged.freeze_line(sale, line);
                staged
                    .allocations
                    .records
                    .remove(&(sale, line, product, index));
                let pieces = u32::try_from(pieces).map_err(|_| ConfirmationError::Overflow)?;
                staged.add_short((sale, line, product), pieces, lot.unit_cost.unwrap_or(0))?;
            }
            let item =
                (staged.products.get_mut(&product)).ok_or(ConfirmationError::InvalidDraft)?;
            for (_, line, sale, live, pieces, cost) in on_lot {
                if pieces > 0 {
                    continue;
                }
                let back = u32::try_from(pieces.unsigned_abs())
                    .map_err(|_| ConfirmationError::Overflow)?;
                let records = &mut staged.allocations.records;
                records.remove(&(sale, line, product, index));
                records.insert((sale, line, product, item.lots.len()), (pieces, cost));
                item.lots.push(Lot {
                    remaining: if live { back } else { 0 },
                    first: Some(back),
                    source: Some(LotSource::Return),
                    ..lot.clone()
                });
            }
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
