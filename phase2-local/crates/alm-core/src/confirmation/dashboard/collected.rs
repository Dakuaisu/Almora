//! The list behind the Collected card of the Dashboard and Sales (HTML L3151–3250
//! collectedBreakdown), over the same bills and payments as the card, so it adds up to it.
use std::cmp::Reverse;

use super::{
    DashboardDetail, DashboardError, DashboardPeriod, DashboardReceiptId, DashboardSource,
};
use crate::confirmation::{
    ConfirmationFixture, CreationKey, PaymentMode, ReceiptMode, SalesDetail, SalesPeriod,
    SalesSource,
};
use crate::{BillDate, DraftCustomer, Money, Role};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CollectedNote {
    FullBill,
    /// Money taken (or given back) on a bill of this total, the rest still owed.
    PartOf(Money),
    /// An udhaar payment and what was typed with it, blank without a note.
    Payment(String),
}

/// One line of the Collected list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CollectedRow {
    pub source: DashboardSource,
    pub date: BillDate,
    /// When the authority saved it, in milliseconds.
    pub created_ms: Option<u64>,
    pub customer: String,
    /// A Credit bill's part payment is counted as cash.
    pub mode: PaymentMode,
    pub amount: Money,
    pub note: CollectedNote,
}

/// The Collected list and what it adds up to.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CollectedBreakdown {
    pub rows: Vec<CollectedRow>,
    pub cash: Money,
    pub online: Money,
    pub total: Money,
}

impl ConfirmationFixture {
    /// The Collected card's money, newest first: what was taken on bills, and payments received.
    ///
    /// # Errors
    /// As [`Self::dashboard`].
    pub fn collected_breakdown(
        &self,
        role: Role,
        today: BillDate,
        period: DashboardPeriod,
    ) -> Result<Vec<CollectedRow>, DashboardError> {
        self.collected_rows(self.dashboard(role, today, period)?.collected_detail)
    }

    /// The Sales screen's Collected card, over the bills and payments its dates and search
    /// show. Cash and online totals for any dates are the Owner's, as the Cash Book's earlier
    /// days are (DEC-034); a Manager sees the card's figure alone.
    ///
    /// # Errors
    /// Denies Managers; rejects records Sales cannot list.
    pub fn sales_collected_breakdown(
        &self,
        role: Role,
        today: BillDate,
        period: SalesPeriod,
        search: &str,
    ) -> Result<CollectedBreakdown, DashboardError> {
        crate::permissions::require(role, crate::permissions::Capability::CashBookHistory)
            .map_err(|_| DashboardError::AccessDenied)?;
        let history = self
            .sales_history_for_reports(Role::Owner, today, period, search)
            .map_err(|_| DashboardError::UnsupportedRecord)?;
        let details = history
            .collected
            .details
            .iter()
            .map(|detail| self.sales_detail(detail))
            .collect::<Option<Vec<_>>>()
            .ok_or(DashboardError::UnsupportedRecord)?;
        Ok(CollectedBreakdown {
            rows: self.collected_rows(details)?,
            cash: history.collected.cash,
            online: history.collected.online,
            total: history.total_collected,
        })
    }

    fn sales_detail(&self, detail: &SalesDetail) -> Option<DashboardDetail> {
        let (source, date) = match detail.source {
            SalesSource::Bill(draft_id) => {
                let (review, receipt, _) = self.current_sales.get(&draft_id)?;
                let invoice = receipt.invoice;
                (
                    DashboardSource::Bill { draft_id, invoice },
                    review.draft.bill_date()?,
                )
            }
            SalesSource::Receipt(id) => {
                let slot = id.0.checked_sub(1)?;
                (
                    DashboardSource::Receipt(DashboardReceiptId(slot)),
                    self.preview_payments.get(slot)?.date,
                )
            }
        };
        Some(DashboardDetail {
            source,
            date,
            mode: detail.mode,
            amount: detail.amount,
        })
    }

    fn collected_rows(
        &self,
        details: Vec<DashboardDetail>,
    ) -> Result<Vec<CollectedRow>, DashboardError> {
        // At the same moment, bills come before payments (L3155, L3172).
        let (bills, payments): (Vec<_>, Vec<_>) = details
            .into_iter()
            .partition(|detail| matches!(detail.source, DashboardSource::Bill { .. }));
        let mut rows = bills
            .into_iter()
            .chain(payments)
            .map(|detail| self.collected_row(detail))
            .collect::<Result<Vec<_>, _>>()?;
        rows.sort_by_key(|row| Reverse((row.date.parts(), row.created_ms)));
        Ok(rows)
    }

    fn collected_row(&self, detail: DashboardDetail) -> Result<CollectedRow, DashboardError> {
        let (key, customer, mode, note) = match detail.source {
            DashboardSource::Bill { draft_id, .. } => {
                let (review, receipt, _) = self
                    .current_sales
                    .get(&draft_id)
                    .ok_or(DashboardError::UnsupportedRecord)?;
                let customer = match review.draft.customer() {
                    DraftCustomer::Selected { name, .. } | DraftCustomer::Typed(name) => {
                        name.clone()
                    }
                    DraftCustomer::Unassigned => String::new(),
                };
                let owed = receipt
                    .total
                    .minor_units()
                    .checked_sub(detail.amount.minor_units())
                    .ok_or(DashboardError::Overflow)?;
                // A credit given back only in part is still open below zero.
                let note = if owed > 50 || (detail.amount.minor_units() < 0 && owed < -50) {
                    CollectedNote::PartOf(receipt.total)
                } else {
                    CollectedNote::FullBill
                };
                (
                    self.bill_creation_key(draft_id),
                    customer,
                    review.payment_mode,
                    note,
                )
            }
            DashboardSource::Receipt(DashboardReceiptId(slot)) => {
                let saved = self
                    .preview_payments
                    .get(slot)
                    .ok_or(DashboardError::UnsupportedRecord)?
                    .metadata
                    .as_ref();
                let text = |of: fn(&super::super::CustomerReceiptMetadata) -> &String| {
                    saved.map(of).cloned().unwrap_or_default()
                };
                (
                    saved.map(|saved| saved.creation_key),
                    text(|saved| &saved.selected_name),
                    match detail.mode {
                        ReceiptMode::Cash => PaymentMode::Cash,
                        ReceiptMode::Online => PaymentMode::Online,
                    },
                    CollectedNote::Payment(text(|saved| &saved.note)),
                )
            }
        };
        Ok(CollectedRow {
            source: detail.source,
            date: detail.date,
            created_ms: key.map(CreationKey::value).filter(|ms| *ms > 0),
            customer,
            mode,
            amount: detail.amount,
            note,
        })
    }
}
