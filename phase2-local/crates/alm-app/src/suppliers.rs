use std::collections::HashMap;

use crate::ipc::State;
use alm_core::ProductId;
use alm_core::confirmation::{
    PurchaseSupplierId, SavedPurchaseSupplier, SupplierContact, SupplierContactError, parse_quote,
};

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
    fn listed_supplier(&self, id: &str) -> Result<SavedPurchaseSupplier, String> {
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
        let contact = SupplierContact {
            id,
            name: form.name.trim().to_owned(),
            mobile: form.mobile.trim().to_owned(),
            note: form.note.trim().to_owned(),
        };
        let mut scratch = self.posted.fixture.clone();
        scratch
            .save_supplier_contact(role, &contact)
            .map_err(contact_message)?;
        let intent = match id {
            None => alm_sync::Intent::AddSupplier {
                name: contact.name,
                mobile: contact.mobile,
                note: contact.note,
            },
            Some(id) => alm_sync::Intent::EditSupplier {
                id: u64::try_from(id.index()).map_err(refusal)?,
                name: contact.name,
                mobile: contact.mobile,
                note: contact.note,
            },
        };
        self.send(&intent)?;
        self.suppliers.form = None;
        self.message = "Supplier saved ✓".into();
        Ok(())
    }

    /// Delete's question, from the Edit Supplier form.
    pub(crate) fn supplier_delete_open(&mut self, id: &str) -> Result<(), String> {
        let supplier = self.listed_supplier(id)?;
        self.suppliers.form = None;
        self.suppliers.delete = Some(supplier.id);
        Ok(())
    }

    pub(crate) fn supplier_delete(&mut self, id: &str) -> Result<(), String> {
        let supplier = self.listed_supplier(id)?;
        let id: PurchaseSupplierId = supplier.id;
        self.send(&alm_sync::Intent::DeleteSupplier {
            id: u64::try_from(id.index()).map_err(refusal)?,
        })?;
        self.suppliers.delete = None;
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

    /// Saves every supplier column of one product row; inputs are named `s<supplier index>`.
    pub(crate) fn supplier_quotes(
        &mut self,
        mut terms: HashMap<String, String>,
    ) -> Result<(), String> {
        let role = self.require_owner()?;
        let product = terms
            .remove("product")
            .and_then(|id| id.parse().ok())
            .map(ProductId::new)
            .ok_or("Unknown product.")?;
        let suppliers = self
            .posted
            .purchase_suppliers(role)
            .map_err(refusal)?
            .to_vec();
        let mut rates = Vec::new();
        for supplier in suppliers {
            let key = format!("s{}", supplier.id.index());
            let was = terms.remove(&format!("was_{key}"));
            let Some(text) = terms.remove(&key) else {
                continue;
            };
            // Only send boxes that changed relative to how the row was drawn, so a quote updated
            // on another device beside this box is not overwritten.
            if was.as_deref().is_some_and(|w| w.trim() == text.trim()) {
                continue;
            }
            let rate = parse_quote(&text).map_err(|_| {
                format!(
                    "{}: enter exact rupees, or leave blank to clear.",
                    supplier.name
                )
            })?;
            rates.push((u64::try_from(supplier.id.index()).map_err(refusal)?, rate));
        }
        if !rates.is_empty() {
            self.send(&alm_sync::Intent::SetSupplierPrices {
                product: product.value(),
                rates,
            })?;
        }
        self.message = "Supplier prices saved ✓".into();
        Ok(())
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
pub fn supplier_delete_open(state: State<'_, AppState>, id: String) -> Result<String, String> {
    with(&state, "suppliers", |trial| trial.supplier_delete_open(&id))
}

#[tauri::command(async)]
pub fn supplier_delete(state: State<'_, AppState>, id: String) -> Result<String, String> {
    with(&state, "suppliers", |trial| trial.supplier_delete(&id))
}

#[tauri::command(async)]
pub fn supplier_whatsapp_url(state: State<'_, AppState>, id: String) -> Result<String, String> {
    state.lock()?.supplier_whatsapp_url(&id)
}

#[tauri::command(async)]
pub fn supplier_quotes(
    state: State<'_, AppState>,
    terms: HashMap<String, String>,
) -> Result<String, String> {
    with(&state, "suppliers", |trial| trial.supplier_quotes(terms))
}
