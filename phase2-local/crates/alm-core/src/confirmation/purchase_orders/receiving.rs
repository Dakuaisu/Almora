use super::{
    BillDate, ConfirmationError, ConfirmationFixture, Money, ProductId, PurchaseError,
    PurchaseLine, PurchaseOrderId, PurchaseProduct, PurchaseReceipt, Quantity, ReceiptInventory,
    Role, SaleUnit, owner,
};
use crate::confirmation::PieceDemand;

mod close_remaining;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReceiveLine {
    pub quantity: Quantity,
    pub rate: Money,
}

#[derive(Clone, Copy, Debug)]
pub struct ReceiveRequest<'a> {
    pub role: Role,
    pub id: PurchaseOrderId,
    pub date: Option<BillDate>,
    pub today: BillDate,
    pub lines: &'a [ReceiveLine],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReceiveResult {
    Received,
    NothingToReceive,
}

impl ReceiveResult {
    pub const fn warning(self) -> Option<&'static str> {
        match self {
            Self::Received => None,
            Self::NothingToReceive => Some("Enter at least one quantity to receive"),
        }
    }
}

#[derive(Clone)]
#[cfg_attr(any(test, feature = "test-support"), derive(Debug, Eq, PartialEq))]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub(super) struct PurchaseCost {
    pub(super) product: ProductId,
    pub(super) average: Money,
}

impl super::PurchaseBook {
    /// The running average receipt cost, when one is kept.
    pub(in crate::confirmation) fn average_cost(&self, id: ProductId) -> Option<Money> {
        self.costs
            .iter()
            .find(|c| c.product == id)
            .map(|c| c.average)
    }

    /// Products' Avg Cost: the average later receipts blend from.
    pub(in crate::confirmation) fn set_average(&mut self, id: ProductId, average: Money) {
        match self.costs.iter_mut().find(|c| c.product == id) {
            Some(cost) => cost.average = average,
            None => self.costs.push(PurchaseCost {
                product: id,
                average,
            }),
        }
    }

    /// A blank or 0 Avg Cost: no average is kept, so the buy price stands in (`avgCostOf`).
    pub(in crate::confirmation) fn clear_average(&mut self, id: ProductId) {
        self.costs.retain(|c| c.product != id);
    }
}

impl PurchaseCost {
    pub(super) const fn product(&self) -> ProductId {
        self.product
    }
}

/// The product a line's goods go to: its own, else the one of its item's name.
fn product_of(products: &[PurchaseProduct], line: &PurchaseLine) -> Option<usize> {
    let own = |id| products.iter().position(|p| p.id == id);
    (line.product_id.and_then(own)).or_else(|| products.iter().position(|p| p.item == line.item))
}

impl ConfirmationFixture {
    /// Whether receiving `cases` of each line of the order, as far as they remain, would split a
    /// piece (DEC-044): the form asks before anything is sent.
    ///
    /// # Errors
    /// [`PurchaseError::Quantity`] as [`Self::check_cases`], or an unknown order.
    pub fn check_receipt(
        &self,
        id: PurchaseOrderId,
        cases: &[Quantity],
    ) -> Result<(), PurchaseError> {
        let order = (self.purchases.orders.get(id.0))
            .filter(|order| !order.deleted)
            .ok_or(PurchaseError::OrderNotFound)?;
        order.items.iter().zip(cases).try_for_each(|(line, cases)| {
            product_of(&self.purchases.products, &line.line).map_or(Ok(()), |index| {
                let product = self.purchases.products[index].id;
                self.check_cases(product, (*cases).min(line.remaining()))
            })
        })
    }

