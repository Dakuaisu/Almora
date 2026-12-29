//! The supplier price comparison (HTML `priceCompareModal` L7835-7920) over Products or
//! Suppliers, and "＋ Supplier" of that dialog and of the product form.
use std::collections::HashMap;

use alm_core::confirmation::{SavedPurchaseSupplier, SupplierPriceComparison, parse_quote};
use alm_core::permissions::Capability;
use alm_core::{Money, ProductId, Role};

use crate::ipc::State;
use crate::suppliers::SupplierForm;
use crate::views::{self, ProductAsk};
use crate::{AppState, Trial, refusal, with_html, with_screen};

/// The open comparison.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Compare {
    /// The one product compared; `None`: every product with a rate.
    product: Option<ProductId>,
    /// The screen it was opened from.
    from: &'static str,
    /// "＋ Supplier" is asking for the name.
    adding: bool,
}

impl Trial {
    pub(crate) fn compare_open(&mut self, id: &str, from: &str) -> Result<&'static str, String> {
        self.require_owner()?;
        let from = ["products", "suppliers"]
            .into_iter()
            .find(|screen| *screen == from)
            .ok_or("Unknown screen.")?;
        let product = match id {
            "" => None,
            id => Some(ProductId::new(id.parse().map_err(|_| "Unknown product.")?)),
        };
        self.comparison(product)?;
        self.compare = Some(Compare {
            product,
            from,
            adding: false,
        });
        Ok(from)
    }

    fn comparison(&self, product: Option<ProductId>) -> Result<SupplierPriceComparison, String> {
        self.posted
            .compare_supplier_prices(self.require_owner()?, product)
            .map_err(refusal)
    }

    /// The comparison over `tab`, when it was opened there. A product deleted meanwhile leaves
    /// nothing to compare.
    pub(crate) fn compare_modal(&self, tab: &str) -> String {
        let Some(compare) = self.compare.as_ref().filter(|open| open.from == tab) else {
            return String::new();
        };
        if compare.adding {
            return views::supplier_name_dialog();
        }
        self.comparison(compare.product).map_or_else(
            |_| String::new(),
            |held| views::compare_dialog(&held, compare.product.is_some()),
        )
    }

    /// The supplier rates typed in the boxes `s<supplier index>`. Only one that differs from how
    /// it was drawn (`was_s<index>`) counts, so a rate changed on another device beside it is not
    /// put back. `cell` gives a supplier's box and its name for the person.
    pub(crate) fn typed_rates(
        &self,
        role: Role,
        typed: &HashMap<String, String>,
        cell: impl Fn(&SavedPurchaseSupplier) -> (String, String),
    ) -> Result<Vec<(SavedPurchaseSupplier, Option<Money>)>, String> {
        let mut rates = Vec::new();
        for supplier in self.posted.purchase_suppliers(role).map_err(refusal)? {
            let key = format!("s{}", supplier.id.index());
            let Some(text) = typed.get(&key) else {
                continue;
            };
            let was = typed.get(&format!("was_{key}"));
            if was.is_some_and(|was| was.trim() == text.trim()) {
                continue;
            }
            let rate = parse_quote(text).map_err(|_| {
                let (id, name) = cell(supplier);
                crate::field_error(
                    &id,
                    &format!("{name}: enter exact rupees, or leave blank to clear."),
                )
            })?;
            rates.push((supplier.clone(), rate));
        }
        Ok(rates)
    }

    pub(crate) fn send_rates(
        &mut self,
        product: ProductId,
        rates: &[(SavedPurchaseSupplier, Option<Money>)],
    ) -> Result<(), String> {
        let rates = rates
            .iter()
            .map(|(supplier, rate)| {
                Ok((u64::try_from(supplier.id.index()).map_err(refusal)?, *rate))
            })
            .collect::<Result<_, String>>()?;
        self.send(&alm_sync::Intent::SetSupplierPrices {
            product: product.value(),
            rates,
        })
        .map(drop)
    }

    /// Saves the cell just left and answers with its product's row, drawn from what is held now.
    /// A refusal names the cell.
    pub(crate) fn supplier_quotes(
        &mut self,
        typed: HashMap<String, String>,
    ) -> Result<String, String> {
        let role = self.require_owner()?;
        let product = typed
            .get("product")
            .and_then(|id| id.parse().ok())
            .map(ProductId::new)
            .ok_or("Unknown product.")?;
        let item = self
            .comparison(Some(product))?
            .rows
            .pop()
            .map(|row| row.item)
            .ok_or("Unknown product.")?;
        let cell = |supplier: &SavedPurchaseSupplier| {
            (
                views::price_box(product, supplier.id),
                format!("{item} — {}", supplier.name),
            )
        };
        let rates = self.typed_rates(role, &typed, cell)?;
        let mut said = String::new();
        if let Some((supplier, _)) = rates.first() {
            let (id, name) = cell(supplier);
            self.send_rates(product, &rates)
                .map_err(|error| crate::field_error(&id, &format!("{name}: {error}")))?;
            said = format!("{name} saved ✓");
        }
        views::compare_row(&self.comparison(Some(product))?, &said)
            .ok_or_else(|| "Unknown product.".into())
    }

    /// Asks for the name of a new supplier over the comparison or the product form, or goes back
    /// to it; answers with the screen that is under them.
    pub(crate) fn price_supplier_ask(&mut self, adding: bool) -> Result<&'static str, String> {
        self.require_owner()?;
        if let Some(compare) = &mut self.compare {
            compare.adding = adding;
            return Ok(compare.from);
        }
        if self.products.form.is_none() {
            return Err("No product is open.".into());
        }
        self.products.ask = adding.then_some(ProductAsk::Supplier);
        Ok("products")
    }

    pub(crate) fn price_supplier_add(
        &mut self,
        form: SupplierForm,
    ) -> Result<&'static str, String> {
        self.require(Capability::AddSupplier)?;
        self.supplier_save(form)?;
        self.price_supplier_ask(false)
    }
}

/// "⚖️ Compare Suppliers", "⚖️ Compare Prices" (`id` blank) and a product row's ⚖.
#[tauri::command(async)]
pub fn compare_open(
    state: State<'_, AppState>,
    id: String,
    from: String,
) -> Result<String, String> {
    with_screen(&state, |trial| trial.compare_open(&id, &from))
}

#[tauri::command(async)]
pub fn compare_close(state: State<'_, AppState>) -> Result<String, String> {
    with_screen(&state, |trial| {
        Ok(trial.compare.take().map_or("products", |open| open.from))
    })
}

#[tauri::command(async)]
pub fn supplier_quotes(
    state: State<'_, AppState>,
    terms: HashMap<String, String>,
) -> Result<String, String> {
    with_html(&state, |trial| trial.supplier_quotes(terms))
}

#[tauri::command(async)]
pub fn price_supplier_ask(state: State<'_, AppState>) -> Result<String, String> {
    with_screen(&state, |trial| trial.price_supplier_ask(true))
}

#[tauri::command(async)]
pub fn price_supplier_close(state: State<'_, AppState>) -> Result<String, String> {
    with_screen(&state, |trial| trial.price_supplier_ask(false))
}

#[tauri::command(async)]
pub fn price_supplier_add(
    state: State<'_, AppState>,
    terms: SupplierForm,
) -> Result<String, String> {
    with_screen(&state, |trial| trial.price_supplier_add(terms))
}
