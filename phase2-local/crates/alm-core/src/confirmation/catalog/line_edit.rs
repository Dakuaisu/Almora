//! In-place quantity edit of a posted bill line (legacy `editBill` → `saveBill`). Stock and lots
//! follow the new quantity: extra packets are taken oldest lot first, fewer packets go back to
//! this line's newest lots first. Profit keeps the line's frozen unit cost
//! (`costAtSale = round(cost / qty, 2)`) times the new quantity, as the HTML does.
use super::{Catalog, ConfirmationError};
use crate::DraftId;

/// Rounds `cost / qty` to whole paise, halves up (`Math.round`). A return's cost and pieces are
/// both below zero, so its unit cost is above.
pub(super) fn unit_cost(cost: i64, qty: i64) -> Option<i64> {
    let (cost, qty) = if qty < 0 { (-cost, -qty) } else { (cost, qty) };
    if qty == 0 {
        return None;
    }
    Some((cost * 2 + qty).div_euclid(qty * 2))
}

impl Catalog {
    /// Moves `line` of sale `sale` from `from` to `to` packets and refreezes the sale cost from
    /// the per-line frozen unit costs of `quantities` (every ordinary line, in order).
    pub(in crate::confirmation) fn stage_line_edit(
        &self,
        sale: DraftId,
        lines: &[(u64, u32, u32)],
    ) -> Result<Self, ConfirmationError> {
        let mut staged = self.clone();
        let mut total = Some(0_i64);
        for (line, &(product, from, to)) in lines.iter().enumerate() {
            let frozen = match self.allocations.line_units.get(&(sale, line)) {
                Some(unit) => *unit,
                None => self.first_frozen_unit(sale, line),
            };
            staged.allocations.line_units.insert((sale, line), frozen);
            if to > from {
                let pack = self.line_pack(sale, line);
                staged.take(sale, line, product, to - from, pack)?;
            } else if to < from {
                staged.release(sale, line, product, from - to)?;
            }
            total = match (total, frozen) {
                (Some(sum), Some(unit)) => {
                    let cost = match self.allocations.line_bases.get(&(sale, line)).copied() {
                        Some(basis) => super::piece_accounting::scaled_basis(basis, i64::from(to))?,
                        None => unit
                            .checked_mul(i64::from(to))
                            .ok_or(ConfirmationError::Overflow)?,
                    };
                    Some(sum.checked_add(cost).ok_or(ConfirmationError::Overflow)?)
                }
                _ => None,
            };
        }
        staged.allocations.sale_costs.insert(sale, total);
        staged.settle_all(lines.iter().map(|&(product, _, _)| product))?;
        Ok(staged)
    }

    /// The pack a posted line was taken in (one piece when unknown, as the movement registers).
    pub(super) fn line_pack(&self, sale: DraftId, line: usize) -> std::num::NonZeroU32 {
        self.allocations
            .packs
            .get(&(sale, line))
            .copied()
            .unwrap_or(std::num::NonZeroU32::MIN)
    }

    /// The unit cost a line not yet frozen freezes at: its frozen cost (as posted) per piece, as
    /// the SQL authority freezes `cost_minor`.
    pub(super) fn first_frozen_unit(&self, sale: DraftId, line: usize) -> Option<i64> {
        let pieces = self.line_pieces(sale, line);
        let cost = match self.allocations.line_bases.get(&(sale, line)) {
            Some(basis) => super::piece_accounting::scaled_basis(*basis, pieces).ok(),
            None => self.line_cost(sale, line),
        };
        cost.and_then(|cost| unit_cost(cost, pieces))
    }

    pub(super) fn line_cost(&self, sale: DraftId, line: usize) -> Option<i64> {
        let lots = self
            .allocations
            .records
            .range((sale, line, 0, 0)..)
            .take_while(|((s, l, _, _), _)| *s == sale && *l == line)
            .try_fold(0_i64, |sum, (_, (_, cost))| sum.checked_add((*cost)?))?;
        match self.line_short(sale, line) {
            Some((pieces, unit)) => {
                let pack = self.line_pack(sale, line);
                let short =
                    super::piece_accounting::piece_cost(unit, i64::from(pieces), pack).ok()?;
                lots.checked_add(short)
            }
            None => Some(lots),
        }
    }

