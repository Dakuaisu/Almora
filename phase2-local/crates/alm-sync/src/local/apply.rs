//! Applies one intent to a copy of the simulated state.
use alm_core::Role;
use alm_core::confirmation::manual_cashbook::{CashBookDeletion, ManualCashBookDraft};
use alm_core::confirmation::owner_billing::{
    BillingDirectory, CrateSaleTerms, OwnerBillingError, ReceiptTerms, SaleTerms, edit_saved_bill,
    post_saved_sale_at, priced_draft, save_receipt_at, sell_crate_at,
};

/// The core's refusal as SQL raises it: a bill whose customer was renamed since it was read is
/// a stale review; a Piece line without a rate and a quantity that splits a piece are said in
/// the authority's own words.
fn bill_refusal(fixture: &ConfirmationFixture, error: OwnerBillingError) -> AuthorityError {
    match error {
        OwnerBillingError::Confirmation(ConfirmationError::StaleReview) => {
            AuthorityError::StaleReview
        }
        OwnerBillingError::Confirmation(error) => line_refusal(fixture, error),
        other => rejected(other),
    }
}

fn line_refusal(fixture: &ConfirmationFixture, error: ConfirmationError) -> AuthorityError {
    match error {
        ConfirmationError::PieceRateRequired => {
            AuthorityError::Rejected(alm_core::confirmation::PIECE_RATE_REQUIRED.into())
        }
        other => fixture
            .quantity_refusal(other)
            .map_or_else(|| rejected(other), AuthorityError::Rejected),
    }
}
use alm_core::confirmation::{ConfirmationError, ConfirmationFixture, LineEdit, ReceiptMode};

use super::{State, commands, rejected};
use crate::{AuthorityError, Intent, Outcome, SaleReceipt};

