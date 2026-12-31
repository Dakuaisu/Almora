use std::collections::HashMap;

use crate::ipc::State;
use alm_core::confirmation::cases_from_text;
use alm_core::{ProductId, Quantity};

use crate::{AppState, Trial, ipc::IpcId, refusal, with};

#[derive(serde::Deserialize)]
pub struct Line {
    pub product: String,
    pub qty: String,
}

fn product(text: &str) -> Result<ProductId, String> {
    text.parse()
        .map(ProductId::new)
        .map_err(|_| "Unknown product.".into())
}

impl Trial {
    /// Cases of `product` as typed, refused when they would split a piece (DEC-044); `None` when
    /// blank.
    fn order_cases(&self, product: ProductId, text: &str) -> Result<Option<Quantity>, String> {
        if text.trim().is_empty() {
            return Ok(None);
        }
        let cases = cases_from_text(text)
            .and_then(|cases| self.posted.check_cases(product, cases).map(|()| cases));
        cases
            .map(Some)
            .map_err(|error| crate::refusals::purchase(&self.posted, error))
    }

    fn planner(
        &mut self,
    ) -> Result<&mut alm_core::confirmation::order_planner::OrderPlanner, String> {
        let role = self.require_owner()?;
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
        let typed = self.order.typed.get(&id.value());
        let qty = self.order_cases(id, typed.map_or("", String::as_str))?;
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

    /// A cart line's Set: blank is 0.
    pub(crate) fn order_set(&mut self, line: &Line) -> Result<(), String> {
        self.require_owner()?;
        let id = product(&line.product)?;
        let cases = self.order_cases(id, &line.qty)?.unwrap_or_default();
        self.planner()?.set_quantity(id, cases);
        Ok(())
    }

    /// "📋 Copy Plan": the cart, or what is low while it is empty (`copyOrderPlan`, L10821).
    pub(crate) fn order_copy_text(&mut self) -> Result<String, String> {
        let role = self.require_owner()?;
        let today = self.today()?;
        let plan = self.planner()?.clone();
        let mut text = None;
        self.posted
            .copy_order_plan(
                role,
                &plan,
                today,
                Some(&mut |copied: &str| {
                    text = Some(copied.to_owned());
                    Ok(())
                }),
            )
            .map_err(refusal)?;
        text.ok_or_else(|| "Nothing to copy.".into())
    }

    /// "→ Create Purchase": the PO form over Purchases, with the cart's lines (L10546).
    pub(crate) fn order_checkout(&mut self) -> Result<(), String> {
        let today = self.today()?;
        let role = self.require_owner()?;
        let cart = self.planner()?.checkout(role, today).map_err(refusal)?;
        self.po_from_cart(&cart);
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
    with(&state, "order", |trial| trial.order_set(&terms))
}

#[tauri::command(async)]
pub fn order_remove(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    with(&state, "order", |trial| {
        trial.planner()?.remove_item(ProductId::new(id.value()));
        Ok(())
    })
}

#[tauri::command(async)]
pub fn order_clear(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "order", |trial| {
        trial.planner()?.clear_cart();
        Ok(())
    })
}

#[tauri::command(async)]
pub fn order_copy_text(state: State<'_, AppState>) -> Result<String, String> {
    state.lock()?.order_copy_text()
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
    crate::with_html(&state, |trial| {
        trial.order_keep_typed(&terms)?;
        Ok(r#"<span id="order-typed" hidden></span>"#.to_owned())
    })
}

/// The search as it is typed: only the list is drawn again (`renderGroups`).
#[tauri::command(async)]
pub fn order_search_live(state: State<'_, AppState>, terms: Search) -> Result<String, String> {
    crate::with_html(&state, |trial| {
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
    })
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
                        let typed = typed.map_or("", String::as_str);
                        Ok((row.product, self.order_cases(row.product, typed)?))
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
    with(&state, "purchases", Trial::order_checkout)
}
