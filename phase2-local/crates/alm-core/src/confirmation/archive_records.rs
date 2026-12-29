//! Projects the live fixture into the archive `Records` the backup, restore and structured
//! exports work on (legacy `DB` products / customers / sales / payments). Values are copied, not
//! recalculated: totals, paid and balances are the fixture's.
use super::owner_billing::BillingDirectory;
use super::{ConfirmationError, ConfirmationFixture, ReceiptMode};
use crate::synthetic_read_model::{Customer, Line, LineKind, Product, Receipt, Records, Sale};
use crate::{BillDate, DraftCustomer, DraftCustomerId, Money, Role};
use std::collections::BTreeMap;

#[cfg(test)]
thread_local! {
    static BALANCE_WORK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(super) fn count_balance_work() {
    BALANCE_WORK.with(|work| work.set(work.get() + 1));
}

fn mode(mode: ReceiptMode) -> &'static str {
    match mode {
        ReceiptMode::Cash => "Cash",
        ReceiptMode::Online => "Online",
    }
}

impl ConfirmationFixture {
    /// The archive records for this device's synthetic shop. Crate and checkout bills are not
    /// representable in the archive line model yet and are rejected.
    ///
    /// # Errors
    /// Denies Managers; rejects crate/checkout bills and inconsistent records.
    pub fn archive_records(
        &self,
        role: Role,
        directory: &BillingDirectory,
    ) -> Result<Records, ConfirmationError> {
        if role != Role::Owner {
            return Err(ConfirmationError::AccessDenied);
        }
        let levels: std::collections::BTreeMap<_, _> = self
            .catalog
            .order_planner_stock(self.product_reorder_default)
            .map(|(id, _, reorder)| (id.value(), reorder))
            .collect();
        let rows = self
            .product_list(role, "", None)
            .map_err(|_| ConfirmationError::AccessDenied)?
            .rows;
        // Derive all recorded movements from the frozen stock register in one pass. An old
        // book without that history still backs up exact current stock, with unknown movement
        // totals; with it, a product that never moved has none.
        let from = BillDate::new(1, 1, 1).map_err(|_| ConfirmationError::InvalidDraft)?;
        let through = BillDate::new(9999, 12, 31).map_err(|_| ConfirmationError::InvalidDraft)?;
        let all = super::MovementRange::new(from, through)
            .map_err(|_| ConfirmationError::InvalidDraft)?;
        let movements: Option<BTreeMap<_, _>> =
            self.open_piece_movement_range(role, all).ok().map(|rows| {
                rows.into_iter()
                    .map(|row| (row.product.value(), (row.received, row.dispatched)))
                    .collect()
            });
        let products = rows
            .into_iter()
            .map(|row| {
                let label = self.catalog.label(row.product).cloned().unwrap_or_default();
                let tax = self.catalog.product_tax(row.product);
                Product {
                    avg_cost_minor: self
                        .purchases
                        .average_cost(row.product)
                        .map(Money::minor_units),
                    opening_cost_minor: self
                        .product_costs(role, row.product)
                        .ok()
                        .and_then(|(_, opening)| opening)
                        .map(Money::minor_units),
                    gst_basis_points: tax.as_ref().and_then(|t| t.gst_rate),
                    cess_basis_points: tax.as_ref().and_then(|t| t.cess),
                    hsn: tax.and_then(|t| t.hsn),
                    reorder: levels
                        .get(&row.product.value())
                        .copied()
                        .unwrap_or(self.product_reorder_default),
                    item: row.item,
                    company: row.brand,
                    pack: label.pack_size,
                    uom: label.uom,
                    packet_quantity: self
                        .component_pack(row.product, crate::SaleUnit::Piece)
                        .map_or(1, std::num::NonZeroU32::get),
                    mrp_minor: label.mrp.map_or(0, Money::minor_units),
                    buy_minor: row.buy.minor_units(),
                    sell_minor: row.sell.minor_units(),
                    purchased: 0,
                    sold: 0,
                    on_hand: row.on_hand,
                    inventory: self.product_stock_quantity(role, row.product).map(|qty| {
                        let moved = movements
                            .as_ref()
                            .map(|all| all.get(&row.product.value()).copied().unwrap_or_default());
                        crate::synthetic_read_model::ArchivedInventory {
                            pack: qty.pack,
                            on_hand_pieces: qty.pieces,
                            purchased_pieces: moved.map(|(received, _)| received),
                            sold_pieces: moved.map(|(_, sold)| sold),
                        }
                    }),
                }
            })
            .collect();
        let mut customers = Vec::new();
        for customer in directory.customers(self) {
            let ledger = self.customer_ledger(role, &DraftCustomerId::new(customer.id.clone()))?;
            customers.push(Customer {
                address: customer.address(),
                name: customer.name,
                mobile: customer.mobile,
                balance_minor: ledger.closing.minor_units(),
                gstin: customer.gstin,
            });
        }
        let mut sales = Vec::new();
        let balances = HistoricalBalances::from_fixture(self)?;
        for (id, (review, receipt, _)) in &self.current_sales {
            if (review.checkout.is_some() || !review.draft.crate_rows().is_empty())
                && !review.is_named_crate_sale()
            {
                return Err(ConfirmationError::UnsupportedSalesRecord(*id));
            }
            let customer = match review.draft.customer() {
                DraftCustomer::Selected { name, .. } | DraftCustomer::Typed(name) => name.clone(),
                DraftCustomer::Unassigned => String::new(),
            };
            let date = review
                .draft
                .bill_date()
                .ok_or(ConfirmationError::InvalidDraft)?;
            let paid = receipt.received.ok_or(ConfirmationError::InvalidDraft)?;
            let mut lines = Vec::new();
            for (index, line) in review.draft.lines().iter().enumerate() {
                let (quantity, price) = review.line_values(index)?;
                // DEC-039: the pack, unit and MRP the line was sold with; none recorded, none.
                let label = self
                    .posted_line_label(*id, index)
                    .cloned()
                    .unwrap_or_default();
                let amount = price
                    .minor_units()
                    .checked_mul(i64::from(quantity))
                    .ok_or(ConfirmationError::Overflow)?;
                lines.push(Line {
                    item: self.frozen_item_name(*id, index).to_owned(),
                    pack: label.pack_size,
                    uom: label.uom,
                    packet_quantity: self.posted_line_pack(*id, index).get(),
                    kind: LineKind::Item,
                    rate_minor: price.minor_units(),
                    quantity,
                    amount_minor: amount,
                    piece: line.unit() == crate::SaleUnit::Piece,
                    mrp_minor: label.mrp.map(Money::minor_units),
                });
            }
            let mut component_index = review.draft.lines().len();
            for (index, row) in review.draft.crate_rows().iter().enumerate() {
                let price = review.crate_rate(index)?;
                let quantity = row.quantity().get();
                lines.push(Line {
                    item: row.name().unwrap_or_default().to_owned(),
                    pack: String::new(),
                    uom: String::new(),
                    packet_quantity: 1,
                    kind: LineKind::Crate {
                        components: row
                            .components()
                            .iter()
                            .map(|component| {
                                let item = self.frozen_item_name(*id, component_index).to_owned();
                                component_index += 1;
                                crate::synthetic_read_model::Component {
                                    item,
                                    quantity: component.quantity.get(),
                                    piece: component.unit == crate::SaleUnit::Piece,
                                }
                            })
                            .collect(),
                    },
                    rate_minor: price.minor_units(),
                    quantity,
                    amount_minor: price
                        .minor_units()
                        .checked_mul(i64::from(quantity))
                        .ok_or(ConfirmationError::Overflow)?,
                    piece: false,
                    mrp_minor: None,
                });
            }
            sales.push(Sale {
                id: format!("sale-{id}"),
                date,
                number: receipt.invoice,
                customer,
                // The bill's Payment Mode as chosen, as the HTML's Sales CSV writes it (L10069).
                mode: review.payment_mode.label().into(),
                lines,
                total_minor: receipt.total.minor_units(),
                paid_minor: paid.minor_units(),
                cancelled: self
                    .lifecycle
                    .get(id)
                    .is_some_and(|(cancelled, _)| *cancelled),
                cancel_reason: self.cancel_reasons.get(id).cloned(),
                as_on_bill_date: balances.for_sale(
                    self,
                    *id,
                    review.draft.customer(),
                    receipt.invoice,
                ),
                loading_rate_minor: Some(review.loading_rate().minor_units()),
                line_labels: true,
                note: review.draft().note().to_owned(),
            });
        }
        sales.sort_by_key(|sale| sale.number);
        let mut receipts = Vec::new();
        for (slot, payment) in self.preview_payments.iter().enumerate() {
            let customer = match &payment.metadata {
                Some(metadata) => metadata.selected_name.clone(),
                None => directory
                    .customer(self, &payment.customer_id)
                    .map(|c| c.name.to_owned())
                    .unwrap_or_else(|_| payment.customer_id.clone()),
            };
            receipts.push(Receipt {
                id: format!("receipt-{slot}"),
                date: payment.date,
                mode: payment.mode.map_or("Cash", mode).into(),
                customer,
                amount_minor: payment.amount.minor_units(),
                note: payment
                    .metadata
                    .as_ref()
                    .map(|metadata| metadata.note.clone())
                    .unwrap_or_default(),
            });
        }
        Ok(Records {
            reorder_default: self.product_reorder_default,
            products,
            customers,
            sales,
            receipts,
        })
    }
}

