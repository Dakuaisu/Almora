//! New Bill's crate builder (HTML `openCrateBuilder` L10115-10352): a one-off crate made while
//! billing, from scratch or from a saved crate, with its contents, its price per crate and
//! optionally saved as a template; and the same dialog for a crate row already on the bill.
use std::collections::HashMap;
use std::num::NonZeroU32;

use crate::ipc::State;
use alm_core::projection::ProjectedProductTerms;
use alm_core::{CrateComponent, CrateRow, Money, ProductId, SaleUnit};

use crate::{AppState, Trial, refusal, with};

/// One contents row as typed: the picked product's ID, the item box, the quantity and the unit
/// (`Piece` or `Case`, the HTML's `Packet`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BuilderRow {
    pub product: String,
    pub item: String,
    pub qty: String,
    pub unit: String,
}

/// `crateComp()`: an empty Piece row of six.
fn blank_row() -> BuilderRow {
    BuilderRow {
        product: String::new(),
        item: String::new(),
        qty: "6".into(),
        unit: "Piece".into(),
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CrateBuilder {
    /// The crate row being changed, or `None` for a new one.
    pub row: Option<usize>,
    pub name: String,
    pub rows: Vec<BuilderRow>,
    pub price: String,
    /// The price was typed or came from a saved crate (`priceTouched`): the suggestion no
    /// longer replaces it.
    pub touched: bool,
    pub save_template: bool,
    /// Opened from Edit Bill (the HTML's one bill form, `buildBillForm`): saving changes its copy.
    pub edit: bool,
}

/// What the dialog shows besides the fields: the saved crates and the suggested price.
pub struct BuilderView<'a> {
    pub builder: &'a CrateBuilder,
    pub templates: &'a [(u64, String)],
    pub suggested: Money,
}

fn unit_of(component: &CrateComponent) -> &'static str {
    match component.unit {
        SaleUnit::Piece => "Piece",
        SaleUnit::Case => "Case",
    }
}

impl Trial {
    /// The products the builder prices from: names, sell rates and MRPs this role holds.
    fn builder_products(&self) -> Result<Vec<ProjectedProductTerms>, String> {
        Ok(self.screen_rows(self.held_stored()).products.clone())
    }

    /// `suggestedPrice()`: each row's quantity at the MRP for Pieces, the sell rate for Cases.
    fn suggested_price(&self, builder: &CrateBuilder) -> Result<Money, String> {
        let products = self.builder_products()?;
        let mut total = 0_i64;
        for row in &builder.rows {
            let Some(product) = products.iter().find(|p| p.id.to_string() == row.product) else {
                continue;
            };
            let rate = if row.unit == "Case" {
                product.sell
            } else {
                product.label.mrp.unwrap_or(Money::from_minor_units(0))
            };
            let qty: i64 = row.qty.trim().parse().unwrap_or(0);
            total = total.saturating_add(qty.saturating_mul(rate.minor_units()));
        }
        Ok(Money::from_minor_units(total))
    }

    fn rows_of(&self, components: &[CrateComponent]) -> Result<Vec<BuilderRow>, String> {
        let products = self.builder_products()?;
        Ok(components
            .iter()
            .map(|c| BuilderRow {
                product: c.product.value().to_string(),
                item: products
                    .iter()
                    .find(|p| p.id == c.product.value())
                    .map_or_else(|| c.product.to_string(), |p| p.item.clone()),
                qty: c.quantity.to_string(),
                unit: unit_of(c).into(),
            })
            .collect())
    }

    /// Opens the builder: `None` for "📦 Add Crate", or the crate row to change (`✎ edit`).
    pub(crate) fn bill_crate_build(&mut self, line: Option<usize>) -> Result<(), String> {
        self.require(alm_core::permissions::Capability::NewBill)?;
        let row = match line {
            None => None,
            Some(index) => {
                let (draft, _) = self.current.as_ref().ok_or("No draft is open.")?;
                let row = draft
                    .crate_rows()
                    .get(index)
                    .ok_or("No such crate on this bill.")?
                    .clone();
                Some((index, row))
            }
        };
        self.open_builder(row, false)
    }

    /// The same dialog over Edit Bill, for its copy's crate row `row` or a new one.
    pub(crate) fn sale_edit_crate_build(
        &mut self,
        row: Option<(usize, CrateRow)>,
    ) -> Result<(), String> {
        self.require(alm_core::permissions::Capability::EditSale)?;
        self.open_builder(row, true)
    }

