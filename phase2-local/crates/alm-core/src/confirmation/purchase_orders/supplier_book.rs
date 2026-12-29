//! Suppliers screen (legacy VIEWS.suppliers): per-supplier purchase count and amount bought.
use super::{ConfirmationFixture, PurchaseError, PurchaseOrder, PurchaseSupplierId, owner};
use crate::{Money, Role};

impl PurchaseSupplierId {
    /// Fixture-local position, for carrying a selection across IPC.
    pub const fn index(self) -> usize {
        self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SupplierBookRow {
    pub id: PurchaseSupplierId,
    pub name: String,
    pub mobile: String,
    pub note: String,
    /// Purchase orders with at least one receipt (`poBought(po) > 0`).
    pub purchases: usize,
    /// Received quantity times receipt rate, the line's for a receipt at 0, summed over every
    /// receipt (`poBought`, `liBought` L6257).
    pub bought: Money,
}

/// Typed comparison quote: blank (or zero) clears it; otherwise exact non-negative rupees.
pub fn parse_quote(text: &str) -> Result<Option<Money>, crate::RupeesError> {
    if text.trim().is_empty() {
        Ok(None)
    } else {
        Money::parse_rupees(text).map(|rate| (!rate.is_zero()).then_some(rate))
    }
}

impl ConfirmationFixture {
    /// Owner-only listed suppliers sorted by name.
    pub fn supplier_book(&self, role: Role) -> Result<Vec<SupplierBookRow>, PurchaseError> {
        owner(role)?;
        let mut rows = Vec::new();
        for supplier in self.purchases.suppliers.iter().filter(|s| !s.deleted) {
            let mut purchases = 0;
            let mut bought = 0_i64;
            for order in self
                .purchases
                .orders
                .iter()
                .filter(|o| o.supplier_id == supplier.id && !o.deleted())
            {
                let order_total = order_bought(order)?;
                if order_total > 0 {
                    purchases += 1;
                    bought = bought
                        .checked_add(order_total)
                        .ok_or(PurchaseError::ReceiptOverflow)?;
                }
            }
            rows.push(SupplierBookRow {
                id: supplier.id,
                name: supplier.name.clone(),
                mobile: supplier.mobile.clone(),
                note: supplier.note.clone(),
                purchases,
                bought: Money::from_minor_units(bought),
            });
        }
        rows.sort_by(|a, b| crate::compare_names(&a.name, &b.name));
        Ok(rows)
    }

    /// Reports' "Supplier-wise Purchases" (L8886–8896): what was bought under each supplier name
    /// an order carries, also of a supplier deleted since; largest first, equal sums in the
    /// order list's order.
    pub fn supplier_purchases(&self, role: Role) -> Result<Vec<(String, Money)>, PurchaseError> {
        owner(role)?;
        let mut sums: Vec<(&str, i64)> = Vec::new();
        for order in self.purchases.orders.iter().rev().filter(|o| !o.deleted()) {
            let value = order_bought(order)?;
            if value <= 0 {
                continue;
            }
            match sums.iter_mut().find(|sum| sum.0 == order.supplier_name) {
                Some(sum) => {
                    sum.1 = sum
                        .1
                        .checked_add(value)
                        .ok_or(PurchaseError::ReceiptOverflow)?;
                }
                None => sums.push((&order.supplier_name, value)),
            }
        }
        sums.sort_by_key(|sum| std::cmp::Reverse(sum.1));
        Ok(sums
            .into_iter()
            .map(|(name, value)| (name.to_owned(), Money::from_minor_units(value)))
            .collect())
    }
}

/// `poBought`: every receipt's quantity at its rate, a receipt at 0 at the line's.
fn order_bought(order: &PurchaseOrder) -> Result<i64, PurchaseError> {
    let mut total = 0_i64;
    for line in &order.items {
        for receipt in line.receipts() {
            let rate = if receipt.rate.minor_units() > 0 {
                receipt.rate
            } else {
                line.line.rate
            };
            total = rate
                .minor_units()
                .checked_mul(i64::from(receipt.quantity.get()))
                .and_then(|value| total.checked_add(value))
                .ok_or(PurchaseError::ReceiptOverflow)?;
        }
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use super::parse_quote;
    use crate::confirmation::demo_fixture::{fixture, seed_purchasing};
    use crate::confirmation::{
        PurchaseDraft, PurchaseError, PurchaseLine, PurchaseSupplier, ReceiveLine, ReceiveRequest,
    };
    use crate::{BillDate, Money, ProductId, Role};

    /// E8 (`liBought` L6257): a receipt at rate 0 is bought at its line's rate, which a later
    /// receipt with a rate changes (`if (rt > 0) li.rate = rt`, L7032).
    #[test]
    fn a_receipt_at_rate_0_is_bought_at_the_lines_rate() {
        let mut fixture = fixture().unwrap();
        seed_purchasing(&mut fixture).unwrap();
        let day = BillDate::new(2025, 4, 30).unwrap();
        let draft = PurchaseDraft {
            supplier: Some(PurchaseSupplier {
                id: None,
                name: "Synthetic Depot".into(),
            }),
            date: Some(day),
            note: String::new(),
            items: vec![PurchaseLine {
                item: "Synthetic Lime".into(),
                product_id: Some(ProductId::new(1)),
                ordered: NonZeroU32::new(10).unwrap(),
                rate: Money::from_minor_units(6_000),
            }],
        };
        let id = fixture.save_purchase_order(Role::Owner, &draft).unwrap();
        for (quantity, rate, bought) in [(2, 0, 2 * 6_000), (3, 7_000, 5 * 7_000)] {
            fixture
                .receive_purchase_order(ReceiveRequest {
                    role: Role::Owner,
                    id,
                    date: Some(day),
                    today: day,
                    lines: &[ReceiveLine {
                        quantity,
                        rate: Money::from_minor_units(rate),
                    }],
                })
                .unwrap();
            let rows = fixture.supplier_book(Role::Owner).unwrap();
            let depot = rows.iter().find(|r| r.name == "Synthetic Depot").unwrap();
            assert_eq!((depot.purchases, depot.bought.minor_units()), (1, bought));
        }
    }

    /// The Suppliers screen's totals, largest first, with a deleted supplier's still counted and
    /// an order nothing was received on left out.
    #[test]
    fn purchases_by_supplier_add_up_to_the_suppliers_screen() {
        let mut fixture = fixture().unwrap();
        seed_purchasing(&mut fixture).unwrap();
        assert_eq!(fixture.supplier_purchases(Role::Owner), Ok(vec![]));
        let day = BillDate::new(2025, 4, 30).unwrap();
        for (name, quantity) in [
            ("Synthetic Depot", 2),
            ("Synthetic Wholesale", 5),
            ("Synthetic Depot", 1),
            ("Synthetic Wholesale", 0),
        ] {
            let draft = PurchaseDraft {
                supplier: Some(PurchaseSupplier {
                    id: None,
                    name: name.into(),
                }),
                date: Some(day),
                note: String::new(),
                items: vec![PurchaseLine {
                    item: "Synthetic Lime".into(),
                    product_id: Some(ProductId::new(1)),
                    ordered: NonZeroU32::new(10).unwrap(),
                    rate: Money::from_minor_units(6_000),
                }],
            };
            let id = fixture.save_purchase_order(Role::Owner, &draft).unwrap();
            if quantity > 0 {
                fixture
                    .receive_purchase_order(ReceiveRequest {
                        role: Role::Owner,
                        id,
                        date: Some(day),
                        today: day,
                        lines: &[ReceiveLine {
                            quantity,
                            rate: Money::from_minor_units(6_000),
                        }],
                    })
                    .unwrap();
            }
        }
        let expected = vec![
            (
                "Synthetic Wholesale".to_owned(),
                Money::from_minor_units(30_000),
            ),
            (
                "Synthetic Depot".to_owned(),
                Money::from_minor_units(18_000),
            ),
        ];
        assert_eq!(
            fixture.supplier_purchases(Role::Owner).as_ref(),
            Ok(&expected)
        );
        let book = fixture.supplier_book(Role::Owner).unwrap();
        for (name, total) in &expected {
            let row = book.iter().find(|row| row.name == *name).unwrap();
            assert_eq!(row.bought, *total, "{name}");
        }
        let depot = book
            .iter()
            .find(|row| row.name == "Synthetic Depot")
            .unwrap();
        fixture.delete_supplier(Role::Owner, depot.id).unwrap();
        assert_eq!(fixture.supplier_purchases(Role::Owner), Ok(expected));
        assert_eq!(
            fixture.supplier_purchases(Role::Manager),
            Err(PurchaseError::AccessDenied)
        );
    }

    #[test]
    fn supplier_book_and_quote_text_follow_core_rules() {
        assert_eq!(parse_quote(" "), Ok(None));
        assert_eq!(parse_quote("0"), Ok(None));
        assert_eq!(
            parse_quote("68.50"),
            Ok(Some(Money::from_minor_units(6_850)))
        );
        assert!(parse_quote("-1").is_err());
        let mut fixture = fixture().unwrap();
        seed_purchasing(&mut fixture).unwrap();
        let rows = fixture.supplier_book(Role::Owner).unwrap();
        let names: Vec<_> = rows
            .iter()
            .map(|r| (r.name.as_str(), r.purchases, r.bought.minor_units()))
            .collect();
        assert_eq!(
            names,
            [("Synthetic Depot", 0, 0), ("Synthetic Wholesale", 0, 0)]
        );
        assert_eq!(
            fixture.supplier_book(Role::Manager),
            Err(PurchaseError::AccessDenied)
        );
    }
}