#[derive(Copy, Clone)]
struct BalanceEvent {
    stamp: u64,
    invoice: u64,
    amount: i128,
    date: BillDate,
}

struct BalancePrefix(Vec<(u64, i128, BillDate)>);

impl BalancePrefix {
    fn from_events(events: &[BalanceEvent], key: impl Fn(&BalanceEvent) -> u64) -> Self {
        let mut ordered: Vec<_> = events.iter().collect();
        ordered.sort_unstable_by_key(|event| {
            #[cfg(test)]
            count_balance_work();
            key(event)
        });
        let mut sum = 0;
        let mut latest: Option<BillDate> = None;
        Self(
            ordered
                .into_iter()
                .map(|event| {
                    #[cfg(test)]
                    count_balance_work();
                    sum += event.amount;
                    let date = latest
                        .filter(|day| day.parts() > event.date.parts())
                        .unwrap_or(event.date);
                    latest = Some(date);
                    (key(event), sum, date)
                })
                .collect(),
        )
    }

    fn before(&self, cutoff: u64) -> (i128, Option<BillDate>) {
        let i = self.0.partition_point(|(key, ..)| {
            #[cfg(test)]
            count_balance_work();
            *key < cutoff
        });
        i.checked_sub(1)
            .map_or((0, None), |i| (self.0[i].1, Some(self.0[i].2)))
    }
}