    fn open_builder(&mut self, row: Option<(usize, CrateRow)>, edit: bool) -> Result<(), String> {
        let mut builder = match row {
            None => CrateBuilder {
                row: None,
                name: "Mixed Crate".into(),
                rows: vec![blank_row()],
                price: String::new(),
                touched: false,
                save_template: false,
                edit,
            },
            Some((index, row)) => CrateBuilder {
                row: Some(index),
                name: row.name().unwrap_or("Crate").to_owned(),
                rows: self.rows_of(row.components())?,
                price: row.rate().map_or_else(String::new, |r| r.to_rupee_text()),
                touched: row.rate().is_some(),
                save_template: false,
                edit,
            },
        };
        if !builder.touched {
            let suggested = self.suggested_price(&builder)?;
            builder.price = suggested.rounded_rupees().to_string();
        }
        self.crate_builder = Some(builder);
        Ok(())
    }

    fn builder_capability(&self) -> alm_core::permissions::Capability {
        if self.crate_builder.as_ref().is_some_and(|b| b.edit) {
            alm_core::permissions::Capability::EditSale
        } else {
            alm_core::permissions::Capability::NewBill
        }
    }

    /// The price box follows the suggestion until it is typed in (`updPrice`).
    fn refresh_suggestion(&mut self) -> Result<(), String> {
        let Some(builder) = self.crate_builder.clone() else {
            return Ok(());
        };
        let suggested = self.suggested_price(&builder)?;
        if !builder.touched
            && let Some(builder) = self.crate_builder.as_mut()
        {
            builder.price = suggested.rounded_rupees().to_string();
        }
        Ok(())
    }

    /// Reads the dialog's fields into the builder; `_changed` lists the boxes edited since Rust
    /// last took them, last edited last. When the contents changed on an untouched builder, the
    /// price follows the new contents even on Save.
    fn read_builder(&mut self, terms: &mut HashMap<String, String>) -> Result<(), String> {
        let role = self.require(self.builder_capability())?;
        let template = terms.remove("template").unwrap_or_default();
        let changed_raw = terms.remove("_changed").unwrap_or_default();
        let changed: Vec<&str> = changed_raw.split_whitespace().collect();
        let template_pos = changed.iter().rposition(|&f| f == "template");
        let price_pos = changed.iter().rposition(|&f| f == "price");
        let products = self.builder_products()?;
        let mut builder = self.crate_builder.clone().ok_or("No crate is open.")?;
        let before_rows = builder.rows.clone();
        if let Some(name) = terms.remove("name") {
            builder.name = name;
        }
        for (i, row) in builder.rows.iter_mut().enumerate() {
            if let Some(item) = terms.remove(&format!("product_q_{i}")) {
                let picked = terms.remove(&format!("product_{i}")).unwrap_or_default();
                // Typing over a picked item drops it (HTML L10236-10239); a typed name is the
                // product of exactly that name (`prodByItem`), else none.
                let typed = item.trim();
                let name_of = |id: &str| {
                    products
                        .iter()
                        .find(|p| p.id.to_string() == id)
                        .map(|p| p.item.as_str())
                };
                row.product = if typed.is_empty() {
                    String::new()
                } else if name_of(&picked) == Some(typed) {
                    picked
                } else {
                    products
                        .iter()
                        .find(|p| p.item == typed)
                        .map_or_else(String::new, |p| p.id.to_string())
                };
                row.item = item;
            }
            if let Some(qty) = terms.remove(&format!("qty_{i}")) {
                row.qty = qty;
            }
            if let Some(unit) = terms.remove(&format!("unit_{i}")) {
                row.unit = if unit == "Case" { "Case" } else { "Piece" }.into();
            }
        }
        let contents_changed = builder.rows != before_rows;
        let price = terms.remove("price");
        builder.save_template = terms.remove("save_template").is_some();
        // "— Load a saved crate —" (`sel.onchange`): its name, contents and price.
        if template_pos.is_some() && !template.is_empty() {
            let id = template
                .parse()
                .map_err(|_| "Choose a saved crate.".to_owned())
                .and_then(|value| {
                    self.posted
                        .crate_template_id(role, value)
                        .map_err(|_| "Choose a saved crate.".to_owned())
                })?;
            let saved = self
                .posted
                .crate_template(role, id)
                .map_err(refusal)?
                .clone();
            builder.name = saved.name;
            builder.rows = self.rows_of(&saved.components)?;
            builder.price = saved.price.to_rupee_text();
            builder.touched = true;
        }
        if let Some(price) = price {
            if changed.is_empty() {
                // Plain submit with no _changed: the price in the box is the price.
                if price != builder.price {
                    builder.touched = true;
                }
                builder.price = price;
            } else if price_pos.is_some_and(|p| template_pos.is_none_or(|t| p > t)) {
                // Named in _changed after any template load: it wins and freezes the suggestion.
                builder.touched = true;
                builder.price = price;
            }
        }
        if !builder.touched && contents_changed {
            let suggested = self.suggested_price(&builder)?;
            builder.price = suggested.rounded_rupees().to_string();
        }
        self.crate_builder = Some(builder);
        Ok(())
    }

