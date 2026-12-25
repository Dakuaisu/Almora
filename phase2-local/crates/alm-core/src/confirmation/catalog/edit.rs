use super::{Catalog, ConfirmationError, Review};

impl Catalog {
    pub(in crate::confirmation) fn stage_append(
        &self,
        review: &Review,
    ) -> Result<Self, ConfirmationError> {
        let id = review.draft.id();
        let retained_pack = self.allocations.packs.get(&(id, 0)).copied();
        let retained_basis = self.allocations.line_bases.get(&(id, 0)).copied();
        let old_cost = self
            .allocations
            .sale_costs
            .get(&id)
            .copied()
            .ok_or(ConfirmationError::InvalidDraft)?;
        let mut source = self.clone();
        source.allocations.line_bases.remove(&(id, 0));
        let retained_shorts = source.sale_shorts(id);
        for (key, _) in &retained_shorts {
            source.allocations.shorts.remove(key);
        }
        let (mut staged, _, _) = source.stage(review)?;
        for (key, short) in staged.sale_shorts(id) {
            staged.allocations.shorts.remove(&key);
            staged.allocations.shorts.insert((id, 1, key.2), short);
        }
        staged.allocations.shorts.extend(retained_shorts);
        if let Some(appended_pack) = staged.allocations.packs.remove(&(id, 0)) {
            staged.allocations.packs.insert((id, 1), appended_pack);
        }
        if let Some(pack) = retained_pack {
            staged.allocations.packs.insert((id, 0), pack);
        }
        if let Some(basis) = staged.allocations.line_bases.remove(&(id, 0)) {
            staged.allocations.line_bases.insert((id, 1), basis);
        }
        if let Some(basis) = retained_basis {
            staged.allocations.line_bases.insert((id, 0), basis);
        }
        let new_cost = staged
            .allocations
            .sale_costs
            .get(&id)
            .copied()
            .ok_or(ConfirmationError::InvalidDraft)?;
        let cost = match (old_cost, new_cost) {
            (Some(old), Some(new)) => {
                Some(old.checked_add(new).ok_or(ConfirmationError::Overflow)?)
            }
            (None, _) | (_, None) => None,
        };
        let product = review.draft.lines()[0].product_id().value();
        let added: Vec<_> = staged
            .allocations
            .records
            .iter()
            .filter(|((sale, line, item, _), _)| *sale == id && *line == 0 && *item == product)
            .map(|(&key, &value)| (key, value))
            .collect();
        for ((sale, line, item, lot), value) in added {
            staged.allocations.records.remove(&(sale, line, item, lot));
            staged
                .allocations
                .records
                .insert((sale, 1, item, lot), value);
        }
        staged.allocations.sale_costs.insert(id, cost);
        Ok(staged)
    }
}
