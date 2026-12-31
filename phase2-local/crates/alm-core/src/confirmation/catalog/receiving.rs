use super::{Catalog, ConfirmationError, Lot, Money, ProductId};
use crate::confirmation::PieceDemand;
use crate::{BillDate, Quantity, SaleUnit};

impl Catalog {
    pub(in crate::confirmation) fn record_receipt_buy(
        &mut self,
        id: ProductId,
        rate: Money,
    ) -> Result<(), ConfirmationError> {
        self.products
            .get_mut(&id.value())
            .ok_or(ConfirmationError::InvalidDraft)?
            .pricing
            .set_receipt_buy(rate)
    }

    pub(in crate::confirmation) fn receive_lot(
        &mut self,
        id: ProductId,
        date: BillDate,
        quantity: Quantity,
        rate: Money,
        source: super::LotSource,
    ) -> Result<(), ConfirmationError> {
        let product = self
            .products
            .get_mut(&id.value())
            .ok_or(ConfirmationError::InvalidDraft)?;
        let pieces = PieceDemand::new(id, quantity, SaleUnit::Case, product.pack)?.pieces();
        let pieces = u32::try_from(pieces).map_err(|_| ConfirmationError::InvalidAmount)?;
        product.stock = product
            .stock
            .checked_add(i64::from(pieces))
            .ok_or(ConfirmationError::Overflow)?;
        product.lots.push(Lot {
            remaining: pieces,
            pack: product.pack,
            unit_cost: Some(rate.minor_units()),
            date: Some(date),
            first: Some(pieces),
            source: Some(source),
        });
        self.settle(id.value())
    }

    #[cfg(test)]
    pub(in crate::confirmation) fn receipt_lots(&self, id: ProductId) -> Vec<(BillDate, u32, i64)> {
        let mut lots: Vec<_> = self.products[&id.value()]
            .lots
            .iter()
            .filter_map(|lot| Some((lot.date?, lot.remaining / lot.pack.get(), lot.unit_cost?)))
            .collect();
        lots.sort_by_key(|lot| lot.0.parts());
        lots
    }
}
