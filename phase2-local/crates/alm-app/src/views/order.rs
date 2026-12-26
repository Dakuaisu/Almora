//! Order Planner: ALM_Business_Manager.html L10577–10925 (VIEWS.order, orderCheckout) and the PO
//! form's sheet paste (poForm paste, L6640–6760). Rows, suggestions, rates, cart total, checkout
//! and paste parsing come from `open_order_planner`, `OrderPlanner` and `parse_purchase_paste`.
use std::fmt::Write as _;

use alm_core::Role;
use alm_core::confirmation::order_planner::{OrderPlanRow, OrderPlanner, OrderPlannerError};
use alm_core::confirmation::{ConfirmationFixture, PurchaseDraft};

use super::widgets::search_popup;
use super::{denied, money_r};
use crate::gst_print::{esc, indian_digits};
use crate::quantity_display::stock_label;

#[derive(Clone, Debug)]
pub struct OrderState {
    pub planner: Option<OrderPlanner>,
    pub low_only: bool,
    /// "🏭 By Supplier" rather than "🏷 By Brand" (`orderMode`).
    pub by_supplier: bool,
    /// "Search item / brand…" (`orderQ2`).
    pub query: String,
    pub draft: Option<PurchaseDraft>,
    pub warnings: Vec<String>,
    /// Each row's Order Qty as typed (`ORDERQ`), kept while the list is drawn again.
    pub typed: std::collections::BTreeMap<u64, String>,
}

impl Default for OrderState {
    /// The HTML opens on By Brand, Low / Out only (`orderLowOnly = true`, `orderMode = "brand"`).
    fn default() -> Self {
        Self {
            planner: None,
            low_only: true,
            by_supplier: false,
            query: String::new(),
            draft: None,
            warnings: Vec::new(),
            typed: std::collections::BTreeMap::new(),
        }
    }
}

const NO_SUPPLIER_PRICE: &str = "— no supplier price —";

/// `a.localeCompare(b)` for group names: punctuation and symbols before digits before letters,
/// letters ignoring case first.
fn locale_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let key = |s: &str| -> Vec<(u8, String)> {
        s.chars()
            .map(|c| {
                let class = if c.is_alphabetic() {
                    2
                } else if c.is_numeric() {
                    1
                } else {
                    0
                };
                (class, c.to_lowercase().collect())
            })
            .collect()
    };
    key(a).cmp(&key(b)).then_with(|| b.cmp(a))
}

