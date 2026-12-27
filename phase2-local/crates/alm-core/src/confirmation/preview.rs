use std::num::NonZeroU32;

use super::{ConfirmationError, ConfirmationFixture, DraftId, Money, ProposedPayment, Role};
use crate::bill_math::{checked_line_amount, round_balance};
use crate::{BillDate, DraftCustomer, ProductId};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BalanceMode {
    AsOnBillDate,
    Latest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreviewLine {
    /// `ProductId::new(0)` on a crate line.
    pub product: ProductId,
    pub quantity: NonZeroU32,
    pub price: Money,
    pub amount: Money,
    /// The HTML's own label for a line that is not a product: `Crate: <name>`.
    pub label: Option<String>,
    /// Sold by Piece (DEC-039): `quantity` counts pieces and `price` is per piece.
    pub piece: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PreviousBalance {
    pub amount: Money,
    pub date: Option<BillDate>,
}

/// Explicitly allowlisted bill data; never includes cost or profit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BillPreview {
    pub invoice: u64,
    pub date: BillDate,
    pub customer: String,
    pub lines: Vec<PreviewLine>,
    pub items_quantity: u32,
    pub items_total: Money,
    pub loading: Money,
    pub total: Money,
    pub paid: Money,
    pub cancelled: bool,
    pub can_toggle: bool,
    pub balance_mode: BalanceMode,
    pub balance: Money,
    pub previous_balance: Option<PreviousBalance>,
    /// The bill's "Note (optional)"; blank without one.
    pub note: String,
}

/// Synthetic separate receipt, placed after an invoice in fixture posting order.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub(super) struct PreviewPayment {
    pub(super) customer_id: String,
    pub(super) amount: Money,
    pub(super) date: BillDate,
    pub(super) after_invoice: u64,
    pub(super) mode: Option<super::ReceiptMode>,
    pub(super) metadata: Option<super::CustomerReceiptMetadata>,
}

impl ConfirmationFixture {
    /// Projects the current saved regular bill without mutating fixture state.
    /// Historical prior balances and Latest aggregates are rounded to whole rupees.
    ///
    /// # Errors
    /// Denies managers and rejects missing, unsupported, or overflowing data.
    pub fn bill_preview(
        &self,
        role: Role,
        id: DraftId,
        mode: BalanceMode,
    ) -> Result<BillPreview, ConfirmationError> {
        crate::permissions::require(role, crate::permissions::Capability::Sales)
            .map_err(|_| ConfirmationError::AccessDenied)?;
        let (review, receipt, _) = self
            .current_sales
            .get(&id)
            .ok_or(ConfirmationError::DraftNotFound)?;
        if (review.checkout.is_some() || !review.draft.crate_rows().is_empty())
            && !review.is_named_crate_sale()
        {
            return Err(ConfirmationError::InvalidDraft);
        }
        let amounts = review.amounts()?;
        if amounts.total != receipt.total {
            return Err(ConfirmationError::InvalidDraft);
        }
        let (customer, customer_id) = match (review.draft.customer(), review.payment) {
            // Someone no longer on file has no earlier balance and no Latest due (L4222-4249).
            (DraftCustomer::Selected { id, name }, ProposedPayment::Named(_)) => (
                name.clone(),
                Some(id.value()).filter(|id| self.registered_customers.contains(*id)),
            ),
            (DraftCustomer::Typed(name), ProposedPayment::WalkIn(_))
                if name == "Local - Neighbor" =>
            {
                (name.clone(), None)
            }
            _ => return Err(ConfirmationError::InvalidDraft),
        };
        let date = review
            .draft
            .bill_date()
            .ok_or(ConfirmationError::InvalidDraft)?;
        let paid = receipt.received.ok_or(ConfirmationError::InvalidDraft)?;
        let cancelled = self
            .lifecycle
            .get(&id)
            .ok_or(ConfirmationError::InvalidDraft)?
            .0;
        let lines = review
            .draft
            .lines()
            .iter()
            .enumerate()
            .map(|(index, line)| {
                let (quantity, price) = review.line_values(index)?;
                let amount =
                    checked_line_amount(price, quantity).ok_or(ConfirmationError::Overflow)?;
                Ok(PreviewLine {
                    product: line.product_id(),
                    quantity: line.quantity(),
                    price,
                    amount,
                    label: match self.frozen_item_name(id, index) {
                        "" => None,
                        label => Some(label.to_owned()),
                    },
                    piece: line.unit() == crate::SaleUnit::Piece,
                })
            })
            .collect::<Result<Vec<_>, ConfirmationError>>()?;
        // `totQty`: every line's quantity, each crate line counting its crates.
        let mut items_quantity = review
            .draft
            .lines()
            .iter()
            .try_fold(0_u32, |sum, line| sum.checked_add(line.quantity().get()))
            .ok_or(ConfirmationError::Overflow)?;
        let mut lines = lines;
        for (index, row) in review.draft.crate_rows().iter().enumerate() {
            let price = review.crate_rate(index)?;
            let amount = checked_line_amount(price, row.quantity().get())
                .ok_or(ConfirmationError::Overflow)?;
            lines.push(PreviewLine {
                product: ProductId::new(0),
                quantity: row.quantity(),
                price,
                amount,
                label: Some(format!("Crate: {}", row.name().unwrap_or_default())),
                piece: false,
            });
            items_quantity = items_quantity
                .checked_add(row.quantity().get())
                .ok_or(ConfirmationError::Overflow)?;
        }
        let (previous, previous_date) = if let Some(customer_id) = customer_id {
            self.preview_balance(
                customer_id,
                Some((id, receipt.invoice, self.bill_creation_key(id))),
            )?
        } else {
            (0, None)
        };
        let own_due = receipt
            .total
            .minor_units()
            .checked_sub(paid.minor_units())
            .ok_or(ConfirmationError::Overflow)?;
        let use_latest = customer_id.is_some() && mode == BalanceMode::Latest;
        let previous = if use_latest {
            previous
        } else {
            round_balance(previous).ok_or(ConfirmationError::Overflow)?
        };
        let balance = if use_latest {
            round_balance(
                self.preview_balance(customer_id.ok_or(ConfirmationError::InvalidDraft)?, None)?
                    .0,
            )
            .ok_or(ConfirmationError::Overflow)?
        } else {
            previous
                .checked_add(own_due)
                .ok_or(ConfirmationError::Overflow)?
        };
        Ok(BillPreview {
            invoice: receipt.invoice,
            date,
            customer,
            lines,
            items_quantity,
            items_total: amounts.subtotal,
            loading: amounts.loading,
            total: receipt.total,
            paid,
            cancelled,
            can_toggle: customer_id.is_some(),
            balance_mode: if use_latest {
                BalanceMode::Latest
            } else {
                BalanceMode::AsOnBillDate
            },
            balance: Money::from_minor_units(balance),
            previous_balance: (!use_latest && previous != 0).then_some(PreviousBalance {
                amount: Money::from_minor_units(previous),
                date: previous_date,
            }),
            note: review.draft.note().to_owned(),
        })
    }