    /// Synthetic staged receiving; historical allocations are not recalculated.
    /// Zero-rate FIFO fallback is captured on receipt, not repriced after a later line-rate change.
    pub fn receive_purchase_order(
        &mut self,
        request: ReceiveRequest<'_>,
    ) -> Result<ReceiveResult, PurchaseError> {
        // DEC-034: a Manager receives quantities only; the order's own rates apply.
        let capability = if request.lines.iter().all(|line| line.rate.is_zero()) {
            crate::permissions::Capability::ReceiveGoods
        } else {
            crate::permissions::Capability::ReceiveGoodsAtRates
        };
        crate::permissions::require(request.role, capability)
            .map_err(|_| PurchaseError::AccessDenied)?;
        let mut purchases = self.purchases.clone();
        let mut catalog = self.catalog.clone();
        let order = purchases
            .orders
            .get_mut(request.id.0)
            .filter(|order| !order.deleted)
            .ok_or(PurchaseError::OrderNotFound)?;
        if request.lines.len() != order.items.len() || order.cancelled {
            return Err(PurchaseError::InvalidReceipt);
        }
        let mut any = false;
        for (position, (line, input)) in order.items.iter_mut().zip(request.lines).enumerate() {
            if input.rate.minor_units() < 0 || input.quantity < Quantity::ZERO {
                return Err(PurchaseError::InvalidReceipt);
            }
            let Some(quantity) = input.quantity.min(line.remaining()).positive() else {
                continue;
            };
            let rate = input.rate;
            let receipt_rate = if request.role == Role::Manager {
                line.line.rate
            } else {
                rate
            };
            if rate.minor_units() > 0 {
                line.line.rate = rate;
            }
            let product_index = product_of(&purchases.products, &line.line);
            let mut inventory = ReceiptInventory::Unmatched;
            if let Some(product) = product_index.map(|index| &mut purchases.products[index]) {
                let pack = self
                    .product_stock_quantity(request.role, product.id)
                    .ok_or(PurchaseError::InvalidReceipt)?
                    .pack;
                inventory = ReceiptInventory::Applied(product.id, pack);
                // `applyReceiptCost`: `Math.max(0, stockOf(item).onHand)` (DEC-041).
                let before = catalog
                    .stock_pieces(product.id)
                    .ok_or(PurchaseError::InvalidReceipt)?
                    .max(0);
                let added = PieceDemand::new(product.id, quantity, SaleUnit::Case, pack)
                    .map_err(|error| match error {
                        ConfirmationError::Overflow => PurchaseError::ReceiptOverflow,
                        error => PurchaseError::Quantity(error),
                    })?
                    .pieces();
                let cost = match purchases
                    .costs
                    .iter_mut()
                    .find(|cost| cost.product == product.id)
                {
                    Some(cost) => cost,
                    None => {
                        purchases.costs.push(PurchaseCost {
                            product: product.id,
                            average: product.buy_rate,
                        });
                        purchases
                            .costs
                            .last_mut()
                            .ok_or(PurchaseError::InvalidReceipt)?
                    }
                };
                let previous = cost.average.minor_units();
                let incoming = if rate.minor_units() > 0 {
                    rate.minor_units()
                } else {
                    previous
                };
                let total = i128::from(before) * i128::from(previous)
                    + i128::from(added) * i128::from(incoming);
                let count = i128::from(before) + i128::from(added);
                cost.average = Money::from_minor_units(
                    i64::try_from((total + count / 2) / count)
                        .map_err(|_| PurchaseError::ReceiptOverflow)?,
                );
                if rate.minor_units() > 0 {
                    catalog
                        .record_receipt_buy(product.id, rate)
                        .map_err(|_| PurchaseError::ReceiptOverflow)?;
                    product.buy_rate = rate;
                    purchases
                        .quotes
                        .entry(product.id.value())
                        .or_default()
                        .record_receipt(&order.supplier_name, rate);
                }
                let fifo_rate = if rate.minor_units() > 0 {
                    rate
                } else if line.line.rate.minor_units() > 0 {
                    line.line.rate
                } else {
                    cost.average
                };
                let source = crate::confirmation::LotSource::Receipt {
                    order: u64::try_from(request.id.0)
                        .map_err(|_| PurchaseError::ReceiptOverflow)?,
                    line: u32::try_from(position).map_err(|_| PurchaseError::ReceiptOverflow)?,
                    receipt: u32::try_from(line.receipts.len())
                        .map_err(|_| PurchaseError::ReceiptOverflow)?,
                };
                catalog
                    .receive_lot(
                        product.id,
                        request.date.unwrap_or(request.today),
                        quantity,
                        fifo_rate,
                        source,
                    )
                    .map_err(|_| PurchaseError::ReceiptOverflow)?;
            }
            line.received = line
                .received
                .checked_add(quantity)
                .ok_or(PurchaseError::ReceiptOverflow)?;
            line.receipt_inventory.resize(line.receipts.len(), None);
            line.receipt_inventory.push(Some(inventory));
            line.receipts.push(PurchaseReceipt {
                date: request.date.unwrap_or(request.today),
                quantity,
                rate: receipt_rate,
            });
            any = true;
        }
        if !any {
            return Ok(ReceiveResult::NothingToReceive);
        }
        purchases.orders[request.id.0].changed();
        let movement = self
            .movement_epoch
            .checked_add(1)
            .ok_or(PurchaseError::ReceiptOverflow)?;
        self.purchases = purchases;
        self.catalog = catalog;
        self.movement_epoch = movement;
        Ok(ReceiveResult::Received)
    }

    pub fn purchase_cost(
        &self,
        role: Role,
        id: ProductId,
        supplier: &str,
    ) -> Result<Option<(Money, Money, Option<Money>)>, PurchaseError> {
        owner(role)?;
        Ok(self
            .purchases
            .products
            .iter()
            .find(|p| p.id == id)
            .map(|p| {
                let cost = self.purchases.costs.iter().find(|cost| cost.product == id);
                let average = cost.map_or(p.buy_rate, |cost| cost.average);
                let quote = self
                    .purchases
                    .quotes
                    .get(&id.value())
                    .and_then(|quotes| quotes.receipt_quote(supplier));
                (average, p.buy_rate, quote)
            }))
    }

    pub fn purchase_movements(
        &self,
        role: Role,
        id: PurchaseOrderId,
    ) -> Result<Vec<(BillDate, Quantity)>, PurchaseError> {
        owner(role)?;
        let order = self
            .purchases
            .orders
            .get(id.0)
            .ok_or(PurchaseError::OrderNotFound)?;
        Ok(order
            .items
            .iter()
            .flat_map(|line| {
                line.receipts
                    .iter()
                    .map(|receipt| (receipt.date, receipt.quantity))
            })
            .collect())
    }

    pub fn purchase_received_on(
        &self,
        role: Role,
        id: PurchaseOrderId,
        date: BillDate,
    ) -> Result<Quantity, PurchaseError> {
        owner(role)?;
        let order = self
            .purchases
            .orders
            .get(id.0)
            .ok_or(PurchaseError::OrderNotFound)?;
        let received = order
            .items
            .iter()
            .flat_map(|line| &line.receipts)
            .filter(|receipt| receipt.date == date)
            .map(|receipt| receipt.quantity);
        Quantity::sum(received).ok_or(PurchaseError::ReceiptOverflow)
    }
}
