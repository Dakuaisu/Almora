use crate::ipc::State;
use alm_core::Money;
use alm_core::confirmation::PaymentMode;
use alm_core::confirmation::owner_billing::{self, OwnerBillingError, SaleTerms};
use alm_sync::{Intent, Outcome, SaleIntent};

use crate::ipc::{IpcDraft, IpcId};
use crate::{AppState, refusal, views, with};

#[derive(serde::Deserialize)]
pub struct Terms {
    pub date: String,
    pub paid: String,
    #[serde(default)]
    pub mode: String,
}

/// The Payment Mode select's value; a form without one is a cash bill.
pub(crate) fn payment_mode(text: &str) -> Result<PaymentMode, String> {
    match text {
        "" => Ok(PaymentMode::Cash),
        text => PaymentMode::from_label(text).ok_or_else(|| crate::refusals::PAYMENT_MODE.into()),
    }
}

fn posting_error(error: OwnerBillingError) -> String {
    match error {
        OwnerBillingError::Customer => {
            "Select a connected customer on New Bill and save the draft.".into()
        }
        OwnerBillingError::NoSavedDraft => "Save or reopen the Manager draft first.".into(),
        OwnerBillingError::NoReview => "Review the sale before confirming.".into(),
        OwnerBillingError::ReviewLimit => "Review limit reached.".into(),
        OwnerBillingError::WalkInNotPaidInFull => {
            alm_core::confirmation::WALK_IN_PAID_IN_FULL.into()
        }
        OwnerBillingError::WalkInWithCrates => alm_core::confirmation::WALK_IN_ITEMS_ONLY.into(),
        OwnerBillingError::WalkInOnCredit => alm_core::confirmation::WALK_IN_CASH_OR_ONLINE.into(),
        OwnerBillingError::Confirmation(error) => refusal(error),
        OwnerBillingError::Date(error) => refusal(error),
    }
}

impl crate::Trial {
    /// Reviews the saved draft on a copy of the authority's state (nothing is registered or
    /// posted) and keeps the reviewed terms as the intent `sale_confirm` sends.
    pub(crate) fn sale_prepare(&mut self, terms: &Terms) -> Result<(), String> {
        let role = self.require_owner()?;
        self.reviewed = None;
        self.posting.invalidate();
        let mode = payment_mode(&terms.mode)?;
        let saved = self
            .current
            .as_ref()
            .and_then(|(draft, saved)| saved.then_some(draft));
        let mut scratch = self.posted.fixture.clone();
        self.posting
            .prepare(
                &mut scratch,
                &self.directory,
                role,
                saved,
                SaleTerms {
                    date: &terms.date,
                    paid: &terms.paid,
                    mode,
                },
            )
            .map_err(posting_error)?;
        let draft = self
            .posting
            .pending(role)
            .ok_or("Review the sale before confirming.")?
            .review()
            .draft()
            .clone();
        let prices = owner_billing::priced_draft(&scratch, role, &draft)
            .map_err(refusal)?
            .lines
            .iter()
            .map(|line| line.unit_price)
            .collect();
        self.reviewed = Some(SaleIntent {
            date: draft.bill_date().ok_or("Enter a valid bill date.")?,
            paid: Money::parse_rupees(&terms.paid).map_err(refusal)?,
            draft,
            prices,
            mode,
        });
        Ok(())
    }

    /// The saved walk-in bill's total at today's Owner prices, which it must be paid in full.
    #[cfg(test)]
    pub(crate) fn walk_in_total(&self) -> Option<Money> {
        self.payment_view()
            .filter(|view| view.walk_in)
            .map(|view| view.total)
    }

    /// The saved bill's payment as this role may see it: its total at the rates it will post at
    /// (a crate bill's at its crate's), and the customer's balance before it (DEC-034: the Owner
    /// and a Manager see balances; a Manager device without its book holds none).
    pub(crate) fn payment_view(&self) -> Option<views::PaymentView> {
        let (draft, saved) = self.current.as_ref()?;
        if !*saved {
            return None;
        }
        let role = self.role();
        let total = match (draft.crate_rows(), draft.lines().is_empty()) {
            ([row], true) => self.drafting().crate_line_amounts(role, row).ok()?.total,
            _ => {
                owner_billing::priced_draft(&self.posted, role, draft)
                    .ok()?
                    .total
            }
        };
        let old = match draft.customer() {
            alm_core::DraftCustomer::Selected { id, .. } if self.manager_customers().is_none() => {
                Some(self.customer_balance_for_picker(id.value()))
            }
            _ => None,
        };
        Some(views::PaymentView {
            total,
            old,
            walk_in: alm_core::confirmation::is_walk_in(draft.customer()),
        })
    }

