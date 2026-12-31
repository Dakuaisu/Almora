//! The simulation's catalog, purchasing, stock, opening, godown and GST commands: each runs
//! the same core rule the screens used to call directly, on the state copy `commit` rolls back.
use alm_core::confirmation::{GstBill, PurchaseOrderId, PurchaseSupplierId};
use alm_core::{Quantity, Role};

use super::{State, rejected};
use crate::{AuthorityError, Intent, Outcome};

mod books;
pub(super) use books::import_legacy;
mod purchasing;

const ROLE: Role = Role::Owner;

fn said(text: impl Into<String>) -> AuthorityError {
    AuthorityError::Rejected(text.into())
}

fn order_id(state: &State, index: u64) -> Result<PurchaseOrderId, AuthorityError> {
    state
        .fixture
        .purchase_orders(ROLE)
        .map_err(rejected)?
        .iter()
        .filter(|order| !order.deleted())
        .map(|order| order.id)
        .find(|id| u64::try_from(id.index()).is_ok_and(|i| i == index))
        .ok_or_else(|| said("Purchase order not found"))
}

fn supplier_id(state: &State, index: u64) -> Result<PurchaseSupplierId, AuthorityError> {
    state
        .fixture
        .purchase_suppliers(ROLE)
        .map_err(rejected)?
        .iter()
        .map(|supplier| supplier.id)
        .find(|id| u64::try_from(id.index()).is_ok_and(|i| i == index))
        .ok_or_else(|| said("Unknown supplier"))
}

/// Rejects as stale when a PO's remaining quantities differ from the reviewed ones.
fn check_remaining(
    state: &State,
    id: PurchaseOrderId,
    remaining: &[Quantity],
) -> Result<(), AuthorityError> {
    let order = state
        .fixture
        .purchase_orders(ROLE)
        .map_err(rejected)?
        .iter()
        .find(|order| order.id == id)
        .ok_or_else(|| said("Purchase order not found"))?;
    let current: Vec<Quantity> = order
        .items
        .iter()
        .map(alm_core::confirmation::SavedPurchaseLine::remaining)
        .collect();
    if current == remaining {
        Ok(())
    } else {
        Err(AuthorityError::StaleReview)
    }
}

fn index(value: usize) -> Result<u64, AuthorityError> {
    u64::try_from(value).map_err(|_| AuthorityError::Invalid)
}

fn bill(text: &str) -> Result<GstBill, AuthorityError> {
    GstBill::from_record_text(text).map_err(|_| AuthorityError::Invalid)
}

fn gst_error(error: alm_core::confirmation::GstBillError) -> AuthorityError {
    error.warning().map_or_else(|| rejected(error), said)
}

pub(super) fn apply(state: &mut State, intent: &Intent) -> Result<Outcome, AuthorityError> {
    match intent {
        Intent::SaveProduct(_)
        | Intent::DeleteProduct { .. }
        | Intent::AddSupplier { .. }
        | Intent::EditSupplier { .. }
        | Intent::DeleteSupplier { .. }
        | Intent::SetSupplierPrices { .. }
        | Intent::SavePurchaseOrder(_)
        | Intent::EditPurchaseOrder { .. }
        | Intent::DeletePurchaseOrder { .. }
        | Intent::ReceivePurchaseOrder { .. }
        | Intent::ReceiveGoods { .. }
        | Intent::ClosePurchaseOrder { .. } => purchasing::apply(state, intent),
        Intent::SaveCrate(_)
        | Intent::DeleteCrate { .. }
        | Intent::SetReorderDefault { .. }
        | Intent::SetLoadingDefault { .. }
        | Intent::SaveShopDetails(_)
        | Intent::RecordRestore
        | Intent::ImportLegacy(_)
        | Intent::ResolveLegacyQuarantine(_)
        | Intent::SaveOpening { .. }
        | Intent::SaveCustomer(_)
        | Intent::DeleteCustomer { .. }
        | Intent::SaveGodown { .. }
        | Intent::DeleteGodown { .. }
        | Intent::CountStock { .. }
        | Intent::SaveGstBill { .. }
        | Intent::SaveReviewedGstBill { .. }
        | Intent::CancelGstBill { .. }
        | Intent::DeleteGstBill { .. }
        | Intent::ImportGstBill { .. } => books::apply(state, intent),
        // `commit` replaces the whole state for a fill.
        Intent::FillFromBackup(_)
        | Intent::PostSale(_)
        | Intent::SellCrate(_)
        | Intent::CancelSale { .. }
        | Intent::RestoreSale { .. }
        | Intent::EditSale { .. }
        | Intent::EditBill { .. }
        | Intent::RecordReceipt { .. }
        | Intent::SaveCashDay { .. }
        | Intent::DeleteCashDay { .. } => Err(AuthorityError::Invalid),
    }
}
