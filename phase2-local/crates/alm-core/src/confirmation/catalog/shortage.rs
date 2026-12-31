//! DEC-041: a bill is never refused for lack of stock. Pieces beyond the lots are short: the
//! line holds them as a short entry, costed as `fifoCostOf` costs a shortfall (L1290-1299),
//! and the product's stock goes below zero. Pieces that reach the lots (a receipt, a count that
//! raises stock, a return, or pieces a cancel or an edit gives back) cover the shortage first,
//! a count's own and then each line's oldest first; a covered piece becomes the line's piece
//! of that lot, so a later cancel returns it there.
use std::collections::BTreeSet;
use std::num::NonZeroU32;

use super::piece_accounting::piece_cost;
use super::{AllocationState, Catalog, ConfirmationError, DraftId, Lot, Product, Short};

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

impl AllocationState {
    /// Moves a line's pieces of one lot by `delta`, costed at the lot's rate; at zero the line
    /// holds nothing of it.
    pub(super) fn shift(
        &mut self,
        key: (DraftId, usize, u64, usize),
        delta: i64,
        lot: &Lot,
    ) -> Result<(), ConfirmationError> {
        let (pieces, cost) = self.records.get(&key).copied().unwrap_or((0, Some(0)));
        let pieces = pieces
            .checked_add(delta)
            .ok_or(ConfirmationError::Overflow)?;
        if pieces == 0 {
            self.records.remove(&key);
            return Ok(());
        }
        let cost = match (cost, lot.unit_cost) {
            (Some(_), Some(unit)) => Some(piece_cost(unit, pieces, lot.pack)?),
            _ => None,
        };
        self.records.insert(key, (pieces, cost));
        Ok(())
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
                allocations.shift((sale, line, product, index), i64::from(taken), lot)?;
            }
        }
        Ok(())
    }

    /// The shortage in the order it is covered: the count's own, then each line's, oldest first.
    /// Each part keeps its cost per packet and pack; neighbours alike are one.
    pub(super) fn owed(
        &self,
        product: u64,
    ) -> Result<Vec<(i64, NonZeroU32, u32)>, ConfirmationError> {
        let item = self
            .products
            .get(&product)
            .ok_or(ConfirmationError::InvalidDraft)?;
        let mut open: Vec<_> = self
            .allocations
            .shorts
            .iter()
            .filter(|((_, _, p), short)| *p == product && short.open)
            .map(|(&(sale, line, _), short)| (short.seq, sale, line, *short))
            .collect();
        open.sort_unstable_by_key(|(seq, ..)| *seq);
        let mut owed = vec![(item.short_unit(), item.pack, item.count_short)];
        for (_, sale, line, short) in open {
            let pack = self.line_pack(sale, line);
            match owed.last_mut() {
                Some(last) if (last.0, last.1) == (short.unit, pack) => {
                    last.2 = last
                        .2
                        .checked_add(short.pieces)
                        .ok_or(ConfirmationError::Overflow)?;
                }
                _ => owed.push((short.unit, pack, short.pieces)),
            }
        }
        owed.retain(|(_, _, pieces)| *pieces != 0);
        Ok(owed)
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