    fn preview_balance(
        &self,
        customer: &str,
        before: Option<(DraftId, u64, Option<super::CreationKey>)>,
    ) -> Result<(i64, Option<BillDate>), ConfirmationError> {
        let opening = self.customer_openings.get(customer);
        let mut balance = opening
            .map(|value| value.amount)
            .unwrap_or(Money::from_minor_units(0))
            .minor_units();
        let mut date: Option<BillDate> = None;
        for (id, (review, receipt, _)) in &self.current_sales {
            #[cfg(test)]
            super::archive_records::count_balance_work();
            let DraftCustomer::Selected { id: other, .. } = review.draft.customer() else {
                continue;
            };
            if other.value() != customer
                || before.is_some_and(|(target, invoice, key)| {
                    *id == target
                        || !before_cutoff(
                            key,
                            self.bill_creation_key(*id),
                            receipt.invoice < invoice,
                        )
                })
                || self
                    .lifecycle
                    .get(id)
                    .ok_or(ConfirmationError::InvalidDraft)?
                    .0
            {
                continue;
            }
            let paid = receipt
                .received
                .ok_or(ConfirmationError::InvalidDraft)?
                .minor_units();
            let due = receipt
                .total
                .minor_units()
                .checked_sub(paid)
                .ok_or(ConfirmationError::Overflow)?;
            balance = balance
                .checked_add(due)
                .ok_or(ConfirmationError::Overflow)?;
            let candidate = review
                .draft
                .bill_date()
                .ok_or(ConfirmationError::InvalidDraft)?;
            if date.is_none_or(|old| candidate.to_string() > old.to_string()) {
                date = Some(candidate);
            }
        }
        for payment in &self.preview_payments {
            #[cfg(test)]
            super::archive_records::count_balance_work();
            if payment.customer_id != customer
                || before.is_some_and(|(_, invoice, key)| {
                    !before_cutoff(
                        key,
                        payment
                            .metadata
                            .as_ref()
                            .map(|metadata| metadata.creation_key),
                        payment.after_invoice < invoice,
                    )
                })
            {
                continue;
            }
            balance = balance
                .checked_sub(payment.amount.minor_units())
                .ok_or(ConfirmationError::Overflow)?;
            if date.is_none_or(|old| payment.date.to_string() > old.to_string()) {
                date = Some(payment.date);
            }
        }
        Ok((balance, date))
    }
}

// Keyed targets compare a missing peer as zero without persisting a timestamp.
// Only an unkeyed target uses the legacy invoice-anchor cutoff.
fn before_cutoff(
    target: Option<super::CreationKey>,
    peer: Option<super::CreationKey>,
    anchor_before: bool,
) -> bool {
    match target {
        Some(target) => peer.unwrap_or(super::CreationKey::new(0)) < target,
        None => anchor_before,
    }
}
