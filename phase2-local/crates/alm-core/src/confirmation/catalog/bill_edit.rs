//! Stock, lots and frozen costs of a whole-bill edit (HTML `saveBill` on an edited bill,
//! L4038-4074): a kept line keeps its frozen unit cost and pack, a new line is costed FIFO at
//! save time. Pieces stay lot-exact: what a line gives back returns to its own lots, or to the
//! shortage when it was short (DEC-041), and what a return no longer brings leaves the lots it
//! went into (DEC-044).
use std::collections::BTreeSet;
use std::num::NonZeroU32;

use super::returns::Posted;
use super::{Catalog, ConfirmationError, piece_accounting};
use crate::{BillDate, DraftId};

/// One line of the edited bill (ordinary lines, then each crate row's components): the posted
/// line it keeps, if any, its product, pieces (below zero, returned) and pack.
pub(in crate::confirmation) struct EditedDemand {
    pub keep: Option<usize>,
    pub product: u64,
    pub pieces: i64,
    pub pack: NonZeroU32,
}

/// The posted bill, how many lines it held, and its new date and lines.
pub(in crate::confirmation) struct EditedBill<'a> {
    pub sale: DraftId,
    pub posted: usize,
    pub date: BillDate,
    pub lines: &'a [EditedDemand],
}

fn count(pieces: i64) -> Result<u32, ConfirmationError> {
    u32::try_from(pieces.unsigned_abs()).map_err(|_| ConfirmationError::Overflow)
}