struct HistoricalBalances<'a> {
    keys: BTreeMap<crate::DraftId, Option<super::CreationKey>>,
    by_customer: BTreeMap<&'a str, (BalancePrefix, BalancePrefix)>,
}

impl<'a> HistoricalBalances<'a> {
    fn from_fixture(fixture: &'a ConfirmationFixture) -> Result<Self, ConfirmationError> {
        #[cfg(test)]
        for _ in &fixture.first_posts {
            count_balance_work();
        }
        let keys: BTreeMap<_, _> = fixture.first_posts.iter().copied().collect();
        let mut customers: BTreeMap<&str, Vec<BalanceEvent>> = BTreeMap::new();
        for (id, (review, receipt, _)) in &fixture.current_sales {
            #[cfg(test)]
            count_balance_work();
            let DraftCustomer::Selected { id: customer, .. } = review.draft.customer() else {
                continue;
            };
            if fixture
                .lifecycle
                .get(id)
                .ok_or(ConfirmationError::InvalidDraft)?
                .0
            {
                continue;
            }
            customers
                .entry(customer.value())
                .or_default()
                .push(BalanceEvent {
                    stamp: keys
                        .get(id)
                        .copied()
                        .flatten()
                        .map_or(0, super::CreationKey::value),
                    invoice: receipt.invoice,
                    amount: i128::from(receipt.total.minor_units())
                        - i128::from(
                            receipt
                                .received
                                .ok_or(ConfirmationError::InvalidDraft)?
                                .minor_units(),
                        ),
                    date: review
                        .draft
                        .bill_date()
                        .ok_or(ConfirmationError::InvalidDraft)?,
                });
        }
        for payment in &fixture.preview_payments {
            #[cfg(test)]
            count_balance_work();
            customers
                .entry(&payment.customer_id)
                .or_default()
                .push(BalanceEvent {
                    stamp: payment
                        .metadata
                        .as_ref()
                        .map_or(0, |meta| meta.creation_key.value()),
                    invoice: payment.after_invoice,
                    amount: -i128::from(payment.amount.minor_units()),
                    date: payment.date,
                });
        }
        let by_customer = customers
            .into_iter()
            .map(|(id, events)| {
                (
                    id,
                    (
                        BalancePrefix::from_events(&events, |e| e.stamp),
                        BalancePrefix::from_events(&events, |e| e.invoice),
                    ),
                )
            })
            .collect();
        Ok(Self { keys, by_customer })
    }

