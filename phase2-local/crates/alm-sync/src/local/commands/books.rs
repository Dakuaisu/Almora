//! Crates, the shop's settings, openings, godown rows, stock counts and standalone GST bills.
use alm_core::confirmation::{
    ConfirmationFixture, CrateTemplate, CrateTemplateError, GODOWN_ROW_GONE, GstBillId,
    ManualGodownError, ManualGodownInput, OpeningBalance, PhysicalCountError, PhysicalCountInput,
    StockCountReason,
};
use alm_core::projection::ShopDetailsError;
use alm_core::{CrateComponent, DraftCustomerId, ProductId, SaleUnit};

use super::{ROLE, State, bill, gst_error, rejected, said};
use crate::{AuthorityError, Intent, Outcome, gst_bill_key, stock_count_reason};

pub(super) fn apply(state: &mut State, intent: &Intent) -> Result<Outcome, AuthorityError> {
    match intent {
        Intent::SaveCrate(c) => {
            let components = c
                .components
                .iter()
                .map(|(product, quantity, piece)| {
                    Some(CrateComponent::new(
                        ProductId::new(*product),
                        quantity.positive()?,
                        if *piece {
                            SaleUnit::Piece
                        } else {
                            SaleUnit::Case
                        },
                    ))
                })
                .collect::<Option<Vec<_>>>()
                .ok_or(AuthorityError::Invalid)?;
            let template = CrateTemplate {
                name: c.name.clone(),
                components,
                price: c.price,
            };
            let fixture = &mut state.fixture;
            match c.id {
                Some(value) => {
                    let id = fixture.crate_template_id(ROLE, value).map_err(rejected)?;
                    fixture
                        .edit_crate_template(ROLE, id, template)
                        .map_err(|error| crate_refusal(fixture, error))?;
                    Ok(Outcome::Created(value))
                }
                None => {
                    let id = fixture
                        .save_crate_template(ROLE, template)
                        .map_err(|error| crate_refusal(fixture, error))?;
                    Ok(Outcome::Created(id.value()))
                }
            }
        }
        Intent::RecordRestore => Ok(Outcome::Done),
        Intent::ResolveLegacyQuarantine(decision) => {
            alm_core::legacy::resolve::resolve(&mut state.legacy, decision).map_err(rejected)?;
            Ok(Outcome::Done)
        }
        Intent::ImportLegacy(plan) => Ok(Outcome::Created(import_legacy(
            &mut state.legacy,
            &mut state.legacy_sources,
            plan,
        )?)),
        Intent::SetLoadingDefault { rate } => {
            state
                .fixture
                .set_bill_loading(ROLE, *rate)
                .map_err(rejected)?;
            state.shop.advance();
            Ok(Outcome::Done)
        }
        Intent::SetReorderDefault { level } => {
            state
                .fixture
                .save_product_reorder_default(ROLE, *level)
                .map_err(rejected)?;
            state.shop.advance();
            Ok(Outcome::Done)
        }
        Intent::SaveShopDetails(terms) => {
            state.shop = state
                .shop
                .save(terms.profile(), terms.reorder)
                .map_err(|error| match error {
                    ShopDetailsError::Outdated => AuthorityError::StaleReview,
                    other => rejected(other),
                })?;
            let fixture = &mut state.fixture;
            fixture
                .set_bill_loading(ROLE, terms.loading)
                .map_err(rejected)?;
            fixture
                .save_product_reorder_default(ROLE, terms.reorder)
                .map_err(rejected)?;
            Ok(Outcome::Done)
        }
        Intent::DeleteCrate { id } => {
            let fixture = &mut state.fixture;
            let id = fixture.crate_template_id(ROLE, *id).map_err(rejected)?;
            fixture.delete_crate_template(ROLE, id).map_err(rejected)?;
            Ok(Outcome::Done)
        }
        Intent::SaveOpening {
            customer,
            amount,
            date,
        } => {
            state
                .fixture
                .save_customer_opening(
                    ROLE,
                    &DraftCustomerId::new(customer.clone()),
                    OpeningBalance {
                        amount: *amount,
                        date: *date,
                    },
                )
                .map_err(rejected)?;
            Ok(Outcome::Done)
        }
        Intent::SaveGodown { item, cases, note } => {
            state
                .fixture
                .save_manual_godown(ROLE, ManualGodownInput { item, cases, note })
                .map_err(godown_error)?;
            Ok(Outcome::Done)
        }
        Intent::DeleteGodown { item } => {
            state
                .fixture
                .delete_manual_godown(ROLE, item)
                .map_err(godown_error)?;
            Ok(Outcome::Done)
        }
        Intent::CountStock {
            product,
            counted,
            fridge,
            date,
            reason,
            note,
            on_hand,
            loose,
            on_hand_pieces,
            pack,
        } => {
            let product = ProductId::new(*product);
            let current = state
                .fixture
                .open_physical_count(ROLE, product)
                .map_err(rejected)?;
            if on_hand_pieces.is_some_and(|n| n != current.on_hand_pieces)
                || pack.is_some_and(|n| n != current.pack)
                || (on_hand_pieces.is_none() && pack.is_none() && current.on_hand != *on_hand)
            {
                return Err(AuthorityError::StaleReview);
            }
            let reason: Option<StockCountReason> = match reason {
                Some(code) => Some(stock_count_reason(code).ok_or(AuthorityError::Invalid)?),
                None => None,
            };
            let counted = counted.to_string();
            let loose = loose.map(|n| n.to_string());
            let fridge = fridge.map(|f| f.to_string());
            state
                .fixture
                .submit_physical_count(
                    ROLE,
                    PhysicalCountInput {
                        product,
                        counted: &counted,
                        loose: loose.as_deref(),
                        on_hand_pieces: *on_hand_pieces,
                        pack: *pack,
                        fridge: fridge.as_deref(),
                        date: *date,
                        reason,
                        note: note.as_deref(),
                    },
                )
                .map_err(|error| match error {
                    PhysicalCountError::StaleReview => AuthorityError::StaleReview,
                    PhysicalCountError::MissingLoosePieces => {
                        said("Enter loose pieces (0 if none).")
                    }
                    PhysicalCountError::InvalidLoosePieces => {
                        said("Loose pieces must be a whole number.")
                    }
                    other => rejected(other),
                })?;
            Ok(Outcome::Done)
        }
        Intent::SaveGstBill { bill: text } | Intent::SaveReviewedGstBill { bill: text, .. } => {
            let mut bill = bill(text)?;
            let ledger = state.fixture.gst_bill_ledger(ROLE).map_err(rejected)?;
            let saved = ledger.bills.iter().find(|b| b.id == bill.id);
            let expected = match saved {
                Some(saved) => Some(saved.number.0),
                None => state.gst.get(&gst_bill_key(bill.id.0)).copied(),
            };
            if expected != Some(bill.number.0) {
                return Err(AuthorityError::StaleReview);
            }
            let previous = match intent {
                Intent::SaveReviewedGstBill { previous, .. } => *previous,
                _ => None,
            };
            if saved.map(|saved| saved.edit_version) != previous {
                return Err(AuthorityError::StaleReview);
            }
            bill.edit_version = previous
                .unwrap_or_default()
                .checked_add(1)
                .ok_or(AuthorityError::Invalid)?;
            let number = bill.number.0;
            state
                .fixture
                .put_gst_bill_record(ROLE, bill)
                .map_err(gst_error)?;
            Ok(Outcome::GstNumber(number))
        }
        Intent::CancelGstBill { id } => {
            state
                .fixture
                .cancel_gst_bill(ROLE, GstBillId(*id))
                .map_err(gst_error)?;
            Ok(Outcome::Done)
        }
        Intent::DeleteGstBill { id } => {
            state
                .fixture
                .delete_gst_bill(ROLE, GstBillId(*id))
                .map_err(gst_error)?;
            // Deleting the highest-numbered bill frees its number again, as in the HTML.
            state.gst.remove(&gst_bill_key(*id));
            Ok(Outcome::Done)
        }
        Intent::ImportGstBill {
            bill: text,
            deleted,
        } => {
            let bill = text.as_deref().map(bill).transpose()?;
            let number = bill.as_ref().map(|b| (b.id.0, b.number.0));
            state
                .fixture
                .import_gst_bill_record(ROLE, bill, deleted.map(GstBillId))
                .map_err(gst_error)?;
            if let Some((id, number)) = number {
                state.gst.insert(gst_bill_key(id), number);
            }
            Ok(Outcome::Done)
        }
        _ => Err(AuthorityError::Invalid),
    }
}

