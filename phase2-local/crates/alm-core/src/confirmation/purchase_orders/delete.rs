//! E5 (L6342-6356): the Owner deletes a purchase order, received or not. It stays in the table
//! and the book, flagged, so ids and numbers are kept (DEC-042); its receipts leave stock.
use super::{ConfirmationFixture, PurchaseError, PurchaseOrderId, ReceiptInventory, Role};
use crate::DraftId;
use crate::confirmation::LotSource;

impl ConfirmationFixture {
    /// Deletes the order the question was asked about, `edits` changes into it.
    ///
    /// # Errors
    /// Denies a Manager; a missing or deleted order is not found; another count is stale; a
    /// receipt whose product's lot names no source (D1) is untraceable. Nothing changes on a
    /// refusal.
    pub fn delete_purchase_order(
        &mut self,
        role: Role,
        id: PurchaseOrderId,
        edits: u64,
    ) -> Result<(), PurchaseError> {
        crate::permissions::require(role, crate::permissions::Capability::DeletePurchaseOrder)
            .map_err(|_| PurchaseError::AccessDenied)?;
        let order = (self.purchases.orders.get(id.0))
            .filter(|order| !order.deleted)
            .ok_or(PurchaseError::OrderNotFound)?;
        if order.edits != edits {
            return Err(PurchaseError::StaleOrder);
        }
        let overflow = |_| PurchaseError::ReceiptOverflow;
        let number = u64::try_from(id.0).map_err(overflow)?;
        let mut lots = Vec::new();
        for (position, line) in order.items.iter().enumerate() {
            for receipt in 0..line.receipts().len() {
                let product = match line.receipt_inventory(receipt) {
                    Some(ReceiptInventory::Unmatched) => continue,
                    Some(ReceiptInventory::Applied(product, _)) => Some(product),
                    None => line.line.product_id,
                };
                // A product deleted since took its lots with it: nothing is left to give back.
                if product.is_some_and(|id| self.catalog.stock_pieces(id).is_none()) {
                    continue;
                }
                let source = LotSource::Receipt {
                    order: number,
                    line: u32::try_from(position).map_err(overflow)?,
                    receipt: u32::try_from(receipt).map_err(overflow)?,
                };
                lots.push((self.catalog.lot_from(source)).ok_or(PurchaseError::Untraceable)?);
            }
        }
        let posted = |sale: DraftId| {
            if (self.lifecycle.get(&sale)).is_some_and(|(cancelled, _)| *cancelled) {
                return None;
            }
            self.current_sales
                .get(&sale)
                .map(|(_, receipt, _)| receipt.invoice)
        };
        let catalog = (self.catalog.stage_order_delete(&lots, posted))
            .map_err(|_| PurchaseError::ReceiptOverflow)?;
        let epoch = if lots.is_empty() {
            self.movement_epoch
        } else {
            (self.movement_epoch.checked_add(1)).ok_or(PurchaseError::ReceiptOverflow)?
        };
        self.catalog = catalog;
        self.movement_epoch = epoch;
        let order = &mut self.purchases.orders[id.0];
        order.deleted = true;
        order.changed();
        Ok(())
    }
}
