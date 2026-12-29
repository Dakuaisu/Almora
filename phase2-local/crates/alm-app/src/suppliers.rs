use crate::ipc::State;
use alm_core::confirmation::{SavedPurchaseSupplier, SupplierContact, SupplierContactError};

use crate::{AppState, Trial, refusal, with};

/// The Add / Edit Supplier form: `id` is `new` or the supplier's index.
#[derive(serde::Deserialize)]
pub struct SupplierForm {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    mobile: String,
    #[serde(default)]
    note: String,
    /// `delete` for the form's Delete; Save otherwise.
    #[serde(default)]
    intent: String,
}

fn contact_message(error: SupplierContactError) -> String {
    match error {
        SupplierContactError::NameRequired => "Enter name".into(),
        SupplierContactError::NameTaken => "Enter a new supplier name.".into(),
        SupplierContactError::SupplierNotFound => "Unknown supplier".into(),
        SupplierContactError::AccessDenied => alm_core::permissions::OWNER_ONLY.into(),
    }
}

impl Trial {
    pub(crate) fn listed_supplier(&self, id: &str) -> Result<SavedPurchaseSupplier, String> {
        let role = self.require_owner()?;
        let index: usize = id.parse().map_err(|_| "Unknown supplier")?;
        self.posted
            .purchase_suppliers(role)
            .map_err(refusal)?
            .get(index)
            .filter(|s| !s.deleted)
            .cloned()
            .ok_or_else(|| "Unknown supplier".into())
    }

    /// Opens Add Supplier (`new`) or Edit Supplier.
    pub(crate) fn supplier_edit(&mut self, id: &str) -> Result<(), String> {
        self.require_owner()?;
        let form = if id == "new" {
            SupplierContact::default()
        } else {
            let s = self.listed_supplier(id)?;
            SupplierContact {
                id: Some(s.id),
                name: s.name,
                mobile: s.mobile,
                note: s.note,
            }
        };
        self.suppliers.delete = None;
        self.suppliers.form = Some(form);
        Ok(())
    }

    /// Checks the form on a copy as the authority will, then sends Add or Edit.
    pub(crate) fn supplier_save(&mut self, form: SupplierForm) -> Result<(), String> {
        let role = self.require_owner()?;
        let id = if form.id == "new" || form.id.is_empty() {
            None
        } else {
            Some(self.listed_supplier(&form.id)?.id)
        };
        if form.intent == "delete" {
            // What was typed comes back when the question is answered with Cancel.
            self.supplier_delete_open(&form.id)?;
            self.suppliers.form = Some(SupplierContact {
                id,
                name: form.name,
                mobile: form.mobile,
                note: form.note,
            });
            return Ok(());
        }
        let contact = SupplierContact {
            id,
            name: form.name.trim().to_owned(),
            mobile: form.mobile.trim().to_owned(),
            note: form.note.trim().to_owned(),
        };
        let SupplierContact {
            name, mobile, note, ..
        } = contact.clone();
        let intent = match id {
            None => alm_sync::Intent::AddSupplier { name, mobile, note },
            Some(id) => alm_sync::Intent::EditSupplier {
                id: u64::try_from(id.index()).map_err(refusal)?,
                name,
                mobile,
                note,
            },
        };
        // The supplier that has the name may be the one the first press saved.
        if !self.unanswered(&intent)? {
            let mut scratch = self.posted.fixture.clone();
            scratch
                .save_supplier_contact(role, &contact)
                .map_err(contact_message)?;
        }
        self.send_saying(&intent, |_| "Supplier saved ✓".into())?;
        self.suppliers.form = None;
        Ok(())
    }

    /// Delete's question, over the Edit Supplier form.
    pub(crate) fn supplier_delete_open(&mut self, id: &str) -> Result<(), String> {
        self.require(alm_core::permissions::Capability::DeleteSupplier)?;
        self.suppliers.delete = Some(self.listed_supplier(id)?.id);
        Ok(())
    }

    pub(crate) fn supplier_delete(&mut self, id: &str) -> Result<(), String> {
        self.require_owner()?;
        let intent = alm_sync::Intent::DeleteSupplier {
            id: id.parse().map_err(|_| "Unknown supplier")?,
        };
        if !self.unanswered(&intent)? {
            self.listed_supplier(id)?;
        }
        self.send(&intent)?;
        self.suppliers = crate::views::SuppliersState::default();
        Ok(())
    }

    /// The list's WA button: `"https://wa.me/91" + cleanPhone(s.mobile)` (HTML L10404).
    pub(crate) fn supplier_whatsapp_url(&self, id: &str) -> Result<String, String> {
        let supplier = self.listed_supplier(id)?;
        Ok(format!(
            "https://wa.me/91{}",
            alm_core::confirmation::whatsapp::clean_phone(&supplier.mobile)
        ))
    }
}

#[tauri::command(async)]
pub fn supplier_edit(state: State<'_, AppState>, id: String) -> Result<String, String> {
    with(&state, "suppliers", |trial| trial.supplier_edit(&id))
}

#[tauri::command(async)]
pub fn supplier_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "suppliers", |trial| {
        trial.suppliers = crate::views::SuppliersState::default();
        Ok(())
    })
}

#[tauri::command(async)]
pub fn supplier_save(state: State<'_, AppState>, terms: SupplierForm) -> Result<String, String> {
    with(&state, "suppliers", |trial| trial.supplier_save(terms))
}

#[tauri::command(async)]
pub fn supplier_delete_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "suppliers", |trial| {
        trial.suppliers.delete = None;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn supplier_delete(state: State<'_, AppState>, id: String) -> Result<String, String> {
    with(&state, "suppliers", |trial| trial.supplier_delete(&id))
}

#[tauri::command(async)]
pub fn supplier_whatsapp_url(state: State<'_, AppState>, id: String) -> Result<String, String> {
    state.lock()?.supplier_whatsapp_url(&id)
}
