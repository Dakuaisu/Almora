//! DEC-044: a line below zero is goods that come back. Its pieces go into the lots, held as the
//! line's allocations below zero: first a lot of their own for what the shortage was owed, at
//! what those short pieces were costed; then the lots sold last, up to what was first in each
//! (the HTML's `lotsFor` un-sells them so); the rest, more than was ever sold, as a lot of its
//! own at the shortage's cost that day. The line's cost is the value put back, below zero, so
//! stock value and profit add up. Undoing a return takes its pieces out again: what later bills
//! took of them turns short on those bills, which keep their cost.
use std::num::NonZeroU32;

use super::piece_accounting::{CostFraction, scaled_basis};
use super::{Catalog, ConfirmationError, DraftId, Lot, LotSource, Product, SaleLine};
use crate::BillDate;
use crate::confirmation::{PieceDemand, Review};

/// A live bill's place in posting order; `None` for a cancelled one, whose pieces are back.
pub(in crate::confirmation) type Posted<'a> = &'a dyn Fn(DraftId) -> Option<u64>;

impl Lot {
    /// The pieces that left the lot and may come back to it. A return's own lot and a deleted
    /// order's take none, nor does one from before its first pieces were kept.
    fn room(&self) -> u32 {
        match (self.source, self.first, self.unit_cost) {
            (Some(LotSource::Return), ..) | (_, None, _) => 0,
            (Some(LotSource::Receipt { .. }), _, None) => 0,
            (_, Some(first), _) => first.saturating_sub(self.remaining),
        }
    }
}

impl Catalog {
    fn item(&mut self, product: u64) -> Result<&mut Product, ConfirmationError> {
        self.products
            .get_mut(&product)
            .ok_or(ConfirmationError::InvalidDraft)
    }

    /// Puts `pieces` that `line` returned into the lots, on the bill's `date`; the exact value put
    /// back, `None` when a lot's cost is unknown.
    pub(super) fn give_back(
        &mut self,
        (sale, line): SaleLine,
        product: u64,
        pieces: u32,
        date: Option<BillDate>,
    ) -> Result<Option<CostFraction>, ConfirmationError> {
        self.settle(product)?;
        let item = self.item(product)?;
        item.stock = item
            .stock
            .checked_add(i64::from(pieces))
            .ok_or(ConfirmationError::Overflow)?;
        let (unit, pack) = (item.short_unit(), item.pack);
        let mut cost = Some(CostFraction::zero());
        let mut left = pieces;
        for (unit, pack, owed) in self.owed(product)? {
            let part = left.min(owed);
            if part == 0 {
                break;
            }
            self.open_return((sale, line), product, part, (unit, pack, date))?;
            if let Some(cost) = cost.as_mut() {
                cost.add(unit, i64::from(part), pack)?;
            }
            left -= part;
        }
        self.settle(product)?;
        let Self {
            products,
            allocations,
            ..
        } = self;
        let item = products
            .get_mut(&product)
            .ok_or(ConfirmationError::InvalidDraft)?;
        for index in item.fifo_lot_indices().into_iter().rev() {
            let lot = &mut item.lots[index];
            let part = left.min(lot.room());
            if part == 0 {
                continue;
            }
            lot.remaining += part;
            left -= part;
            allocations.shift((sale, line, product, index), -i64::from(part), lot)?;
            cost = match (cost, lot.unit_cost) {
                (Some(mut cost), Some(unit)) => {
                    cost.add(unit, i64::from(part), lot.pack)?;
                    Some(cost)
                }
                _ => None,
            };
        }
        if left != 0 {
            self.open_return((sale, line), product, left, (unit, pack, date))?;
            if let Some(cost) = cost.as_mut() {
                cost.add(unit, i64::from(left), pack)?;
            }
        }
        Ok(cost)
    }

    /// A lot of the line's own for `pieces` it returned.
    fn open_return(
        &mut self,
        (sale, line): SaleLine,
        product: u64,
        pieces: u32,
        (unit, pack, date): (i64, NonZeroU32, Option<BillDate>),
    ) -> Result<(), ConfirmationError> {
        let item = self.item(product)?;
        let lot = Lot {
            remaining: pieces,
            pack,
            unit_cost: Some(unit),
            date,
            first: Some(pieces),
            source: Some(LotSource::Return),
        };
        let index = item.lots.len();
        item.lots.push(lot.clone());
        self.allocations
            .shift((sale, line, product, index), -i64::from(pieces), &lot)
    }

