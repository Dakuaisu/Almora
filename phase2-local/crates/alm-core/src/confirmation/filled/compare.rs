//! The rows of a file beside the rows an authority sends, and what a shop's rows add up to.
use std::collections::BTreeSet;

use serde_json::Value;

use crate::confirmation::ConfirmationError;
use crate::confirmation::owner_billing::CustomerFilter;
use crate::projection::ProjectionSnapshot;
use crate::projection::rows::drop_computed;
use crate::{Money, Role};

/// The first place where `held`, an authority's rows, are not `file`'s; `None` when they are the
/// same. The lists a device works out for itself are left out, as they are not in every file; so
/// are the shop's details when the file is from a server that kept none.
pub fn difference(file: &Value, held: &Value) -> Option<String> {
    let (mut file, mut held) = (file.clone(), held.clone());
    drop_computed(&mut file);
    drop_computed(&mut held);
    if file["shop"].is_null()
        && let Some(held) = held.as_object_mut()
    {
        held.remove("shop");
    }
    first(Some(&file), Some(&held), "")
}

fn first(file: Option<&Value>, held: Option<&Value>, path: &str) -> Option<String> {
    if file == held {
        return None;
    }
    let step = |name: &str| match path {
        "" => name.to_owned(),
        path => format!("{path} › {name}"),
    };
    match (file, held) {
        (Some(Value::Object(a)), Some(Value::Object(b))) => {
            let names: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
            names
                .into_iter()
                .find_map(|name| first(a.get(name), b.get(name), &step(name)))
        }
        (Some(Value::Array(a)), Some(Value::Array(b))) => (0..a.len().max(b.len()))
            .find_map(|n| first(a.get(n), b.get(n), &step(&format!("row {}", n + 1)))),
        _ => Some(path.to_owned()),
    }
}

/// What a shop's rows hold and add up to, for a person to compare two of them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShopTotals {
    pub bills: usize,
    pub cancelled: usize,
    /// The bills not cancelled.
    pub sales: Money,
    pub receivable: Money,
    pub products: usize,
    pub customers: usize,
    pub stock_pieces: i64,
    /// `None` when a lot's cost is unknown.
    pub stock_value: Option<Money>,
}

impl ShopTotals {
    /// # Errors
    /// Rejects rows without the Owner's values and totals too large.
    pub fn of(rows: &ProjectionSnapshot) -> Result<Self, ConfirmationError> {
        let owner = rows.owner.as_ref().ok_or(ConfirmationError::AccessDenied)?;
        let live = rows.sales.iter().filter(|sale| !sale.cancelled);
        let sales = live
            .clone()
            .try_fold(0_i64, |sum, sale| sum.checked_add(sale.total.minor_units()))
            .ok_or(ConfirmationError::Overflow)?;
        let stock_pieces = (owner.book.products.iter())
            .try_fold(0_i64, |sum, product| sum.checked_add(product.piece_qty))
            .ok_or(ConfirmationError::Overflow)?;
        Ok(Self {
            bills: rows.sales.len(),
            cancelled: rows.sales.len() - live.count(),
            sales: Money::from_minor_units(sales),
            receivable: rows
                .customer_view(Role::Owner, &CustomerFilter::All)?
                .receivable,
            products: owner.book.products.len(),
            customers: rows.customers.len(),
            stock_pieces,
            stock_value: owner.stock_value,
        })
    }
}