    /// Takes `pieces` for `line` oldest lot first, and the rest short (DEC-041); the exact cost
    /// of what it took, `None` when a lot's cost is unknown.
    pub(super) fn take(
        &mut self,
        sale: DraftId,
        line: usize,
        product: u64,
        pieces: u32,
        pack: std::num::NonZeroU32,
    ) -> Result<Option<super::piece_accounting::CostFraction>, ConfirmationError> {
        let item = self
            .products
            .get_mut(&product)
            .ok_or(ConfirmationError::InvalidDraft)?;
        item.stock = item
            .stock
            .checked_sub(i64::from(pieces))
            .ok_or(ConfirmationError::Overflow)?;
        let mut cost = Some(super::piece_accounting::CostFraction::zero());
        let mut remaining = pieces;
        for lot_index in item.fifo_lot_indices() {
            let lot = &mut item.lots[lot_index];
            let taken = remaining.min(lot.remaining);
            if taken == 0 {
                continue;
            }
            lot.remaining -= taken;
            remaining -= taken;
            cost = match (cost, lot.unit_cost) {
                (Some(mut fraction), Some(unit)) => {
                    fraction.add(unit, i64::from(taken), lot.pack)?;
                    Some(fraction)
                }
                _ => None,
            };
            let entry = self
                .allocations
                .records
                .entry((sale, line, product, lot_index))
                .or_insert((0, Some(0)));
            entry.0 = entry
                .0
                .checked_add(i64::from(taken))
                .ok_or(ConfirmationError::Overflow)?;
            entry.1 = match (entry.1, lot.unit_cost) {
                (Some(_), Some(unit)) => Some(super::piece_accounting::piece_cost(
                    unit, entry.0, lot.pack,
                )?),
                _ => None,
            };
            if remaining == 0 {
                return Ok(cost);
            }
        }
        let unit = item.short_unit();
        if let Some(fraction) = cost.as_mut() {
            fraction.add(unit, i64::from(remaining), pack)?;
        }
        self.add_short((sale, line, product), remaining, unit)?;
        Ok(cost)
    }

    /// Gives back `pieces` of `line`, last taken first: its short pieces, then its newest lots.
    /// The caller settles the product.
    pub(super) fn release(
        &mut self,
        sale: DraftId,
        line: usize,
        product: u64,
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
        let mut remaining = pieces;
        if let Some(short) = self.allocations.shorts.get_mut(&(sale, line, product)) {
            let back = remaining.min(short.pieces);
            short.pieces -= back;
            remaining -= back;
            if short.pieces == 0 {
                self.allocations.shorts.remove(&(sale, line, product));
            }
        }
        if remaining == 0 {
            return Ok(());
        }
        let mut order = item.fifo_lot_indices();
        order.reverse();
        for lot_index in order {
            let key = (sale, line, product, lot_index);
            let Some(&(held, cost)) = self.allocations.records.get(&key) else {
                continue;
            };
            let back =
                remaining.min(u32::try_from(held).map_err(|_| ConfirmationError::InvalidDraft)?);
            let lot = &mut item.lots[lot_index];
            lot.remaining = lot
                .remaining
                .checked_add(back)
                .ok_or(ConfirmationError::Overflow)?;
            remaining -= back;
            let kept = held - i64::from(back);
            if kept == 0 {
                self.allocations.records.remove(&key);
            } else {
                let unit = lot.unit_cost;
                let cost = match (cost, unit) {
                    (Some(_), Some(unit)) => {
                        Some(super::piece_accounting::piece_cost(unit, kept, lot.pack)?)
                    }
                    _ => None,
                };
                self.allocations.records.insert(key, (kept, cost));
            }
            if remaining == 0 {
                return Ok(());
            }
        }
        Err(ConfirmationError::InvalidDraft)
    }
}

#[cfg(test)]
mod tests {
    use super::unit_cost;

    #[test]
    fn frozen_unit_cost_rounds_like_math_round() {
        assert_eq!(unit_cost(7_000, 1), Some(7_000));
        assert_eq!(unit_cost(1_001, 2), Some(501));
        assert_eq!(unit_cost(1_003, 3), Some(334));
        assert_eq!(unit_cost(-1_001, -2), Some(501));
        assert_eq!(unit_cost(5, 0), None);
    }
}