    /// Takes `pieces` that a return put into a lot out of it. What it no longer holds later bills
    /// took: their lines turn short at the lot's rate, newest bill first, and keep their cost; what
    /// a count took is the count's shortage. The caller settles.
    pub(super) fn draw(
        &mut self,
        product: u64,
        index: usize,
        pieces: u32,
        posted: Posted<'_>,
    ) -> Result<(), ConfirmationError> {
        let item = self.item(product)?;
        item.stock = item
            .stock
            .checked_sub(i64::from(pieces))
            .ok_or(ConfirmationError::Overflow)?;
        let lot = item
            .lots
            .get_mut(index)
            .ok_or(ConfirmationError::InvalidDraft)?;
        let held = pieces.min(lot.remaining);
        lot.remaining -= held;
        let lot = lot.clone();
        let mut left = pieces - held;
        if left == 0 {
            return Ok(());
        }
        let mut holders: Vec<_> = self
            .allocations
            .records
            .iter()
            .filter(|&(&(_, _, p, l), &(pieces, _))| p == product && l == index && pieces > 0)
            .filter_map(|(&(sale, line, ..), &(pieces, _))| {
                posted(sale).map(|place| (place, line, sale, pieces))
            })
            .collect();
        holders.sort_unstable();
        for (_, line, sale, pieces) in holders.into_iter().rev() {
            let part = left.min(u32::try_from(pieces).map_err(|_| ConfirmationError::Overflow)?);
            self.freeze_line(sale, line);
            self.allocations
                .shift((sale, line, product, index), -i64::from(part), &lot)?;
            self.add_short((sale, line, product), part, lot.unit_cost.unwrap_or(0))?;
            left -= part;
            if left == 0 {
                return Ok(());
            }
        }
        let item = self.item(product)?;
        item.count_short = item
            .count_short
            .checked_add(left)
            .ok_or(ConfirmationError::Overflow)?;
        Ok(())
    }

    /// Takes back out of the lots `pieces` of a line's return, oldest lot first. The caller
    /// settles.
    pub(super) fn take_back(
        &mut self,
        (sale, line): SaleLine,
        product: u64,
        pieces: u32,
        posted: Posted<'_>,
    ) -> Result<(), ConfirmationError> {
        let mut left = pieces;
        for index in self.item(product)?.fifo_lot_indices() {
            let key = (sale, line, product, index);
            let put = match self.allocations.records.get(&key) {
                Some(&(put, _)) if put < 0 => put.unsigned_abs(),
                _ => continue,
            };
            let part = left.min(u32::try_from(put).map_err(|_| ConfirmationError::Overflow)?);
            let lot = self.item(product)?.lots[index].clone();
            self.allocations.shift(key, i64::from(part), &lot)?;
            self.draw(product, index, part, posted)?;
            left -= part;
            if left == 0 {
                return Ok(());
            }
        }
        Err(ConfirmationError::InvalidDraft)
    }

    /// A line whose pieces move keeps its cost: its unit cost is frozen, as a first edit freezes
    /// it.
    pub(super) fn freeze_line(&mut self, sale: DraftId, line: usize) {
        if !self.allocations.line_units.contains_key(&(sale, line)) {
            let unit = self.first_frozen_unit(sale, line);
            self.allocations.line_units.insert((sale, line), unit);
        }
    }

    /// [`Self::stage_sale`] for a bill with goods that come back, line by line as they stand, on
    /// a copy of the whole catalog: a return may cover what earlier bills are short.
    pub(super) fn stage_returns(
        &self,
        review: &Review,
        demands: &[PieceDemand],
    ) -> Result<Self, ConfirmationError> {
        let id = review.draft.id();
        let mut staged = self.clone();
        let mut total = Some(0_i64);
        for (line, demand) in demands.iter().enumerate() {
            staged.allocations.packs.insert((id, line), demand.pack());
            let cost = staged.move_line(
                (id, line),
                demand.product().value(),
                (demand.pieces(), demand.pack()),
                review.draft.bill_date(),
            )?;
            total = match (total, cost) {
                (Some(sum), Some(cost)) => {
                    Some(sum.checked_add(cost).ok_or(ConfirmationError::Overflow)?)
                }
                _ => None,
            };
        }
        staged.allocations.sale_costs.insert(id, total);
        Ok(staged)
    }

    /// Takes a new line's pieces from the lots, or puts what it returns into them; its cost.
    pub(super) fn move_line(
        &mut self,
        (sale, line): SaleLine,
        product: u64,
        (moved, pack): (i64, NonZeroU32),
        date: Option<BillDate>,
    ) -> Result<Option<i64>, ConfirmationError> {
        let pieces =
            u32::try_from(moved.unsigned_abs()).map_err(|_| ConfirmationError::Overflow)?;
        let fraction = if moved > 0 {
            self.take(sale, line, product, pieces, pack)?
        } else {
            self.give_back((sale, line), product, pieces, date)?
        };
        let Some(fraction) = fraction else {
            return Ok(None);
        };
        let basis = fraction.basis(pieces);
        self.allocations.line_bases.insert((sale, line), basis);
        scaled_basis(basis, moved).map(Some)
    }
}
