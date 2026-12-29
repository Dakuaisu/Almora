use crate::ipc::State;
use alm_core::Money;
use alm_core::confirmation::OpeningBalance;
use alm_core::confirmation::owner_billing::{CustomerContact, CustomerFormError};

use crate::views::{CustomerForm, plain_rupees};
use crate::{AppState, refusal, text, with};

#[derive(serde::Deserialize)]
pub struct Filter {
    q: String,
    #[serde(default)]
    mode: String,
}

#[cfg(test)]
pub struct Opening {
    pub customer: String,
    pub amount: String,
    pub date: String,
}

#[tauri::command(async)]
pub fn customers_filter(state: State<'_, AppState>, terms: Filter) -> Result<String, String> {
    with(&state, "customers", |trial| {
        trial.require(alm_core::permissions::Capability::Customers)?;
        let view = &mut trial.customers;
        // "Only Due" keeps what the box holds (L7136-7140).
        (view.due_only, view.query) = match terms.mode.as_str() {
            "due" => (true, terms.q),
            "all" => (false, String::new()),
            _ => (false, terms.q),
        };
        Ok(())
    })
}

/// The search as it is typed: the list alone, of everyone it finds (typing leaves "Only Due").
#[tauri::command(async)]
pub fn customers_filter_live(state: State<'_, AppState>, terms: Filter) -> Result<String, String> {
    crate::with_html(&state, |trial| {
        let role = trial.require(alm_core::permissions::Capability::Customers)?;
        (trial.customers.due_only, trial.customers.query) = (false, terms.q);
        let rows = trial.screen_rows(trial.held_stored());
        crate::views::customers_list(rows, role, &trial.customers).map_err(refusal)
    })
}

/// The ledger, over the Dashboard when opened from its own names, else over Customers.
#[tauri::command(async)]
pub fn customer_open(
    state: State<'_, AppState>,
    id: String,
    from: Option<String>,
) -> Result<String, String> {
    crate::with_screen(&state, |trial| {
        trial.customer_open(id, from.as_deref() == Some("dashboard"))
    })
}

#[tauri::command(async)]
pub fn customer_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "customers", |trial| {
        trial.customers.open = None;
        trial.customers.form = None;
        trial.customers.delete = None;
        Ok(())
    })
}

/// The Add / Edit Customer form (`editCustomer`): `new`, or a customer's ID.
#[tauri::command(async)]
pub fn customer_edit(state: State<'_, AppState>, id: String) -> Result<String, String> {
    with(&state, "customers", |trial| trial.customer_edit(&id))
}

#[derive(Default, serde::Deserialize)]
pub struct Contact {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub mobile: String,
    #[serde(default)]
    pub addr1: String,
    #[serde(default)]
    pub addr2: String,
    /// The Owner's form only.
    #[serde(default)]
    pub gstin: String,
    #[serde(default)]
    pub opening: String,
    /// `delete` for the form's Delete; Save otherwise.
    #[serde(default)]
    pub intent: String,
}

#[tauri::command(async)]
pub fn customer_save(state: State<'_, AppState>, terms: Contact) -> Result<String, String> {
    with(&state, "customers", |trial| trial.customer_save(terms))
}

/// Delete's question, "Yes, continue".
#[tauri::command(async)]
pub fn customer_delete(state: State<'_, AppState>, id: String) -> Result<String, String> {
    with(&state, "customers", |trial| trial.customer_delete(&id))
}

/// Delete's question, Cancel: the form comes back as it was typed.
#[tauri::command(async)]
pub fn customer_delete_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "customers", |trial| {
        trial.customers.delete = None;
        Ok(())
    })
}

const OPENING: &str = "Enter an amount with up to two decimal places (negative for an advance).";
/// The HTML has one device, so no words for a customer changed on another since the form opened.
const RENAMED: &str = "This customer was renamed since the form was opened — open it again.";
const GONE: &str = "This customer is no longer on file — open the form again.";

fn form_refusal(error: CustomerFormError) -> String {
    match error {
        CustomerFormError::Stale => RENAMED.into(),
        CustomerFormError::UnknownCustomer => GONE.into(),
        other => other.warning().unwrap_or_else(|| refusal(other)),
    }
}

