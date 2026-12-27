//! DEC-041: a bill is never refused for lack of stock. Pieces beyond the lots are short: the
//! line holds them as a short entry, costed as `fifoCostOf` costs a shortfall (L1290-1299),
//! and the product's stock goes below zero. Pieces that reach the lots (a receipt, a count
//! that raises stock, or pieces a cancel or an edit gives back) cover the shortage first,
//! a count's own and then each line's oldest first; a covered piece becomes the line's piece
//! of that lot, so a later cancel returns it there.
use std::collections::BTreeSet;

use super::piece_accounting::piece_cost;
use super::{Catalog, ConfirmationError, DraftId, Product, Short};

impl Product {
    /// The shortfall's cost per packet: the last buy price, else the newest lot's rate, else 0.
    /// The HTML gives a lot without a rate the average cost; here only unknown openings, counts
    /// from before DEC-042 and a deleted order's lots have none, and they are passed over.
    pub(super) fn short_unit(&self) -> i64 {
        let buy = self.pricing.buy().minor_units();
        if buy > 0 {
            return buy;
        }
        self.fifo_lot_indices()
            .into_iter()
            .rev()
            .find_map(|index| self.lots[index].unit_cost)
            .unwrap_or(0)
    }
}

impl Catalog {
    /// Adds `pieces` beyond the lots to the line's short entry (a new one is the newest).
    pub(super) fn add_short(
        &mut self,
        key: (DraftId, usize, u64),
        pieces: u32,
        unit: i64,
    ) -> Result<(), ConfirmationError> {
        let allocations = &mut self.allocations;
        match allocations.shorts.get_mut(&key) {
            Some(short) if short.open => {
                short.pieces = short
                    .pieces
                    .checked_add(pieces)
                    .ok_or(ConfirmationError::Overflow)?;
            }
            Some(_) => return Err(ConfirmationError::InvalidDraft),
            None => {
                let seq = allocations.next_short;
                allocations.next_short = seq.checked_add(1).ok_or(ConfirmationError::Overflow)?;
                allocations.shorts.insert(
                    key,
                    Short {
                        pieces,
                        unit,
                        seq,
                        open: true,
                    },
                );
            }
        }
        Ok(())
    }

    /// Covers the product's shortage from what its lots hold, oldest lot first.
    pub(super) fn settle(&mut self, product: u64) -> Result<(), ConfirmationError> {
        let Self {
            products,
            allocations,
            ..
        } = self;
        let item = products
            .get_mut(&product)
            .ok_or(ConfirmationError::InvalidDraft)?;
        let order = item.fifo_lot_indices();
        let take = |wanted: u32, item: &mut Product| -> Option<(usize, u32)> {
            let index = order
                .iter()
                .copied()
                .find(|&index| item.lots[index].remaining > 0)?;
            let lot = &mut item.lots[index];
            let taken = wanted.min(lot.remaining);
            lot.remaining -= taken;
            Some((index, taken))
        };
        while item.count_short > 0 {
            let Some((_, taken)) = take(item.count_short, item) else {
                return Ok(());
            };
            item.count_short -= taken;
        }
        let mut open: Vec<_> = allocations
            .shorts
            .iter()
            .filter(|((_, _, p), short)| *p == product && short.open)
            .map(|(&key, short)| (short.seq, key))
            .collect();
        open.sort_unstable();
        for (_, key @ (sale, line, _)) in open {
            while let Some(short) = allocations.shorts.get_mut(&key) {
                let Some((index, taken)) = take(short.pieces, item) else {
                    return Ok(());
                };
                short.pieces -= taken;
                if short.pieces == 0 {
                    allocations.shorts.remove(&key);
                }
                let lot = &item.lots[index];
                let entry = allocations
                    .records
                    .entry((sale, line, product, index))
                    .or_insert((0, Some(0)));
                entry.0 = entry
                    .0
                    .checked_add(taken)
                    .ok_or(ConfirmationError::Overflow)?;
                entry.1 = match (entry.1, lot.unit_cost) {
                    (Some(_), Some(unit)) => Some(piece_cost(unit, entry.0, lot.pack)?),
                    _ => None,
                };
            }
        }
        Ok(())
    }

    /// [`Self::settle`] for each product, in product order.
    pub(super) fn settle_all(
        &mut self,
        products: impl IntoIterator<Item = u64>,
    ) -> Result<(), ConfirmationError> {
        for product in products.into_iter().collect::<BTreeSet<_>>() {
            self.settle(product)?;
        }
        Ok(())
    }

    /// The line's short pieces and their cost per packet.
    pub(super) fn line_short(&self, sale: DraftId, line: usize) -> Option<(u32, i64)> {
        self.allocations
            .shorts
            .range((sale, line, 0)..=(sale, line, u64::MAX))
            .next()
            .map(|(_, short)| (short.pieces, short.unit))
    }

    /// The sale's short entries, open or closed.
    pub(super) fn sale_shorts(&self, sale: DraftId) -> Vec<((DraftId, usize, u64), Short)> {
        self.allocations
            .shorts
            .range((sale, 0, 0)..=(sale, usize::MAX, u64::MAX))
            .map(|(&key, &short)| (key, short))
            .collect()
    }
}
