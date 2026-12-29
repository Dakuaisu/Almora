//! Clipboard text and autocomplete options; each command returns a string, not a screen.
use crate::ipc::State;
use alm_core::BillDate;
use alm_core::confirmation::ConfirmationError;

use crate::views::{self, SearchOption};
use crate::{AppState, Trial, refusal};

fn lock<'a>(state: &'a State<'_, AppState>) -> Result<std::sync::MutexGuard<'a, Trial>, String> {
    state.lock()
}

impl Trial {
    pub(crate) fn reorder_copy_text(&self) -> Result<String, String> {
        let role = self.require(alm_core::permissions::Capability::Reorder)?;
        let mut text = None;
        self.posted
            .copy_reorder_list(role, self.today()?, &mut |copied| text = Some(copied))
            .map_err(refusal)?;
        text.ok_or_else(|| "Nothing to copy.".into())
    }

    pub(crate) fn godown_copy_text(&self) -> Result<String, String> {
        let role = self.require(alm_core::permissions::Capability::Godown)?;
        self.posted
            .manual_godown_copy_text(role, self.today()?)
            .map_err(refusal)?
            .ok_or_else(|| "Godown list is empty".into())
    }

    pub(crate) fn rate_copy_text(&mut self) -> Result<String, String> {
        let role = self.require(alm_core::permissions::Capability::RateList)?;
        let today: BillDate = self.today()?;
        let profile = self.shop.business_profile(role).map_err(refusal)?.clone();
        let [name, ..] = profile.header();
        self.posted
            .rate_list_text(role, &mut self.rates, name, today)
            .map_err(refusal)?
            .map(|(text, _)| text)
            .ok_or_else(|| "Tick at least one item.".into())
    }

    /// The products whose item, or with `brands` also brand, holds `q`: ID, item and brand.
    fn catalog_item_rows(
        &self,
        role: alm_core::Role,
        q: &str,
        brands: bool,
    ) -> Result<Vec<(u64, String, String)>, String> {
        Ok(match role {
            alm_core::Role::Owner if !brands => self
                .posted
                .item_suggestions(role, q)
                .map_err(refusal)?
                .into_iter()
                .map(|row| (row.product.value(), row.item, row.brand))
                .collect(),
            alm_core::Role::Owner => self
                .posted
                .product_suggestions(role, q)
                .map_err(refusal)?
                .into_iter()
                .map(|row| (row.product.value(), row.item, row.brand))
                .collect(),
            alm_core::Role::Manager => {
                let needle = q.trim().to_lowercase();
                self.posted
                    .lists
                    .products
                    .iter()
                    .filter(|p| {
                        p.item.to_lowercase().contains(&needle)
                            || (brands && p.brand.to_lowercase().contains(&needle))
                    })
                    .take(40)
                    .map(|p| (p.id, p.item.clone(), p.brand.clone()))
                    .collect()
            }
        })
    }

    /// The item autocomplete for GST lines (`field` is the line's item box) and the Godown.
    pub(crate) fn item_options(
        &self,
        q: &str,
        field: &str,
        submit: Option<&str>,
    ) -> Result<String, String> {
        // GST lines are the Owner's; the Godown's item box is a Manager's too (DEC-034), from
        // its products' names only.
        let role = self.require(if submit.is_some() {
            alm_core::permissions::Capability::GstSales
        } else {
            alm_core::permissions::Capability::Godown
        })?;
        // The Godown's box looks in item names alone (L10965).
        let rows = self.catalog_item_rows(role, q, submit.is_some())?;
        let fills: Vec<_> = rows
            .iter()
            .map(|(_, item, _)| [(field, item.as_str())])
            .collect();
        let options: Vec<_> = rows
            .iter()
            .zip(&fills)
            .map(|((_, item, brand), fill)| SearchOption {
                fill,
                label: item,
                sub: brand,
                submit,
            })
            .collect();
        Ok(views::search_options(&options))
    }

