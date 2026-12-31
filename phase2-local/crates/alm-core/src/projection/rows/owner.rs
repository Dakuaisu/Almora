//! The Owner-only values of a projection batch.
use serde_json::Value;

use super::super::book::{self, BookFormatError};
use super::super::{OwnerValues, ProjectedPurchaseLine, ProjectedPurchaseOrder};
use super::{date, list, money, number, quantity, text};
use crate::Money;

pub(super) fn decode_owner(o: &Value) -> Result<OwnerValues, BookFormatError> {
    Ok(OwnerValues {
        sale_costs: list(&o["sale_costs"])
            .iter()
            .map(|r| {
                Ok((
                    crate::DraftId::from_json(&r[0]).ok_or(BookFormatError)?,
                    money(&r[1]),
                    r[2].as_i64().map(Money::from_minor_units),
                ))
            })
            .collect::<Result<_, BookFormatError>>()?,
        stock_value: o["stock_value"].as_i64().map(Money::from_minor_units),
        buy_rates: list(&o["buy_rates"])
            .iter()
            .map(|r| (number(&r[0]), money(&r[1])))
            .collect(),
        supplier_prices: list(&o["supplier_prices"])
            .iter()
            .map(|r| (number(&r[0]), number(&r[1]), money(&r[2])))
            .collect(),
        purchase_orders: list(&o["purchase_orders"])
            .iter()
            .map(|po| {
                Ok(ProjectedPurchaseOrder {
                    id: number(&po["id"]),
                    supplier: text(&po["supplier"]),
                    date: date(&po["date"])?,
                    status: text(&po["status"]),
                    lines: list(&po["lines"])
                        .iter()
                        .map(|l| {
                            Ok(ProjectedPurchaseLine {
                                item: text(&l["item"]),
                                product: l["product"].as_u64(),
                                ordered: quantity(&l["ordered"])?,
                                received: quantity(&l["received"])?,
                                remaining: quantity(&l["remaining"])?,
                                rate: money(&l["rate"]),
                            })
                        })
                        .collect::<Result<_, BookFormatError>>()?,
                })
            })
            .collect::<Result<_, BookFormatError>>()?,
        book: if o["book"].is_object() {
            book::from_json(&o["book"])?
        } else {
            book::OwnerBook::default()
        },
    })
}