/// A crate whose component does not come to whole pieces is refused in the authority's words.
fn crate_refusal(fixture: &ConfirmationFixture, error: CrateTemplateError) -> AuthorityError {
    match error {
        CrateTemplateError::Quantity(quantity) => fixture
            .quantity_refusal(quantity)
            .map_or_else(|| rejected(quantity), AuthorityError::Rejected),
        other => rejected(other),
    }
}

fn godown_error(error: ManualGodownError) -> AuthorityError {
    match error {
        ManualGodownError::ItemNameRequired => said("Type an item name"),
        ManualGodownError::InvalidCases => said("Enter quantity (cases)"),
        ManualGodownError::NotFound => said(GODOWN_ROW_GONE),
        ManualGodownError::AccessDenied => AuthorityError::Denied,
    }
}

/// The authority's legacy import: the source file must hash to the plan's digest; it is kept
/// by digest and the plan applied (`legacy::import::apply`).
pub(in crate::local) fn import_legacy(
    imports: &mut alm_core::legacy::import::LegacyImports,
    sources: &mut std::collections::BTreeMap<String, std::sync::Arc<str>>,
    plan: &alm_core::legacy::import::ImportPlan,
) -> Result<u64, AuthorityError> {
    alm_core::legacy::import::check_source(plan).map_err(rejected)?;
    let id = alm_core::legacy::import::apply(imports, plan);
    sources
        .entry(plan.digest.clone())
        .or_insert_with(|| plan.source.as_str().into());
    Ok(id)
}
