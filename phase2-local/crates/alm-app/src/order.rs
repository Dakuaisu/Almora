use std::collections::HashMap;

use crate::ipc::State;
use alm_core::ProductId;
use alm_core::confirmation::PurchaseSupplier;

use crate::{AppState, Trial, ipc::IpcId, refusal, with};

#[derive(serde::Deserialize)]
pub struct Line {
    pub product: String,
    pub qty: String,
}

#[derive(serde::Deserialize)]
pub struct Po {
    pub supplier: String,
    pub date: String,
    pub note: String,
    pub paste: String,
    pub intent: String,
}

fn product(text: &str) -> Result<ProductId, String> {
    text.parse()
        .map(ProductId::new)
        .map_err(|_| "Unknown product.".into())
}

fn quantity(text: &str) -> Result<Option<i64>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse()
        .map(Some)
        .map_err(|_| "Quantity must be a whole number.".into())
}

impl Trial {
    fn planner(
        &mut self,
    ) -> Result<&mut alm_core::confirmation::order_planner::OrderPlanner, String> {
        let role = self.require_owner()?;
        self.refresh()?;
        self.require_owner()?;
        if self.order.planner.is_none() {
            self.order.planner = Some(self.posted.open_order_planner(role).map_err(refusal)?);
        }
        self.order
            .planner
            .as_mut()
            .ok_or_else(|| "Planner unavailable.".into())
    }

    /// ＋ Add or ➕ Add all (`name="add"`): the plan form sends every row's Order Qty as typed
    /// (`qty_<product>`), kept for the list drawn again; blank or 0 is the suggestion
    /// (`+ORDERQ[item] || suggestQty`).
    pub(crate) fn order_add(&mut self, terms: &HashMap<String, String>) -> Result<(), String> {
        self.order_keep_typed(terms)?;
        let add = terms.get("add").map_or("", String::as_str);
        if let Some(group) = add.strip_prefix("group:") {
            return self.order_add_all(group);
        }
        let id = product(add)?;
        let qty = quantity(self.order.typed.get(&id.value()).map_or("", String::as_str))?;
        if !self.planner()?.add_item(id, qty) {
            return Err("Item is already in the cart.".into());
        }
        Ok(())
    }

    fn order_keep_typed(&mut self, terms: &HashMap<String, String>) -> Result<(), String> {
        self.require_owner()?;
        let mut typed = std::collections::BTreeMap::new();
        for (name, text) in terms {
            if let Some(id) = name.strip_prefix("qty_") {
                typed.insert(product(id)?.value(), text.trim().to_owned());
            }
        }
        self.order.typed.extend(typed);
        Ok(())
    }

    /// One row's ＋ Add as the plan form sends it.
    #[cfg(test)]
    pub(crate) fn order_add_line(&mut self, line: &Line) -> Result<(), String> {
        self.order_add(&HashMap::from([
            ("add".to_owned(), line.product.clone()),
            (format!("qty_{}", line.product), line.qty.clone()),
        ]))
    }

    pub(crate) fn order_checkout(&mut self) -> Result<(), String> {
        let today = self.today()?;
        let role = self.require_owner()?;
        let draft = self.planner()?.checkout(role, today).map_err(refusal)?;
        self.order.draft = Some(draft);
        self.order.warnings.clear();
        Ok(())
    }

    pub(crate) fn order_po(&mut self, po: &Po) -> Result<(), String> {
        let role = self.require_owner()?;
        let mut draft = self
            .order
            .draft
            .clone()
            .ok_or("No purchase order is open.")?;
        let name = po.supplier.trim();
        if draft.supplier.as_ref().is_none_or(|s| s.name != name) {
            draft.supplier = (!name.is_empty()).then(|| PurchaseSupplier {
                id: None,
                name: name.to_owned(),
            });
        }
        draft.date = po.date.parse().ok();
        draft.note.clone_from(&po.note);
        if po.intent == "paste" {
            let warnings = self
                .posted
                .parse_purchase_paste(role, &mut draft, &po.paste)
                .map_err(|error| error.to_string())?;
            self.order.warnings = [
                warnings.unmatched_warning_text(),
                warnings.mixed_party_warning_text(),
            ]
            .into_iter()
            .flatten()
            .collect();
            self.order.draft = Some(draft);
            return Ok(());
        }
        self.send(&alm_sync::Intent::SavePurchaseOrder(
            alm_sync::PurchaseOrderTerms {
                supplier: draft
                    .supplier
                    .as_ref()
                    .map(|s| -> Result<_, String> {
                        Ok((
                            s.id.map(|id| u64::try_from(id.index()))
                                .transpose()
                                .map_err(refusal)?,
                            s.name.clone(),
                        ))
                    })
                    .transpose()?,
                date: draft.date,
                note: draft.note.clone(),
                lines: draft
                    .items
                    .iter()
                    .map(|line| alm_sync::PurchaseLineTerms {
                        item: line.item.clone(),
                        product: line.product_id.map(ProductId::value),
                        ordered: line.ordered.get(),
                        rate: line.rate,
                    })
                    .collect(),
            },
        ))?;
        if let Some(planner) = self.order.planner.as_mut() {
            planner.remove_saved_draft(&draft);
        }
        self.order.draft = None;
        self.order.warnings.clear();
        self.message = "Purchase order saved ✓ (no stock until received)".into();
        Ok(())
    }
}

