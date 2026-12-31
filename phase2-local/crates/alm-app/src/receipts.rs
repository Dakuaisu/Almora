use crate::ipc::State;
use alm_core::Role;
use alm_core::confirmation::owner_billing::{
    BillingDirectory, OwnerBillingError, ReceiptTerms, save_receipt,
};
use alm_core::confirmation::{ConfirmationError, ConfirmationFixture, ReceiptMode};
use alm_core::{DraftCustomer, Money};

use crate::views::PaymentDialog;
use crate::{AppState, Trial, refusal};

/// The screens Receive Payment opens over (HTML: the Counter, Dashboard and Customers, and a
/// customer's ledger on Customers).
const SCREENS: [&str; 3] = ["counter", "dashboard", "customers"];

#[derive(Clone, Copy, serde::Deserialize)]
pub enum Mode {
    Cash,
    Online,
}

/// A receipt for a customer by ID, as the dialog records it once the customer is chosen.
pub struct Terms {
    pub customer: String,
    pub date: String,
    pub amount: String,
    pub mode: Mode,
}

/// The dialog's fields as typed.
#[derive(Default, serde::Deserialize)]
pub struct DialogTerms {
    #[serde(default)]
    pub customer: String,
    #[serde(default)]
    pub customer_q: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub amount: String,
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub note: String,
}

const AMOUNT: &str = "Enter an amount in rupees, with up to two decimals.";

#[cfg(test)]
pub fn save(
    fixture: &mut ConfirmationFixture,
    directory: &BillingDirectory,
    role: Role,
    terms: Terms,
) -> Result<(), String> {
    save_noted(fixture, directory, role, &terms, "")
}

fn save_noted(
    fixture: &mut ConfirmationFixture,
    directory: &BillingDirectory,
    role: Role,
    terms: &Terms,
    note: &str,
) -> Result<(), String> {
    let mode = match terms.mode {
        Mode::Cash => ReceiptMode::Cash,
        Mode::Online => ReceiptMode::Online,
    };
    save_receipt(
        fixture,
        directory,
        role,
        &terms.customer,
        ReceiptTerms {
            date: &terms.date,
            amount: terms.amount.trim(),
            mode,
            note,
        },
    )
    .map_err(|error| match error {
        OwnerBillingError::Confirmation(
            ConfirmationError::InvalidAmount | ConfirmationError::Overflow,
        ) => AMOUNT.into(),
        OwnerBillingError::Date(error) => refusal(error),
        OwnerBillingError::Customer => "Pick a customer".into(),
        other => refusal(other),
    })
}

impl Trial {
    /// The customer the box names: the picked one while its own name is in it, else the one
    /// customer of exactly the typed name (L5887-5891); never the walk-in.
    fn payment_customer(&self, id: &str, typed: &str) -> Option<String> {
        match self.box_customer(id, Some(typed), false)? {
            DraftCustomer::Selected { id, .. } => Some(id.value().to_owned()),
            DraftCustomer::Typed(_) | DraftCustomer::Unassigned => None,
        }
    }

    fn payment_balance(&self, dialog: &PaymentDialog) -> Option<Money> {
        self.payment_customer(&dialog.customer, &dialog.customer_q)
            .map(|id| self.customer_balance_for_picker(&id))
    }

    /// The dialog over the screen it is open on, if any.
    pub(crate) fn payment_modal(&self, tab: &str) -> String {
        match &self.payment_dialog {
            Some(dialog) if dialog.from == tab => {
                crate::views::payment_dialog(dialog, self.payment_balance(dialog))
            }
            _ => String::new(),
        }
    }

    /// Opens Receive Payment over `from`, for `customer` when opened from a ledger (which
    /// closes first, L7356-7362).
    pub(crate) fn receipt_open(
        &mut self,
        from: &str,
        customer: Option<&str>,
    ) -> Result<(), String> {
        self.require(alm_core::permissions::Capability::RecordReceipt)?;
        let from = SCREENS
            .iter()
            .find(|screen| **screen == from)
            .ok_or("Unknown screen.")?;
        let mut dialog = PaymentDialog {
            from: (*from).to_owned(),
            mode: "Cash".into(),
            date: self.today()?.to_string(),
            ..PaymentDialog::default()
        };
        if let Some(id) = customer.filter(|id| !id.is_empty()) {
            let (id, name) = self
                .listed_customer(id)
                .ok_or_else(|| "Pick a customer".to_owned())?;
            dialog.customer = id;
            dialog.customer_q = name;
        }
        self.customers.open = None;
        self.dash_detail = None;
        self.payment_dialog = Some(dialog);
        Ok(())
    }

