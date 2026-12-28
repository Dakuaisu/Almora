use std::collections::HashMap;

use crate::ipc::State;
use alm_core::confirmation::crate_component_from_text;
use alm_core::{Money, ProductId};

use crate::views::CrateForm;
use crate::{AppState, Trial, ipc::IpcId, refusal, with};

fn blank_row() -> (String, String, String) {
    (String::new(), "1".into(), "Case".into())
}

impl Trial {
    fn crate_product_matches(&self, role: alm_core::Role, id: &str, typed: &str) -> bool {
        let Ok(pid) = id.trim().parse::<u64>().map(ProductId::new) else {
            return false;
        };
        match role {
            alm_core::Role::Owner => self
                .posted
                .product_list(role, "", None)
                .ok()
                .and_then(|list| {
                    list.rows
                        .into_iter()
                        .find(|row| row.product == pid)
                        .map(|row| row.item)
                })
                .is_some_and(|item| item == typed),
            alm_core::Role::Manager => self
                .posted
                .lists
                .products
                .iter()
                .find(|p| p.id == pid.value())
                .is_some_and(|p| p.item == typed),
        }
    }

    pub(crate) fn crate_submit(
        &mut self,
        mut terms: HashMap<String, String>,
    ) -> Result<(), String> {
        let role = self.require(alm_core::permissions::Capability::SaveCrate)?;
        let mut form = self.crate_form.take().ok_or("No crate is open.")?;
        form.name = terms.remove("name").unwrap_or_default();
        form.price = terms.remove("price").unwrap_or_default();
        let mut unknown_typed = false;
        for (i, row) in form.rows.iter_mut().enumerate() {
            let id = terms.remove(&format!("product_{i}")).unwrap_or_default();
            let typed = terms.remove(&format!("product_q_{i}"));
            row.0 = match typed.as_deref().map(str::trim) {
                Some("") => String::new(),
                Some(text) if !self.crate_product_matches(role, &id, text) => {
                    unknown_typed = true;
                    String::new()
                }
                Some(_) | None => id,
            };
            row.1 = terms.remove(&format!("qty_{i}")).unwrap_or_default();
            row.2 = terms.remove(&format!("unit_{i}")).unwrap_or_default();
        }
        if terms.remove("intent").as_deref() != Some("save") {
            form.rows.push(blank_row());
            self.crate_form = Some(form);
            return Ok(());
        }
        let saved = if unknown_typed {
            Err("Unknown item.".into())
        } else {
            self.save_crate(role, &form)
        };
        if saved.is_err() {
            self.crate_form = Some(form);
        }
        saved
    }

    fn save_crate(&mut self, role: alm_core::Role, form: &CrateForm) -> Result<(), String> {
        let components = form
            .rows
            .iter()
            .filter(|(product, _, _)| !product.is_empty())
            .map(|(product, qty, unit)| {
                let id = product
                    .parse()
                    .map(ProductId::new)
                    .map_err(|_| "Unknown item.".to_owned())?;
                crate_component_from_text(id, qty, unit)
                    .map_err(|_| "Each item needs a whole quantity above zero.".to_owned())
            })
            .collect::<Result<Vec<_>, _>>()?;
        let price = Money::parse_rupees(&form.price)
            .map_err(|_| "Enter the crate price in rupees.".to_owned())?;
        if let Some(value) = form.id {
            self.posted
                .crate_template_id(role, value)
                .map_err(refusal)?;
        }
        let intent = alm_sync::Intent::SaveCrate(alm_sync::CrateTerms {
            id: form.id,
            name: form.name.trim().to_owned(),
            price,
            components: components
                .iter()
                .map(|c| {
                    (
                        c.product.value(),
                        c.quantity.get(),
                        c.unit == alm_core::SaleUnit::Piece,
                    )
                })
                .collect(),
        });
        self.send_saying(&intent, |_| "Crate template saved ✓".into())?;
        Ok(())
    }
}

#[tauri::command(async)]
pub fn crate_new(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "crates", |trial| {
        trial.require(alm_core::permissions::Capability::Crates)?;
        trial.crate_form = Some(CrateForm {
            rows: vec![blank_row()],
            ..CrateForm::default()
        });
        Ok(())
    })
}

#[tauri::command(async)]
pub fn crate_edit(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    with(&state, "crates", |trial| {
        let role = trial.require(alm_core::permissions::Capability::Crates)?;
        let id = trial
            .posted
            .crate_template_id(role, id.value())
            .map_err(refusal)?;
        let template = trial.posted.crate_template(role, id).map_err(refusal)?;
        trial.crate_form = Some(CrateForm {
            id: Some(id.value()),
            name: template.name.clone(),
            price: template.price.to_rupee_text(),
            rows: template
                .components
                .iter()
                .map(|c| {
                    let unit = match c.unit {
                        alm_core::SaleUnit::Case => "Case",
                        alm_core::SaleUnit::Piece => "Piece",
                    };
                    (
                        c.product.to_string(),
                        c.quantity.to_string(),
                        unit.to_owned(),
                    )
                })
                .collect(),
        });
        Ok(())
    })
}

#[tauri::command(async)]
pub fn crate_submit(
    state: State<'_, AppState>,
    terms: HashMap<String, String>,
) -> Result<String, String> {
    with(&state, "crates", |trial| trial.crate_submit(terms))
}

#[tauri::command(async)]
pub fn crate_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "crates", |trial| {
        trial.crate_form = None;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn crate_delete(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    with(&state, "crates", |trial| {
        let role = trial.require(alm_core::permissions::Capability::DeleteCrate)?;
        let id = id.value();
        let intent = alm_sync::Intent::DeleteCrate { id };
        if !trial.unanswered(&intent)? {
            trial.posted.crate_template_id(role, id).map_err(refusal)?;
        }
        trial.send(&intent).map(drop)
    })
}
