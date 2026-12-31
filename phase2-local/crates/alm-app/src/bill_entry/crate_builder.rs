//! The crate builder (HTML `openCrateBuilder` L10115-10352): a one-off crate made while billing,
//! from scratch or from a saved crate, with its contents, its price per crate and optionally
//! saved as a template; the same dialog for a crate row already on the bill; and the Crates
//! screen's own (`crates.rs`).
use std::collections::HashMap;

use crate::ipc::State;
use alm_core::confirmation::{
    CrateTemplateError, CrateTemplateId, crate_component_from_text, crate_name,
};
use alm_core::permissions::Capability;
use alm_core::projection::ProjectedProductTerms;
use alm_core::{CrateComponent, CrateRow, Money, ProductId, Quantity, SaleUnit};

use crate::views::plain_rupees;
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
    /// Opened on the Crates screen (`opts.template`): saving makes or changes a saved crate.
    pub template: Option<Template>,
}

/// The saved crate the builder makes (`opts.tplId` absent) or changes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Template {
    New,
    Saved(u64),
}

impl CrateBuilder {
    /// The dialog for a crate from scratch.
    pub(crate) fn blank() -> Self {
        Self {
            row: None,
            name: "Mixed Crate".into(),
            rows: vec![blank_row()],
            price: String::new(),
            touched: false,
            save_template: false,
            edit: false,
            template: None,
        }
    }
}

/// The crate the dialog describes, checked.
pub(crate) struct BuiltCrate {
    name: String,
    rate: Money,
    components: Vec<CrateComponent>,
}

impl BuiltCrate {
    /// What saves it as a template: a new one, or the one with `id`.
    pub(crate) fn saved(&self, id: Option<u64>) -> alm_sync::Intent {
        alm_sync::Intent::SaveCrate(alm_sync::CrateTerms {
            id,
            name: self.name.clone(),
            price: self.rate,
            components: self
                .components
                .iter()
                .map(|c| (c.product.value(), c.quantity, c.unit == SaleUnit::Piece))
                .collect(),
        })
    }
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

    /// `suggestedPrice()`: what the picked rows with a quantity come to at today's rates.
    fn suggested_price(&self, builder: &CrateBuilder) -> Result<Money, String> {
        let components: Vec<_> = builder
            .rows
            .iter()
            .filter_map(|row| {
                let product = ProductId::new(row.product.parse().ok()?);
                crate_component_from_text(product, &row.qty, &row.unit).ok()
            })
            .collect();
        self.posted
            .suggest_crate_price(self.role(), &components)
            .map_err(refusal)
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
        let mut builder = CrateBuilder {
            edit,
            ..CrateBuilder::blank()
        };
        if let Some((index, row)) = row {
            builder.row = Some(index);
            row.name().unwrap_or("Crate").clone_into(&mut builder.name);
            builder.rows = self.rows_of(row.components())?;
            builder.price = row.rate().map_or_else(String::new, plain_rupees);
            builder.touched = row.rate().is_some();
        }
        self.show_builder(builder)
    }

    /// Puts a saved crate's name, contents and price in the dialog. One without a price takes the
    /// suggestion, as the HTML's `t.price || ""`.
    pub(crate) fn load_saved(
        &self,
        builder: &mut CrateBuilder,
        id: CrateTemplateId,
    ) -> Result<(), String> {
        let saved = self
            .posted
            .crate_template(self.role(), id)
            .map_err(refusal)?;
        builder.name.clone_from(&saved.name);
        builder.rows = self.rows_of(&saved.components)?;
        builder.touched = !saved.price.is_zero();
        builder.price = plain_rupees(saved.price);
        Ok(())
    }

    pub(crate) fn show_builder(&mut self, mut builder: CrateBuilder) -> Result<(), String> {
        if !builder.touched {
            let suggested = self.suggested_price(&builder)?;
            builder.price = suggested.rounded_rupees().to_string();
        }
        self.crate_builder = Some(builder);
        Ok(())
    }

