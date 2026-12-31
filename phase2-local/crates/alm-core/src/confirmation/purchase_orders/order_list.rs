//! Purchase Orders screen (legacy VIEWS.purchases): the PO list and the Receive Goods form text.
use super::output::PurchaseOrderStatus;
use super::{
    ConfirmationFixture, PurchaseError, PurchaseOrderId, PurchaseOrderSelection, ReceiveLine,
};
use crate::{BillDate, Money, Quantity, Role};

impl PurchaseOrderId {
    /// Fixture-local position, for carrying a selection across IPC.
    pub const fn index(self) -> usize {
        self.0
    }

    /// PO-00N's N, the order's id + 1: given when it is saved, never changed or used again
    /// (DEC-042).
    pub fn number(self) -> Option<u64> {
        u64::try_from(self.0).ok()?.checked_add(1)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PurchaseOrderRow {
    pub id: PurchaseOrderId,
    /// The selection to view, print or receive this order (number is the 1-based PO number).
    pub selection: PurchaseOrderSelection,
    pub number: String,
    pub supplier: String,
    pub date: BillDate,
    pub status: PurchaseOrderStatus,
    pub ordered: Quantity,
    pub received: Quantity,
    pub remaining: Quantity,
    /// Ordered quantity times line rate, to the paisa on the line, summed (the PO value).
    pub value: Money,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PurchaseOrderList {
    /// Newest order first.
    pub rows: Vec<PurchaseOrderRow>,
    /// Pending or partially received.
    pub open: usize,
    pub suppliers: usize,
}

impl ConfirmationFixture {
    /// Owner-only PO list with quantity progress and value.
    pub fn purchase_order_list(&self, role: Role) -> Result<PurchaseOrderList, PurchaseError> {
        crate::permissions::require(role, crate::permissions::Capability::Purchases)
            .map_err(|_| PurchaseError::AccessDenied)?;
        let mut rows = Vec::new();
        for order in self.purchases.orders.iter().filter(|order| !order.deleted) {
            let status = order.status();
            let number = order.id.number().ok_or(PurchaseError::ReceiptOverflow)?;
            let mut row = PurchaseOrderRow {
                id: order.id,
                selection: PurchaseOrderSelection {
                    role,
                    id: order.id,
                    number,
                },
                number: super::output::supplier_html::purchase_order_number(number),
                supplier: order.supplier_name.clone(),
                date: order.date,
                status,
                ordered: Quantity::ZERO,
                received: Quantity::ZERO,
                remaining: Quantity::ZERO,
                value: Money::from_minor_units(0),
            };
            let mut value = 0_i64;
            for line in &order.items {
                for (total, quantity) in [
                    (&mut row.ordered, line.line.ordered),
                    (&mut row.received, line.received),
                    (&mut row.remaining, line.remaining()),
                ] {
                    *total = total
                        .checked_add(quantity)
                        .ok_or(PurchaseError::ReceiptOverflow)?;
                }
                if role == Role::Owner {
                    value = line
                        .line
                        .ordered
                        .amount(line.line.rate)
                        .and_then(|amount| value.checked_add(amount.minor_units()))
                        .ok_or(PurchaseError::ReceiptOverflow)?;
                }
            }
            row.value = Money::from_minor_units(value);
            rows.push(row);
        }
        rows.reverse();
        Ok(PurchaseOrderList {
            open: rows.iter().filter(|row| row.status.can_receive()).count(),
            // `DB.suppliers.length`: a deleted supplier is gone from the list.
            suppliers: self
                .purchases
                .suppliers
                .iter()
                .filter(|supplier| !supplier.deleted)
                .count(),
            rows,
        })
    }
}

/// A typed number of cases, on an order or a receipt: blank is none, as `+value || 0`.
pub fn cases_from_text(text: &str) -> Result<Quantity, PurchaseError> {
    if text.trim().is_empty() {
        return Ok(Quantity::ZERO);
    }
    Quantity::parse(text).map_err(|_| PurchaseError::InvalidQuantity)
}

/// A typed rate; blank is 0 (DEC-042).
pub fn rate_from_text(text: &str) -> Result<Money, PurchaseError> {
    if text.trim().is_empty() {
        return Ok(Money::from_minor_units(0));
    }
    Money::parse_rupees(text).map_err(|_| PurchaseError::InvalidRate)
}

impl ReceiveLine {
    /// One typed row of Receive Goods: at a blank or 0 rate the order's rate, the buy price and
    /// the supplier's price stay as they are (L7031-7043).
    pub fn from_text(quantity: &str, rate: &str) -> Result<Self, PurchaseError> {
        Ok(Self {
            quantity: cases_from_text(quantity)?,
            rate: rate_from_text(rate)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::confirmation::demo_fixture::{fixture, seed_purchasing};
    use crate::confirmation::{
        PurchaseDraft, PurchaseError, PurchaseLine, PurchaseOrderStatus, PurchaseSupplier,
        ReceiveLine, ReceiveRequest,
    };
    use crate::{BillDate, Money, ProductId, Role};

    #[test]
    fn list_tracks_dated_partial_receipts_and_closure() {
        let mut fixture = fixture().unwrap();
        seed_purchasing(&mut fixture).unwrap();
        let day = |d| BillDate::new(2025, 5, d).unwrap();
        let draft = PurchaseDraft {
            supplier: Some(PurchaseSupplier {
                id: None,
                name: "Synthetic Depot".into(),
            }),
            date: Some(day(1)),
            note: String::new(),
            items: vec![PurchaseLine {
                item: "Synthetic Soda".into(),
                product_id: Some(ProductId::new(2)),
                ordered: 10.into(),
                rate: Money::from_minor_units(3_600),
            }],
        };
        let id = fixture.save_purchase_order(Role::Owner, &draft).unwrap();
        // DEC-042: a blank rate is 0, as in the HTML; it was the order's rate.
        assert_eq!(
            ReceiveLine::from_text("", " "),
            Ok(ReceiveLine {
                quantity: 0.into(),
                rate: Money::from_minor_units(0)
            })
        );
        for part in ["x", "2.5005", "-3", "1,200", "4294967296"] {
            assert_eq!(
                ReceiveLine::from_text(part, ""),
                Err(PurchaseError::InvalidQuantity)
            );
        }
        assert_eq!(
            ReceiveLine::from_text("1", "x"),
            Err(PurchaseError::InvalidRate)
        );
        let first = [ReceiveLine::from_text("4", "36").unwrap()];
        fixture
            .receive_purchase_order(ReceiveRequest {
                role: Role::Owner,
                id,
                date: Some(day(2)),
                today: day(2),
                lines: &first,
            })
            .unwrap();
        let list = fixture.purchase_order_list(Role::Owner).unwrap();
        let po = &list.rows[0];
        assert_eq!(
            (
                po.number.as_str(),
                po.status,
                po.ordered,
                po.received,
                po.remaining
            ),
            (
                "PO-001",
                PurchaseOrderStatus::PartiallyReceived,
                10.into(),
                4.into(),
                6.into()
            )
        );
        assert_eq!((po.value.minor_units(), list.open), (36_000, 1));
        fixture.close_remaining(Role::Owner, id, true).unwrap();
        let list = fixture.purchase_order_list(Role::Owner).unwrap();
        assert_eq!(
            (list.rows[0].status, list.rows[0].remaining, list.open),
            (PurchaseOrderStatus::Completed, 0.into(), 0)
        );
        assert_eq!(fixture.product_stock(ProductId::new(2)), Some(44));
        // DEC-034: a Manager lists the orders it receives against.
        assert_eq!(
            fixture
                .purchase_order_list(Role::Manager)
                .map(|l| l.rows.len()),
            Ok(list.rows.len())
        );
    }
}