    fn for_sale(
        &self,
        fixture: &ConfirmationFixture,
        id: crate::DraftId,
        customer: &DraftCustomer,
        invoice: u64,
    ) -> Option<crate::synthetic_read_model::AsOnBillDate> {
        let (balance, date) = match customer {
            DraftCustomer::Selected { id: customer, .. } => {
                let opening = fixture
                    .customer_openings
                    .get(customer.value())
                    .map_or(0, |o| o.amount.minor_units());
                let (events, date) = self.by_customer.get(customer.value()).map_or(
                    (0, None),
                    |(timed, numbered)| match self.keys.get(&id).copied().flatten() {
                        Some(stamp) => timed.before(stamp.value()),
                        None => numbered.before(invoice),
                    },
                );
                (i64::try_from(i128::from(opening) + events).ok()?, date)
            }
            DraftCustomer::Typed(name) if name == "Local - Neighbor" => (0, None),
            _ => return None,
        };
        let previous_minor = crate::bill_math::round_balance(balance)?;
        Some(crate::synthetic_read_model::AsOnBillDate {
            previous_minor,
            previous_date: date.filter(|_| previous_minor != 0),
        })
    }
}

#[cfg(test)]
#[path = "archive_records/scaling_tests.rs"]
mod scaling_tests;

#[cfg(test)]
mod tests {
    use crate::Role;
    use crate::confirmation::demo_fixture::{directory, fixture};
    use crate::confirmation::owner_billing::{ReceiptTerms, save_receipt};
    use crate::confirmation::{ConfirmationError, ReceiptMode};

    #[test]
    fn records_copy_the_fixture_products_customers_and_receipts() {
        let mut f = fixture().unwrap();
        save_receipt(
            &mut f,
            &directory(),
            Role::Owner,
            "batch1-market",
            ReceiptTerms {
                date: "2025-05-01",
                amount: "30.50",
                mode: ReceiptMode::Online,
                note: "",
            },
        )
        .unwrap();
        let records = f.archive_records(Role::Owner, &directory()).unwrap();
        let products: Vec<_> = records
            .products
            .iter()
            .map(|p| (p.item.as_str(), p.sell_minor, p.on_hand))
            .collect();
        assert_eq!(
            products,
            [
                ("Synthetic Lime", 12_050, 50),
                ("Synthetic Soda", 6_250, 40)
            ]
        );
        let customers: Vec<_> = records
            .customers
            .iter()
            .map(|c| (c.name.as_str(), c.balance_minor))
            .collect();
        assert_eq!(
            customers,
            [("Synthetic Customer", 0), ("Synthetic Market", -3_050)]
        );
        assert_eq!(records.receipts[0].customer, "Synthetic Market");
        assert_eq!(
            (
                records.receipts[0].mode.as_str(),
                records.receipts[0].amount_minor
            ),
            ("Online", 3_050)
        );
        assert!(records.sales.is_empty());
        assert_eq!(
            f.archive_records(Role::Manager, &directory()),
            Err(ConfirmationError::AccessDenied)
        );
    }

