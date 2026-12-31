//! The per-screen projection rows of `pull_projection`, both ways.
use serde_json::Value;

use super::book::BookFormatError;
use super::{
    ProjectedCashDay, ProjectedCrate, ProjectedCustomer, ProjectedCustomerName, ProjectedGodownRow,
    ProjectedGstBill, ProjectedProduct, ProjectedProductTerms, ProjectedReceipt, ProjectedSale,
    ProjectedStock, ProjectedSupplier, ProjectionSnapshot, ShopDetails,
};
use crate::confirmation::manual_cashbook::CashBookAmounts;
use crate::{BillDate, Money, Quantity, Role};

mod encode;
mod owner;
mod sales;
pub use encode::encode_rows;
use owner::decode_owner;

/// Takes out the lists [`decode_rows`] computes when they are not sent.
pub fn drop_computed(rows: &mut Value) {
    if let Some(rows) = rows.as_object_mut() {
        rows.remove("sales");
        if let Some(Value::Object(owner)) = rows.get_mut("owner") {
            owner.remove("sale_costs");
        }
    }
}

fn number(value: &Value) -> u64 {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|t| t.parse().ok()))
        .unwrap_or(0)
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn money(value: &Value) -> Money {
    Money::from_minor_units(value.as_i64().unwrap_or(0))
}

fn small(value: &Value) -> Result<u32, BookFormatError> {
    u32::try_from(number(value)).map_err(|_| BookFormatError)
}

fn quantity(value: &Value) -> Result<Quantity, BookFormatError> {
    Quantity::from_json(value).ok_or(BookFormatError)
}