    fn builder_capability(&self) -> Capability {
        match &self.crate_builder {
            Some(builder) if builder.template.is_some() => Capability::SaveCrate,
            Some(builder) if builder.edit => Capability::EditSale,
            _ => Capability::NewBill,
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
            self.load_saved(&mut builder, id)?;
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
        if !builder.touched && builder.rows != before_rows {
            let suggested = self.suggested_price(&builder)?;
            builder.price = suggested.rounded_rupees().to_string();
        }
        self.crate_builder = Some(builder);
        Ok(())
    }

    /// The dialog's buttons on a bill: "Add to Bill" adds or changes the crate row.
    pub(crate) fn bill_crate_builder(
        &mut self,
        terms: HashMap<String, String>,
    ) -> Result<(), String> {
        if self.builder_buttons(terms)? {
            self.add_built_crate()?;
        }
        Ok(())
    }

    /// Takes the fields and does ＋ Add Item, × or a picked item; answers `true` for the button
    /// that saves, which is the screen's own.
    pub(crate) fn builder_buttons(
        &mut self,
        mut terms: HashMap<String, String>,
    ) -> Result<bool, String> {
        let intent = terms.remove("intent").unwrap_or_default();
        self.read_builder(&mut terms)?;
        let builder = self.crate_builder.as_mut().ok_or("No crate is open.")?;
        match intent.as_str() {
            "add" => {
                builder.rows.push(blank_row());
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
            }
            intent => return Ok(intent == "save"),
        }
        self.refresh_suggestion()?;
        Ok(false)
    }

    /// The open dialog as a crate: rows without an item or a quantity are left out, a blank, 0 or
    /// unreadable price is the suggestion and a blank name "Crate".
    pub(crate) fn built_crate(&self) -> Result<BuiltCrate, String> {
        let builder = self.crate_builder.as_ref().ok_or("No crate is open.")?;
        let mut components = Vec::new();
        for row in &builder.rows {
            if row.item.trim().is_empty() && row.product.is_empty() {
                continue;
            }
            let qty = row.qty.trim();
            if qty.is_empty() || Quantity::parse(qty).is_ok_and(Quantity::is_zero) {
                continue;
            }
            let product = row
                .product
                .parse()
                .map(ProductId::new)
                .map_err(|_| format!("Unknown item: {}", row.item.trim()))?;
            components.push(
                crate_component_from_text(product, qty, &row.unit)
                    .map_err(|_| crate::refusals::BAD_CONTENTS.to_owned())?,
            );
        }
        if components.is_empty() {
            return Err("Add at least one item to the crate".into());
        }
        if let Err(CrateTemplateError::Quantity(error)) =
            self.drafting().check_crate_pieces(&components)
        {
            self.quantity_refusal(Err(error))?;
        }
        // `+priceIn.value || Math.round(suggestedPrice())`: text that is no number is the
        // suggestion too. A number that is no price (below zero, part of a paisa) is refused.
        let typed = builder.price.trim();
        let rate = match Money::parse_rupees(typed) {
            Ok(rate) => Some(rate),
            Err(_) if typed.parse::<f64>().is_err() => None,
            Err(_) => return Err("Enter the crate price in rupees.".into()),
        };
        let rate = match rate.filter(|r| !r.is_zero()) {
            Some(rate) => rate,
            None => Money::from_minor_units(
                self.suggested_price(builder)?
                    .rounded_rupees()
                    .saturating_mul(100),
            ),
        };
        Ok(BuiltCrate {
            name: crate_name(&builder.name).to_owned(),
            rate,
            components,
        })
    }

    /// "Add to Bill": the crate row from the dialog (and, when ticked, a saved template).
    fn add_built_crate(&mut self) -> Result<(), String> {
        self.require(self.builder_capability())?;
        let builder = self.crate_builder.clone().ok_or("No crate is open.")?;
        let built = self.built_crate()?;
        if builder.save_template {
            self.require(Capability::SaveCrate)?;
            self.send_saying(&built.saved(None), |_| "Crate template saved ✓".into())?;
        }
        let BuiltCrate {
            name,
            rate,
            components,
        } = built;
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
                    if keep.is_none() {
                        self.check_crate(&row)?;
                    }
                    self.sale_edit_copy()?.edit.crates[i] =
                        alm_core::confirmation::EditedCrate { keep, row };
                }
                None => copy.edit.crates.push(alm_core::confirmation::EditedCrate {
                    keep: None,
                    row: CrateRow::new(Quantity::ONE, components).with_price(name, rate),
                }),
            }
            self.crate_builder = None;
            return Ok(());
        }
        let mut added = false;
        let crates = self
            .current
            .as_ref()
            .and_then(|(draft, _)| draft.crate_rows().get(index?))
            .map_or(Quantity::ONE, CrateRow::quantity);
        let row = CrateRow::new(crates, components).with_price(name, rate);
        self.check_crate(&row)?;
        self.edit_bill(|draft| {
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
        self.builder_modal(|b| b.template.is_none() && b.edit == edit)
    }

    /// The dialog over the Crates screen, when open there.
    pub(crate) fn crate_template_modal(&mut self) -> Result<String, String> {
        self.builder_modal(|b| b.template.is_some())
    }

    fn builder_modal(&mut self, here: impl Fn(&CrateBuilder) -> bool) -> Result<String, String> {
        let Some(builder) = self.crate_builder.as_ref().filter(|b| here(b)) else {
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
