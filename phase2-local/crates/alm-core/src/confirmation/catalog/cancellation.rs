use std::collections::BTreeMap;

use super::returns::Posted;
use super::{Catalog, ConfirmationError};
use crate::DraftId;

impl Catalog {
    /// Cancel gives every allocated piece back to the lot it came from, and the bill's short
    /// pieces back to the shortage (DEC-041); the lots then cover what other bills are short.
    /// Restore takes the same pieces back from those lots; what a lot no longer holds, and the
    /// bill's short pieces, are taken oldest lot first from what the product has left, the rest
    /// short. The allocations then name the lots used. What the bill returned leaves its lots on
    /// a cancel, also when it was sold again, and goes back into them first on a restore
    /// (DEC-044). The bill's frozen cost does not change (`costAtSale`); a line whose pieces
    /// moved has its unit cost frozen, as a first edit freezes it.
    pub(in crate::confirmation) fn stage_cancellation(
        &self,
        id: DraftId,
        cancel: bool,
        posted: Posted<'_>,
    ) -> Result<Self, ConfirmationError> {
        let held: Vec<_> = self
            .allocations
            .records
            .range((id, 0, 0, 0)..)
            .take_while(|((sale, ..), _)| *sale == id)
            .map(|(&key, &value)| (key, value))
            .collect();
        let shorts = self.sale_shorts(id);
        if held.is_empty() && shorts.is_empty() {
            return Err(ConfirmationError::InvalidDraft);
        }
        let count = |quantity: i64| {
            u32::try_from(quantity.unsigned_abs()).map_err(|_| ConfirmationError::Overflow)
        };
        let products = held
            .iter()
            .map(|&((_, _, product, _), _)| product)
            .chain(shorts.iter().map(|&((_, _, product), _)| product));
        let mut staged = self.clone();
        if cancel {
            for &((_, _, product, lot), (quantity, _)) in &held {
                if quantity > 0 {
                    staged.return_to_lot(product, lot, count(quantity)?)?;
                }
            }
            for &(key @ (_, _, product), short) in &shorts {
                let item = staged
                    .products
                    .get_mut(&product)
                    .ok_or(ConfirmationError::InvalidDraft)?;
                item.stock = item
                    .stock
                    .checked_add(i64::from(short.pieces))
                    .ok_or(ConfirmationError::Overflow)?;
                if let Some(entry) = staged.allocations.shorts.get_mut(&key) {
                    entry.open = false;
                }
            }
            // Its own sales of the product are back in the lots already.
            let others = |sale: DraftId| (sale != id).then(|| posted(sale)).flatten();
            for &((_, _, product, lot), (quantity, _)) in &held {
                if quantity < 0 {
                    staged.draw(product, lot, count(quantity)?, &others)?;
                }
            }
            staged.settle_all(products)?;
            return Ok(staged);
        }
        for &((_, _, product, lot), (quantity, _)) in &held {
            if quantity < 0 {
                staged.return_to_lot(product, lot, count(quantity)?)?;
            }
        }
        let mut short = BTreeMap::<(usize, u64), u32>::new();
        for &(key @ (_, line, product), entry) in &shorts {
            staged.allocations.shorts.remove(&key);
            let total = short.entry((line, product)).or_default();
            *total = total
                .checked_add(entry.pieces)
                .ok_or(ConfirmationError::Overflow)?;
        }
        for &(key, (quantity, cost)) in &held {
            if quantity < 0 {
                continue;
            }
            let quantity = count(quantity)?;
            let (_, line, product, lot) = key;
            let item = staged
                .products
                .get_mut(&product)
                .ok_or(ConfirmationError::InvalidDraft)?;
            let layer = item
                .lots
                .get_mut(lot)
                .ok_or(ConfirmationError::InvalidDraft)?;
            let back = quantity.min(layer.remaining);
            layer.remaining -= back;
            item.stock -= i64::from(back);
            if back == quantity {
                continue;
            }
            let total = short.entry((line, product)).or_default();
            *total = total
                .checked_add(quantity - back)
                .ok_or(ConfirmationError::Overflow)?;
            if back == 0 {
                staged.allocations.records.remove(&key);
            } else {
                let back = i64::from(back);
                let cost = match (cost, layer.unit_cost) {
                    (Some(_), Some(unit)) => {
                        Some(super::piece_accounting::piece_cost(unit, back, layer.pack)?)
                    }
                    _ => None,
                };
                staged.allocations.records.insert(key, (back, cost));
            }
        }
        for &(line, _) in short.keys() {
            staged
                .allocations
                .line_units
                .entry((id, line))
                .or_insert_with(|| self.first_frozen_unit(id, line));
        }
        for ((line, product), pieces) in short {
            let pack = self.line_pack(id, line);
            staged.take(id, line, product, pieces, pack)?;
        }
        staged.settle_all(products)?;
        Ok(staged)
    }

    /// Every piece a posted line holds: from its lots and short; below zero for a return.
    pub(in crate::confirmation) fn line_pieces(&self, id: DraftId, line: usize) -> i64 {
        let lots: i64 = self
            .allocations
            .records
            .range((id, line, 0, 0)..)
            .take_while(|((sale, l, ..), _)| *sale == id && *l == line)
            .map(|(_, (quantity, _))| *quantity)
            .sum();
        lots + self
            .line_short(id, line)
            .map_or(0, |(pieces, _)| i64::from(pieces))
    }

    pub(in crate::confirmation) fn frozen_cost(
        &self,
        id: DraftId,
    ) -> Result<Option<i64>, ConfirmationError> {
        self.allocations
            .sale_costs
            .get(&id)
            .copied()
            .ok_or(ConfirmationError::InvalidDraft)
    }

    /// The bill's frozen cost by line: its ordinary `lines`, then each crate's components. They
    /// always add up to the bill's: what the lines alone do not explain goes to the line with no
    /// cost of its own, else to the dearest one.
    pub(in crate::confirmation) fn frozen_line_costs(
        &self,
        id: DraftId,
        lines: usize,
    ) -> Result<Option<Vec<i64>>, ConfirmationError> {
        let Some(total) = self.frozen_cost(id)? else {
            return Ok(None);
        };
        let own: Vec<_> = (0..lines).map(|line| self.frozen_line(id, line)).collect();
        let mut costs: Vec<_> = own.iter().map(|cost| cost.unwrap_or(0)).collect();
        let rest = costs
            .iter()
            .try_fold(total, |rest, cost| rest.checked_sub(*cost))
            .ok_or(ConfirmationError::Overflow)?;
        let holder = own
            .iter()
            .position(Option::is_none)
            .or_else(|| (0..lines).max_by_key(|line| costs[*line]))
            .ok_or(ConfirmationError::InvalidDraft)?;
        costs[holder] = costs[holder]
            .checked_add(rest)
            .ok_or(ConfirmationError::Overflow)?;
        Ok(Some(costs))
    }

    /// One line's part of the frozen cost, as posting and editing a bill add it up.
    fn frozen_line(&self, id: DraftId, line: usize) -> Option<i64> {
        let pieces = self.line_pieces(id, line);
        if let Some(basis) = self.allocations.line_bases.get(&(id, line)) {
            return super::piece_accounting::scaled_basis(*basis, pieces).ok();
        }
        match self.allocations.line_units.get(&(id, line)) {
            Some(unit) => unit.and_then(|unit| unit.checked_mul(pieces)),
            None => self.line_cost(id, line),
        }
    }
}