/// A stock figure (DEC-041) or a bill's packets (DEC-044), which may be below zero; as lenient as
/// [`number`] otherwise.
fn signed(value: &Value) -> i64 {
    value
        .as_i64()
        .or_else(|| value.as_str().and_then(|t| t.parse().ok()))
        .unwrap_or(0)
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn date(value: &Value) -> Result<BillDate, BookFormatError> {
    value
        .as_str()
        .and_then(|t| t.parse().ok())
        .ok_or(BookFormatError)
}

/// Pack Size, Unit and MRP (DEC-039): `pack_size`, `uom`, `mrp`, absent from older authorities.
fn label(r: &Value) -> Result<crate::confirmation::ProductLabel, BookFormatError> {
    let mrp = match &r["mrp"] {
        Value::Null => None,
        value => Some(
            value
                .as_i64()
                .filter(|mrp| *mrp >= 0)
                .map(Money::from_minor_units)
                .ok_or(BookFormatError)?,
        ),
    };
    Ok(crate::confirmation::ProductLabel {
        pack_size: text(&r["pack_size"]),
        uom: text(&r["uom"]),
        mrp,
    })
}

/// One snapshot's rows in the wire format, for `role`. An Owner's rows without the Sales list
/// get it, and each bill's cost, from the book's bills and the customers' balances.
///
/// # Errors
/// [`BookFormatError`] for rows no authority sends.
pub fn decode_rows(d: &Value, role: Role) -> Result<ProjectionSnapshot, BookFormatError> {
    let mut s = ProjectionSnapshot {
        sales_unsupported: match &d["sales_unsupported"] {
            Value::Null => None,
            id => Some(crate::DraftId::from_json(id).ok_or(BookFormatError)?),
        },
        catalog: list(&d["catalog"])
            .iter()
            .map(|r| {
                Ok(ProjectedProduct {
                    id: number(&r["id"]),
                    name: text(&r["name"]),
                    rate: money(&r["rate"]),
                    label: label(r)?,
                    pack: if r["pack"].is_null() {
                        1
                    } else {
                        small(&r["pack"])?.max(1)
                    },
                })
            })
            .collect::<Result<_, BookFormatError>>()?,
        shop: ShopDetails::from_json(&d["shop"], role),
        ..ProjectionSnapshot::default()
    };
    if role != Role::Owner {
        // A Manager file holds the catalog and customer names only, whatever was sent.
        s.customer_names = list(&d["customer_names"])
            .iter()
            .map(|r| ProjectedCustomerName {
                id: text(&r["id"]),
                name: text(&r["name"]),
            })
            .collect();
        // DEC-034: the customers with balances and contacts, and the book without costs,
        // whatever else the object held.
        s.customers = customers(&d["customers"], role);
        let manager = &d["manager"];
        if manager.is_object() {
            s.manager = Some(crate::projection::ManagerValues {
                book: crate::projection::book::from_json(&crate::projection::book::manager_json(
                    &manager["book"],
                ))
                .map_err(|_| BookFormatError)?,
                loading: money(&manager["loading"]),
            });
        }
        return Ok(s);
    }
    s.products = list(&d["products"])
        .iter()
        .map(|r| {
            Ok(ProjectedProductTerms {
                id: number(&r["id"]),
                item: text(&r["item"]),
                brand: text(&r["brand"]),
                sell: money(&r["sell"]),
                reorder_level: small(&r["reorder_level"])?,
                label: label(r)?,
            })
        })
        .collect::<Result<_, BookFormatError>>()?;
    s.stock = list(&d["stock"])
        .iter()
        .map(|r| {
            Ok(ProjectedStock {
                product: number(&r["product"]),
                item: text(&r["item"]),
                brand: text(&r["brand"]),
                on_hand: signed(&r["on_hand"]),
                reorder_level: small(&r["reorder_level"])?,
            })
        })
        .collect::<Result<_, BookFormatError>>()?;
    s.customers = customers(&d["customers"], role);
    s.sales = list(&d["sales"])
        .iter()
        .map(|r| {
            Ok(ProjectedSale {
                draft_id: crate::DraftId::from_json(&r["draft_id"]).ok_or(BookFormatError)?,
                invoice: number(&r["invoice"]),
                date: date(&r["date"])?,
                customer: text(&r["customer"]),
                items: list(&r["items"]).iter().map(text).collect(),
                lines: small(&r["lines"])?,
                packets: signed(&r["packets"]),
                total: money(&r["total"]),
                paid: money(&r["paid"]),
                mode: match (r["credit"].as_bool(), r["online"].as_bool()) {
                    (Some(true), Some(true)) => return Err(BookFormatError),
                    (Some(true), _) => crate::confirmation::PaymentMode::Credit,
                    (_, Some(true)) => crate::confirmation::PaymentMode::Online,
                    _ => crate::confirmation::PaymentMode::Cash,
                },
                cancelled: r["cancelled"].as_bool().unwrap_or(false),
                cancel_reason: r["cancel_reason"].as_str().map(str::to_owned),
                balance: money(&r["balance"]),
            })
        })
        .collect::<Result<_, BookFormatError>>()?;
    s.receipts = list(&d["receipts"])
        .iter()
        .map(|r| {
            Ok(ProjectedReceipt {
                slot: number(&r["slot"]),
                date: date(&r["date"])?,
                customer: text(&r["customer"]),
                amount: money(&r["amount"]),
                online: r["online"].as_bool().unwrap_or(false),
            })
        })
        .collect::<Result<_, BookFormatError>>()?;
    s.cash_days = list(&d["cash_days"])
        .iter()
        .map(|r| {
            Ok(ProjectedCashDay {
                id: number(&r["id"]),
                date: date(&r["date"])?,
                amounts: CashBookAmounts {
                    cash: money(&r["cash"]),
                    paytm: money(&r["paytm"]),
                    phonepe: money(&r["phonepe"]),
                    goods: money(&r["goods"]),
                    misc: money(&r["misc"]),
                    salary: money(&r["salary"]),
                    debt: money(&r["debt"]),
                },
                notes: crate::confirmation::manual_cashbook::CashDayNotes {
                    goods: text(&r["goods_note"]),
                    misc: text(&r["misc_note"]),
                },
            })
        })
        .collect::<Result<_, BookFormatError>>()?;
    s.suppliers = list(&d["suppliers"])
        .iter()
        .map(|r| ProjectedSupplier {
            id: number(&r["id"]),
            name: text(&r["name"]),
            mobile: text(&r["mobile"]),
            note: text(&r["note"]),
            deleted: r["deleted"].as_bool().unwrap_or(false),
        })
        .collect();
    s.crates = list(&d["crates"])
        .iter()
        .map(|r| {
            Ok(ProjectedCrate {
                id: number(&r["id"]),
                name: text(&r["name"]),
                price: money(&r["price"]),
                components: small(&r["components"])?,
            })
        })
        .collect::<Result<_, BookFormatError>>()?;
    s.godown = list(&d["godown"])
        .iter()
        .map(|r| {
            Ok(ProjectedGodownRow {
                item: text(&r["item"]),
                cases: quantity(&r["cases"])?,
                note: text(&r["note"]),
            })
        })
        .collect::<Result<_, BookFormatError>>()?;
    s.gst_bills = list(&d["gst_bills"])
        .iter()
        .map(|r| {
            Ok(ProjectedGstBill {
                id: number(&r["id"]),
                number: number(&r["number"]),
                date: date(&r["date"])?,
                customer: text(&r["customer"]),
                cancelled: r["cancelled"].as_bool().unwrap_or(false),
            })
        })
        .collect::<Result<_, BookFormatError>>()?;
    if d["owner"].is_object() {
        let mut owner = decode_owner(&d["owner"])?;
        if d["sales"].is_null() && s.sales_unsupported.is_none() {
            (s.sales, owner.sale_costs) = sales::from_book(&owner.book.sales, &s.customers)?;
        }
        s.owner = Some(owner);
    }
    Ok(s)
}

/// The customer rows; a GSTIN is the Owner's (DEC-042), whatever a Manager was sent.
fn customers(rows: &Value, role: Role) -> Vec<ProjectedCustomer> {
    list(rows)
        .iter()
        .map(|r| ProjectedCustomer {
            id: text(&r["id"]),
            name: text(&r["name"]),
            balance: money(&r["balance"]),
            mobile: text(&r["mobile"]),
            addr1: text(&r["addr1"]),
            addr2: text(&r["addr2"]),
            gstin: match role {
                Role::Owner => text(&r["gstin"]),
                Role::Manager => String::new(),
            },
        })
        .collect()
}
