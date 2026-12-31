//! Products, supplier quotes and purchase orders.
use alm_core::ProductId;
use alm_core::confirmation::{
    ConfirmationFixture, ProductText, PurchaseDraft, PurchaseError, PurchaseLine, PurchaseSupplier,
    ReceiveLine, ReceiveRequest, SupplierContact, SupplierContactError, SupplierPriceEdit,
};

use super::{ROLE, State, check_remaining, index, order_id, rejected, said, supplier_id};
use crate::{AuthorityError, Intent, Outcome};

pub(super) fn apply(state: &mut State, intent: &Intent) -> Result<Outcome, AuthorityError> {
    match intent {
        Intent::SaveProduct(p) => {
            let id = ProductId::new(p.id);
            let fixture = &mut state.fixture;
            let mut entry = if p.new {
                fixture.begin_product_entry(ROLE, id)
            } else {
                fixture.open_product_entry(ROLE, id)
            }
            .map_err(rejected)?;
            if let Some((buy, sell)) = p.reviewed {
                let pricing = entry.pricing();
                if (pricing.buy(), pricing.sell()) != (buy, sell) {
                    return Err(AuthorityError::StaleReview);
                }
            }
            let reorder = p.reorder.map(|r| r.to_string()).unwrap_or_default();
            let text = ProductText {
                item: &p.item,
                brand: &p.brand,
                buy: &p.buy.to_rupee_text(),
                sell: &p.sell.to_rupee_text(),
                reorder_level: &reorder,
            };
            let failed = |error: alm_core::confirmation::ProductEntryError| {
                error.warning_text().map_or_else(|| rejected(error), said)
            };
            entry.apply_text(&text).map_err(failed)?;
            if p.costs.is_some_and(|c| {
                [c.average, c.opening]
                    .into_iter()
                    .flatten()
                    .any(|m| m.minor_units() < 0)
            }) {
                return Err(said(
                    "Costs must be amounts in rupees (0 or more), or blank.",
                ));
            }
            entry.packet_quantity = p.pack;
            // DEC-039: a save from before Pack Size, Unit and MRP leaves them as they are.
            entry.label.clone_from(&p.label);
            // A save from before GST %, Cess % and HSN leaves them as they are.
            if let Some(tax) = &p.tax {
                entry.tax.clone_from(tax);
            }
            fixture.save_product_entry(ROLE, &entry).map_err(failed)?;
            if let Some(costs) = p.costs {
                fixture.set_product_costs(ROLE, id, costs).map_err(failed)?;
            }
            Ok(Outcome::Done)
        }
        Intent::DeleteProduct { id } => {
            state
                .fixture
                .delete_product(ROLE, ProductId::new(*id))
                .map_err(rejected)?;
            Ok(Outcome::Done)
        }
        Intent::AddSupplier { name, mobile, note } => {
            let saved = state
                .fixture
                .save_supplier_contact(
                    ROLE,
                    &SupplierContact {
                        id: None,
                        name: name.clone(),
                        mobile: mobile.clone(),
                        note: note.clone(),
                    },
                )
                .map_err(supplier_refusal)?;
            Ok(Outcome::Created(index(saved.id.index())?))
        }
        Intent::EditSupplier {
            id,
            name,
            mobile,
            note,
        } => {
            let id = supplier_id(state, *id)?;
            state
                .fixture
                .save_supplier_contact(
                    ROLE,
                    &SupplierContact {
                        id: Some(id),
                        name: name.clone(),
                        mobile: mobile.clone(),
                        note: note.clone(),
                    },
                )
                .map_err(supplier_refusal)?;
            Ok(Outcome::Done)
        }
        Intent::DeleteSupplier { id } => {
            let id = supplier_id(state, *id)?;
            state
                .fixture
                .delete_supplier(ROLE, id)
                .map_err(supplier_refusal)?;
            Ok(Outcome::Done)
        }
        Intent::SetSupplierPrices { product, rates } => {
            for (supplier, rate) in rates {
                let supplier = supplier_id(state, *supplier)?;
                state
                    .fixture
                    .edit_comparison_price(
                        ROLE,
                        SupplierPriceEdit {
                            product: ProductId::new(*product),
                            supplier,
                            rate: *rate,
                        },
                    )
                    .map_err(rejected)?;
            }
            Ok(Outcome::Done)
        }
        Intent::SavePurchaseOrder(po) => {
            let draft = purchase_draft(state, po)?;
            let id = state
                .fixture
                .save_purchase_order(ROLE, &draft)
                .map_err(|e| order_refusal(&state.fixture, e))?;
            Ok(Outcome::Created(index(id.index())?))
        }
        Intent::DeletePurchaseOrder { po, edits } => {
            let id = order_id(state, *po)?;
            (state.fixture.delete_purchase_order(ROLE, id, *edits))
                .map(|()| Outcome::Done)
                .map_err(|e| order_refusal(&state.fixture, e))
        }
        Intent::EditPurchaseOrder { po, edits, terms } => {
            let draft = purchase_draft(state, terms)?;
            let id = order_id(state, *po)?;
            (state.fixture.edit_purchase_order(ROLE, id, *edits, &draft))
                .map(|()| Outcome::Done)
                .map_err(|e| order_refusal(&state.fixture, e))
        }
        Intent::ReceivePurchaseOrder {
            po,
            date,
            today,
            lines,
            remaining,
        } => {
            let id = order_id(state, *po)?;
            check_remaining(state, id, remaining)?;
            let lines: Vec<ReceiveLine> = lines
                .iter()
                .map(|(quantity, rate)| ReceiveLine {
                    quantity: *quantity,
                    rate: *rate,
                })
                .collect();
            let result = state
                .fixture
                .receive_purchase_order(ReceiveRequest {
                    role: ROLE,
                    id,
                    date: *date,
                    today: *today,
                    lines: &lines,
                })
                .map_err(|e| order_refusal(&state.fixture, e))?;
            match result.warning() {
                Some(warning) => Err(said(warning)),
                None => Ok(Outcome::Done),
            }
        }
        Intent::ReceiveGoods {
            po,
            date,
            today,
            lines,
            remaining,
        } => {
            let id = order_id(state, *po)?;
            check_remaining(state, id, remaining)?;
            let lines: Vec<_> = lines
                .iter()
                .map(|quantity| ReceiveLine {
                    quantity: *quantity,
                    rate: alm_core::Money::from_minor_units(0),
                })
                .collect();
            let result = state
                .fixture
                .receive_purchase_order(ReceiveRequest {
                    role: alm_core::Role::Manager,
                    id,
                    date: *date,
                    today: *today,
                    lines: &lines,
                })
                .map_err(|e| order_refusal(&state.fixture, e))?;
            match result.warning() {
                Some(warning) => Err(said(warning)),
                None => Ok(Outcome::Done),
            }
        }
        Intent::ClosePurchaseOrder { po, remaining } => {
            let id = order_id(state, *po)?;
            check_remaining(state, id, remaining)?;
            state
                .fixture
                .close_remaining(ROLE, id, true)
                .map_err(|e| said(e.to_string()))?;
            Ok(Outcome::Done)
        }
        _ => Err(AuthorityError::Invalid),
    }
}

