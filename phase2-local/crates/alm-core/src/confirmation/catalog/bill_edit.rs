//! Stock, lots and frozen costs of a whole-bill edit (HTML `saveBill` on an edited bill,
//! L4038-4074): a kept line keeps its frozen unit cost and pack, a new line is costed FIFO at
//! save time. Pieces stay lot-exact: what a line gives back returns to its own lots, or to the
//! shortage when it was short (DEC-041).
use std::collections::BTreeSet;
use std::num::NonZeroU32;

use super::{Catalog, ConfirmationError, piece_accounting};
use crate::DraftId;

/// One line of the edited bill (ordinary lines, then each crate row's components): the posted
/// line it keeps, if any, its product, pieces and pack.
pub(in crate::confirmation) struct EditedDemand {
    pub keep: Option<usize>,
    pub product: u64,
    pub pieces: u32,
    pub pack: NonZeroU32,
}

impl Catalog {
    /// Every posted line the edit drops gives its pieces back, and a kept line gives back what
    /// it no longer needs (short pieces, then its newest lots); then, in the edited order, a kept
    /// line takes what it needs more and a new line takes all of its pieces, oldest lot first and
    /// the rest short. Every line is frozen afterwards, as an edit freezes them.
    pub(in crate::confirmation) fn stage_bill_edit(
        &self,
        sale: DraftId,
        posted: usize,
        lines: &[EditedDemand],
    ) -> Result<Self, ConfirmationError> {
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
            if kept.contains(&old) {
                continue;
            }
            let item = staged
                .products
                .get_mut(&product)
                .ok_or(ConfirmationError::InvalidDraft)?;
            item.stock = item
                .stock
                .checked_add(i64::from(quantity))
                .ok_or(ConfirmationError::Overflow)?;
            let layer = item
                .lots
                .get_mut(lot)
                .ok_or(ConfirmationError::InvalidDraft)?;
            layer.remaining = layer
                .remaining
                .checked_add(quantity)
                .ok_or(ConfirmationError::Overflow)?;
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
            if line.pieces < pieces {
                staged.release(sale, new, line.product, pieces - line.pieces)?;
            }
            frozen.push(Some((pieces, unit)));
        }
        let mut total = Some(0_i64);
        for (new, (line, frozen)) in lines.iter().zip(frozen).enumerate() {
            let cost = match frozen {
                Some((pieces, unit)) => {
                    if line.pieces > pieces {
                        let pack = staged.line_pack(sale, new);
                        staged.take(sale, new, line.product, line.pieces - pieces, pack)?;
                    }
                    match (staged.allocations.line_bases.get(&(sale, new)), unit) {
                        (Some(basis), _) => {
                            Some(piece_accounting::scaled_basis(*basis, line.pieces)?)
                        }
                        (None, Some(unit)) => Some(
                            unit.checked_mul(i64::from(line.pieces))
                                .ok_or(ConfirmationError::Overflow)?,
                        ),
                        (None, None) => None,
                    }
                }
                None => {
                    let taken = staged.take(sale, new, line.product, line.pieces, line.pack)?;
                    let s = &mut staged.allocations;
                    s.packs.insert((sale, new), line.pack);
                    match taken {
                        Some(fraction) => {
                            let cost = fraction.rounded()?;
                            s.line_bases
                                .insert((sale, new), fraction.basis(line.pieces));
                            s.line_units.insert(
                                (sale, new),
                                super::line_edit::unit_cost(cost, line.pieces),
                            );
                            Some(cost)
                        }
                        None => {
                            s.line_units.insert((sale, new), None);
                            None
                        }
                    }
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
}
