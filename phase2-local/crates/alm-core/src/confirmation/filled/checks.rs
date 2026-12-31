//! What a file's rows must hold together before a shop is made of them.
use std::collections::{BTreeMap, BTreeSet};

use super::{FillError, named};
use crate::projection::ProjectionSnapshot;
use crate::projection::book::OwnerBook;

/// Every record another one names is there, each next number is free, and no amount is one the
/// authority would have refused.
pub(super) fn check_records(
    book: &OwnerBook,
    snapshot: &ProjectionSnapshot,
) -> Result<(), FillError> {
    let found = |held: bool, what| held.then_some(()).ok_or(FillError::Unknown(what));
    let free = |held: bool, what| held.then_some(()).ok_or(FillError::Number(what));
    let products: BTreeSet<u64> = book.products.iter().map(|p| p.id).collect();
    let customers: BTreeSet<&str> = book.customers.iter().map(|c| c.id.as_str()).collect();
    let listed: BTreeSet<&str> = snapshot.customers.iter().map(|c| c.id.as_str()).collect();
    for customer in book.customers.iter().filter(|c| c.registered) {
        found(listed.contains(customer.id.as_str()), "a customer")?;
    }
    for (id, _) in named(book) {
        found(customers.contains(id), "a customer")?;
    }
    for receipt in &book.receipts {
        found(customers.contains(receipt.customer.as_str()), "a customer")?;
    }
    for (product, ..) in &book.checkout_terms {
        found(products.contains(product), "a product")?;
    }
    let p = &book.purchasing;
    let suppliers: BTreeSet<u64> = p.suppliers.iter().map(|s| s.id).collect();
    let names: BTreeSet<&str> = p.suppliers.iter().map(|s| s.name.as_str()).collect();
    for order in &p.orders {
        found(suppliers.contains(&order.supplier), "a supplier")?;
    }
    for (product, quotes) in &p.quotes {
        found(products.contains(product), "a product")?;
        for (name, _) in quotes {
            found(names.contains(name.as_str()), "a supplier")?;
        }
    }
    let manifests: BTreeSet<u64> = book.legacy.manifests.iter().map(|m| m.id).collect();
    for record in &book.legacy.records {
        found(manifests.contains(&record.manifest), "an old-app import")?;
    }
    let s = &book.settings;
    let mut invoices = BTreeSet::new();
    for sale in &book.sales {
        if sale.invoice == 0 || !invoices.insert(sale.invoice) {
            return Err(FillError::Bill(sale.invoice));
        }
        free(sale.invoice < s.next_invoice, "bill")?;
    }
    for day in &book.cash_days {
        free(day.id < s.next_cash, "Cash Book")?;
    }
    for template in &book.crates.templates {
        free(template.id <= book.crates.last_id, "crate")?;
    }
    let allowed = book
        .products
        .iter()
        .all(|p| p.sell.minor_units() >= 0 && p.buy.minor_units() >= 0)
        && book.receipts.iter().all(|r| r.amount.minor_units() != 0)
        && (p.orders.iter().flat_map(|order| &order.lines)).all(|line| {
            (line.received.checked_add(line.closed)).is_some_and(|done| done <= line.ordered)
        })
        && s.loading_rate.minor_units() >= 0;
    if allowed {
        Ok(())
    } else {
        Err(FillError::Unreadable)
    }
}

/// A product's stock is what its lots hold less what open bills and counts took beyond them.
pub(super) fn check_stock(book: &OwnerBook) -> Result<(), FillError> {
    let mut short: BTreeMap<u64, i64> = BTreeMap::new();
    for sale in book.sales.iter().filter(|sale| !sale.cancelled) {
        for entry in &sale.shorts {
            *short.entry(entry.product).or_default() += i64::from(entry.piece_qty);
        }
    }
    for product in &book.products {
        let held: i64 = product.lots.iter().map(|l| i64::from(l.piece_qty)).sum();
        let owed = short.get(&product.id).copied().unwrap_or_default();
        if product.piece_qty != held - owed - i64::from(product.count_short) {
            let item = product
                .details
                .as_ref()
                .map_or_else(|| product.id.to_string(), |details| details.item.clone());
            return Err(FillError::Stock(item));
        }
    }
    Ok(())
}