    /// The payment totals for the amount being typed (`data-live`), changing nothing.
    pub(crate) fn pay_live(&self, paid: &str) -> Result<String, String> {
        self.require(alm_core::permissions::Capability::PostSale)?;
        let view = self
            .payment_view()
            .ok_or("Save the bill as a draft first.")?;
        Ok(views::payment_totals(&view, paid))
    }

    /// Sends the reviewed sale through the outbox; `serial` must be the review on screen.
    pub(crate) fn sale_confirm(&mut self, serial: u64) -> Result<u64, String> {
        let role = self.require_owner()?;
        if self.posting.pending(role).map(|p| p.serial()) != Some(serial) {
            return Err(posting_error(OwnerBillingError::Confirmation(
                alm_core::confirmation::ConfirmationError::StaleReview,
            )));
        }
        let sale = self
            .reviewed
            .clone()
            .ok_or("Review the sale before confirming.")?;
        let outcome = self.send(&Intent::PostSale(sale))?;
        self.posting.invalidate();
        self.reviewed = None;
        match outcome {
            Outcome::Sale(receipt) => Ok(receipt.invoice),
            Outcome::Done | Outcome::GstNumber(_) | Outcome::Created(_) => {
                Err("Unexpected outcome.".into())
            }
        }
    }
}

#[derive(serde::Deserialize)]
pub struct Post {
    #[serde(default)]
    pub paid: String,
    #[serde(default)]
    pub mode: String,
}

impl crate::Trial {
    /// DEC-034: posts the saved bill (a Manager's, when online) through the same idempotent
    /// `post_sale` path as the Owner's review: each line at the selling rate this device holds,
    /// each crate row at its copied rate. The authority re-checks prices, stock and terms; stale
    /// terms send the bill back for review. Only this explicit action posts a draft.
    #[cfg(test)]
    pub(crate) fn bill_post(&mut self, paid: &str) -> Result<u64, String> {
        self.bill_post_in(paid, PaymentMode::Cash)
    }

    pub(crate) fn bill_post_in(&mut self, paid: &str, mode: PaymentMode) -> Result<u64, String> {
        let role = self.require(alm_core::permissions::Capability::PostSale)?;
        let (draft, saved) = self.current.clone().ok_or("No draft is open.")?;
        if !saved {
            return Err("Save the bill as a draft first.".into());
        }
        let prices = owner_billing::priced_draft(&self.posted, role, &draft)
            .map_err(refusal)?
            .lines
            .iter()
            .map(|line| line.unit_price)
            .collect();
        let paid = Money::parse_rupees(if paid.trim().is_empty() {
            "0"
        } else {
            paid.trim()
        })
        .map_err(|_| "Enter the amount paid in rupees.")?;
        let sale = SaleIntent {
            date: draft.bill_date().ok_or("Enter a valid bill date.")?,
            paid,
            draft,
            prices,
            mode,
        };
        match self.send(&Intent::PostSale(sale)) {
            Ok(Outcome::Sale(receipt)) => {
                self.current = None;
                self.message = format!("Bill #{} posted ✓", receipt.invoice);
                Ok(receipt.invoice)
            }
            Ok(Outcome::Done | Outcome::GstNumber(_) | Outcome::Created(_)) => {
                Err("Unexpected outcome.".into())
            }
            Err(error)
                if error == crate::device::refused(&alm_sync::AuthorityError::StaleReview) =>
            {
                self.refresh()?;
                Err(format!("{error} The bill shows the current terms."))
            }
            Err(error) => Err(error),
        }
    }
}

#[tauri::command(async)]
pub fn bill_post(state: State<'_, AppState>, terms: Post) -> Result<String, String> {
    with(&state, "bill", |trial| {
        trial
            .bill_post_in(&terms.paid, payment_mode(&terms.mode)?)
            .map(drop)
    })
}

#[derive(serde::Deserialize)]
pub struct PayLive {
    #[serde(default)]
    pub paid: String,
}

