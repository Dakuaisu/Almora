//! Products: ALM_Business_Manager.html L7462–7580 (VIEWS.products) and the editProduct dialog
//! (L7582–7833). Rows, margin %, status and brand chips come from `product_list`; prices from
//! `ProductEntry::pricing`; the suppliers' rates from `compare_supplier_prices`.
use std::collections::HashMap;
use std::fmt::Write as _;

use alm_core::Role;
use alm_core::confirmation::{
    ConfirmationFixture, ProductEntry, ProductEntryError, ProductList, PurchaseSupplierId,
    StockStatus,
};

use super::widgets::{guarded_modal_dirty, live_search};
use super::{NEW_SUPPLIER, denied, money_r, plain_rupees};
use crate::gst_print::{esc, fmt_rupees};
use crate::quantity_display::stock_label;

#[derive(Clone, Debug, Default)]
pub struct ProductsState {
    pub query: String,
    pub brand: Option<String>,
    pub form: Option<ProductEntry>,
    /// Pcs/Packet as last typed, so a live preview does not replace a half-typed number.
    pub pack: Option<String>,
    /// MRP as last typed, for the same reason.
    pub mrp: Option<String>,
    /// Reorder Level as last typed, for the same reason.
    pub reorder: Option<String>,
    /// Supplier Buy Prices as last sent by the form, boxes and how they were drawn.
    pub rates: HashMap<String, String>,
    /// Something was typed in the form.
    pub typed: bool,
    /// What the form is asking.
    pub ask: Option<ProductAsk>,
    /// GST %, Cess %, HSN, Avg Cost and Opening Stock Cost as shown or last typed.
    pub extra: ProductExtra,
    /// Buy and sell rates when the existing product form was opened, sent as `reviewed`.
    pub opened_reviewed: Option<(alm_core::Money, alm_core::Money)>,
    /// Avg Cost and Opening Stock Cost when the existing product form was opened, so untouched
    /// boxes are not sent back over a newer moving average.
    pub opened_costs: Option<(String, String)>,
    /// ID assigned to the open new-product form on its first Save press, reused on retry so a
    /// lost response cannot create a second product under a different ID.
    pub pending_new_id: Option<alm_core::ProductId>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProductAsk {
    Delete,
    /// "＋ Supplier": the new supplier's name.
    Supplier,
}

impl ProductsState {
    /// Closes the form and all it held; the search and the brand stay.
    pub fn close(&mut self) {
        *self = Self {
            query: std::mem::take(&mut self.query),
            brand: self.brand.take(),
            ..Self::default()
        };
    }
}

/// The form's GST %, Cess %, HSN / SAC, Avg Cost and Opening Stock Cost boxes, as text.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ProductExtra {
    pub gst: String,
    pub cess: String,
    pub hsn: String,
    pub avg: String,
    pub opening: String,
}