    /// A payment's note is backed up with it; a payment without one is written as before.
    #[test]
    fn a_payment_note_is_archived_only_when_set() {
        let mut f = fixture().unwrap();
        for note in ["UPI ref 42", ""] {
            save_receipt(
                &mut f,
                &directory(),
                Role::Owner,
                "batch1-market",
                ReceiptTerms {
                    date: "2025-05-01",
                    amount: "10",
                    mode: ReceiptMode::Cash,
                    note,
                },
            )
            .unwrap();
        }
        let records = f.archive_records(Role::Owner, &directory()).unwrap();
        assert_eq!(records.receipts[0].note, "UPI ref 42");
        let json = |i: usize| serde_json::to_value(&records.receipts[i]).unwrap();
        assert_eq!(json(0)["note"], "UPI ref 42");
        assert!(json(1).get("note").is_none());
        let back: crate::synthetic_read_model::Receipt = serde_json::from_value(json(1)).unwrap();
        assert_eq!(back, records.receipts[1]);
    }

    #[test]
    fn archive_round_trip_keeps_scoped_bills_and_their_prior_balances() {
        use crate::confirmation::{BalanceMode, RequestId};
        use crate::synthetic_read_model::{ReadModel, SaleId};
        use crate::{DraftCustomer, DraftId, DraftLine, Money, ProductId, ProvisionalDraft};
        use std::num::NonZeroU32;
        let mut f = fixture().unwrap();
        let directory = directory();
        let date = "2025-05-02".parse().unwrap();
        let ids = [
            DraftId::scoped("owner:dev-a", 1).unwrap(),
            DraftId::scoped("owner:dev-b", 1).unwrap(),
        ];
        for (index, id) in ids.into_iter().enumerate() {
            let customer = if index == 0 {
                "batch1-customer"
            } else {
                "batch1-market"
            };
            let customer: DraftCustomer = directory.select_customer(&f, customer).unwrap();
            f.register_draft(
                ProvisionalDraft::new(
                    id,
                    vec![DraftLine::new(
                        ProductId::new(1),
                        NonZeroU32::new(u32::try_from(index + 1).unwrap()).unwrap(),
                    )],
                )
                .with_customer(customer)
                .with_bill_date(Some(date)),
            )
            .unwrap();
            let review = f
                .review_named(Role::Owner, id, Money::from_minor_units(0))
                .unwrap();
            f.confirm(Role::Owner, RequestId::for_draft(id), &review)
                .unwrap();
        }
        let records = f.archive_records(Role::Owner, &directory).unwrap();
        let model = ReadModel::create(Role::Owner, records, |_| Ok(())).unwrap();
        let restored =
            ReadModel::restore(Role::Owner, &model.backup(Role::Owner).unwrap(), |_| Ok(()))
                .unwrap();
        for (index, id) in ids.into_iter().enumerate() {
            let key = format!("sale-{id}");
            let sale = restored
                .records(Role::Owner)
                .unwrap()
                .sales
                .iter()
                .find(|s| s.id == key)
                .unwrap();
            let preview = f
                .bill_preview(Role::Owner, id, BalanceMode::AsOnBillDate)
                .unwrap();
            assert_eq!(sale.number, u64::try_from(index + 1).unwrap());
            assert_eq!(
                (sale.customer.as_str(), sale.total_minor),
                (preview.customer.as_str(), preview.total.minor_units())
            );
            assert_eq!(
                sale.as_on_bill_date.as_ref().unwrap().previous_minor,
                preview
                    .previous_balance
                    .map_or(0, |previous| previous.amount.minor_units())
            );
            assert!(
                restored
                    .archived_estimate(
                        Role::Owner,
                        &SaleId::new(key),
                        date,
                        BalanceMode::AsOnBillDate
                    )
                    .is_ok()
            );
        }
    }
}
