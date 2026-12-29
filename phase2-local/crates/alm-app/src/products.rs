use crate::ipc::State;
use alm_core::ProductId;
use alm_core::confirmation::{PriceField, ProductText};

use crate::{AppState, Trial, ipc::IpcId, refusal, with};

#[derive(serde::Deserialize)]
pub struct Filter {
    q: String,
    #[serde(default)]
    brand: String,
}

#[derive(Default, serde::Deserialize)]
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
    /// GST % and Cess % (blank = auto), HSN / SAC (blank = auto), Avg Cost and Opening Stock
    /// Cost (the HTML's `gstr`, `cessr`, `hsnr`, `avgc`, `openc`).
    /// Absent from a form that does not show them: the save leaves them as they are.
    #[serde(default)]
    pub gst: Option<String>,
    #[serde(default)]
    pub cess: Option<String>,
    #[serde(default)]
    pub hsn: Option<String>,
    #[serde(default)]
    pub avg: Option<String>,
    #[serde(default)]
    pub opening: Option<String>,
    /// The price box the user typed in, sent by live forms (`_changed`).
    #[serde(default, rename = "_changed")]
    pub changed: String,
}

const PERCENT: &str = "GST % and Cess % must be percentages (0 or more), or blank.";
const COSTS: &str = "Costs must be amounts in rupees (0 or more), or blank.";

fn price_fields(changed: &str) -> Vec<PriceField> {
    changed
        .split_whitespace()
        .filter_map(|field| match field {
            "buy" => Some(PriceField::Buy),
            "margin" => Some(PriceField::Margin),
            "sell" => Some(PriceField::Sell),
            _ => None,
        })
        .collect()
}

fn cost(text: &str) -> Result<Option<alm_core::Money>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    alm_core::Money::parse_rupees(text)
        .map(Some)
        .map_err(|_| COSTS.to_owned())
}