    /// The dialog's buttons: ＋ Add Item, ×, a picked item, or "Add to Bill".
    pub(crate) fn bill_crate_builder(
        &mut self,
        mut terms: HashMap<String, String>,
    ) -> Result<(), String> {
        let intent = terms.remove("intent").unwrap_or_default();
        self.read_builder(&mut terms)?;
        let builder = self.crate_builder.as_mut().ok_or("No crate is open.")?;
        match intent.as_str() {
            "add" => {
                builder.rows.push(blank_row());
                return self.refresh_suggestion();
            }
            remove if remove.starts_with("remove:") => {
                let index: usize = remove["remove:".len()..]
                    .parse()
                    .map_err(|_| "No such row.".to_owned())?;
                if index < builder.rows.len() {
                    builder.rows.remove(index);
                }
                if builder.rows.is_empty() {
                    builder.rows.push(blank_row());
                }
                return self.refresh_suggestion();
            }
            "save" => {}
            _ => return Ok(()),
        }
        self.add_built_crate()
    }

    /// "Add to Bill": the crate row from the dialog (and, when ticked, a saved template).
    fn add_built_crate(&mut self) -> Result<(), String> {
        self.require(self.builder_capability())?;
        let builder = self.crate_builder.clone().ok_or("No crate is open.")?;
        let mut components = Vec::new();
        for row in &builder.rows {
            if row.item.trim().is_empty() && row.product.is_empty() {
                continue;
            }
            let qty = row.qty.trim();
            if qty.is_empty() || qty == "0" {
                continue;
            }
            let product = row
                .product
                .parse()
                .map(ProductId::new)
                .map_err(|_| format!("Unknown item: {}", row.item.trim()))?;
            components.push(
                alm_core::confirmation::crate_component_from_text(product, qty, &row.unit)
                    .map_err(|_| "Each item needs a whole quantity above zero.".to_owned())?,
            );
        }
        if components.is_empty() {
            return Err("Add at least one item to the crate".into());
        }
        // `+priceIn.value || Math.round(suggestedPrice())`.
        let typed = builder.price.trim();
        let rate = match typed {
            "" => None,
            text => Some(
                Money::parse_rupees(text)
                    .map_err(|_| "Enter the crate price in rupees.".to_owned())?,
            ),
        };
        let rate = match rate.filter(|r| !r.is_zero()) {
            Some(rate) => rate,
            None => Money::from_minor_units(
                self.suggested_price(&builder)?
                    .rounded_rupees()
                    .saturating_mul(100),
            ),
        };
        let name = match builder.name.trim() {
            "" => "Crate".to_owned(),
            name => name.to_owned(),
        };
        if builder.save_template {
            self.require(alm_core::permissions::Capability::SaveCrate)?;
            let intent = alm_sync::Intent::SaveCrate(alm_sync::CrateTerms {
                id: None,
                name: name.clone(),
                price: rate,
                components: components
                    .iter()
                    .map(|c| {
                        (
                            c.product.value(),
                            c.quantity.get(),
                            c.unit == SaleUnit::Piece,
                        )
                    })
                    .collect(),
            });
            self.send_saying(&intent, |_| "Crate template saved ✓".into())?;
        }
        let index = builder.row;
        if builder.edit {
            // Changed contents are a new crate row (`keep: None`); a crate changed only in name
            // or price keeps the posted one it was.
            let copy = self.sale_edit_copy()?;
            match index.filter(|&i| i < copy.edit.crates.len()) {
                Some(i) => {
                    let old = &copy.edit.crates[i];
                    let row = CrateRow::new(old.row.quantity(), components).with_price(name, rate);
                    let keep = old
                        .keep
                        .filter(|_| old.row.components() == row.components());
                    copy.edit.crates[i] = alm_core::confirmation::EditedCrate { keep, row };
                }
                None => copy.edit.crates.push(alm_core::confirmation::EditedCrate {
                    keep: None,
                    row: CrateRow::new(NonZeroU32::MIN, components).with_price(name, rate),
                }),
            }
            self.crate_builder = None;
            return Ok(());
        }
        let mut added = false;
        self.edit_bill(|draft| {
            let crates = index
                .and_then(|i| draft.crate_rows().get(i))
                .map_or(NonZeroU32::MIN, CrateRow::quantity);
            let row = CrateRow::new(crates, components).with_price(name, rate);
            match index {
                Some(i) if i < draft.crate_rows().len() => {
                    draft.replace_crate_row(i, row);
                }
                _ => {
                    draft.add_crate_row(row);
                    added = true;
                }
            }
            Ok(true)
        })?;
        if added {
            self.bill_rows.give_place();
        }
        self.crate_builder = None;
        Ok(())
    }

