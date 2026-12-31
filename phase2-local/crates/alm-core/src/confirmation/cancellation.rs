use super::{
    ConfirmationError, ConfirmationFixture, DraftId, ProposedPayment, Receipt, Review, Role,
};
use crate::DraftCustomer;

pub(super) fn require_received_regular(
    review: &Review,
    receipt: &Receipt,
) -> Result<(), ConfirmationError> {
    let received = receipt
        .received
        .ok_or(ConfirmationError::InvalidDraft)?
        .minor_units();
    let due = receipt
        .due
        .ok_or(ConfirmationError::InvalidDraft)?
        .minor_units();
    let named = matches!(review.draft.customer(), DraftCustomer::Selected { .. })
        && matches!(review.payment, ProposedPayment::Named(_));
    let walk_in = super::is_walk_in(review.draft.customer())
        && matches!(review.payment, ProposedPayment::WalkIn(_))
        && review.checkout.is_none()
        && review.draft.crate_rows().is_empty()
        && due == 0;
    if !(named || walk_in)
        || ((review.checkout.is_some() || !review.draft.crate_rows().is_empty())
            && !review.is_named_crate_sale())
        || received == 0
    {
        return Err(ConfirmationError::InvalidDraft);
    }
    Ok(())
}

/// The HTML's Reason (`($("#cxreason").value || "").trim()`): blank is no reason.
fn reason(text: Option<&str>) -> Option<String> {
    text.map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

impl ConfirmationFixture {
    pub fn cancel_sale(&mut self, role: Role, id: DraftId) -> Result<(), ConfirmationError> {
        self.set_cancelled(role, id, true, None)
    }

    /// `cancelSale` (HTML L6190-6226): any posted bill that is not already cancelled, paid or
    /// not. Its pieces go back to the lots they came from; the balance, cash or online, the
    /// ledgers, reports and profit drop it. A bill already cancelled keeps its Reason.
    ///
    /// # Errors
    /// Denies a role without the matrix row; rejects an unknown bill and overflow.
    pub fn cancel_sale_with_reason(
        &mut self,
        role: Role,
        id: DraftId,
        text: Option<&str>,
    ) -> Result<(), ConfirmationError> {
        self.set_cancelled(role, id, true, reason(text))
    }

    /// `undoCancelSale` (HTML L6228-6239): takes back the bill's pieces from the lots they came
    /// from, the rest by FIFO from what is left, and removes the Reason.
    ///
    /// # Errors
    /// Denies a Manager (DEC-034); never refused for stock (DEC-041).
    pub fn undo_cancel_sale(&mut self, role: Role, id: DraftId) -> Result<(), ConfirmationError> {
        self.set_cancelled(role, id, false, None)
    }

    /// The Reason a cancelled bill was cancelled with.
    pub fn cancel_reason(&self, id: DraftId) -> Option<&str> {
        self.cancel_reasons.get(&id).map(String::as_str)
    }

    /// A bill's place in posting order, and whether it is live.
    pub(super) fn bill_place(&self, id: DraftId) -> Option<(u64, bool)> {
        let (_, receipt, _) = self.current_sales.get(&id)?;
        let cancelled = (self.lifecycle.get(&id)).is_some_and(|(cancelled, _)| *cancelled);
        Some((receipt.invoice, !cancelled))
    }

    /// A live bill's place in posting order; `None` for a cancelled one.
    pub(super) fn live_place(&self, id: DraftId) -> Option<u64> {
        (self.bill_place(id)).and_then(|(place, live)| live.then_some(place))
    }

    fn set_cancelled(
        &mut self,
        role: Role,
        id: DraftId,
        cancel: bool,
        reason: Option<String>,
    ) -> Result<(), ConfirmationError> {
        let capability = if cancel {
            crate::permissions::Capability::CancelSale
        } else {
            crate::permissions::Capability::RestoreSale
        };
        crate::permissions::require(role, capability)
            .map_err(|_| ConfirmationError::AccessDenied)?;
        let &(cancelled, _) = self
            .lifecycle
            .get(&id)
            .ok_or(ConfirmationError::DraftNotFound)?;
        let (review, receipt, revision) = self
            .current_sales
            .get(&id)
            .ok_or(ConfirmationError::DraftNotFound)?;
        if cancelled == cancel {
            return Ok(());
        }
        let customer = match (review.draft.customer(), receipt.due) {
            (DraftCustomer::Selected { id, .. }, Some(due)) => {
                Some((id.value().to_owned(), due.minor_units()))
            }
            _ => None,
        };
        let received = receipt.received.map_or(0, crate::Money::minor_units);
        let adjust = |value: i64, amount: i64| {
            if cancel {
                value.checked_sub(amount)
            } else {
                value.checked_add(amount)
            }
            .ok_or(ConfirmationError::Overflow)
        };
        let ledger = adjust(self.ledger, receipt.total.minor_units())?;
        let received_ledger = adjust(self.received_ledger, received)?;
        let balance = match &customer {
            Some((customer, due)) => Some(adjust(
                *self
                    .customer_balances
                    .get(customer)
                    .ok_or(ConfirmationError::InvalidDraft)?,
                *due,
            )?),
            None => None,
        };
        let revision = revision.checked_add(1).ok_or(ConfirmationError::Overflow)?;
        let movement = self
            .movement_epoch
            .checked_add(1)
            .ok_or(ConfirmationError::Overflow)?;
        let catalog =
            (self.catalog).stage_cancellation(id, cancel, &|sale| self.live_place(sale))?;
        let mut sale = self
            .current_sales
            .get(&id)
            .cloned()
            .ok_or(ConfirmationError::DraftNotFound)?;
        sale.2 = revision;
        self.catalog = catalog;
        self.ledger = ledger;
        self.received_ledger = received_ledger;
        if let (Some((customer, _)), Some(balance)) = (customer, balance) {
            self.customer_balances.insert(customer, balance);
        }
        self.current_sales.insert(id, sale);
        self.movement_epoch = movement;
        self.lifecycle.insert(id, (cancel, movement));
        match reason {
            Some(reason) if cancel => self.cancel_reasons.insert(id, reason),
            _ => self.cancel_reasons.remove(&id),
        };
        Ok(())
    }
}