#[tauri::command(async)]
pub fn pay_live(state: State<'_, AppState>, terms: PayLive) -> Result<String, String> {
    let trial = state.lock()?;
    trial.pay_live(&terms.paid)
}

#[tauri::command(async)]
pub fn sale_prepare(state: State<'_, AppState>, terms: Terms) -> Result<String, String> {
    with(&state, "review", |trial| trial.sale_prepare(&terms))
}

#[tauri::command(async)]
pub fn sale_confirm(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    let id = id.value();
    with(&state, "sales", |trial| {
        let invoice = trial.sale_confirm(id)?;
        trial.message = format!("Bill #{invoice} confirmed {}.", trial.authority_name());
        Ok(())
    })
}

#[tauri::command(async)]
pub fn sales_filter(
    state: State<'_, AppState>,
    terms: views::SalesFilter,
) -> Result<String, String> {
    let filter = terms.checked().map_err(refusal)?;
    with(&state, "sales", |trial| {
        trial.require(alm_core::permissions::Capability::Sales)?;
        trial.sales_filter = filter;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn sale_cancel(state: State<'_, AppState>, id: IpcDraft) -> Result<String, String> {
    let id = id.value();
    with(&state, "sales", |trial| {
        trial.send(&Intent::CancelSale { draft: id }).map(drop)
    })
}

impl crate::Trial {
    /// A posted bill that may be edited: a walk-in may not, whichever authority holds it.
    fn editable_sale(
        &self,
        role: alm_core::Role,
        id: alm_core::DraftId,
    ) -> Result<&alm_core::ProvisionalDraft, String> {
        let draft = self
            .posted
            .current_sale(role, id)
            .map_err(refusal)?
            .0
            .draft();
        if alm_core::confirmation::is_walk_in(draft.customer()) {
            return Err(alm_core::confirmation::WALK_IN_NOT_EDITABLE.into());
        }
        Ok(draft)
    }

    pub(crate) fn sale_edit_open(&mut self, id: alm_core::DraftId) -> Result<(), String> {
        let role = self.require(alm_core::permissions::Capability::EditSale)?;
        self.editable_sale(role, id)?;
        self.sale_edit = Some(id);
        Ok(())
    }

    pub(crate) fn sale_edit_save(
        &mut self,
        mut terms: std::collections::HashMap<String, String>,
    ) -> Result<(), String> {
        let role = self.require(alm_core::permissions::Capability::EditSale)?;
        let id = terms
            .remove("id")
            .and_then(|text| alm_core::DraftId::parse(&text).ok())
            .ok_or("Unknown bill.")?;
        let draft = self.editable_sale(role, id)?;
        // Ordinary lines, then each crate line (crates and rate).
        let lines = draft.lines().len() + draft.crate_rows().len();
        let edits = (0..lines)
            .map(|i| {
                let qty = terms.remove(&format!("qty_{i}")).unwrap_or_default();
                let rate = terms.remove(&format!("rate_{i}")).unwrap_or_default();
                alm_core::confirmation::LineEdit::from_text(&qty, &rate)
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| {
                "Each line needs a whole quantity above zero and a rate in rupees.".to_owned()
            })?;
        let lines = edits
            .iter()
            .map(|edit| (edit.quantity.get(), edit.price.minor_units()))
            .collect();
        let outcome = self.send(&Intent::EditSale { draft: id, lines })?;
        self.sale_edit = None;
        if let Outcome::Sale(receipt) = outcome {
            self.message = format!("Bill #{} saved ✓", receipt.invoice);
        }
        Ok(())
    }
}

#[tauri::command(async)]
pub fn sale_edit_open(state: State<'_, AppState>, id: IpcDraft) -> Result<String, String> {
    let id = id.value();
    with(&state, "sales", |trial| trial.sale_edit_open(id))
}

#[tauri::command(async)]
pub fn sale_edit_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "sales", |trial| {
        trial.sale_edit = None;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn sale_edit_save(
    state: State<'_, AppState>,
    terms: std::collections::HashMap<String, String>,
) -> Result<String, String> {
    with(&state, "sales", |trial| trial.sale_edit_save(terms))
}

#[tauri::command(async)]
pub fn sale_restore(state: State<'_, AppState>, id: IpcDraft) -> Result<String, String> {
    let id = id.value();
    with(&state, "sales", |trial| {
        trial.send(&Intent::RestoreSale { draft: id }).map(drop)
    })
}