    /// Validates the receipt on a copy of the authority's state, then sends it as an intent.
    #[cfg(test)]
    pub(crate) fn receipt_save(&mut self, terms: Terms) -> Result<(), String> {
        self.receipt_record(&terms, "")
    }

    fn receipt_record(&mut self, terms: &Terms, note: &str) -> Result<(), String> {
        let role = self.require(alm_core::permissions::Capability::RecordReceipt)?;
        let amount =
            Money::parse_signed_rupees(terms.amount.trim()).map_err(|_| AMOUNT.to_owned())?;
        let mut scratch = self.posted.fixture.clone();
        save_noted(&mut scratch, &self.directory, role, terms, note)?;
        let intent = alm_sync::Intent::RecordReceipt {
            customer: terms.customer.clone(),
            date: terms.date.parse().map_err(refusal)?,
            amount,
            online: matches!(terms.mode, Mode::Online),
            note: note.trim().to_owned(),
        };
        self.send_saying(&intent, |_| {
            format!("Payment of {} recorded ✓", crate::views::money_r(amount))
        })?;
        Ok(())
    }

    /// Save Payment: the customer the box names, then the amount and date in the HTML's words
    /// and order; the dialog closes and the screen under it is drawn again (L5932-5955).
    pub(crate) fn receipt_dialog_save(&mut self, terms: DialogTerms) -> Result<(), String> {
        self.require(alm_core::permissions::Capability::RecordReceipt)?;
        let dialog = self.payment_dialog.as_mut().ok_or("No payment is open.")?;
        (
            dialog.customer,
            dialog.customer_q,
            dialog.amount,
            dialog.mode,
            dialog.date,
            dialog.note,
        ) = (
            terms.customer.clone(),
            terms.customer_q.clone(),
            terms.amount.clone(),
            terms.mode.clone(),
            terms.date.clone(),
            terms.note.clone(),
        );
        let customer = self
            .payment_customer(&terms.customer, &terms.customer_q)
            .ok_or("Pick a customer")?;
        // `if (!(+amt.value))`: blank, zero or not a number (L5935).
        if terms
            .amount
            .trim()
            .parse::<f64>()
            .map_or(true, |value| value == 0.0 || !value.is_finite())
        {
            return Err("Enter amount".into());
        }
        if terms.date.trim().is_empty() {
            return Err("Pick the payment date".into());
        }
        let record = Terms {
            customer,
            date: terms.date.clone(),
            amount: terms.amount.clone(),
            mode: if terms.mode == "Online" {
                Mode::Online
            } else {
                Mode::Cash
            },
        };
        self.receipt_record(&record, &terms.note)?;
        self.payment_dialog = None;
        Ok(())
    }

    fn payment_from(&self) -> String {
        self.payment_dialog
            .as_ref()
            .map_or_else(|| "counter".to_owned(), |dialog| dialog.from.clone())
    }
}

fn screen_of(tab: &str) -> &'static str {
    SCREENS
        .iter()
        .find(|screen| **screen == tab)
        .copied()
        .unwrap_or("counter")
}

#[tauri::command(async)]
pub fn receipt_open(
    state: State<'_, AppState>,
    from: Option<String>,
    id: Option<String>,
) -> Result<String, String> {
    let from = from.unwrap_or_default();
    crate::with_screen(&state, |trial| {
        trial.receipt_open(&from, id.as_deref())?;
        Ok(screen_of(&from))
    })
}

#[tauri::command(async)]
pub fn receipt_close(state: State<'_, AppState>) -> Result<String, String> {
    crate::with_screen(&state, |trial| {
        let from = trial.payment_from();
        trial.payment_dialog = None;
        Ok(screen_of(&from))
    })
}

/// The balance line for the customer the box names as it is typed.
#[tauri::command(async)]
pub fn receipt_live(state: State<'_, AppState>, terms: DialogTerms) -> Result<String, String> {
    crate::with_html(&state, |trial| {
        trial.require(alm_core::permissions::Capability::RecordReceipt)?;
        let balance = trial
            .payment_customer(&terms.customer, &terms.customer_q)
            .map(|id| trial.customer_balance_for_picker(&id));
        Ok(crate::views::payment_balance(balance))
    })
}

#[tauri::command(async)]
pub fn receipt_save(state: State<'_, AppState>, terms: DialogTerms) -> Result<String, String> {
    crate::with_screen(&state, |trial| {
        let from = trial.payment_from();
        trial.receipt_dialog_save(terms)?;
        Ok(screen_of(&from))
    })
}