/// The same words as the SQL authority's purchase functions.
fn order_refusal(fixture: &ConfirmationFixture, error: PurchaseError) -> AuthorityError {
    match error {
        PurchaseError::StaleOrder => AuthorityError::StaleReview,
        PurchaseError::Quantity(split) => fixture
            .quantity_refusal(split)
            .map_or_else(|| said(error.to_string()), said),
        error => said(error.to_string()),
    }
}

/// The same words as the SQL authority's `add_supplier`.
fn supplier_refusal(error: SupplierContactError) -> AuthorityError {
    match error {
        SupplierContactError::NameRequired => said("Enter name"),
        SupplierContactError::NameTaken => said("Enter a new supplier name."),
        SupplierContactError::SupplierNotFound => said("Unknown supplier"),
        SupplierContactError::AccessDenied => AuthorityError::Denied,
    }
}

fn purchase_draft(
    state: &State,
    po: &crate::intent::PurchaseOrderTerms,
) -> Result<PurchaseDraft, AuthorityError> {
    let supplier = match &po.supplier {
        Some((id, name)) => Some(PurchaseSupplier {
            id: id.map(|i| supplier_id(state, i)).transpose()?,
            name: name.clone(),
        }),
        None => None,
    };
    let items = po
        .lines
        .iter()
        .map(|line| {
            Ok(PurchaseLine {
                item: line.item.clone(),
                product_id: line.product.map(ProductId::new),
                ordered: line.ordered.positive().ok_or(AuthorityError::Invalid)?,
                rate: line.rate,
            })
        })
        .collect::<Result<_, AuthorityError>>()?;
    Ok(PurchaseDraft {
        supplier,
        date: po.date,
        note: po.note.clone(),
        items,
    })
}
