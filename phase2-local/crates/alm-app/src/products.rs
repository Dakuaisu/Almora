use std::collections::HashMap;

use crate::ipc::State;
use alm_core::confirmation::{PriceField, ProductCosts, ProductText};
use alm_core::{Money, ProductId};

use crate::views::{ProductAsk, plain_rupees};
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
    /// Supplier Buy Prices, as [`Trial::typed_rates`] reads them.
    #[serde(flatten)]
    pub rates: HashMap<String, String>,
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
    /// The form's GST %, Cess %, HSN, Avg Cost and Opening Stock Cost as stored. An Opening Stock
    /// Cost equal to the average (else the buy price) is the automatic one, and its box is blank.
    pub(crate) fn product_extra(
        &self,
        entry: &alm_core::confirmation::ProductEntry,
    ) -> Result<crate::views::ProductExtra, String> {
        use alm_core::confirmation::percent_text;
        let role = self.require_owner()?;
        let (id, new) = entry.target();
        let buy = entry.pricing().buy();
        let (avg, opening) = if new {
            (buy, None)
        } else {
            self.posted.product_costs(role, id).map_err(refusal)?
        };
        let automatic = if avg.is_zero() { buy } else { avg };
        Ok(crate::views::ProductExtra {
            gst: entry.tax.gst_rate.map_or_else(String::new, percent_text),
            cess: entry.tax.cess.map_or_else(String::new, percent_text),
            hsn: entry.tax.hsn.clone().unwrap_or_default(),
            avg: plain_rupees(avg),
            opening: opening
                .filter(|opening| *opening != automatic)
                .map_or_else(String::new, plain_rupees),
        })
    }

    /// Avg Cost and Opening Stock Cost to save: `None` when neither box differs from how it was
    /// opened. A blank or 0 Opening Stock Cost is automatic, so it follows a new Avg Cost too.
    fn typed_costs(
        &self,
        form: &Form,
        (id, new): (ProductId, bool),
    ) -> Result<Option<ProductCosts>, String> {
        if form.avg.is_none() && form.opening.is_none() {
            return Ok(None);
        }
        let role = self.require_owner()?;
        let text = |typed: &Option<String>| typed.as_deref().unwrap_or("").trim().to_owned();
        let (avg, opening) = (text(&form.avg), text(&form.opening));
        let opened = self.products.opened_costs.as_ref().filter(|_| !new);
        let avg_changed = opened.is_none_or(|(old, _)| old.trim() != avg);
        let opening_changed = opened.is_none_or(|(_, old)| old.trim() != opening);
        if !avg_changed && !opening_changed {
            return Ok(None);
        }
        // The book's average now, when only Opening Stock Cost was typed.
        let average = if avg_changed {
            cost(&avg)?
        } else {
            Some(self.posted.product_costs(role, id).map_err(refusal)?.0)
        };
        let opening = cost(&opening)?.filter(|cost| !cost.is_zero());
        Ok(Some(ProductCosts {
            average,
            opening: (opening_changed || opening.is_none())
                .then(|| opening.unwrap_or(Money::from_minor_units(0))),
        }))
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
        let rates = self.typed_rates(role, &form.rates, |supplier| {
            let id = crate::views::product_rate_box(supplier.id);
            (id, supplier.name.clone())
        })?;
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
        let costs = self.typed_costs(form, (id, new))?;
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
        let said = |_: &alm_sync::Outcome| "Product saved ✓".to_owned();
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
                    id = next_id;
                } else {
                    return Err(error);
                }
            } else {
                return Err(error);
            }
        }
        if !rates.is_empty()
            && let Err(error) = self.send_rates(id, &rates)
        {
            // The form stays for its rates, as the saved product's: Save again adds no second one.
            let told = format!("The product is saved, its supplier prices are not: {error}");
            self.product_open(id)
                .map_err(|unknown| format!("{told} {unknown}"))?;
            return Err(told);
        }
        self.products.close();
        Ok(())
    }

    /// Live "buy keeps margin" preview: core recalculates; only the form is returned.
    pub(crate) fn product_preview(&mut self, form: &Form) -> Result<String, String> {
        let role = self.require_owner()?;
        let entry = self.products.form.as_mut().ok_or("No product is open.")?;
        // The form drawn again must keep what was typed in the other boxes.
        entry.item.clone_from(&form.item);
        entry.brand.clone_from(&form.brand);
        let label = entry.label.get_or_insert_with(Default::default);
        label.pack_size.clone_from(&form.pack_size);
        label.uom.clone_from(&form.uom);
        self.products.reorder = Some(form.reorder.clone());
        self.products.pack = Some(form.pack.clone());
        self.products.mrp = Some(form.mrp.clone());
        self.products.rates.clone_from(&form.rates);
        self.products.typed = true;
        self.products.extra = crate::views::ProductExtra {
            gst: form.gst.clone().unwrap_or_default(),
            cess: form.cess.clone().unwrap_or_default(),
            hsn: form.hsn.clone().unwrap_or_default(),
            avg: form.avg.clone().unwrap_or_default(),
            opening: form.opening.clone().unwrap_or_default(),
        };
        let fields = price_fields(&form.changed);
        if !fields.is_empty() {
            entry
                .preview_prices(&form.buy, &form.margin, &form.sell, &fields)
                .map_err(|_| "Enter prices in rupees (up to two decimals).".to_owned())?;
        }
        Ok(crate::views::product_form(
            &self.posted,
            role,
            &self.products,
        ))
    }

    /// Opens "Edit Product".
    fn product_open(&mut self, id: ProductId) -> Result<(), String> {
        let role = self.require_owner()?;
        let entry = self.posted.open_product_entry(role, id).map_err(refusal)?;
        let extra = self.product_extra(&entry)?;
        self.products.close();
        self.products.opened_reviewed = Some((entry.pricing().buy(), entry.pricing().sell()));
        self.products.opened_costs = Some((extra.avg.clone(), extra.opening.clone()));
        self.products.extra = extra;
        self.products.form = Some(entry);
        Ok(())
    }

    /// Delete's question, over the form.
    fn product_delete_open(&mut self) -> Result<(), String> {
        self.require_owner()?;
        let entry = self.products.form.as_ref().ok_or("No product is open.")?;
        if entry.target().1 {
            return Err("This product is not saved yet.".into());
        }
        self.products.ask = Some(ProductAsk::Delete);
        Ok(())
    }

    pub(crate) fn product_delete(&mut self) -> Result<(), String> {
        self.require_owner()?;
        let entry = self.products.form.as_ref().ok_or("No product is open.")?;
        let (id, new) = entry.target();
        if new {
            return Err("This product is not saved yet.".into());
        }
        self.send(&alm_sync::Intent::DeleteProduct { id: id.value() })?;
        self.products.close();
        Ok(())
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
        // The HTML's new product starts with the Unit "ml" and the shop's reorder level.
        entry.reorder_level = Some(trial.posted.product_reorder_default());
        entry.label = Some(alm_core::confirmation::ProductLabel {
            uom: "ml".into(),
            ..Default::default()
        });
        let extra = trial.product_extra(&entry)?;
        trial.products.close();
        trial.products.extra = extra;
        trial.products.form = Some(entry);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn product_edit(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    let id = ProductId::new(id.value());
    with(&state, "products", |trial| trial.product_open(id))
}

#[tauri::command(async)]
pub fn product_save(state: State<'_, AppState>, terms: Form) -> Result<String, String> {
    with(&state, "products", |trial| trial.product_save(&terms))
}

#[tauri::command(async)]
pub fn product_delete_open(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "products", Trial::product_delete_open)
}

#[tauri::command(async)]
pub fn product_delete(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "products", Trial::product_delete)
}

/// Delete's Cancel: back to the form, with what was typed in it.
#[tauri::command(async)]
pub fn product_delete_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "products", |trial| {
        trial.products.ask = None;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn product_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "products", |trial| {
        trial.products.close();
        Ok(())
    })
}
