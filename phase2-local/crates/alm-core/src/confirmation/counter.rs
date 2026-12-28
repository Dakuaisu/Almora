use std::cmp::Reverse;

use super::{ConfirmationError, ConfirmationFixture};
use crate::{BillDate, DraftCustomer, DraftCustomerId, DraftId, Role};

#[cfg(test)]
#[path = "counter/attention_tests.rs"]
mod attention_tests;
#[cfg(test)]
#[path = "counter/recents_tests.rs"]
mod recents_tests;

/// Caller-supplied creation order for the in-memory fixture, independent of document date and invoice.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub struct CreationKey(u64);

impl CreationKey {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn value(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CounterBill {
    pub draft_id: DraftId,
    pub invoice: u64,
}

/// Count-only Owner attention indicators.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CounterAttention {
    pub low_stock: usize,
    pub open_purchase_orders: usize,
    pub debtors: usize,
}

/// A recent bill's Payment Mode, as the HTML tags it (`s.paymentMode || "Cash"`, L2444).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CounterTag {
    Cash,
    Online,
    Credit,
}

/// A recent bill as the Counter lists it: who, when and how it was paid, never an amount.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CounterRecent {
    pub bill: CounterBill,
    /// `None` without a name, an empty one included.
    pub customer: Option<String>,
    pub date: Option<BillDate>,
    /// When the authority first posted it (`s.created`), in milliseconds.
    pub created_ms: Option<u64>,
    pub tag: CounterTag,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Counter {
    pub billed_today: Vec<CounterBill>,
    pub billed_today_count: usize,
    pub recents: Vec<CounterBill>,
    pub debtor_ids: Vec<DraftCustomerId>,
    pub attention: CounterAttention,
}

impl ConfirmationFixture {
    /// Reads the Counter (DEC-034: the Owner's and a Manager's; it holds no profit) without
    /// changing fixture state.
    /// Active bills dated `today` are listed in first-post order; undated bills are eligible only for recents.
    /// Recents take up to six active bills by descending creation key, treating a missing key as zero.
    /// Equal keys keep the newest first post first, matching prepend followed by a stable sort.
    /// Debtors are registered accounts with a positive balance after rounding to whole rupees.
    ///
    /// # Errors
    /// Denies a role the matrix keeps from it before reading and rejects inconsistent fixture
    /// sale records.
    pub fn counter(&self, role: Role, today: BillDate) -> Result<Counter, ConfirmationError> {
        crate::permissions::require(role, crate::permissions::Capability::Counter)
            .map_err(|_| ConfirmationError::AccessDenied)?;
        let mut billed_today = Vec::new();
        let mut recents = Vec::new();
        for (id, key) in self.first_posts.iter().rev() {
            let (review, receipt, _) = self
                .current_sales
                .get(id)
                .ok_or(ConfirmationError::InvalidDraft)?;
            if self
                .lifecycle
                .get(id)
                .ok_or(ConfirmationError::InvalidDraft)?
                .0
            {
                continue;
            }
            let row = CounterBill {
                draft_id: *id,
                invoice: receipt.invoice,
            };
            if review.draft.bill_date() == Some(today) {
                billed_today.push(row);
            }
            recents.push((key.unwrap_or(CreationKey(0)), row));
        }
        billed_today.reverse();
        recents.sort_by_key(|(key, _)| Reverse(*key));
        recents.truncate(6);
        let debtor_ids: Vec<_> = self
            .registered_customers
            .iter()
            .filter_map(|id| {
                let paise = self.customer_balances.get(id).copied().unwrap_or_default();
                let rounded = paise.div_euclid(100) + i64::from(paise.rem_euclid(100) >= 50);
                (rounded > 0).then(|| DraftCustomerId::new(id.clone()))
            })
            .collect();
        let attention = CounterAttention {
            low_stock: self
                .catalog
                .order_planner_stock(self.product_reorder_default)
                .filter(|(product, _, reorder)| {
                    self.product_stock_quantity(role, *product)
                        .is_some_and(|stock| stock.is_low(*reorder))
                })
                .count(),
            open_purchase_orders: self.purchases.receivable_count(),
            debtors: debtor_ids.len(),
        };
        Ok(Counter {
            billed_today_count: billed_today.len(),
            billed_today,
            recents: recents.into_iter().map(|(_, row)| row).collect(),
            debtor_ids,
            attention,
        })
    }

    /// Labels each of the Counter's recent bills without exposing amounts.
    ///
    /// # Errors
    /// Denies Managers and rejects bills missing from the fixture.
    pub fn counter_recents(
        &self,
        role: Role,
        counter: &Counter,
    ) -> Result<Vec<CounterRecent>, ConfirmationError> {
        counter
            .recents
            .iter()
            .map(|bill| {
                let (review, _) = self.current_sale(role, bill.draft_id)?;
                let customer = match review.draft().customer() {
                    DraftCustomer::Unassigned => None,
                    DraftCustomer::Typed(name) | DraftCustomer::Selected { name, .. } => {
                        Some(name.clone()).filter(|name| !name.is_empty())
                    }
                };
                let tag = match review.mode() {
                    super::PaymentMode::Cash => CounterTag::Cash,
                    super::PaymentMode::Online => CounterTag::Online,
                    super::PaymentMode::Credit => CounterTag::Credit,
                };
                Ok(CounterRecent {
                    bill: *bill,
                    customer,
                    date: review.draft().bill_date(),
                    created_ms: self
                        .bill_creation_key(bill.draft_id)
                        .map(CreationKey::value)
                        .filter(|ms| *ms > 0),
                    tag,
                })
            })
            .collect()
    }
}
