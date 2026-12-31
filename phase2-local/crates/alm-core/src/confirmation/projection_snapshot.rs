//! Builds the role-filtered device projection from the authority's current state.
use super::manual_cashbook::ManualCashBook;
use super::owner_billing::{BillingDirectory, CustomerFilter};
use super::{ConfirmationError, ConfirmationFixture, SalesPeriod};
use crate::projection::{
    OwnerValues, ProjectedCashDay, ProjectedCrate, ProjectedCustomer, ProjectedCustomerName,
    ProjectedGodownRow, ProjectedGstBill, ProjectedProduct, ProjectedProductTerms,
    ProjectedPurchaseLine, ProjectedPurchaseOrder, ProjectedReceipt, ProjectedSale, ProjectedStock,
    ProjectedSupplier, ProjectionSnapshot, customer_name, online,
};
use crate::{BillDate, Money, Role};

impl ConfirmationFixture {
    pub(crate) fn projection_snapshot(
        &self,
        role: Role,
        directory: &BillingDirectory,
        cashbook: &ManualCashBook,
        today: Option<BillDate>,
    ) -> Result<ProjectionSnapshot, ConfirmationError> {
        let catalog = directory
            .products(self)
            .filter_map(|(id, name)| {
                let (_, rate, _) = directory.provisional_terms(self, id)?;
                Some(ProjectedProduct {
                    id: id.value(),
                    name: name.to_owned(),
                    rate,
                    label: self.catalog.label(id).cloned().unwrap_or_default(),
                    pack: self
                        .component_pack(id, crate::SaleUnit::Piece)
                        .map_or(1, std::num::NonZeroU32::get),
                })
            })
            .collect();
        if role != Role::Owner {
            // Names only, in the Customers list's order; balances stay with the Owner.
            let customer_names = directory
                .customer_book(self, Role::Owner, &CustomerFilter::All)?
                .rows
                .into_iter()
                .map(|row| ProjectedCustomerName {
                    id: row.customer.id.to_owned(),
                    name: row.customer.name.to_owned(),
                })
                .collect();
            let mut owner = self.owner_book(Role::Owner, cashbook)?;
            owner.cash_days.retain(|day| Some(day.date) == today);
            let book = crate::projection::book::from_json(&crate::projection::book::manager_json(
                &crate::projection::book::to_json(&owner),
            ))
            .map_err(|_| ConfirmationError::InvalidDraft)?;
            return Ok(ProjectionSnapshot {
                catalog,
                customer_names,
                customers: self.projected_customers(directory, Role::Manager)?,
                manager: Some(crate::projection::ManagerValues {
                    book,
                    loading: self.bill_loading,
                }),
                ..ProjectionSnapshot::default()
            });
        }
        let mut snapshot = self.screen_lists(directory, cashbook)?;
        snapshot.catalog = catalog;
        snapshot.customers = self.projected_customers(directory, Role::Owner)?;
        if let Some(owner) = snapshot.owner.as_mut() {
            owner.book = self.owner_book(role, cashbook)?;
        }
        Ok(snapshot)
    }