pub(super) fn apply(
    state: &mut State,
    directory: &BillingDirectory,
    intent: &Intent,
    stamp: u64,
) -> Result<Outcome, AuthorityError> {
    let role = Role::Owner;
    let fixture = &mut state.fixture;
    match intent {
        Intent::PostSale(sale) => {
            let id = sale.draft.id();
            if fixture.current_sale(role, id).is_ok() {
                return Err(AuthorityError::AlreadyPosted);
            }
            // Crate rows beside the lines carry their copied name and rate, for a directory
            // customer, as New Bill reviewed them.
            if !sale.draft.crate_rows().is_empty()
                && (sale
                    .draft
                    .crate_rows()
                    .iter()
                    .any(|row| row.name().is_none() || row.rate().is_none())
                    || !matches!(
                        sale.draft.customer(),
                        alm_core::DraftCustomer::Selected { .. }
                    ))
            {
                return Err(rejected("crate row"));
            }
            let priced = priced_draft(fixture, role, &sale.draft)
                .map_err(|error| line_refusal(fixture, error))?;
            let current: Vec<_> = priced.lines.iter().map(|line| line.unit_price).collect();
            if current != sale.prices {
                return Err(AuthorityError::StaleReview);
            }
            // Atomic in the core: refused, it leaves no effect (see `commit`'s in-place path).
            let receipt = post_saved_sale_at(
                fixture,
                directory,
                role,
                &sale.draft,
                SaleTerms {
                    date: &sale.date.to_string(),
                    paid: &sale.paid.to_rupee_text(),
                    mode: sale.mode,
                },
                Some(stamp),
            )
            .map_err(|error| bill_refusal(fixture, error))?;
            Ok(Outcome::Sale(SaleReceipt {
                draft: id,
                invoice: receipt.invoice,
                quantity: receipt.quantity,
                total: receipt.total,
            }))
        }
        Intent::SellCrate(c) => {
            let template = fixture
                .crate_template_id(role, c.template)
                .map_err(rejected)?;
            let current = fixture.crate_template(role, template).map_err(rejected)?;
            let components: Vec<_> = current
                .components
                .iter()
                .map(|x| {
                    (
                        x.product.value(),
                        x.quantity,
                        x.unit == alm_core::SaleUnit::Piece,
                    )
                })
                .collect();
            if current.price != c.rate || components != c.components {
                return Err(AuthorityError::StaleReview);
            }
            let customer = alm_core::DraftCustomer::Selected {
                id: alm_core::DraftCustomerId::new(c.customer.0.clone()),
                name: c.customer.1.clone(),
            };
            let receipt = sell_crate_at(
                fixture,
                directory,
                role,
                &CrateSaleTerms {
                    draft: c.draft,
                    template,
                    quantity: c
                        .quantity
                        .nonzero()
                        .ok_or_else(|| rejected(ConfirmationError::InvalidAmount))?,
                    customer: &customer,
                    date: c.date,
                    paid: c.paid,
                    mode: c.mode,
                    note: &c.note,
                },
                Some(stamp),
            )
            .map_err(|e| match e {
                OwnerBillingError::Confirmation(ConfirmationError::DraftAlreadyPosted) => {
                    AuthorityError::AlreadyPosted
                }
                other => bill_refusal(fixture, other),
            })?;
            Ok(Outcome::Sale(SaleReceipt {
                draft: c.draft,
                invoice: receipt.invoice,
                quantity: receipt.quantity,
                total: receipt.total,
            }))
        }
        Intent::CancelSale { draft, reason } => fixture
            .cancel_sale_with_reason(role, *draft, reason.as_deref())
            .map(|()| Outcome::Done)
            .map_err(rejected),
        Intent::EditBill { draft, edit } => {
            let receipt = edit_saved_bill(fixture, directory, role, *draft, edit)
                .map_err(|error| bill_refusal(fixture, error))?;
            Ok(Outcome::Sale(SaleReceipt {
                draft: *draft,
                invoice: receipt.invoice,
                quantity: receipt.quantity,
                total: receipt.total,
            }))
        }
        Intent::RestoreSale { draft } => fixture
            .undo_cancel_sale(role, *draft)
            .map(|()| Outcome::Done)
            .map_err(rejected),
        Intent::EditSale { draft, lines } => {
            let edits = lines
                .iter()
                .map(|(quantity, rate)| {
                    Some(LineEdit {
                        quantity: std::num::NonZeroU32::new(*quantity)?,
                        price: alm_core::Money::from_minor_units(*rate),
                    })
                })
                .collect::<Option<Vec<_>>>()
                .ok_or(AuthorityError::Invalid)?;
            let id = *draft;
            let receipt = fixture
                .edit_posted_lines(role, id, &edits)
                .map_err(|error| line_refusal(fixture, error))?;
            Ok(Outcome::Sale(SaleReceipt {
                draft: *draft,
                invoice: receipt.invoice,
                quantity: receipt.quantity,
                total: receipt.total,
            }))
        }
        Intent::RecordReceipt {
            customer,
            date,
            amount,
            online,
            note,
        } => save_receipt_at(
            fixture,
            directory,
            role,
            customer,
            ReceiptTerms {
                date: &date.to_string(),
                amount: &amount.to_rupee_text(),
                mode: if *online {
                    ReceiptMode::Online
                } else {
                    ReceiptMode::Cash
                },
                note,
            },
            stamp,
        )
        .map(|()| Outcome::Done)
        .map_err(rejected),
        Intent::SaveCashDay {
            id,
            date,
            amounts,
            notes,
        } => {
            let mut draft = match id {
                Some(id) => state.cashbook.find(role, *id).map_err(rejected)?.draft(),
                None => ManualCashBookDraft::new(None, *amounts),
            };
            draft.date = Some(*date);
            draft.amounts = *amounts;
            state
                .cashbook
                .save_with_notes(role, &draft, notes.as_ref())
                .map_err(rejected)?;
            Ok(Outcome::Done)
        }
        Intent::DeleteCashDay { id } => {
            let row = state.cashbook.find(role, *id).map_err(rejected)?;
            state
                .cashbook
                .delete(role, CashBookDeletion::Confirm(row.id))
                .map_err(rejected)?;
            Ok(Outcome::Done)
        }
        // An opening is for a customer on file, as SQL's save_opening takes it (DEC-042).
        Intent::SaveOpening { customer, .. } if directory.customer(fixture, customer).is_err() => {
            Err(AuthorityError::Rejected("not_found: customer".into()))
        }
        other => commands::apply(state, other),
    }
}
