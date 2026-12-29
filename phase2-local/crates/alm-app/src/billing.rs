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

pub(crate) fn is_stale(error: &str) -> bool {
    error == crate::device::refused(&alm_sync::AuthorityError::StaleReview)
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
        self.follow_rename()?;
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
            date: draft.bill_date().ok_or(crate::refusals::NO_BILL_DATE)?,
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

    /// A post the authority refused as stale: this device pulls and the bill takes its
    /// customer's current name, nothing is posted, and the page is drawn again with the refusal
    /// and the payment entered, so the next press sends what the page shows.
    pub(crate) fn refused_stale(
        &mut self,
        error: &str,
        entered: views::EnteredPayment,
    ) -> Result<(), String> {
        if self.refresh().is_err() {
            self.mark_sync_problem();
        }
        self.follow_rename()?;
        self.posting.invalidate();
        self.reviewed = None;
        self.entered = Some(entered);
        self.message = format!("{error} The bill shows the current terms.");
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn sale_confirm(&mut self, serial: u64) -> Result<u64, String> {
        self.sale_confirm_in(serial)?
            .ok_or_else(|| self.message.clone())
    }

    /// Sends the reviewed sale through the outbox; `serial` must be the review on screen.
    /// `None`: refused as stale, for Owner review to be drawn again (`refused_stale`).
    pub(crate) fn sale_confirm_in(&mut self, serial: u64) -> Result<Option<u64>, String> {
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
        let draft = sale.draft.id();
        let entered = views::EnteredPayment {
            draft,
            date: Some(sale.date),
            paid: sale.paid,
            mode: sale.mode,
        };
        let outcome = match self.send(&Intent::PostSale(sale)) {
            Err(error) if is_stale(&error) => {
                self.refused_stale(&error, entered)?;
                return Ok(None);
            }
            outcome => outcome?,
        };
        self.posting.invalidate();
        self.reviewed = None;
        self.entered = None;
        match outcome {
            Outcome::Sale(receipt) => {
                // `DRAFT = null`: New Bill starts fresh behind the saved bill (L3980).
                if self
                    .current
                    .as_ref()
                    .is_some_and(|(current, _)| current.id() == draft)
                {
                    self.current = None;
                }
                self.open_saved_bill(draft);
                self.message = format!(
                    "Bill #{} confirmed {}.",
                    receipt.invoice,
                    self.authority_name()
                );
                Ok(Some(receipt.invoice))
            }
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
    /// After a bill posts, the saved bill opens with Next Bill (HTML `showInvoice(saved, true)`).
    pub(crate) fn open_saved_bill(&mut self, id: alm_core::DraftId) {
        self.open_bill_after(id, true, None);
    }

    /// The saved bill opens once the command's render finds it (`fresh`: just posted, with Next
    /// Bill); Close returns to `from`.
    pub(crate) fn open_bill_after(
        &mut self,
        id: alm_core::DraftId,
        fresh: bool,
        from: Option<&'static str>,
    ) {
        self.print_view = Some(id.to_string());
        self.invoice_fresh = fresh;
        self.invoice_from = from;
        self.invoice_pending = true;
        self.invoice_stale = None;
    }

    /// The screen after a post: the saved bill, or, when the connection was lost after the
    /// authority took the bill and this device does not hold it yet, `previous` with the posted
    /// message, so nobody enters the bill again.
    pub(crate) fn after_post(&mut self, previous: &str) -> Result<String, String> {
        if std::mem::take(&mut self.invoice_pending) {
            let role = self.role();
            let mode = self.prefs.balance_mode();
            let stale = self.invoice_stale.take();
            let held = self
                .print_view
                .as_deref()
                .and_then(|text| alm_core::DraftId::parse(text).ok())
                .is_some_and(|id| {
                    self.posted.bill_preview(role, id, mode).is_ok()
                        && stale.is_none_or(|from| self.posted.sale_revision(role, id) != Ok(from))
                });
            if held {
                return self.draw("estimate");
            }
            self.print_view = None;
            self.invoice_fresh = false;
            self.message
                .push_str(" The bill appears here when the connection is back.");
        }
        self.draw(previous)
    }

    /// DEC-034: posts the saved bill (a Manager's, when online) through the same idempotent
    /// `post_sale` path as the Owner's review: each line at the selling rate this device holds,
    /// each crate row at its copied rate. The authority re-checks prices and terms; stale
    /// terms send the bill back for review. Only this explicit action posts a draft.
    #[cfg(test)]
    pub(crate) fn bill_post(&mut self, paid: &str) -> Result<u64, String> {
        self.bill_post_in(paid, PaymentMode::Cash)?
            .ok_or_else(|| self.message.clone())
    }

    /// `None`: refused as stale, for New Bill to be drawn again (`refused_stale`).
    pub(crate) fn bill_post_in(
        &mut self,
        paid: &str,
        mode: PaymentMode,
    ) -> Result<Option<u64>, String> {
        let role = self.require(alm_core::permissions::Capability::PostSale)?;
        self.follow_rename()?;
        let (draft, saved) = self.current.clone().ok_or("No draft is open.")?;
        if !saved {
            return Err("Save the bill as a draft first.".into());
        }
        let prices: Vec<Money> = owner_billing::priced_draft(&self.posted, role, &draft)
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
        let id = draft.id();
        // Refuse without posting when the rates moved since the page showed "Posts at today's rates".
        if let Some((shown_id, shown)) = &self.shown_post_prices
            && *shown_id == id
            && *shown != prices
        {
            let entered = views::EnteredPayment {
                draft: id,
                date: None,
                paid,
                mode,
            };
            self.refused_stale(
                &crate::device::refused(&alm_sync::AuthorityError::StaleReview),
                entered,
            )?;
            return Ok(None);
        }
        let sale = SaleIntent {
            date: draft.bill_date().ok_or(crate::refusals::NO_BILL_DATE)?,
            paid,
            draft,
            prices,
            mode,
        };
        match self.send(&Intent::PostSale(sale)) {
            Ok(Outcome::Sale(receipt)) => {
                self.current = None;
                self.shown_post_prices = None;
                self.entered = None;
                self.open_saved_bill(id);
                self.message = format!("Bill #{} posted ✓", receipt.invoice);
                Ok(Some(receipt.invoice))
            }
            Ok(Outcome::Done | Outcome::GstNumber(_) | Outcome::Created(_)) => {
                Err("Unexpected outcome.".into())
            }
            Err(error) if is_stale(&error) => {
                let entered = views::EnteredPayment {
                    draft: id,
                    date: None,
                    paid,
                    mode,
                };
                self.refused_stale(&error, entered)?;
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }
}

#[tauri::command(async)]
pub fn bill_post(state: State<'_, AppState>, terms: Post) -> Result<String, String> {
    crate::with_post(&state, |trial| {
        trial.bill_post_in(&terms.paid, payment_mode(&terms.mode)?)?;
        Ok("bill")
    })
}

#[derive(serde::Deserialize)]
pub struct PayLive {
    #[serde(default)]
    pub paid: String,
}

#[tauri::command(async)]
pub fn pay_live(state: State<'_, AppState>, terms: PayLive) -> Result<String, String> {
    crate::with_html(&state, |trial| trial.pay_live(&terms.paid))
}

#[tauri::command(async)]
pub fn sale_prepare(state: State<'_, AppState>, terms: Terms) -> Result<String, String> {
    with(&state, "review", |trial| trial.sale_prepare(&terms))
}

#[tauri::command(async)]
pub fn sale_confirm(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    let id = id.value();
    crate::with_post(&state, |trial| {
        Ok(match trial.sale_confirm_in(id)? {
            Some(_) => "sales",
            None => "review",
        })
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

/// The search as it is typed, or a date as it is changed: the cards and the list alone.
#[tauri::command(async)]
pub fn sales_filter_live(
    state: State<'_, AppState>,
    terms: views::SalesFilter,
) -> Result<String, String> {
    let filter = terms.checked().map_err(refusal)?;
    crate::with_html(&state, |trial| {
        let role = trial.require(alm_core::permissions::Capability::Sales)?;
        trial.sales_filter = filter;
        let rows = trial.screen_rows(trial.held_stored());
        views::sales_list(
            rows,
            &trial.posted,
            role,
            &trial.sales_filter,
            trial.today()?,
        )
        .map_err(refusal)
    })
}

#[tauri::command(async)]
pub fn sale_cancel_open(state: State<'_, AppState>, id: IpcDraft) -> Result<String, String> {
    let id = id.value();
    with(&state, "sales", |trial| trial.sale_cancel_open(id))
}

#[tauri::command(async)]
pub fn sale_cancel(
    state: State<'_, AppState>,
    terms: std::collections::HashMap<String, String>,
) -> Result<String, String> {
    with(&state, "sales", |trial| trial.sale_cancel(&terms))
}

#[tauri::command(async)]
pub fn sale_cancel_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "sales", crate::Trial::sale_cancel_close)
}

#[tauri::command(async)]
pub fn sale_edit_open(state: State<'_, AppState>, id: IpcDraft) -> Result<String, String> {
    let id = id.value();
    with(&state, "sales", |trial| trial.sale_edit_open(id))
}

#[tauri::command(async)]
pub fn sale_edit_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "sales", |trial| {
        trial.sale_edit_close();
        Ok(())
    })
}

#[tauri::command(async)]
/// Save Changes opens the saved bill (HTML L4190-4194); the dialog's other buttons stay on Sales.
pub fn sale_edit_save(
    state: State<'_, AppState>,
    terms: std::collections::HashMap<String, String>,
) -> Result<String, String> {
    crate::with_post(&state, |trial| {
        trial.sale_edit_save(terms)?;
        Ok("sales")
    })
}

#[tauri::command(async)]
pub fn sale_edit_live(
    state: State<'_, AppState>,
    terms: std::collections::HashMap<String, String>,
) -> Result<String, String> {
    crate::with_html(&state, |trial| trial.sale_edit_live(&terms))
}

#[tauri::command(async)]
pub fn sale_edit_customer_search(state: State<'_, AppState>, q: String) -> Result<String, String> {
    let trial = state.lock()?;
    trial.require(alm_core::permissions::Capability::EditSale)?;
    Ok(trial.sale_edit_customer_search(&q))
}

#[tauri::command(async)]
pub fn sale_edit_item_search(state: State<'_, AppState>, q: String) -> Result<String, String> {
    let trial = state.lock()?;
    trial.require(alm_core::permissions::Capability::EditSale)?;
    Ok(trial.sale_edit_item_search(&q))
}

#[tauri::command(async)]
pub fn sale_restore_open(state: State<'_, AppState>, id: IpcDraft) -> Result<String, String> {
    let id = id.value();
    with(&state, "sales", |trial| trial.sale_restore_open(id))
}

#[tauri::command(async)]
pub fn sale_restore(state: State<'_, AppState>, id: IpcDraft) -> Result<String, String> {
    let id = id.value();
    with(&state, "sales", |trial| trial.sale_restore(id))
}

#[tauri::command(async)]
pub fn sale_restore_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "sales", crate::Trial::sale_restore_close)
}