impl crate::Trial {
    /// Opens the ledger and names the screen it is over.
    pub(crate) fn customer_open(
        &mut self,
        id: String,
        dashboard: bool,
    ) -> Result<&'static str, String> {
        self.require_owner()?;
        self.directory
            .customer(&self.posted, &id)
            .map_err(refusal)?;
        if dashboard {
            self.dash_detail = Some(crate::views::DashDetail::Ledger(id));
            return Ok("dashboard");
        }
        self.customers.open = Some(id);
        self.dash_detail = None;
        Ok("customers")
    }

    pub(crate) fn customer_edit(&mut self, id: &str) -> Result<(), String> {
        self.require(alm_core::permissions::Capability::SaveCustomer)?;
        let form = if id == "new" {
            CustomerForm {
                opening: "0".into(),
                ..CustomerForm::default()
            }
        } else {
            let c = self.directory.customer(&self.posted, id).map_err(refusal)?;
            let opening = self.customer_opening(id);
            CustomerForm {
                id: Some(c.id),
                opening: plain_rupees(opening),
                opened_name: c.name.clone(),
                opened_gstin: c.gstin.clone(),
                opened_opening: opening,
                name: c.name,
                mobile: c.mobile,
                addr1: c.addr1,
                addr2: c.addr2,
                gstin: c.gstin,
            }
        };
        self.customers.form = Some(form);
        self.customers.delete = None;
        Ok(())
    }

    /// The customer's saved opening balance as the Owner's ledger reads it (zero without one).
    fn customer_opening(&self, id: &str) -> Money {
        if self.role() != alm_core::Role::Owner {
            return Money::from_minor_units(0);
        }
        self.posted
            .customer_ledger_with_opening(
                alm_core::Role::Owner,
                &alm_core::DraftCustomerId::new(id.to_owned()),
            )
            .ok()
            .and_then(|ledger| {
                ledger
                    .entries
                    .into_iter()
                    .find(|entry| entry.kind == alm_core::confirmation::OpeningLedgerKind::Opening)
            })
            .map_or(Money::from_minor_units(0), |entry| {
                Money::from_minor_units(entry.debit.minor_units() - entry.credit.minor_units())
            })
    }

    /// The one request the form saves (DEC-042): a new name (with the one the form opened with),
    /// GSTIN and opening balance go only when changed in it, and only from the Owner's form.
    fn customer_request(&self, form: &Contact) -> Result<CustomerContact, String> {
        let id = Some(form.id.clone()).filter(|id| !id.is_empty());
        let mut contact = CustomerContact {
            id: id.clone(),
            name: form.name.clone(),
            mobile: form.mobile.clone(),
            addr1: form.addr1.clone(),
            addr2: form.addr2.clone(),
            ..CustomerContact::default()
        };
        if self.role() != alm_core::Role::Owner {
            return Ok(contact);
        }
        let opened = self.customers.form.as_ref();
        let (name, gstin, opening) = opened.map_or_else(
            || (String::new(), String::new(), Money::from_minor_units(0)),
            |f| {
                (
                    f.opened_name.clone(),
                    f.opened_gstin.clone(),
                    f.opened_opening,
                )
            },
        );
        if id.is_some() && form.name.trim() != name {
            contact.was = Some(name);
        }
        if form.gstin.trim() != gstin {
            contact.gstin = Some(form.gstin.trim().to_owned());
        }
        let typed = OpeningBalance::parse_amount(&form.opening)
            .map_err(|_| OPENING.to_owned())?
            .unwrap_or(Money::from_minor_units(0));
        if typed != opening {
            contact.opening = Some(typed);
        }
        Ok(contact)
    }

    /// Checks the form on a copy of the directory as the authority will, then sends it
    /// (DEC-034: the Owner and a Manager). Delete asks first, refused while a balance remains.
    pub(crate) fn customer_save(&mut self, form: Contact) -> Result<(), String> {
        let role = self.require(alm_core::permissions::Capability::SaveCustomer)?;
        if let Some(open) = self.customers.form.as_mut() {
            open.name.clone_from(&form.name);
            open.mobile.clone_from(&form.mobile);
            open.addr1.clone_from(&form.addr1);
            open.addr2.clone_from(&form.addr2);
            open.gstin.clone_from(&form.gstin);
            open.opening.clone_from(&form.opening);
        }
        if form.intent == "delete" {
            let role = self.require(alm_core::permissions::Capability::DeleteCustomer)?;
            self.delete_check(role, &form.id)?;
            self.customers.delete = Some(form.id);
            return Ok(());
        }
        let contact = self.customer_request(&form)?;
        let intent = alm_sync::Intent::SaveCustomer(contact.clone());
        // The customer that has the name may be the one the first press saved.
        if !self.unanswered(&intent)? {
            self.save_check(role, &contact)?;
        }
        if let Err(error) = self.send_saying(&intent, |_| "Customer saved ✓".into()) {
            if !self.refused_last(&intent)? {
                return Err(error);
            }
            if self.refresh().is_err() {
                self.mark_sync_problem();
            }
            return Err(self.save_check(role, &contact).err().unwrap_or(error));
        }
        self.customers.form = None;
        Ok(())
    }

    /// Deletes the customer the question asked about: its bills stay (DEC-042).
    pub(crate) fn customer_delete(&mut self, id: &str) -> Result<(), String> {
        let role = self.require(alm_core::permissions::Capability::DeleteCustomer)?;
        if self.customers.delete.as_deref() != Some(id) {
            return Err("Unknown customer.".into());
        }
        let intent = alm_sync::Intent::DeleteCustomer { id: id.to_owned() };
        if let Err(error) = self.send(&intent) {
            if !self.refused_last(&intent)? {
                return Err(error);
            }
            if self.refresh().is_err() {
                self.mark_sync_problem();
            }
            return Err(self.delete_check(role, id).err().unwrap_or(error));
        }
        self.customers.delete = None;
        self.customers.form = None;
        self.customers.open = None;
        Ok(())
    }

    /// The authority refused `intent` when it was last sent, for a change this device had not
    /// pulled: once pulled, the form says what. A lost answer may have saved it (its outcome is
    /// unknown), and a pull would then read the customer as a name already taken.
    pub(crate) fn refused_last(&self, intent: &alm_sync::Intent) -> Result<bool, String> {
        if self.signed_out() || self.revoked {
            return Ok(false);
        }
        let canonical = intent.canonical();
        let entries = self.outbox.entries().map_err(text)?;
        Ok(entries
            .iter()
            .rev()
            .find(|entry| entry.intent == canonical)
            .is_some_and(|entry| {
                entry.status == alm_store::OutboxStatus::Rejected
                    && !crate::device::is_not_run(entry.outcome.as_deref())
            }))
    }

    /// The form's save checked on a copy of what this device holds, as the authority checks it.
    fn save_check(&self, role: alm_core::Role, contact: &CustomerContact) -> Result<(), String> {
        let (mut directory, mut scratch) = (self.directory.clone(), self.posted.fixture.clone());
        directory
            .save_customer(&mut scratch, role, contact)
            .map(drop)
            .map_err(form_refusal)
    }

    fn delete_check(&self, role: alm_core::Role, id: &str) -> Result<(), String> {
        let (mut directory, mut scratch) = (self.directory.clone(), self.posted.fixture.clone());
        directory
            .delete_customer(&mut scratch, role, id)
            .map_err(form_refusal)
    }
}

/// The opening as `save_opening` alone sets it, still accepted for requests queued before the
/// Customers form carried it (the ledger's own form is gone, DEC-042).
#[cfg(test)]
pub fn save_opening(trial: &mut crate::Trial, terms: Opening) -> Result<(), String> {
    trial.require_owner()?;
    let customer = trial
        .directory
        .customer(&trial.posted, &terms.customer)
        .map_err(refusal)?;
    let amount = OpeningBalance::parse_amount(&terms.amount).map_err(|_| OPENING.to_owned())?;
    let date = if terms.date.is_empty() {
        None
    } else {
        Some(terms.date.parse().map_err(refusal)?)
    };
    let (id, name) = (customer.id.to_owned(), customer.name.to_owned());
    trial.send(&alm_sync::Intent::SaveOpening {
        customer: id.clone(),
        amount,
        date,
    })?;
    trial.customers.open = Some(id);
    trial.message = format!("Opening balance saved for {name}.");
    Ok(())
}
