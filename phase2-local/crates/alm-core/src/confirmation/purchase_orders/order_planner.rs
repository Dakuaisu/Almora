mod copy;

pub use copy::{CopyPlanFeedback, CopyPlanRejected};

use crate::{BillDate, Money, ProductId, Quantity, Role};

use super::{
    ConfirmationFixture, PurchaseDraft, PurchaseError, PurchaseLine, PurchaseOrderId,
    PurchaseSupplier, owner,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OrderPlannerError {
    AccessDenied,
    EmptyCart,
    QuantityOutOfRange,
    AmountOverflow,
    ProductNotFound,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OrderPlanRow {
    pub product: ProductId,
    pub item: String,
    pub on_hand: i64,
    pub stock: crate::confirmation::StockQuantity,
    pub reorder_level: u32,
    pub suggested_quantity: Quantity,
    pub unit_rate: Money,
    pub best_supplier: Option<PurchaseSupplier>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OrderCartLine {
    pub product: ProductId,
    pub item: String,
    pub quantity: Quantity,
    pub unit_rate: Money,
    pub best_supplier: Option<PurchaseSupplier>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OrderPlanner {
    rows: Vec<OrderPlanRow>,
    cart: Vec<OrderCartLine>,
}

impl OrderPlanner {
    /// Updates stock, quotes and cart pricing from the latest book. Cart membership, quantities
    /// and a detached, already-open PO draft are independent of the projection.
    pub fn refresh_rows(&mut self, fresh: Self) {
        self.rows = fresh.rows;
        for line in &mut self.cart {
            if let Some(row) = self.rows.iter().find(|row| row.product == line.product) {
                line.item.clone_from(&row.item);
                line.unit_rate = row.unit_rate;
                line.best_supplier.clone_from(&row.best_supplier);
            }
        }
    }

    pub fn rows(&self, low_only: bool) -> impl Iterator<Item = &OrderPlanRow> {
        self.rows
            .iter()
            .filter(move |row| !low_only || row.stock.is_low(row.reorder_level))
    }

    pub const fn cart(&self) -> &[OrderCartLine] {
        self.cart.as_slice()
    }

    /// Captures the displayed rate and supplier. Blank or zero before Add uses the suggestion.
    pub fn add_item(&mut self, product: ProductId, quantity: Option<Quantity>) -> bool {
        let Some(row) = self.rows.iter().find(|row| row.product == product) else {
            return false;
        };
        if self.cart.iter().any(|line| line.item == row.item) {
            return false;
        }
        self.cart.push(OrderCartLine {
            product,
            item: row.item.clone(),
            quantity: quantity
                .filter(|qty| !qty.is_zero())
                .unwrap_or(row.suggested_quantity),
            unit_rate: row.unit_rate,
            best_supplier: row.best_supplier.clone(),
        });
        true
    }

    /// Adds supplied visible group members in order without changing existing cart lines.
    pub fn add_all(
        &mut self,
        role: Role,
        members: &[(ProductId, Option<Quantity>)],
    ) -> Result<(), OrderPlannerError> {
        owner(role).map_err(|_| OrderPlannerError::AccessDenied)?;
        for &(product, quantity) in members {
            self.add_item(product, quantity);
        }
        Ok(())
    }

    /// Editing a cart line to zero keeps it in the cart, including its best supplier.
    pub fn set_quantity(&mut self, product: ProductId, quantity: Quantity) -> bool {
        let Some(line) = self.cart.iter_mut().find(|line| line.product == product) else {
            return false;
        };
        line.quantity = quantity;
        true
    }

    pub fn remove_item(&mut self, product: ProductId) -> bool {
        let len = self.cart.len();
        self.cart.retain(|line| line.product != product);
        self.cart.len() != len
    }

    /// "🗑 Clear": the cart is empty again; the rows stay.
    pub fn clear_cart(&mut self) {
        self.cart.clear();
    }

    pub fn cart_total(&self) -> Result<Money, OrderPlannerError> {
        self.cart
            .iter()
            .try_fold(0_i64, |total, line| {
                total.checked_add(line.quantity.amount(line.unit_rate)?.minor_units())
            })
            .map(Money::from_minor_units)
            .ok_or(OrderPlannerError::AmountOverflow)
    }

    /// Opens a detached PO draft. Supplier inference sees every cart line, even omitted quantities.
    pub fn checkout(&self, role: Role, date: BillDate) -> Result<PurchaseDraft, OrderPlannerError> {
        owner(role).map_err(|_| OrderPlannerError::AccessDenied)?;
        let items = self
            .cart
            .iter()
            .filter(|line| line.quantity > Quantity::ZERO)
            .map(|line| {
                if !self.rows.iter().any(|row| row.product == line.product) {
                    return Err(OrderPlannerError::ProductNotFound);
                }
                if line.quantity > Quantity::from(u32::MAX) {
                    return Err(OrderPlannerError::QuantityOutOfRange);
                }
                Ok(PurchaseLine {
                    item: line.item.clone(),
                    product_id: Some(line.product),
                    ordered: line.quantity,
                    rate: line.unit_rate,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        if items.is_empty() {
            return Err(OrderPlannerError::EmptyCart);
        }
        let mut candidates = self
            .cart
            .iter()
            .filter_map(|line| line.best_supplier.as_ref());
        let supplier = candidates
            .next()
            .filter(|first| candidates.all(|candidate| candidate.name == first.name))
            .cloned();
        Ok(PurchaseDraft {
            supplier,
            date: Some(date),
            note: String::new(),
            items,
        })
    }
}

impl ConfirmationFixture {
    pub fn open_order_planner(&self, role: Role) -> Result<OrderPlanner, OrderPlannerError> {
        owner(role).map_err(|_| OrderPlannerError::AccessDenied)?;
        let columns = self.purchases.price_suppliers();
        let rows = self
            .catalog
            .order_planner_stock(self.product_reorder_default)
            .filter_map(|(product, on_hand, reorder_level)| {
                let (item, buy_rate) = self.supplier_price_product(product)?;
                let quote = self.purchases.reorder_quote(product, &columns);
                let suggested = (i64::from(reorder_level) * 3 - on_hand).max(1);
                Some(OrderPlanRow {
                    product,
                    item: item.to_owned(),
                    on_hand,
                    stock: self.product_stock_quantity(role, product)?,
                    reorder_level,
                    suggested_quantity: Quantity::from_thousandths(suggested.saturating_mul(1_000)),
                    unit_rate: quote.map_or(buy_rate, |(_, rate)| rate),
                    best_supplier: quote.map(|(name, _)| PurchaseSupplier {
                        name: name.to_owned(),
                        id: columns
                            .iter()
                            .find(|supplier| supplier.name == name)
                            .map(|s| s.id),
                    }),
                })
            })
            .collect();
        Ok(OrderPlanner {
            rows,
            cart: Vec::new(),
        })
    }

    /// Every product an order can name, in the shop's order, with its item and buy price.
    ///
    /// # Errors
    /// Denies a Manager: it carries costs.
    pub fn orderable_products(
        &self,
        role: Role,
    ) -> Result<Vec<(ProductId, &str, Money)>, PurchaseError> {
        owner(role)?;
        Ok((self.catalog.order_planner_stock(0))
            .filter_map(|(id, ..)| {
                let (item, buy) = self.supplier_price_product(id)?;
                Some((id, item, buy))
            })
            .collect())
    }

    /// Saves through the ordinary PO path, removing only the saved item names after success.
    pub fn save_order_plan(
        &mut self,
        role: Role,
        plan: &mut OrderPlanner,
        draft: &PurchaseDraft,
    ) -> Result<PurchaseOrderId, PurchaseError> {
        let id = self.save_purchase_order(role, draft)?;
        plan.remove_saved(&self.purchases.orders[id.0].items);
        Ok(id)
    }
}

impl OrderPlanner {
    fn remove_saved(&mut self, saved: &[super::SavedPurchaseLine]) {
        self.cart
            .retain(|entry| !saved.iter().any(|line| line.line.item == entry.item));
    }

    /// After the authority saved the cart as an order: only the items saved leave it (L10571).
    pub fn remove_items(&mut self, saved: &[String]) {
        self.cart.retain(|entry| !saved.contains(&entry.item));
    }
}
