use crate::ipc::State;
use alm_core::ProductId;
use alm_core::confirmation::{PriceField, ProductText};

use crate::{AppState, Trial, ipc::IpcId, refusal, with};

#[derive(serde::Deserialize)]
pub struct Filter {
    q: String,
    brand: String,
}

#[derive(serde::Deserialize)]
pub struct Form {
    pub item: String,
    pub brand: String,
    pub buy: String,
    #[serde(default)]
    pub margin: String,
    pub sell: String,
    pub reorder: String,
    #[serde(default)]
    pub pack: String,
    /// Pack Size, Unit and MRP (DEC-039, the HTML's `ps`, `uom`, `mrp`).
    #[serde(default)]
    pub pack_size: String,
    #[serde(default)]
    pub uom: String,
    #[serde(default)]
    pub mrp: String,
    /// The price box the user typed in, sent by live forms (`_changed`).
    #[serde(default, rename = "_changed")]
    pub changed: String,
}

impl Trial {
    pub(crate) fn product_save(&mut self, form: &Form) -> Result<(), String> {
        let role = self.require_owner()?;
        let mut entry = self.products.form.clone().ok_or("No product is open.")?;
        let text = ProductText {
            item: &form.item,
            brand: &form.brand,
            buy: &form.buy,
            sell: &form.sell,
            reorder_level: &form.reorder,
        };
        let failed = |error: alm_core::confirmation::ProductEntryError| {
            error.warning_text().unwrap_or_else(|| refusal(error))
        };
        entry.apply_text(&text).map_err(failed)?;
        entry.apply_packet_quantity(&form.pack).map_err(failed)?;
        entry.label = Some(alm_core::confirmation::ProductLabel {
            pack_size: form.pack_size.trim().to_owned(),
            uom: form.uom.trim().to_owned(),
            mrp: None,
        });
        entry.apply_mrp(&form.mrp).map_err(failed)?;
        let (id, new) = entry.target();
        let reviewed = if new {
            None
        } else {
            let pricing = self
                .posted
                .open_product_entry(role, id)
                .map_err(failed)?
                .pricing();
            Some((pricing.buy(), pricing.sell()))
        };
        let pricing = entry.pricing();
        self.send(&alm_sync::Intent::SaveProduct(alm_sync::ProductTerms {
            id: id.value(),
            new,
            item: entry.item.clone(),
            brand: entry.brand.clone(),
            buy: pricing.buy(),
            sell: pricing.sell(),
            reorder: entry.reorder_level,
            reviewed,
            pack: entry.packet_quantity,
            label: entry.label.clone(),
        }))?;
        self.products.form = None;
        self.products.pack = None;
        self.products.mrp = None;
        self.message = format!("{} saved ✓", entry.item);
        Ok(())
    }
}

impl Trial {
    /// Live "buy keeps margin" preview: core recalculates; only the form card is returned.
    pub(crate) fn product_preview(&mut self, form: &Form) -> Result<String, String> {
        self.require_owner()?;
        let entry = self.products.form.as_mut().ok_or("No product is open.")?;
        // The re-rendered card must keep what was typed in the other boxes.
        entry.item.clone_from(&form.item);
        entry.brand.clone_from(&form.brand);
        if let Ok(level) = form.reorder.trim().parse() {
            entry.reorder_level = Some(level);
        } else if form.reorder.trim().is_empty() {
            entry.reorder_level = None;
        }
        let label = entry.label.get_or_insert_with(Default::default);
        label.pack_size.clone_from(&form.pack_size);
        label.uom.clone_from(&form.uom);
        let pack = self.products.pack.insert(form.pack.clone());
        let mrp = self.products.mrp.insert(form.mrp.clone());
        let changed = match form.changed.as_str() {
            "buy" => PriceField::Buy,
            "margin" => PriceField::Margin,
            "sell" => PriceField::Sell,
            _ => return Ok(crate::views::product_form(entry, Some(pack), Some(mrp))),
        };
        entry
            .preview_prices(&form.buy, &form.margin, &form.sell, changed)
            .map_err(|_| "Enter prices in rupees (up to two decimals).".to_owned())?;
        Ok(crate::views::product_form(entry, Some(pack), Some(mrp)))
    }
}

#[tauri::command(async)]
pub fn product_preview(state: State<'_, AppState>, terms: Form) -> Result<String, String> {
    let mut trial = state.lock()?;
    trial.product_preview(&terms)
}

#[tauri::command(async)]
pub fn products_filter(state: State<'_, AppState>, terms: Filter) -> Result<String, String> {
    with(&state, "products", |trial| {
        trial.require_owner()?;
        trial.products.query = terms.q;
        trial.products.brand = (!terms.brand.is_empty()).then_some(terms.brand);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn product_new(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "products", |trial| {
        let role = trial.require_owner()?;
        let id = trial.posted.next_product_id(role).map_err(refusal)?;
        let mut entry = trial
            .posted
            .begin_product_entry(role, id)
            .map_err(refusal)?;
        // The HTML's new product starts with the Unit "ml".
        entry.label = Some(alm_core::confirmation::ProductLabel {
            uom: "ml".into(),
            ..Default::default()
        });
        trial.products.form = Some(entry);
        trial.products.pack = None;
        trial.products.mrp = None;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn product_edit(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    let id = ProductId::new(id.value());
    with(&state, "products", |trial| {
        let role = trial.require_owner()?;
        trial.products.form = Some(trial.posted.open_product_entry(role, id).map_err(refusal)?);
        trial.products.pack = None;
        trial.products.mrp = None;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn product_save(state: State<'_, AppState>, terms: Form) -> Result<String, String> {
    with(&state, "products", |trial| trial.product_save(&terms))
}

#[tauri::command(async)]
pub fn product_delete(state: State<'_, AppState>, q: String) -> Result<String, String> {
    let mut trial = state.lock()?;
    let html = trial.product_delete(&q)?;
    match html {
        Some(html) => Ok(html),
        None => trial.render("products"),
    }
}

impl Trial {
    /// "ask" shows the confirmation; "confirm" deletes through the authority.
    pub(crate) fn product_delete(&mut self, step: &str) -> Result<Option<String>, String> {
        self.require_owner()?;
        let entry = self.products.form.as_ref().ok_or("No product is open.")?;
        let (id, new) = entry.target();
        if new {
            return Err("This product is not saved yet.".into());
        }
        if step != "confirm" {
            let html = self.render("products")?;
            return Ok(Some(html.replacen(
                "data-delete-ask hidden",
                "data-delete-ask",
                1,
            )));
        }
        let item = entry.item.clone();
        self.send(&alm_sync::Intent::DeleteProduct { id: id.value() })?;
        self.products.form = None;
        self.products.pack = None;
        self.message = format!("{item} deleted ✓");
        Ok(None)
    }
}

#[tauri::command(async)]
pub fn product_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "products", |trial| {
        trial.products.form = None;
        trial.products.pack = None;
        Ok(())
    })
}