impl Trial {
    /// The form's GST %, Cess %, HSN, Avg Cost and Opening Stock Cost as stored.
    pub(crate) fn product_extra(
        &self,
        entry: &alm_core::confirmation::ProductEntry,
    ) -> Result<crate::views::ProductExtra, String> {
        use alm_core::confirmation::percent_text;
        let role = self.require_owner()?;
        let (id, new) = entry.target();
        let (avg, opening) = if new {
            (entry.pricing().buy(), None)
        } else {
            self.posted.product_costs(role, id).map_err(refusal)?
        };
        Ok(crate::views::ProductExtra {
            gst: entry.tax.gst_rate.map_or_else(String::new, percent_text),
            cess: entry.tax.cess.map_or_else(String::new, percent_text),
            hsn: entry.tax.hsn.clone().unwrap_or_default(),
            avg: avg.to_rupee_text(),
            opening: opening.map_or_else(String::new, |m| m.to_rupee_text()),
        })
    }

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
        if form.changed.trim().is_empty() {
            entry.apply_text(&text).map_err(failed)?;
        } else {
            // Save pressed straight after typing applies the changed price fields in order on
            // the entry's own prices, instead of stale text in the other boxes.
            entry
                .apply_text(&ProductText {
                    item: &form.item,
                    brand: &form.brand,
                    buy: "",
                    sell: "",
                    reorder_level: &form.reorder,
                })
                .map_err(failed)?;
            let fields = price_fields(&form.changed);
            if !fields.is_empty() {
                entry
                    .preview_prices(&form.buy, &form.margin, &form.sell, &fields)
                    .map_err(failed)?;
            }
        }
        entry.apply_packet_quantity(&form.pack).map_err(failed)?;
        entry.label = Some(alm_core::confirmation::ProductLabel {
            pack_size: form.pack_size.trim().to_owned(),
            uom: form.uom.trim().to_owned(),
            mrp: None,
        });
        entry.apply_mrp(&form.mrp).map_err(failed)?;
        let percent = |text: Option<&String>| {
            alm_core::confirmation::parse_percent(text.map_or("", String::as_str))
                .ok_or_else(|| PERCENT.to_owned())
        };
        // `gstr.value.trim() === "" ? null : …`, `hsnr.value.trim() || null` (OPEN-012: HSN is
        // free text, as in the HTML).
        let tax = if form.gst.is_some() || form.cess.is_some() || form.hsn.is_some() {
            entry.tax = alm_core::confirmation::ProductTaxOverrides {
                gst_rate: percent(form.gst.as_ref())?,
                cess: percent(form.cess.as_ref())?,
                hsn: form
                    .hsn
                    .as_deref()
                    .map(str::trim)
                    .filter(|hsn| !hsn.is_empty())
                    .map(str::to_owned),
            };
            Some(entry.tax.clone())
        } else {
            None
        };
        let (mut id, new) = entry.target();
        if new {
            // Take the new product ID on the first Save press and reuse it if retried.
            id = match self.products.pending_new_id {
                Some(pending) => pending,
                None => {
                    let chosen = self.posted.next_product_id(role).map_err(refusal)?;
                    self.products.pending_new_id = Some(chosen);
                    chosen
                }
            };
        }
        let costs = if !new {
            match &self.products.opened_costs {
                Some((old_avg, old_open)) => {
                    let avg_changed = form.avg.as_deref().unwrap_or("").trim() != old_avg.trim();
                    let open_changed =
                        form.opening.as_deref().unwrap_or("").trim() != old_open.trim();
                    if !avg_changed && !open_changed {
                        None
                    } else {
                        // Keep the book's current average when only Opening Stock Cost was edited,
                        // and leave Opening Stock Cost out when only Avg Cost was edited.
                        let average = if avg_changed {
                            cost(form.avg.as_deref().unwrap_or(""))?
                        } else {
                            Some(self.posted.product_costs(role, id).map_err(refusal)?.0)
                        };
                        let opening = if open_changed {
                            cost(form.opening.as_deref().unwrap_or(""))?
                        } else {
                            None
                        };
                        Some(alm_core::confirmation::ProductCosts { average, opening })
                    }
                }
                None if form.avg.is_some() || form.opening.is_some() => {
                    Some(alm_core::confirmation::ProductCosts {
                        average: cost(form.avg.as_deref().unwrap_or(""))?,
                        opening: cost(form.opening.as_deref().unwrap_or(""))?,
                    })
                }
                None => None,
            }
        } else if form.avg.is_some() || form.opening.is_some() {
            Some(alm_core::confirmation::ProductCosts {
                average: cost(form.avg.as_deref().unwrap_or(""))?,
                opening: cost(form.opening.as_deref().unwrap_or(""))?,
            })
        } else {
            None
        };
        let reviewed = if new {
            None
        } else {
            self.products.opened_reviewed.or_else(|| {
                self.posted
                    .open_product_entry(role, id)
                    .ok()
                    .map(|e| (e.pricing().buy(), e.pricing().sell()))
            })
        };
        let pricing = entry.pricing();
        let make_intent = |id: ProductId, reviewed| {
            alm_sync::Intent::SaveProduct(alm_sync::ProductTerms {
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
                tax: tax.clone(),
                costs,
            })
        };
        let intent = make_intent(id, reviewed);
        let said = |_: &alm_sync::Outcome| format!("{} saved ✓", entry.item);
        if let Err(error) = self.send_saying(&intent, said) {
            if !new
                && error == crate::device::refused(&alm_sync::AuthorityError::StaleReview)
                && self.refused_last(&intent)?
            {
                if self.refresh().is_err() {
                    self.mark_sync_problem();
                }
                // The prices held now may be the ones asked for, saved by the first press.
                let held = self
                    .posted
                    .open_product_entry(role, id)
                    .ok()
                    .map(|held| (held.pricing().buy(), held.pricing().sell()));
                if held != Some((pricing.buy(), pricing.sell())) {
                    return Err("This product changed on another device — open it again.".into());
                }
                self.send_saying(&make_intent(id, held), said)?;
            } else if new
                && error
                    == crate::refusal(alm_core::confirmation::ProductEntryError::ProductIdInUse)
                && self.refused_last(&intent)?
            {
                if self.refresh().is_err() {
                    self.mark_sync_problem();
                    return Err(error);
                }
                let next_id = self.posted.next_product_id(role).map_err(refusal)?;
                if next_id != id {
                    self.products.pending_new_id = Some(next_id);
                    self.send_saying(&make_intent(next_id, reviewed), said)?;
                } else {
                    return Err(error);
                }
            } else {
                return Err(error);
            }
        }
        self.products.form = None;
        self.products.pack = None;
        self.products.mrp = None;
        self.products.opened_reviewed = None;
        self.products.opened_costs = None;
        self.products.pending_new_id = None;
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
        let extra = crate::views::ProductExtra {
            gst: form.gst.clone().unwrap_or_default(),
            cess: form.cess.clone().unwrap_or_default(),
            hsn: form.hsn.clone().unwrap_or_default(),
            avg: form.avg.clone().unwrap_or_default(),
            opening: form.opening.clone().unwrap_or_default(),
        };
        self.products.extra.clone_from(&extra);
        let fields = price_fields(&form.changed);
        if !fields.is_empty() {
            entry
                .preview_prices(&form.buy, &form.margin, &form.sell, &fields)
                .map_err(|_| "Enter prices in rupees (up to two decimals).".to_owned())?;
        }
        Ok(crate::views::product_form(
            entry,
            Some(pack),
            Some(mrp),
            &extra,
        ))
    }
}