    /// The component item autocomplete in the crate builder (`field` is `product_q_{row}`).
    pub(crate) fn crate_item_options(
        &self,
        q: &str,
        field: &str,
        submit: Option<&str>,
    ) -> Result<String, String> {
        let Some(index) = field
            .strip_prefix("product_q_")
            .and_then(|suffix| suffix.parse::<usize>().ok())
        else {
            return Err("Unknown field.".into());
        };
        let role = self.require(alm_core::permissions::Capability::Crates)?;
        let rows = self.catalog_item_rows(role, q, true)?;
        let id_field = format!("product_{index}");
        let ids: Vec<String> = rows.iter().map(|(id, _, _)| id.to_string()).collect();
        let fills: Vec<_> = rows
            .iter()
            .zip(&ids)
            .map(|((_, item, _), id)| [(id_field.as_str(), id.as_str()), (field, item.as_str())])
            .collect();
        // `sub: "MRP ₹" + fmtN(p.mrp)` (DEC-039: the product's stored MRP, `₹0` when unset).
        let subs: Vec<String> = rows
            .iter()
            .map(|(id, ..)| {
                let mrp = self
                    .posted
                    .product_label(alm_core::ProductId::new(*id))
                    .and_then(|label| label.mrp)
                    .unwrap_or(alm_core::Money::from_minor_units(0));
                format!("MRP ₹{}", crate::gst_print::fmt_rupees(mrp))
            })
            .collect();
        let options: Vec<_> = rows
            .iter()
            .zip(&fills)
            .zip(&subs)
            .map(|(((_, item, _), fill), sub)| SearchOption {
                fill,
                label: item,
                sub,
                submit,
            })
            .collect();
        Ok(views::search_options(&options))
    }
}

#[tauri::command(async)]
pub fn reorder_copy_text(state: State<'_, AppState>) -> Result<String, String> {
    lock(&state)?.reorder_copy_text()
}

#[tauri::command(async)]
pub fn godown_copy_text(state: State<'_, AppState>) -> Result<String, String> {
    lock(&state)?.godown_copy_text()
}

#[tauri::command(async)]
pub fn rate_copy_text(state: State<'_, AppState>) -> Result<String, String> {
    lock(&state)?.rate_copy_text()
}

#[tauri::command(async)]
pub fn rate_whatsapp_url(state: State<'_, AppState>) -> Result<String, String> {
    let mut trial = lock(&state)?;
    let role = trial.require(alm_core::permissions::Capability::RateList)?;
    let today = trial.today()?;
    let trial = &mut *trial;
    let profile = trial.shop.business_profile(role).map_err(refusal)?.clone();
    let [name, ..] = profile.header();
    trial
        .posted
        .rate_list_text(role, &mut trial.rates, name, today)
        .map_err(refusal)?
        .map(|(_, uri)| uri)
        .ok_or_else(|| "Tick at least one item first".into())
}

#[tauri::command(async)]
pub fn receipt_customer_search(state: State<'_, AppState>, q: String) -> Result<String, String> {
    let trial = lock(&state)?;
    let role = trial.require(alm_core::permissions::Capability::RecordReceipt)?;
    // Precomputed balances from the held projection avoid scanning every customer's ledger.
    let rows = trial.screen_rows(trial.held_stored()).customers.as_slice();
    let balances = (!rows.is_empty()).then_some(rows);
    views::receipt_customer_options(&trial.posted, &trial.directory, role, balances, &q)
        .map_err(|error: ConfirmationError| refusal(error))
}

#[tauri::command(async)]
pub fn gst_item_search(
    state: State<'_, AppState>,
    q: String,
    field: String,
) -> Result<String, String> {
    let Some(index) = field
        .strip_prefix("item_")
        .filter(|i| i.parse::<usize>().is_ok())
    else {
        return Err("Unknown field.".into());
    };
    // A pick fills its own line only (`fillGstItem` for that line).
    lock(&state)?.item_options(&q, &field, Some(&format!("fill:{index}")))
}

#[tauri::command(async)]
pub fn godown_item_search(state: State<'_, AppState>, q: String) -> Result<String, String> {
    lock(&state)?.item_options(&q, "item", None)
}
