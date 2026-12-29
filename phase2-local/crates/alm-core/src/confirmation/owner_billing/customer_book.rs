use crate::confirmation::{ConfirmationError, ConfirmationFixture};
use crate::{DraftCustomerId, Money, Role};

use super::{BillingDirectory, DirectoryCustomer};

/// Which side of zero a balance sits on, with the amount to show as positive.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BalanceSide {
    Due(Money),
    Advance(Money),
    Settled,
}

impl BalanceSide {
    pub fn of(balance: Money) -> Result<Self, ConfirmationError> {
        let paise = balance.minor_units();
        Ok(match paise.cmp(&0) {
            std::cmp::Ordering::Greater => Self::Due(balance),
            std::cmp::Ordering::Equal => Self::Settled,
            std::cmp::Ordering::Less => Self::Advance(Money::from_minor_units(
                paise.checked_neg().ok_or(ConfirmationError::Overflow)?,
            )),
        })
    }

    /// The side a balance shows as on the Customers and Dashboard screens: whole rupees, as the
    /// HTML's `custBalanceMap` rounds each customer (L1125). The stored balance stays exact.
    pub fn whole(balance: Money) -> Result<Self, ConfirmationError> {
        let rupees = balance.rounded_rupees();
        Self::of(Money::from_minor_units(
            rupees.checked_mul(100).ok_or(ConfirmationError::Overflow)?,
        ))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CustomerFilter {
    All,
    /// The Customers screen's "Only Due" (`custQ === "__due"`): due in whole rupees
    /// (`bm[c.id] > 0` over `custBalanceMap`, L7154).
    Due,
    /// Case-insensitive name match.
    Name(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CustomerBookRow {
    pub customer: DirectoryCustomer,
    /// The exact balance.
    pub balance: Money,
    /// Its side in whole rupees ([`BalanceSide::whole`]).
    pub side: BalanceSide,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CustomerBook {
    /// Filtered rows sorted by name.
    pub rows: Vec<CustomerBookRow>,
    /// Totals of the whole-rupee sides over every directory customer, independent of the
    /// filter (L7107-7108).
    pub receivable: Money,
    pub advances: Money,
    pub debtors: usize,
    pub customers: usize,
}

impl CustomerBook {
    /// The Dashboard's top debtors: the largest balances, at most `count`.
    pub fn top_debtors(&self, count: usize) -> Vec<&CustomerBookRow> {
        let mut rows = self.running();
        rows.retain(|row| is_debtor(row.balance));
        rows.truncate(count);
        rows
    }

    /// Everyone with a running balance (`udhaarBreakdown`, L3258), largest first in whole
    /// rupees; equal balances in the order the customers were added.
    pub fn running(&self) -> Vec<&CustomerBookRow> {
        let mut rows: Vec<_> = self
            .rows
            .iter()
            .filter(|row| row.balance.rounded_rupees() != 0)
            .collect();
        rows.sort_by_key(|row| {
            (
                std::cmp::Reverse(row.balance.rounded_rupees()),
                row.customer.added(),
            )
        });
        rows
    }
}

/// The Counter's debtor rule: a positive balance after rounding to whole rupees.
pub fn is_debtor(balance: Money) -> bool {
    balance.rounded_rupees() > 0
}

impl BillingDirectory {
    /// Owner-only customer list with opening-aware closing balances (the L14 ledger).
    ///
    /// # Errors
    /// Denies Managers, propagates ledger errors and rejects total overflow.
    pub fn customer_book(
        &self,
        authority: &ConfirmationFixture,
        role: Role,
        filter: &CustomerFilter,
    ) -> Result<CustomerBook, ConfirmationError> {
        if role != Role::Owner {
            return Err(ConfirmationError::AccessDenied);
        }
        let mut receivable = 0_i64;
        let mut advances = 0_i64;
        let mut debtors = 0;
        let mut customers = 0;
        let mut rows = Vec::new();
        let needle = match filter {
            CustomerFilter::Name(text) => text.trim().to_lowercase(),
            CustomerFilter::All | CustomerFilter::Due => String::new(),
        };
        for customer in self.customers(authority) {
            let balance = authority
                .customer_ledger(role, &DraftCustomerId::new(customer.id.clone()))?
                .closing;
            let side = BalanceSide::whole(balance)?;
            customers += 1;
            match side {
                BalanceSide::Due(amount) => {
                    receivable = receivable
                        .checked_add(amount.minor_units())
                        .ok_or(ConfirmationError::Overflow)?;
                }
                BalanceSide::Advance(amount) => {
                    advances = advances
                        .checked_add(amount.minor_units())
                        .ok_or(ConfirmationError::Overflow)?;
                }
                BalanceSide::Settled => {}
            }
            if is_debtor(balance) {
                debtors += 1;
            }
            let keep = match filter {
                CustomerFilter::All => true,
                CustomerFilter::Due => matches!(side, BalanceSide::Due(_)),
                CustomerFilter::Name(_) => customer.name.to_lowercase().contains(&needle),
            };
            if keep {
                rows.push(CustomerBookRow {
                    customer,
                    balance,
                    side,
                });
            }
        }
        // The order the rows are sent in; a list on a screen sorts them again for reading.
        rows.sort_by(|a, b| a.customer.name.cmp(&b.customer.name));
        Ok(CustomerBook {
            rows,
            receivable: Money::from_minor_units(receivable),
            advances: Money::from_minor_units(advances),
            debtors,
            customers,
        })
    }
}

#[cfg(test)]
#[path = "customer_book_tests.rs"]
mod tests;
