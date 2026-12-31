use crate::Role;

use super::super::{ConfirmationFixture, PurchaseError, PurchaseOrderId, owner};

impl ConfirmationFixture {
    /// Closes each unreceived case only when an Owner confirms the prompt.
    ///
    /// # Errors
    /// Denies Managers before looking up the selected order.
    pub fn close_remaining(
        &mut self,
        role: Role,
        id: PurchaseOrderId,
        confirmed: bool,
    ) -> Result<(), PurchaseError> {
        owner(role)?;
        if !confirmed {
            return Ok(());
        }
        let order = self
            .purchases
            .orders
            .get_mut(id.0)
            .filter(|order| !order.deleted)
            .ok_or(PurchaseError::OrderNotFound)?;
        for line in &mut order.items {
            // Together at most what was ordered, so it always fits.
            line.cancelled = line
                .cancelled
                .checked_add(line.remaining())
                .ok_or(PurchaseError::ReceiptOverflow)?;
        }
        order.changed();
        Ok(())
    }
}
