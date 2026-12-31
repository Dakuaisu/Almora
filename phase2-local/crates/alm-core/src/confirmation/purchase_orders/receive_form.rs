use super::{
    BillDate, ConfirmationFixture, Money, PurchaseError, PurchaseOrderId, Quantity, Role, fmt,
};

/// Detached defaults for the Receive Goods form, in saved purchase-order row order.
#[derive(Debug, Eq, PartialEq)]
pub struct ReceiveForm {
    pub id: PurchaseOrderId,
    pub supplier_name: String,
    pub received_on: BillDate,
    pub rows: Vec<ReceiveFormRow>,
}

#[derive(Debug, Eq, PartialEq)]
pub struct ReceiveFormRow {
    pub item: String,
    pub ordered: Quantity,
    pub received: Quantity,
    pub remaining: Quantity,
    pub rate: Money,
    pub receive_now: Quantity,
    pub rate_editable: bool,
    pub quantity_editable: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReceiveFormError {
    AccessDenied,
    OrderNotFound,
}

impl fmt::Display for ReceiveFormError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AccessDenied => fmt::Display::fmt(&PurchaseError::AccessDenied, f),
            Self::OrderNotFound => f.write_str("PO not found"),
        }
    }
}

impl std::error::Error for ReceiveFormError {}

impl ConfirmationFixture {
    /// Opens a detached Receive Goods form without recording any receipts.
    ///
    /// # Errors
    /// Denies Managers before looking up the order and warns if the order is missing.
    pub fn open_purchase_receive_form(
        &self,
        role: Role,
        id: PurchaseOrderId,
        today: BillDate,
    ) -> Result<ReceiveForm, ReceiveFormError> {
        crate::permissions::require(role, crate::permissions::Capability::Purchases)
            .map_err(|_| ReceiveFormError::AccessDenied)?;
        let order = self
            .purchases
            .orders
            .get(id.0)
            .filter(|order| !order.deleted)
            .ok_or(ReceiveFormError::OrderNotFound)?;
        let rows = order
            .items
            .iter()
            .map(|line| {
                let remaining = line.remaining();
                ReceiveFormRow {
                    item: line.line.item.clone(),
                    ordered: line.line.ordered,
                    received: line.received,
                    remaining,
                    rate: if role == Role::Owner {
                        line.line.rate
                    } else {
                        Money::from_minor_units(0)
                    },
                    receive_now: remaining,
                    rate_editable: !remaining.is_zero() && role == Role::Owner,
                    quantity_editable: !remaining.is_zero(),
                }
            })
            .collect();
        Ok(ReceiveForm {
            id: order.id,
            supplier_name: order.supplier_name.clone(),
            received_on: today,
            rows,
        })
    }
}
