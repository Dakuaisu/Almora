use std::collections::BTreeMap;

use super::{Catalog, ConfirmationError};
use crate::DraftId;

impl Catalog {
    /// Cancel gives every allocated piece back to the lot it came from. Restore takes the same
    /// pieces back from those lots; what a lot no longer holds is taken oldest lot first from
    /// what the product has left, and the allocations then name the lots used. The bill's frozen
    /// cost does not change (`costAtSale`); a line whose pieces moved has its unit cost frozen,
    /// as a first edit freezes it.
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
        if held.is_empty() {
            return Err(ConfirmationError::InvalidDraft);
        }
        let mut staged = self.clone();
        if cancel {
            for ((_, _, product, lot), (quantity, _)) in held {
                let item = staged
                    .products
                    .get_mut(&product)
                    .ok_or(ConfirmationError::InvalidDraft)?;
                item.stock = item
                    .stock
                    .checked_add(quantity)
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
            return Ok(staged);
        }
        let mut needed = BTreeMap::<u64, u32>::new();
        for &((_, _, product, _), (quantity, _)) in &held {
            let total = needed.entry(product).or_default();
            *total = total
                .checked_add(quantity)
                .ok_or(ConfirmationError::Overflow)?;
        }
        for (product, pieces) in &needed {
            let item = self
                .products
                .get(product)
                .ok_or(ConfirmationError::InvalidDraft)?;
            super::check_stock(item, *pieces)?;
        }
        let mut short = BTreeMap::<(usize, u64), u32>::new();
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
            item.stock -= back;
            if back == quantity {
                continue;
            }
            *short.entry((line, product)).or_default() += quantity - back;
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
            staged.take(id, line, product, pieces)?;
        }
        Ok(staged)
    }

    pub(in crate::confirmation) fn line_pieces(&self, id: DraftId, line: usize) -> u32 {
        self.allocations
            .records
            .range((id, line, 0, 0)..)
            .take_while(|((sale, l, ..), _)| *sale == id && *l == line)
            .map(|(_, (quantity, _))| *quantity)
            .sum()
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