    /// The Owner's lists that are computed from the books, with the owner values beside them.
    fn screen_lists(
        &self,
        directory: &BillingDirectory,
        cashbook: &ManualCashBook,
    ) -> Result<ProjectionSnapshot, ConfirmationError> {
        let role = Role::Owner;
        // The sales list's own period filter needs a date; `All` ignores it.
        let any_day = BillDate::new(2000, 1, 1).map_err(|_| ConfirmationError::InvalidDraft)?;
        let (history, sales_unsupported) =
            match self.sales_history_for_reports(role, any_day, SalesPeriod::All, "") {
                Ok(history) => (history.rows, None),
                Err(ConfirmationError::UnsupportedSalesRecord(id)) => (Vec::new(), Some(id)),
                Err(error) => return Err(error),
            };
        let zero = Money::from_minor_units(0);
        let mut sales = Vec::new();
        let mut sale_costs = Vec::new();
        for row in &history {
            let id = row.bill.draft_id;
            let (review, _, _) = self
                .current_sales
                .get(&id)
                .ok_or(ConfirmationError::InvalidDraft)?;
            // A crate line is one item, named by the crate (`li.item || li.name`), after the
            // ordinary lines.
            let ordinary = review.draft.lines().len();
            let crates = review.draft.crate_rows();
            let items = self
                .posted_sale_items
                .get(&id)
                .map(|items| {
                    items
                        .iter()
                        .take(ordinary)
                        .filter_map(|i| i.item.clone())
                        .chain(
                            crates
                                .iter()
                                .map(|row| row.name().unwrap_or_default().to_owned()),
                        )
                        .collect()
                })
                .unwrap_or_default();
            sales.push(ProjectedSale {
                draft_id: id,
                invoice: row.bill.invoice,
                date: row.date,
                customer: customer_name(review.draft.customer()),
                items,
                lines: u32::try_from(ordinary + crates.len())
                    .map_err(|_| ConfirmationError::Overflow)?,
                packets: row.bill.quantity,
                total: row.bill.total,
                paid: row.bill.received.unwrap_or(zero),
                mode: review.payment_mode,
                cancelled: row.cancelled,
                cancel_reason: self.cancel_reasons.get(&id).cloned(),
                balance: row.balance,
            });
            if !row.cancelled {
                let cost = self.catalog.frozen_cost(id)?.map(Money::from_minor_units);
                sale_costs.push((id, review.amounts()?.subtotal, cost));
            }
        }
        let receipts = self
            .preview_payments
            .iter()
            .enumerate()
            .map(|(slot, payment)| {
                Ok(ProjectedReceipt {
                    slot: u64::try_from(slot).map_err(|_| ConfirmationError::Overflow)?,
                    date: payment.date,
                    customer: payment.metadata.as_ref().map_or_else(
                        || {
                            directory
                                .customer(self, &payment.customer_id)
                                .map_or_else(|_| payment.customer_id.clone(), |c| c.name)
                        },
                        |metadata| metadata.selected_name.clone(),
                    ),
                    amount: payment.amount,
                    online: payment.mode.is_some_and(online),
                })
            })
            .collect::<Result<_, ConfirmationError>>()?;
        let list = self
            .stock_list(role, "", false)
            .map_err(|_| ConfirmationError::InvalidDraft)?;
        let mut stock: Vec<_> = list
            .rows
            .iter()
            .map(|row| ProjectedStock {
                product: row.product.value(),
                item: row.item.clone(),
                brand: row.brand.clone(),
                on_hand: row.on_hand,
                reorder_level: row.reorder_level,
            })
            .collect();
        // By what the rows say: a row that did not change must not move, as changes since a
        // checkpoint cannot tell it. The screens order them by the exact stock.
        let order: std::collections::BTreeMap<u64, usize> = (self.catalog)
            .order_planner_stock(self.product_reorder_default)
            .enumerate()
            .map(|(place, (id, ..))| (id.value(), place))
            .collect();
        stock.sort_by_key(|row| (row.on_hand, order.get(&row.product).copied()));
        let cash_days = cashbook
            .rows(role)
            .map_err(|_| ConfirmationError::AccessDenied)?
            .into_iter()
            .map(|row| ProjectedCashDay {
                id: row.id.value(),
                date: row.date,
                amounts: row.amounts,
                notes: cashbook.notes(row.id),
            })
            .collect();
        let mut snapshot = ProjectionSnapshot {
            sales_unsupported,
            sales,
            receipts,
            stock,
            cash_days,
            owner: Some(OwnerValues {
                sale_costs,
                stock_value: list.value,
                ..OwnerValues::default()
            }),
            ..ProjectionSnapshot::default()
        };
        self.project_books(&mut snapshot)?;
        Ok(snapshot)
    }

    /// The Customers list with balances, mobiles and addresses (DEC-034: the Owner's and a
    /// Manager's), and each GSTIN for the Owner only (DEC-042).
    fn projected_customers(
        &self,
        directory: &BillingDirectory,
        role: Role,
    ) -> Result<Vec<ProjectedCustomer>, ConfirmationError> {
        Ok(directory
            .customer_book(self, Role::Owner, &CustomerFilter::All)?
            .rows
            .into_iter()
            .map(|row| ProjectedCustomer {
                id: row.customer.id,
                name: row.customer.name,
                balance: row.balance,
                mobile: row.customer.mobile,
                addr1: row.customer.addr1,
                addr2: row.customer.addr2,
                gstin: match role {
                    Role::Owner => row.customer.gstin,
                    Role::Manager => String::new(),
                },
            })
            .collect())
    }