impl Catalog {
    /// Every posted line the edit drops gives its pieces back, and a kept line gives back what
    /// it no longer needs (short pieces, then its newest lots); then dropped returns, and what a
    /// kept one no longer brings, leave their lots; then, in the edited order, a kept line takes
    /// what it needs more and a new line takes all of its pieces, oldest lot first and the rest
    /// short, or returns them. Every line is frozen afterwards, as an edit freezes them.
    pub(in crate::confirmation) fn stage_bill_edit(
        &self,
        bill: EditedBill<'_>,
        place: Posted<'_>,
    ) -> Result<Self, ConfirmationError> {
        let EditedBill {
            sale,
            posted,
            date,
            lines,
        } = bill;
        let mut kept = BTreeSet::new();
        for line in lines {
            if let Some(old) = line.keep
                && (old >= posted || !kept.insert(old))
            {
                return Err(ConfirmationError::InvalidDraft);
            }
        }
        let a = &self.allocations;
        let mut staged = self.clone();
        let records: Vec<_> = a
            .records
            .range((sale, 0, 0, 0)..)
            .take_while(|((s, ..), _)| *s == sale)
            .map(|(&key, &value)| (key, value))
            .collect();
        let shorts = self.sale_shorts(sale);
        let s = &mut staged.allocations;
        for (key, _) in &records {
            s.records.remove(key);
        }
        for (key, _) in &shorts {
            s.shorts.remove(key);
        }
        for old in 0..posted {
            s.packs.remove(&(sale, old));
            s.line_bases.remove(&(sale, old));
            s.line_units.remove(&(sale, old));
        }
        for &((_, old, product, lot), (quantity, _)) in &records {
            if quantity > 0 && !kept.contains(&old) {
                staged.return_to_lot(product, lot, count(quantity)?)?;
            }
        }
        for &((_, old, product), short) in &shorts {
            if kept.contains(&old) {
                continue;
            }
            let item = staged
                .products
                .get_mut(&product)
                .ok_or(ConfirmationError::InvalidDraft)?;
            item.stock = item
                .stock
                .checked_add(i64::from(short.pieces))
                .ok_or(ConfirmationError::Overflow)?;
        }
        let mut frozen = Vec::with_capacity(lines.len());
        for (new, line) in lines.iter().enumerate() {
            let Some(old) = line.keep else {
                frozen.push(None);
                continue;
            };
            let mut product = None;
            for &((_, l, p, lot), value) in &records {
                if l == old {
                    product = Some(p);
                    staged
                        .allocations
                        .records
                        .insert((sale, new, p, lot), value);
                }
            }
            for &((_, l, p), short) in &shorts {
                if l == old {
                    product = Some(p);
                    staged.allocations.shorts.insert((sale, new, p), short);
                }
            }
            if product != Some(line.product) {
                return Err(ConfirmationError::InvalidDraft);
            }
            let pieces = self.line_pieces(sale, old);
            let unit = match a.line_units.get(&(sale, old)) {
                Some(unit) => *unit,
                None => self.first_frozen_unit(sale, old),
            };
            let pack = a
                .packs
                .get(&(sale, old))
                .copied()
                .ok_or(ConfirmationError::InvalidDraft)?;
            staged.allocations.packs.insert((sale, new), pack);
            if let Some(basis) = a.line_bases.get(&(sale, old)) {
                staged.allocations.line_bases.insert((sale, new), *basis);
            }
            staged.allocations.line_units.insert((sale, new), unit);
            let fewer = pieces.max(0) - line.pieces.max(0);
            if fewer > 0 {
                staged.release(sale, new, line.product, count(fewer)?)?;
            }
            frozen.push(Some((pieces, unit)));
        }
        for &((_, old, product, lot), (quantity, _)) in &records {
            if quantity < 0 && !kept.contains(&old) {
                staged.draw(product, lot, count(quantity)?, place)?;
            }
        }
        for (new, (line, frozen)) in lines.iter().zip(&frozen).enumerate() {
            let fewer = frozen.map_or(0, |(was, _)| line.pieces.min(0) - was.min(0));
            if fewer > 0 {
                staged.take_back((sale, new), line.product, count(fewer)?, place)?;
            }
        }
        let mut total = Some(0_i64);
        for (new, (line, frozen)) in lines.iter().zip(frozen).enumerate() {
            let cost = match frozen {
                Some((was, unit)) => {
                    let sold = line.pieces.max(0) - was.max(0);
                    if sold > 0 {
                        let pack = staged.line_pack(sale, new);
                        staged.take(sale, new, line.product, count(sold)?, pack)?;
                    }
                    let back = was.min(0) - line.pieces.min(0);
                    if back > 0 {
                        staged.give_back((sale, new), line.product, count(back)?, Some(date))?;
                    }
                    match (staged.allocations.line_bases.get(&(sale, new)), unit) {
                        (Some(basis), _) => {
                            Some(piece_accounting::scaled_basis(*basis, line.pieces)?)
                        }
                        (None, Some(unit)) => Some(
                            unit.checked_mul(line.pieces)
                                .ok_or(ConfirmationError::Overflow)?,
                        ),
                        (None, None) => None,
                    }
                }
                None => {
                    staged.allocations.packs.insert((sale, new), line.pack);
                    let cost = staged.move_line(
                        (sale, new),
                        line.product,
                        (line.pieces, line.pack),
                        Some(date),
                    )?;
                    let unit = cost.and_then(|cost| super::line_edit::unit_cost(cost, line.pieces));
                    staged.allocations.line_units.insert((sale, new), unit);
                    cost
                }
            };
            total = match (total, cost) {
                (Some(sum), Some(cost)) => {
                    Some(sum.checked_add(cost).ok_or(ConfirmationError::Overflow)?)
                }
                _ => None,
            };
        }
        staged.allocations.sale_costs.insert(sale, total);
        staged.settle_all(
            records
                .iter()
                .map(|&((_, _, product, _), _)| product)
                .chain(shorts.iter().map(|&((_, _, product), _)| product))
                .chain(lines.iter().map(|line| line.product)),
        )?;
        Ok(staged)
    }

    /// Puts `pieces` of a bill's line back into the lot they were taken from.
    pub(super) fn return_to_lot(
        &mut self,
        product: u64,
        index: usize,
        pieces: u32,
    ) -> Result<(), ConfirmationError> {
        let item = self
            .products
            .get_mut(&product)
            .ok_or(ConfirmationError::InvalidDraft)?;
        item.stock = item
            .stock
            .checked_add(i64::from(pieces))
            .ok_or(ConfirmationError::Overflow)?;
        let lot = item
            .lots
            .get_mut(index)
            .ok_or(ConfirmationError::InvalidDraft)?;
        lot.remaining = lot
            .remaining
            .checked_add(pieces)
            .ok_or(ConfirmationError::Overflow)?;
        Ok(())
    }
}