    /// The dialog alone, for the live suggestion and a loaded template.
    pub(crate) fn bill_crate_live(
        &mut self,
        mut terms: HashMap<String, String>,
    ) -> Result<String, String> {
        self.read_builder(&mut terms)?;
        let builder = self.crate_builder.clone().ok_or("No crate is open.")?;
        let templates = self.bill_crates();
        let suggested = self.suggested_price(&builder)?;
        Ok(crate::views::crate_builder_body(&BuilderView {
            builder: &builder,
            templates: &templates,
            suggested,
        }))
    }

    /// The dialog over New Bill (`edit` false) or Edit Bill, when open there.
    pub(crate) fn crate_builder_modal(&mut self, edit: bool) -> Result<String, String> {
        let Some(builder) = self.crate_builder.as_ref().filter(|b| b.edit == edit) else {
            return Ok(String::new());
        };
        let suggested = self.suggested_price(builder)?;
        let untouched = !builder.touched;
        if untouched && let Some(builder) = self.crate_builder.as_mut() {
            builder.price = suggested.rounded_rupees().to_string();
        }
        let templates = self.bill_crates();
        let builder = self.crate_builder.as_ref().ok_or("No crate is open.")?;
        Ok(crate::views::crate_builder(&BuilderView {
            builder,
            templates: &templates,
            suggested,
        }))
    }

    /// The builder's item search: picking an item submits the dialog so its price follows.
    pub(crate) fn bill_crate_item_options(&self, q: &str, field: &str) -> Result<String, String> {
        self.crate_item_options(q, field, Some("pick"))
    }
}

#[tauri::command(async)]
pub fn bill_crate_build(state: State<'_, AppState>, line: Option<usize>) -> Result<String, String> {
    with(&state, "bill", |trial| trial.bill_crate_build(line))
}

#[tauri::command(async)]
pub fn bill_crate_builder(
    state: State<'_, AppState>,
    terms: HashMap<String, String>,
) -> Result<String, String> {
    with(&state, "bill", |trial| trial.bill_crate_builder(terms))
}

#[tauri::command(async)]
pub fn bill_crate_live(
    state: State<'_, AppState>,
    terms: HashMap<String, String>,
) -> Result<String, String> {
    crate::with_html(&state, |trial| trial.bill_crate_live(terms))
}

#[tauri::command(async)]
pub fn bill_crate_builder_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "bill", |trial| {
        trial.crate_builder = None;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn sale_edit_crate_builder(
    state: State<'_, AppState>,
    terms: HashMap<String, String>,
) -> Result<String, String> {
    with(&state, "sales", |trial| trial.bill_crate_builder(terms))
}

#[tauri::command(async)]
pub fn sale_edit_crate_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "sales", |trial| {
        trial.crate_builder = None;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn bill_crate_item_search(
    state: State<'_, AppState>,
    q: String,
    field: String,
) -> Result<String, String> {
    state.lock()?.bill_crate_item_options(&q, &field)
}