    /// The screen lists (sales, receipts, stock, products, crates, godown) of a view rebuilt from
    /// a Manager's book (DEC-034), which holds no cost: computed as the authority computes them,
    /// with no owner values. The customers are left out: they come with the book.
    ///
    /// # Errors
    /// Propagates read failures from the underlying screens.
    pub fn manager_lists(
        &self,
        directory: &BillingDirectory,
        cashbook: &ManualCashBook,
    ) -> Result<ProjectionSnapshot, ConfirmationError> {
        let snapshot = self.screen_lists(directory, cashbook)?;
        Ok(ProjectionSnapshot {
            sales_unsupported: snapshot.sales_unsupported,
            sales: snapshot.sales,
            receipts: snapshot.receipts,
            stock: snapshot.stock,
            cash_days: snapshot.cash_days,
            products: snapshot.products,
            crates: snapshot.crates,
            godown: snapshot.godown,
            ..ProjectionSnapshot::default()
        })
    }

    /// Products, suppliers, purchase orders, crates, godown and GST bills (Owner only).
    fn project_books(&self, snapshot: &mut ProjectionSnapshot) -> Result<(), ConfirmationError> {
        let role = Role::Owner;
        let index = |value: usize| u64::try_from(value).map_err(|_| ConfirmationError::Overflow);
        let levels: std::collections::BTreeMap<_, _> = self
            .catalog
            .order_planner_stock(self.product_reorder_default)
            .map(|(id, _, reorder)| (id.value(), reorder))
            .collect();
        let owner = snapshot.owner.get_or_insert_with(OwnerValues::default);
        for row in self
            .product_list(role, "", None)
            .map_err(|_| ConfirmationError::AccessDenied)?
            .rows
        {
            let id = row.product.value();
            owner.buy_rates.push((id, row.buy));
            snapshot.products.push(ProjectedProductTerms {
                id,
                item: row.item,
                brand: row.brand,
                sell: row.sell,
                reorder_level: levels
                    .get(&id)
                    .copied()
                    .unwrap_or(self.product_reorder_default),
                label: self.catalog.label(row.product).cloned().unwrap_or_default(),
            });
        }
        for supplier in self
            .purchase_suppliers(role)
            .map_err(|_| ConfirmationError::AccessDenied)?
        {
            snapshot.suppliers.push(ProjectedSupplier {
                id: index(supplier.id.index())?,
                name: supplier.name.clone(),
                mobile: supplier.mobile.clone(),
                note: supplier.note.clone(),
                deleted: supplier.deleted,
            });
        }
        let grid = self
            .compare_supplier_prices(role, None)
            .map_err(|_| ConfirmationError::AccessDenied)?;
        for row in &grid.rows {
            for (supplier, rate) in grid.suppliers.iter().zip(&row.prices) {
                if let Some(rate) = rate {
                    owner.supplier_prices.push((
                        row.product.value(),
                        index(supplier.id.index())?,
                        *rate,
                    ));
                }
            }
        }
        for order in self
            .purchase_orders(role)
            .map_err(|_| ConfirmationError::AccessDenied)?
            .iter()
            .filter(|order| !order.deleted())
        {
            owner.purchase_orders.push(ProjectedPurchaseOrder {
                id: index(order.id.index())?,
                supplier: order.supplier_name.clone(),
                date: order.date,
                status: format!("{:?}", order.status()),
                lines: order
                    .items
                    .iter()
                    .map(|line| ProjectedPurchaseLine {
                        item: line.line.item.clone(),
                        product: line.line.product_id.map(crate::ProductId::value),
                        ordered: line.line.ordered,
                        received: line.received,
                        remaining: line.remaining(),
                        rate: line.line.rate,
                    })
                    .collect(),
            });
        }
        for row in self
            .crate_template_list(role)
            .map_err(|_| ConfirmationError::AccessDenied)?
        {
            snapshot.crates.push(ProjectedCrate {
                id: row.id.value(),
                name: row.template.name.clone(),
                price: row.template.price,
                components: u32::try_from(row.template.components.len())
                    .map_err(|_| ConfirmationError::Overflow)?,
            });
        }
        for row in self
            .open_manual_godown(role)
            .map_err(|_| ConfirmationError::AccessDenied)?
        {
            snapshot.godown.push(ProjectedGodownRow {
                item: row.item.clone(),
                cases: row.cases,
                note: row.note.clone().unwrap_or_default(),
            });
        }
        for bill in self
            .gst_bill_ledger(role)
            .map_err(|_| ConfirmationError::AccessDenied)?
            .bills
        {
            snapshot.gst_bills.push(ProjectedGstBill {
                id: bill.id.0,
                number: bill.number.0,
                date: bill.date,
                customer: bill.customer.clone(),
                cancelled: bill.cancelled,
            });
        }
        // By number, as SQL sends them (20261203000000 L93-96); a bill's ID is the device's.
        snapshot
            .gst_bills
            .sort_by_key(|bill| (bill.number, bill.id));
        Ok(())
    }
}