#[tauri::command(async)]
pub fn order_add(
    state: State<'_, AppState>,
    terms: HashMap<String, String>,
) -> Result<String, String> {
    with(&state, "order", |trial| trial.order_add(&terms))
}

#[tauri::command(async)]
pub fn order_qty(state: State<'_, AppState>, terms: Line) -> Result<String, String> {
    with(&state, "order", |trial| {
        let (id, qty) = (product(&terms.product)?, quantity(&terms.qty)?.unwrap_or(0));
        trial.planner()?.set_quantity(id, qty);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn order_remove(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    with(&state, "order", |trial| {
        trial.planner()?.remove_item(ProductId::new(id.value()));
        Ok(())
    })
}

#[tauri::command(async)]
pub fn order_low(state: State<'_, AppState>, q: Option<String>) -> Result<String, String> {
    with(&state, "order", |trial| {
        trial.require_owner()?;
        // "Low / Out only" and "All products" (an older page toggles).
        trial.order.low_only = match q.as_deref() {
            Some("on") => true,
            Some("off") => false,
            _ => !trial.order.low_only,
        };
        Ok(())
    })
}

/// "🏷 By Brand" / "🏭 By Supplier" (`orderMode`).
#[tauri::command(async)]
pub fn order_mode(state: State<'_, AppState>, q: String) -> Result<String, String> {
    with(&state, "order", |trial| {
        trial.require_owner()?;
        trial.order.by_supplier = q == "supplier";
        Ok(())
    })
}

#[derive(serde::Deserialize)]
pub struct Search {
    #[serde(default)]
    q: String,
}

/// "Search item / brand…" (`orderQ2`).
#[tauri::command(async)]
pub fn order_search(state: State<'_, AppState>, terms: Search) -> Result<String, String> {
    with(&state, "order", |trial| {
        trial.require_owner()?;
        trial.order.query = terms.q;
        Ok(())
    })
}

/// Each row's Order Qty as it is typed (`ORDERQ[item] = +e.target.value`): kept, and nothing is
/// drawn again.
#[tauri::command(async)]
pub fn order_typed(
    state: State<'_, AppState>,
    terms: HashMap<String, String>,
) -> Result<String, String> {
    state.lock()?.order_keep_typed(&terms)?;
    Ok(r#"<span id="order-typed" hidden></span>"#.to_owned())
}

/// The search as it is typed: only the list is drawn again (`renderGroups`).
#[tauri::command(async)]
pub fn order_search_live(state: State<'_, AppState>, terms: Search) -> Result<String, String> {
    let mut trial = state.lock()?;
    trial.require_owner()?;
    trial.order.query = terms.q;
    trial.planner()?;
    let planner = trial
        .order
        .planner
        .clone()
        .ok_or("No order plan is open.")?;
    Ok(crate::views::order_groups_html(
        &trial.posted,
        &planner,
        &trial.order,
    ))
}

impl Trial {
    /// A group's "➕ Add all": every row shown in it that is not in the cart, at the quantity
    /// typed in it or else its suggestion.
    pub(crate) fn order_add_all(&mut self, group: &str) -> Result<(), String> {
        let role = self.require_owner()?;
        self.planner()?;
        let planner = self.order.planner.clone().ok_or("No order plan is open.")?;
        let members: Vec<_> = crate::views::order_groups(&self.posted, &planner, &self.order)
            .into_iter()
            .find(|(name, _)| name == group)
            .map(|(_, rows)| {
                rows.into_iter()
                    .map(|(row, _)| {
                        let typed = self.order.typed.get(&row.product.value());
                        Ok((row.product, quantity(typed.map_or("", String::as_str))?))
                    })
                    .collect::<Result<_, String>>()
            })
            .transpose()?
            .unwrap_or_default();
        self.planner()?.add_all(role, &members).map_err(refusal)?;
        self.message = format!("{group} added to cart");
        Ok(())
    }
}

#[tauri::command(async)]
pub fn order_checkout(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "order", Trial::order_checkout)
}

#[tauri::command(async)]
pub fn order_po(state: State<'_, AppState>, terms: Po) -> Result<String, String> {
    with(&state, "order", |trial| trial.order_po(&terms))
}

#[tauri::command(async)]
pub fn order_discard(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "order", |trial| {
        trial.order.draft = None;
        trial.order.warnings.clear();
        Ok(())
    })
}
