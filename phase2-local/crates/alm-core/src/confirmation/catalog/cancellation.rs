use std::collections::BTreeMap;

use super::{Catalog, ConfirmationError};
use crate::DraftId;

impl Catalog {
    /// Cancel gives every allocated piece back to the lot it came from, and the bill's short
    /// pieces back to the shortage (DEC-041); the lots then cover what other bills are short.
    /// Restore takes the same pieces back from those lots; what a lot no longer holds, and the
    /// bill's short pieces, are taken oldest lot first from what the product has left, the rest
    /// short. The allocations then name the lots used. The bill's frozen cost does not change
    /// (`costAtSale`); a line whose pieces moved has its unit cost frozen, as a first edit
    /// freezes it.
    pub(in crate::confirmation) fn stage_cancellation(
        &self,
        id: DraftId,
        cancel: bool,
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
        let mut staged = self.clone();
        if cancel {
            for &((_, _, product, lot), (quantity, _)) in &held {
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
            staged.settle_all(
                held.iter()
                    .map(|&((_, _, product, _), _)| product)
                    .chain(shorts.iter().map(|&((_, _, product), _)| product)),
            )?;
            return Ok(staged);
        }
        let mut short = BTreeMap::<(usize, u64), u32>::new();
        for &(key @ (_, line, product), entry) in &shorts {
            staged.allocations.shorts.remove(&key);
            let total = short.entry((line, product)).or_default();
            *total = total
                .checked_add(entry.pieces)
                .ok_or(ConfirmationError::Overflow)?;
        }
        for (key, (quantity, cost)) in held {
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
        Ok(staged)
    }

    /// Every piece a posted line holds: from its lots and short.
    pub(in crate::confirmation) fn line_pieces(&self, id: DraftId, line: usize) -> u32 {
        let lots: u32 = self
            .allocations
            .records
            .range((id, line, 0, 0)..)
            .take_while(|((sale, l, ..), _)| *sale == id && *l == line)
            .map(|(_, (quantity, _))| *quantity)
            .sum();
        lots + self.line_short(id, line).map_or(0, |(pieces, _)| pieces)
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
}
