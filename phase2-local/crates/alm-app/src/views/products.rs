//! Products: ALM_Business_Manager.html L7462–7580 (VIEWS.products) and the editProduct form
//! (L7582–7950: name, brand, Pack Size, Unit, Pcs/Packet, MRP, buy/sell and reorder, inline).
//! Rows, margin %, status and brand chips come from `product_list`; prices from
//! `ProductEntry::pricing`.
use std::fmt::Write as _;

use alm_core::Role;
use alm_core::confirmation::{
    ConfirmationFixture, ProductEntry, ProductEntryError, ProductList, StockStatus,
};

use super::widgets::live_search;
use super::{denied, money_r};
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
    let mut html = String::new();
    if let Some(form) = &state.form {
        html += &edit_form(
            form,
            state.pack.as_deref(),
            state.mrp.as_deref(),
            &state.extra,
        );
    }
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
    Ok(html + &rows(fixture, role, &list, state))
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
        let low = match row.status {
            StockStatus::Ok => "",
            StockStatus::Low | StockStatus::Out => r#" <span class="tag low">low</span>"#,
        };
        let _ = write!(
            html,
            r#"<tr><td><b>{}</b><div class="muted" style="font-size:11px">{}</div></td><td class="muted">{} {} × {}</td><td class="num">{}</td><td class="num">{}<div class="muted" style="font-size:10px">avg {}</div></td><td class="num">{}</td><td class="num">{}</td><td class="num"><span>{} pkt</span>{low}</td><td class="num"><button class="btn sm" data-action="product_edit" data-id="{}" aria-label="Edit {}">✎</button></td></tr>"#,
            esc(&row.item),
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
            row.margin_percent.as_deref().unwrap_or("—"),
            stock_label(row.stock.pieces, row.stock.pack.into()),
            row.product,
            esc(&row.item)
        );
    }
    html + "</tbody></table></div>"
}

/// The edit card alone, so a live price preview can replace just this fragment.
pub fn product_form(
    form: &ProductEntry,
    pack: Option<&str>,
    mrp: Option<&str>,
    extra: &ProductExtra,
) -> String {
    edit_form(form, pack, mrp, extra)
}

fn edit_form(
    form: &ProductEntry,
    pack: Option<&str>,
    mrp: Option<&str>,
    extra: &ProductExtra,
) -> String {
    let pricing = form.pricing();
    let reorder = form
        .reorder_level
        .map_or_else(String::new, |r| r.to_string());
    let pack = pack.map_or_else(
        || form.packet_quantity.map_or(1, |p| p.get()).to_string(),
        esc,
    );
    let label = form.label.clone().unwrap_or_default();
    // Blank means no MRP is set.
    let mrp = mrp.map_or_else(
        || label.mrp.map_or_else(String::new, |m| m.to_rupee_text()),
        esc,
    );
    // The HTML asks "Delete <item>?" before removing; the second press confirms.
    let delete = if form.target().1 {
        String::new()
    } else {
        format!(
            r#"<button class="btn danger" type="button" style="margin-right:auto" data-action="product_delete" data-q="ask" aria-label="Delete {0}">Delete</button><span class="help" data-delete-ask hidden>Delete {0}? <button class="btn sm danger" type="button" data-once data-action="product_delete" data-q="confirm">Yes, delete</button></span>"#,
            esc(&form.item)
        )
    };
    format!(
        r#"<div class="card" id="product-form" style="margin-bottom:14px" data-busy><h3>🥤 Product</h3><form data-action="product_save" data-payload="terms" data-live="product_preview" data-target="product-form"><div class="f2"><div><label>Item Name * <input class="inp" id="product-item" name="item" value="{}"></label></div><div><label>Company/Brand <input class="inp" id="product-brand" name="brand" value="{}"></label></div></div><div class="f3"><div><label>Pack Size <input class="inp" id="product-pack-size" name="pack_size" value="{}"></label></div><div><label>Unit <input class="inp" id="product-uom" name="uom" value="{}"></label></div><div><label>Pcs/Packet <input class="inp num" id="product-pack" name="pack" inputmode="numeric" value="{pack}"></label></div></div><div class="f3"><div><label>MRP ₹ <input class="inp num" id="product-mrp" name="mrp" inputmode="decimal" value="{mrp}"></label></div><div><label>Last Buy Price ₹ <input class="inp num" id="product-buy" name="buy" inputmode="decimal" value="{}"></label></div><div><label>Avg Cost ₹ <input class="inp num" id="product-avg" name="avg" inputmode="decimal" value="{avg}"></label></div></div><div class="f3"><div><label>Opening Stock Cost ₹ (FIFO) <input class="inp num" id="product-opening" name="opening" inputmode="decimal" value="{opening}" placeholder="auto (avg cost)"></label></div><div></div><div></div></div><div class="f3"><div><label>Margin ₹ <input class="inp num" id="product-margin" name="margin" inputmode="decimal" value="{}"></label></div><div><label>Sell Rate ₹ <input class="inp num" id="product-sell" name="sell" inputmode="decimal" value="{}"></label></div><div><label>Reorder Level (pkt) <input class="inp num" id="product-reorder" name="reorder" inputmode="numeric" value="{reorder}"></label></div></div><div class="f3"><div><label>GST % (blank = auto) <input class="inp num" id="product-gst" name="gst" inputmode="decimal" value="{gst}" placeholder="auto"></label></div><div><label>Cess % (blank = auto) <input class="inp num" id="product-cess" name="cess" inputmode="decimal" value="{cess}" placeholder="auto"></label></div><div><label>HSN / SAC (blank = auto) <input class="inp" id="product-hsn" name="hsn" value="{hsn}" placeholder="auto"></label></div></div><div class="help">Sell Rate = Last Buy Price + Margin. Margin % is figured from the Last Buy Price. Avg Cost auto-updates on goods receipt (weighted average) and is kept for reference only. GST/Cess/HSN left blank are auto by category (40% aerated · 5% juice/water/snacks/dairy · 18% soda).</div><div class="row" style="justify-content:flex-end">{delete}<button class="btn" type="button" data-drop data-action="product_close">Cancel</button><button class="btn primary" data-once type="submit">Save</button></div></form></div>"#,
        esc(&form.item),
        esc(&form.brand),
        esc(&label.pack_size),
        esc(&label.uom),
        pricing.buy().to_rupee_text(),
        pricing.margin().to_rupee_text(),
        pricing.sell().to_rupee_text(),
        avg = esc(&extra.avg),
        opening = esc(&extra.opening),
        gst = esc(&extra.gst),
        cess = esc(&extra.cess),
        hsn = esc(&extra.hsn),
    )
}