pub fn products_screen(
    fixture: &ConfirmationFixture,
    role: Role,
    state: &ProductsState,
) -> Result<String, ProductEntryError> {
    let list = match fixture.product_list(role, &state.query, state.brand.as_deref()) {
        Ok(list) => list,
        Err(ProductEntryError::AccessDenied) => return Ok(denied("Products")),
        Err(error) => return Err(error),
    };
    let mut html = duplicate_notice(&fixture.duplicate_product_names());
    html += &live_search(
        "products",
        [r#" style="margin-bottom:12px""#, "flex:1;min-width:200px"],
        "Search product…",
        "Search product",
        &state.query,
    );
    let shown = state.brand.as_deref().unwrap_or("");
    let brands = list.brands.iter().map(String::as_str);
    for brand in std::iter::once("").chain(brands) {
        let _ = write!(
            html,
            r#"<button class="{}" type="submit" name="brand" value="{}">{}</button>"#,
            if brand == shown { "pill on" } else { "pill" },
            esc(brand),
            if brand.is_empty() {
                "All".to_owned()
            } else {
                esc(brand)
            }
        );
    }
    html += "</form>";
    html += &rows(fixture, role, &list, state);
    Ok(html + &form_dialog(fixture, role, state))
}

/// The HTML's `dupProductNotice` (L7447), over Products and Stock.
pub(super) fn duplicate_notice(names: &[&str]) -> String {
    if names.is_empty() {
        return String::new();
    }
    format!(
        r#"<div class="card" id="duplicate-products" style="margin-bottom:12px;border-left:3px solid var(--bad)"><b>⚠ Duplicate product names: {}</b><div class="help">Stock and prices are looked up by name, so the second product's stock is counted under the first. Rename one of each pair (✎ on the Products screen) to keep them apart.</div></div>"#,
        esc(&names.join(", "))
    )
}

/// The list alone, drawn again as the search is typed.
pub fn products_list(
    fixture: &ConfirmationFixture,
    role: Role,
    state: &ProductsState,
) -> Result<String, ProductEntryError> {
    let list = fixture.product_list(role, &state.query, state.brand.as_deref())?;
    Ok(rows(fixture, role, &list, state))
}

fn rows(
    fixture: &ConfirmationFixture,
    role: Role,
    list: &ProductList,
    state: &ProductsState,
) -> String {
    let mut html = format!(
        r#"<div id="products-list" class="tbl-wrap" style="max-height:60vh" data-list="{} {}"><table><thead><tr><th>Product</th><th>Pack</th><th class="num">MRP</th><th class="num">Buy</th><th class="num">Sell</th><th class="num">Margin</th><th class="num">Stock</th><th class="num">Actions</th></tr></thead><tbody>"#,
        esc(state.brand.as_deref().unwrap_or("")),
        esc(&state.query)
    );
    if list.rows.is_empty() {
        html += r#"<tr><td colspan="8"><div class="empty">🥤<br>No products</div></td></tr>"#;
    }
    for row in &list.rows {
        let (short, low) = match row.status {
            StockStatus::Ok => ("", ""),
            StockStatus::Low | StockStatus::Out => (
                r#" class="neg""#,
                r#"<span class="tag low" style="margin-left:6px">low</span>"#,
            ),
        };
        let margin = row.margin_percent.as_deref();
        let gain = match margin {
            Some(margin) if !margin.starts_with('-') => " pos",
            _ => "",
        };
        let _ = write!(
            html,
            r#"<tr><td><b>{item}</b><div class="muted" style="font-size:11px">{}</div></td><td class="muted">{} {} × {}</td><td class="num">{}</td><td class="num">{}<div class="muted" style="font-size:10px">avg {}</div></td><td class="num">{}</td><td class="num{gain}">{}</td><td class="num"><span{short}>{}</span>{low}</td><td class="num"><button class="btn sm" type="button" data-action="compare_open" data-id="{id}" data-from="products" aria-label="Compare supplier prices of {item}">⚖</button> <button class="btn sm" type="button" data-action="product_edit" data-id="{id}" aria-label="Edit {item}">✎</button></td></tr>"#,
            esc(&row.brand),
            esc(&row.label.pack_size),
            esc(&row.label.uom),
            row.stock.pack,
            // `p.mrp ? "₹" + fmtN(p.mrp) : "—"`.
            row.label
                .piece_rate()
                .map_or_else(|| "—".to_owned(), |mrp| format!("₹{}", fmt_rupees(mrp))),
            money_r(row.buy),
            // `avgCostOf(p)`: the average, else the buy price.
            money_r(
                fixture
                    .product_costs(role, row.product)
                    .map_or(row.buy, |(avg, _)| avg)
            ),
            money_r(row.sell),
            margin.unwrap_or("—"),
            stock_label(row.stock.pieces, row.stock.pack.into()),
            item = esc(&row.item),
            id = row.product,
        );
    }
    html + "</tbody></table></div>"
}

/// The ID of the form's box for a supplier's rate.
pub fn product_rate_box(supplier: PurchaseSupplierId) -> String {
    format!("product-rate-{}", supplier.index())
}

/// Add or Edit Product, or what it is asking.
fn form_dialog(fixture: &ConfirmationFixture, role: Role, state: &ProductsState) -> String {
    let Some(entry) = &state.form else {
        return String::new();
    };
    let (id, new) = entry.target();
    match state.ask {
        Some(ProductAsk::Supplier) => super::supplier_name_dialog(),
        Some(ProductAsk::Delete) => {
            // The product's own name, not one half typed over it.
            let saved = fixture.open_product_entry(role, id);
            super::confirm_dialog(
                &format!(
                    "Delete {}?",
                    saved.map_or_else(|_| entry.item.clone(), |p| p.item)
                ),
                "",
                "product_delete_close",
                r#"data-action="product_delete""#,
            )
        }
        None => guarded_modal_dirty(
            "🥤",
            if new { "Add Product" } else { "Edit Product" },
            "product_close",
            false,
            &product_form(fixture, role, state),
            "product",
            state.typed,
        ),
    }
}

/// The form alone, so a live price preview replaces just this fragment. As the HTML's boxes stand
/// in no form, Enter does nothing.
pub fn product_form(fixture: &ConfirmationFixture, role: Role, state: &ProductsState) -> String {
    let Some(form) = &state.form else {
        return String::new();
    };
    let pricing = form.pricing();
    let label = form.label.clone().unwrap_or_default();
    let typed = |text: &Option<String>, held: String| text.as_deref().map_or(held, esc);
    let reorder = typed(
        &state.reorder,
        form.reorder_level
            .map_or_else(String::new, |level| level.to_string()),
    );
    let pack = typed(
        &state.pack,
        form.packet_quantity.map_or(1, |p| p.get()).to_string(),
    );
    let mrp = typed(
        &state.mrp,
        label.mrp.map_or_else(|| "0".to_owned(), plain_rupees),
    );
    let delete = if form.target().1 {
        ""
    } else {
        r#"<button class="btn danger" type="button" style="margin-right:auto" data-drop data-action="product_delete_open">Delete</button>"#
    };
    format!(
        r#"<div id="product-form"><form data-action="product_save" data-payload="terms" data-live="product_preview" data-target="product-form" data-flush><button type="submit" disabled hidden aria-hidden="true" tabindex="-1"></button><div class="f2"><div><label>Item Name * <input class="inp" id="product-item" name="item" value="{}"></label></div><div><label>Company/Brand <input class="inp" id="product-brand" name="brand" value="{}"></label></div></div><div class="f3"><div><label>Pack Size <input class="inp" id="product-pack-size" name="pack_size" value="{}"></label></div><div><label>Unit <input class="inp" id="product-uom" name="uom" value="{}"></label></div><div><label>Pcs/Packet <input class="inp num" id="product-pack" name="pack" inputmode="numeric" value="{pack}"></label></div></div><div class="f3"><div><label>MRP ₹ <input class="inp num" id="product-mrp" name="mrp" inputmode="decimal" value="{mrp}"></label></div><div><label>Last Buy Price ₹ <input class="inp num" id="product-buy" name="buy" inputmode="decimal" value="{}"></label></div><div><label>Avg Cost ₹ <input class="inp num" id="product-avg" name="avg" inputmode="decimal" value="{avg}"></label></div></div><div class="f3"><div><label>Opening Stock Cost ₹ (FIFO) <input class="inp num" id="product-opening" name="opening" inputmode="decimal" value="{opening}" placeholder="auto (avg cost)"></label></div><div></div><div></div></div><div class="f3"><div><label>Margin ₹ <input class="inp num" id="product-margin" name="margin" inputmode="decimal" value="{}"></label></div><div><label>Sell Rate ₹ <input class="inp num" id="product-sell" name="sell" inputmode="decimal" value="{}"></label></div><div><label>Reorder Level (pkt) <input class="inp num" id="product-reorder" name="reorder" inputmode="numeric" value="{reorder}"></label></div></div><div class="f3"><div><label>GST % (blank = auto) <input class="inp num" id="product-gst" name="gst" inputmode="decimal" value="{gst}" placeholder="auto"></label></div><div><label>Cess % (blank = auto) <input class="inp num" id="product-cess" name="cess" inputmode="decimal" value="{cess}" placeholder="auto"></label></div><div><label>HSN / SAC (blank = auto) <input class="inp" id="product-hsn" name="hsn" value="{hsn}" placeholder="auto"></label></div></div><div class="help">Sell Rate = Last Buy Price + Margin. Margin % is figured from the Last Buy Price. Avg Cost auto-updates on goods receipt (weighted average) and is kept for reference only. GST/Cess/HSN left blank are auto by category (40% aerated · 5% juice/water/snacks/dairy · 18% soda).</div><hr class="sep"><div class="row" style="justify-content:space-between"><div class="sectit" style="margin:0">Supplier Buy Prices</div>{NEW_SUPPLIER}</div>{rates}<div class="help">Rates each supplier charges you — used in Compare &amp; Order Planner to find the cheapest.</div><div class="row" style="justify-content:flex-end;margin-top:12px">{delete}<button class="btn" type="button" data-drop data-action="product_close">Cancel</button><button class="btn primary" data-once type="submit">Save</button></div></form></div>"#,
        esc(&form.item),
        esc(&form.brand),
        esc(&label.pack_size),
        esc(&label.uom),
        plain_rupees(pricing.buy()),
        plain_rupees(pricing.margin()),
        plain_rupees(pricing.sell()),
        avg = esc(&state.extra.avg),
        opening = esc(&state.extra.opening),
        gst = esc(&state.extra.gst),
        cess = esc(&state.extra.cess),
        hsn = esc(&state.extra.hsn),
        rates = rates(fixture, role, form, &state.rates),
    )
}

/// One box per price column. What was typed stays; an untouched box follows the rate held now.
fn rates(
    fixture: &ConfirmationFixture,
    role: Role,
    form: &ProductEntry,
    typed: &HashMap<String, String>,
) -> String {
    let (id, new) = form.target();
    // A product not saved yet has no rate, only the columns.
    let Ok(held) = fixture.compare_supplier_prices(role, (!new).then_some(id)) else {
        return String::new();
    };
    let prices = held.rows.first().filter(|_| !new).map(|row| &row.prices);
    let mut html = String::from(r#"<div class="f3" style="margin-top:4px">"#);
    for (column, supplier) in held.suppliers.iter().enumerate() {
        let key = format!("s{}", supplier.id.index());
        let now = prices
            .and_then(|prices| prices[column])
            .map_or_else(String::new, plain_rupees);
        let edited = typed
            .get(&key)
            .zip(typed.get(&format!("was_{key}")))
            .filter(|(text, was)| text.trim() != was.trim());
        let (text, was) = edited.unwrap_or((&now, &now));
        let _ = write!(
            html,
            r#"<div><label>{} <input class="inp num" id="{}" name="{key}" inputmode="decimal" value="{}" placeholder="—"></label><input type="hidden" name="was_{key}" value="{}"></div>"#,
            esc(&supplier.name),
            product_rate_box(supplier.id),
            esc(text),
            esc(was),
        );
    }
    html + "</div>"
}