/// The groups the planner shows (`renderGroups`): rows filtered by Low / Out and the search,
/// grouped by brand (`company || "Other"`) or best supplier (`best || "— no supplier price —"`),
/// groups by name (`localeCompare`), rows by packets on hand, lowest first.
pub fn order_groups<'a>(
    fixture: &ConfirmationFixture,
    planner: &'a OrderPlanner,
    state: &OrderState,
) -> Vec<(String, Vec<(&'a OrderPlanRow, String)>)> {
    let brands: std::collections::HashMap<u64, String> = fixture
        .product_list(Role::Owner, "", None)
        .map(|list| {
            list.rows
                .into_iter()
                .map(|row| (row.product.value(), row.brand))
                .collect()
        })
        .unwrap_or_default();
    let needle = state.query.trim().to_lowercase();
    let mut groups: Vec<(String, Vec<(&OrderPlanRow, String)>)> = Vec::new();
    for row in planner.rows(state.low_only) {
        let brand = brands
            .get(&row.product.value())
            .cloned()
            .unwrap_or_default();
        if !needle.is_empty()
            && !row.item.to_lowercase().contains(&needle)
            && !brand.to_lowercase().contains(&needle)
        {
            continue;
        }
        let key = if state.by_supplier {
            row.best_supplier
                .as_ref()
                .map_or_else(|| NO_SUPPLIER_PRICE.to_owned(), |s| s.name.clone())
        } else if brand.is_empty() {
            "Other".to_owned()
        } else {
            brand.clone()
        };
        match groups.iter_mut().find(|(name, _)| *name == key) {
            Some((_, rows)) => rows.push((row, brand)),
            None => groups.push((key, vec![(row, brand)])),
        }
    }
    groups.sort_by(|a, b| locale_cmp(&a.0, &b.0));
    for (_, rows) in &mut groups {
        rows.sort_by(|a, b| a.0.stock.cmp_packets(b.0.stock));
    }
    groups
}

pub fn order_screen(
    fixture: &ConfirmationFixture,
    role: Role,
    state: &OrderState,
) -> Result<String, OrderPlannerError> {
    let opened;
    let planner = match &state.planner {
        Some(planner) => planner,
        None => match fixture.open_order_planner(role) {
            Ok(planner) => {
                opened = planner;
                &opened
            }
            Err(OrderPlannerError::AccessDenied) => return Ok(denied("Order Planner")),
            Err(error) => return Err(error),
        },
    };
    if role != Role::Owner {
        return Ok(denied("Order Planner"));
    }
    let cart = planner.cart();
    let mut html = format!(
        r#"<div class="card" style="margin-bottom:12px;display:flex;gap:14px;align-items:center;flex-wrap:wrap"><div style="font-weight:800">🛒 Cart: {} item{} · {}</div><div style="flex:1"></div><button class="btn primary" data-action="order_checkout">→ Create Purchase</button></div>"#,
        cart.len(),
        if cart.len() == 1 { "" } else { "s" },
        money_r(planner.cart_total()?)
    );
    if let Some(draft) = &state.draft {
        html += &draft_card(draft, &state.warnings);
    }
    if !cart.is_empty() {
        html += r#"<div class="card" style="margin-bottom:12px"><div class="sectit">Cart</div><div class="tbl-wrap"><table><thead><tr><th>Item</th><th class="num">Qty</th><th class="num">Rate</th><th>Supplier</th><th></th></tr></thead><tbody>"#;
        for line in cart {
            let _ = write!(
                html,
                r#"<tr><td><b>{}</b></td><td class="num"><form data-action="order_qty" data-payload="terms" class="row" style="justify-content:flex-end"><input type="hidden" name="product" value="{}"><input class="inp num" name="qty" inputmode="numeric" aria-label="Cart quantity {}" value="{}" style="width:80px"><button class="btn sm" type="submit">Set</button></form></td><td class="num">{}</td><td>{}</td><td><button class="x" data-action="order_remove" data-id="{}" aria-label="Remove {}">×</button></td></tr>"#,
                esc(&line.item),
                line.product,
                esc(&line.item),
                line.quantity,
                money_r(line.unit_rate),
                esc(line.best_supplier.as_ref().map_or("—", |s| s.name.as_str())),
                line.product,
                esc(&line.item)
            );
        }
        html += "</tbody></table></div></div>";
    }
    let on = |yes: bool| if yes { "pill on" } else { "pill" };
    let _ = write!(
        html,
        r#"<div class="row" style="margin-bottom:12px"><button class="{}" type="button" data-action="order_mode" data-q="brand">🏷 By Brand</button><button class="{}" type="button" data-action="order_mode" data-q="supplier">🏭 By Supplier</button><span style="width:8px"></span><button class="{}" type="button" data-action="order_low" data-q="on">Low / Out only</button><button class="{}" type="button" data-action="order_low" data-q="off">All products</button><form class="search" style="flex:1;min-width:180px" data-action="order_search" data-payload="terms" data-live="order_search_live" data-target="order-groups" data-flush><span class="si">🔍</span><input id="order-search" class="inp" name="q" placeholder="Search item / brand…" aria-label="Search item or brand" value="{}" autocomplete="off"></form></div>"#,
        on(!state.by_supplier),
        on(state.by_supplier),
        on(state.low_only),
        on(!state.low_only),
        esc(&state.query)
    );
    html += &order_groups_html(fixture, planner, state);
    Ok(html)
}

fn draft_card(draft: &PurchaseDraft, warnings: &[String]) -> String {
    let supplier = draft.supplier.as_ref().map_or("", |s| s.name.as_str());
    let date = draft.date.map_or_else(String::new, |d| d.to_string());
    let mut html = format!(
        r#"<div class="card" style="margin-bottom:12px"><div class="sectit">New Purchase Order</div><form data-action="order_po" data-payload="terms"><div class="f3"><div class="autobox"><label for="order-supplier">Supplier *</label><input id="order-supplier" class="inp" role="combobox" aria-autocomplete="list" aria-expanded="false" aria-controls="order-supplier-list" name="supplier" data-search="order_supplier_search" placeholder="Supplier…" autocomplete="off" value="{}">{}</div><div><label>Order date <input class="inp" type="date" name="date" value="{date}"></label></div><div><label>Note <input class="inp" name="note" value="{}"></label></div></div><div class="tbl-wrap"><table><thead><tr><th>Item</th><th class="num">Order Qty</th><th class="num">Rate</th></tr></thead><tbody>"#,
        esc(supplier),
        search_popup("order-supplier-list", "Supplier"),
        esc(&draft.note)
    );
    for line in &draft.items {
        let _ = write!(
            html,
            r#"<tr><td>{}</td><td class="num">{}</td><td class="num">{}</td></tr>"#,
            esc(&line.item),
            line.ordered,
            money_r(line.rate)
        );
    }
    html += r#"</tbody></table></div><div class="field"><label>Paste from the supplier's sheet <textarea class="inp" name="paste" rows="3" placeholder="Select rows in the sheet, copy, paste here"></textarea></label></div>"#;
    for warning in warnings {
        let _ = write!(
            html,
            r#"<div class="help" role="alert">⚠ {}</div>"#,
            esc(warning)
        );
    }
    html + r#"<div class="row" style="justify-content:flex-end"><button class="btn" type="button" data-action="order_discard">Discard</button><button class="btn" type="submit" name="intent" value="paste">Fill from paste</button><button class="btn primary" type="submit" name="intent" value="save">Save Purchase Order</button></div></form></div>"#
}

/// The planner's list (`#order-groups`), replaced alone as the search is typed (`renderGroups`).
/// One form holds every row: each Order Qty reaches Rust as it is typed (`order_typed`), and
/// ＋ Add and ➕ Add all send them too.
pub fn order_groups_html(
    fixture: &ConfirmationFixture,
    planner: &OrderPlanner,
    state: &OrderState,
) -> String {
    let cart = planner.cart();
    let groups = order_groups(fixture, planner, state);
    let mut html = String::from(
        r#"<div id="order-groups"><form data-action="order_add" data-payload="terms" data-live="order_typed" data-target="order-typed" data-flush><button type="submit" disabled hidden aria-hidden="true" tabindex="-1"></button><span id="order-typed" hidden></span>"#,
    );
    if groups.is_empty() {
        let _ = write!(
            html,
            r#"<div class="card"><div class="empty"><div class="big">✅</div>{}</div></div>"#,
            if state.low_only {
                "Nothing low right now — switch to All products to order anyway."
            } else {
                "No items match."
            }
        );
    }
    let icon = if state.by_supplier { "🏭" } else { "🏷" };
    for (name, rows) in &groups {
        let _ = write!(
            html,
            r#"<div class="card" style="margin-bottom:14px"><div class="row" style="justify-content:space-between;margin-bottom:8px"><div class="sectit" style="margin:0">{icon} {} · {}</div><button class="btn sm" type="submit" name="add" value="group:{}">➕ Add all</button></div><div class="tbl-wrap"><table><thead><tr><th>Item</th><th class="num">Stock</th><th class="num">Reorder</th><th class="num">Suggest</th><th class="num">Rate ₹</th><th>Order Qty</th><th class="num">Add</th></tr></thead><tbody>"#,
            esc(name),
            rows.len(),
            esc(name)
        );
        for (row, brand) in rows {
            let in_cart = cart.iter().any(|line| line.product == row.product);
            // By Brand: the best supplier and rate under the name, else the brand.
            let sub = match (&row.best_supplier, state.by_supplier) {
                (Some(best), false) => {
                    format!("best: {} @ {}", esc(&best.name), money_r(row.unit_rate))
                }
                _ => esc(brand),
            };
            let add = if in_cart {
                r#"<span class="tag ok">in cart</span>"#.to_owned()
            } else {
                format!(
                    r#"<span class="row" style="justify-content:flex-end;flex-wrap:nowrap"><input id="order-qty-{0}" class="inp num" name="qty_{0}" placeholder="{1}" value="{2}" inputmode="numeric" aria-label="Order quantity {3}" style="width:80px"><button class="btn sm" type="submit" name="add" value="{0}" title="Add to cart" aria-label="Add {3} to cart">➕</button></span>"#,
                    row.product,
                    row.suggested_quantity,
                    esc(state
                        .typed
                        .get(&row.product.value())
                        .map_or("", String::as_str)),
                    esc(&row.item)
                )
            };
            let _ = write!(
                html,
                r#"<tr{}><td><b>{}</b><div class="muted" style="font-size:11px">{sub}</div></td><td class="num{}">{}</td><td class="num">{}</td><td class="num" style="font-weight:700;color:var(--accent)">{} pkt</td><td class="num">{}</td><td colspan="2" class="num">{add}</td></tr>"#,
                if in_cart {
                    r#" style="background:var(--good-bg)""#
                } else {
                    ""
                },
                esc(&row.item),
                if row.stock.pieces <= 0 { " neg" } else { "" },
                stock_label(row.stock.pieces, row.stock.pack.into()),
                indian_digits(u64::from(row.reorder_level)),
                row.suggested_quantity,
                money_r(row.unit_rate),
            );
        }
        html += "</tbody></table></div></div>";
    }
    html += "</form></div>";
    html
}