#[tauri::command(async)]
pub fn product_preview(state: State<'_, AppState>, terms: Form) -> Result<String, String> {
    crate::with_html(&state, |trial| trial.product_preview(&terms))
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

/// The search as it is typed: the list alone, of the brand picked.
#[tauri::command(async)]
pub fn products_filter_live(state: State<'_, AppState>, terms: Filter) -> Result<String, String> {
    crate::with_html(&state, |trial| {
        let role = trial.require_owner()?;
        trial.products.query = terms.q;
        crate::views::products_list(&trial.posted, role, &trial.products).map_err(refusal)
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
        trial.products.extra = trial.product_extra(&entry)?;
        trial.products.form = Some(entry);
        trial.products.pack = None;
        trial.products.mrp = None;
        trial.products.opened_reviewed = None;
        trial.products.opened_costs = None;
        trial.products.pending_new_id = None;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn product_edit(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    let id = ProductId::new(id.value());
    with(&state, "products", |trial| {
        let role = trial.require_owner()?;
        let entry = trial.posted.open_product_entry(role, id).map_err(refusal)?;
        let extra = trial.product_extra(&entry)?;
        trial.products.opened_reviewed = Some((entry.pricing().buy(), entry.pricing().sell()));
        trial.products.opened_costs = Some((extra.avg.clone(), extra.opening.clone()));
        trial.products.extra = extra;
        trial.products.form = Some(entry);
        trial.products.pack = None;
        trial.products.mrp = None;
        trial.products.pending_new_id = None;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn product_save(state: State<'_, AppState>, terms: Form) -> Result<String, String> {
    with(&state, "products", |trial| trial.product_save(&terms))
}

#[tauri::command(async)]
pub fn product_delete(state: State<'_, AppState>, q: String) -> Result<String, String> {
    crate::with_html(&state, |trial| {
        let had_session = !trial.signed_out() && !trial.revoked;
        match trial.product_delete(&q) {
            Ok(Some(html)) => Ok(html),
            Ok(None) => trial.draw("products"),
            Err(error) if had_session && (trial.signed_out() || trial.revoked) => {
                if trial.message.is_empty() {
                    trial.message = error;
                }
                trial.draw("products")
            }
            Err(error) => Err(error),
        }
    })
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
            let html = self.draw("products")?;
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
        self.products.opened_reviewed = None;
        self.products.opened_costs = None;
        self.message = format!("{item} deleted ✓");
        Ok(None)
    }
}

#[tauri::command(async)]
pub fn product_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "products", |trial| {
        trial.products.form = None;
        trial.products.pack = None;
        trial.products.opened_reviewed = None;
        trial.products.opened_costs = None;
        trial.products.pending_new_id = None;
        Ok(())
    })
}
