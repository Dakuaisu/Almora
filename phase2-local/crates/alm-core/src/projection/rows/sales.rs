//! The Owner's Sales list and bill costs from the book's bills, as `pull_projection` sends them:
//! a customer's balance is on each of the customer's bills, so sending the list would send every
//! one of them again after one payment.
use std::collections::BTreeMap;

use super::super::book::{BookCustomerRef, BookFormatError, BookSale};
use super::super::{ProjectedCustomer, ProjectedSale};
use crate::{DraftId, Money};

type SaleCost = (DraftId, Money, Option<Money>);

/// The Sales rows, newest bill first, and the revenue and cost of each bill not cancelled.
pub(super) fn from_book(
    bills: &[BookSale],
    customers: &[ProjectedCustomer],
) -> Result<(Vec<ProjectedSale>, Vec<SaleCost>), BookFormatError> {
    let balances: BTreeMap<&str, Money> = customers
        .iter()
        .map(|customer| (customer.id.as_str(), customer.balance))
        .collect();
    let mut rows = Vec::with_capacity(bills.len());
    let mut costs = Vec::with_capacity(bills.len());
    for bill in bills.iter().rev() {
        rows.push(row(bill, &balances)?);
        if !bill.cancelled {
            costs.push((bill.draft, revenue(bill)?, bill.cost));
        }
    }
    Ok((rows, costs))
}

fn row(
    bill: &BookSale,
    balances: &BTreeMap<&str, Money>,
) -> Result<ProjectedSale, BookFormatError> {
    let paid = bill.received.unwrap_or(Money::from_minor_units(0));
    let (customer, balance) = match &bill.customer {
        BookCustomerRef::Unassigned => ("", None),
        BookCustomerRef::Typed(name) => (name.as_str(), None),
        BookCustomerRef::Selected { id, name } => {
            (name.as_str(), balances.get(id.as_str()).copied())
        }
    };
    let balance = match balance {
        _ if bill.cancelled => Money::from_minor_units(0),
        Some(balance) => balance,
        None => bill
            .total
            .minor_units()
            .checked_sub(paid.minor_units())
            .map(Money::from_minor_units)
            .ok_or(BookFormatError)?,
    };
    // The ordinary lines' items; a crate row is one item, named by its crate.
    let items = bill
        .items
        .iter()
        .take(bill.lines.len())
        .filter_map(|(_, item)| item.clone())
        .chain(bill.crate_rows.iter().map(|row| {
            row.price
                .as_ref()
                .map(|(name, _)| name.clone())
                .unwrap_or_default()
        }))
        .collect();
    Ok(ProjectedSale {
        draft_id: bill.draft,
        invoice: bill.invoice,
        date: bill.date.ok_or(BookFormatError)?,
        customer: customer.to_owned(),
        items,
        lines: u32::try_from(bill.lines.len() + bill.crate_rows.len())
            .map_err(|_| BookFormatError)?,
        packets: bill.quantity,
        total: bill.total,
        paid,
        mode: bill.mode,
        cancelled: bill.cancelled,
        cancel_reason: bill.cancel_reason.clone(),
        balance,
    })
}

/// The bill without its loading: each line and crate row at the price it was charged.
fn revenue(bill: &BookSale) -> Result<Money, BookFormatError> {
    let charged = |index: usize| {
        let term = bill.checkout.as_ref().and_then(|c| c.lines.get(index));
        match term {
            Some(&(true, _, piece, _)) => Some(piece),
            Some(&(false, _, _, case)) => Some(case),
            None => bill.prices.get(index).copied(),
        }
    };
    let quantities = bill
        .lines
        .iter()
        .map(|line| line.quantity)
        .chain(bill.crate_rows.iter().map(|row| row.quantity));
    let mut sum = 0_i64;
    for (index, quantity) in quantities.enumerate() {
        sum = charged(index)
            .and_then(|price| price.minor_units().checked_mul(i64::from(quantity)))
            .and_then(|amount| sum.checked_add(amount))
            .ok_or(BookFormatError)?;
    }
    Ok(Money::from_minor_units(sum))
}
