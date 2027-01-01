//! Stock: ALM_Business_Manager.html L8046–8180 (VIEWS.stock), L1339–1395 (showLots) and
//! L8184–8264 (adjustStock: the Adjust dialog of a stock row).
//! Status, counts and FIFO value come from the account's projection (`stock_view`); lots are
//! read from the authority on demand (`open_stock_lots`).
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::num::NonZeroU64;

use alm_core::confirmation::{
    ConfirmationError, ConfirmationFixture, StockCounts, StockLotsError, StockStatus,
};
use alm_core::projection::{ProjectedStock, ProjectionSnapshot, StockView};
use alm_core::{ProductId, Role};

use super::widgets::live_search;
use super::{denied, kpi, money_r};
use crate::gst_print::{esc, indian_digits};
use crate::quantity_display::{packet_ratio, signed_packets, stock_label};

#[derive(Clone, Debug, Default)]
pub struct StockState {
    pub query: String,
    pub low_only: bool,
    pub lots: Option<ProductId>,
    /// The product whose Adjust dialog is open.
    pub adjust: Option<ProductId>,
    /// The Adjustment Log is open.
    pub log: bool,
}

fn reason_text(reason: Option<alm_core::confirmation::StockCountReason>) -> &'static str {
    use alm_core::confirmation::StockCountReason as R;
    match reason {
        None => "",
        Some(R::CountCorrection) => "Count correction",
        Some(R::DamageOrLeakage) => "Damage / leakage",
        Some(R::Expired) => "Expired",
        Some(R::TheftOrUnknown) => "Theft / unknown",
        Some(R::OwnUseOrSample) => "Own use / sample",
        Some(R::Other) => "Other",
    }
}

/// `showAdjustLog` (HTML L8266-8303): every physical-count correction, newest first, at most
/// 300: by date, then the last saved first across products. A count from before the save order
/// was kept comes after the day's others, by its place in its product's list.
pub fn adjust_log(book: &alm_core::projection::book::OwnerBook) -> String {
    let mut rows = Vec::new();
    for product in &book.products {
        let item = product
            .details
            .as_ref()
            .map_or_else(|| product.id.to_string(), |d| d.item.clone());
        for (index, count) in product.counts.iter().enumerate() {
            let pieces = product.count_pieces.get(index).copied().flatten();
            rows.push((count.date, index, item.clone(), count.clone(), pieces));
        }
    }
    rows.sort_by(|a, b| {
        (b.0.to_string().cmp(&a.0.to_string()))
            .then(b.3.seq.cmp(&a.3.seq))
            .then(b.1.cmp(&a.1))
    });
    let mut html = String::from(
        r#"<div class="help" style="margin-bottom:8px">Every physical-count correction, newest first. This history is permanent — it never merges or disappears.</div><div class="tbl-wrap tbl-dates" style="max-height:60vh"><table><thead><tr><th>Date</th><th>Item</th><th class="num">±Pkt</th><th class="num">Change</th><th>Reason</th><th>Note</th></tr></thead><tbody>"#,
    );
    if rows.is_empty() {
        html += r#"<tr><td colspan="6"><div class="empty">No adjustments yet</div></td></tr>"#;
    }
    for (date, _, item, count, pieces) in rows.into_iter().take(300) {
        // `fmtN` packets (L8269-8275): 15 pieces of 6-packs are -2.5. Counts from before
        // pieces were recorded are whole packets.
        let (from, to, delta, pack) = match pieces {
            Some((from, to, pack)) => (
                from,
                to,
                to - from,
                NonZeroU64::new(u64::from(pack)).unwrap_or(NonZeroU64::MIN),
            ),
            None => (count.from, count.to, count.delta, NonZeroU64::MIN),
        };
        let (from, to, delta) = (
            signed_packets(from, pack),
            signed_packets(to, pack),
            (delta, signed_packets(delta, pack)),
        );
        let (class, sign) = if delta.0 > 0 {
            ("pos", "+")
        } else {
            ("neg", "")
        };
        let _ = write!(
            html,
            r#"<tr><td>{}</td><td>{}</td><td class="num {class}">{sign}{}</td><td class="num muted">{from} → {to}</td><td>{}</td><td class="muted">{}</td></tr>"#,
            date.display(),
            esc(&item),
            delta.1,
            reason_text(count.reason),
            esc(count.note.as_deref().unwrap_or("")),
        );
    }
    html += "</tbody></table></div>";
    super::modal("🧾", "Adjustment Log", "stock_log_close", true, &html)
}

/// `counts` are the Purchased, Sold and Fridge of each product, by id.
pub fn stock_screen(
    projected: &ProjectionSnapshot,
    fixture: &ConfirmationFixture,
    role: Role,
    state: &StockState,
    counts: &BTreeMap<u64, StockCounts>,
) -> Result<String, StockLotsError> {
    let Ok(list) = projected.stock_view_with_inventory(fixture, role, &state.query, state.low_only)
    else {
        return Ok(denied("Stock"));
    };
    let mut html = super::products::duplicate_notice(&fixture.duplicate_product_names());
    html += r#"<div class="kpis" style="margin-bottom:14px">"#;
    // DEC-034: stock value is the Owner's.
    if role == Role::Owner {
        let value = list.value.map_or_else(|| "Unknown".to_owned(), money_r);
        html += &kpi("b", "Stock Value", &value, "at FIFO lot cost", "🏬");
    }
    html += &kpi(
        "a",
        "SKUs in stock",
        &list.in_stock.to_string(),
        &format!("of {}", list.skus),
        "📦",
    );
    html += &kpi(
        "w",
        "Low Stock",
        &list.low.to_string(),
        "need reorder soon",
        "⚠️",
    );
    html += &kpi(
        "r",
        "Out of Stock",
        &list.out.to_string(),
        "reorder now",
        "🛑",
    );
    let pill = if state.low_only { "pill on" } else { "pill" };
    html += "</div>";
    html += &live_search(
        "stock",
        [r#" style="margin-bottom:12px""#, "flex:1"],
        "Search item…",
        "Search item",
        &state.query,
    );
    let _ = write!(
        html,
        r#"<button class="{pill}" type="submit" name="low" value="toggle">⚠️ Low/Out only</button></form>"#
    );
    html += &rows(&list, fixture, role, state, counts);
    // A dialog is of a product the search may have left out meanwhile.
    let name = |id: ProductId| {
        projected
            .stock
            .iter()
            .find(|row| row.product == id.value())
            .map_or("Product", |row| row.item.as_str())
    };
    if state.log
        && role == Role::Owner
        && let Some(owner) = &projected.owner
    {
        html += &adjust_log(&owner.book);
    }
    if let Some(id) = state.lots {
        let lots = fixture.open_stock_lots(role, id)?;
        // showLots (L1339-1395): an old lot's source and first pieces are "—".
        let mut body = String::from(
            r#"<div class="help" style="margin-bottom:8px">Oldest stock sells first (FIFO). Each new bill freezes its cost from these lots — e.g. 10 left @ ₹480 then 10 received @ ₹460: the next 10 sold cost ₹480 each, the following ones ₹460.</div><div class="tbl-wrap tbl-dates" style="max-height:48vh"><table><thead><tr><th>Received</th><th>From</th><th class="num">Bought</th><th class="num">Left</th><th class="num">Rate ₹</th><th class="num">Value</th></tr></thead><tbody>"#,
        );
        if lots.rows.is_empty() {
            body += r#"<tr><td colspan="6"><div class="empty"><div class="big">📭</div>No unsold lots</div></td></tr>"#;
        }
        let quantities = fixture.stock_lot_quantities(role, id)?;
        let origins = fixture.stock_lot_origins(role, id)?;
        for ((lot, quantity), origin) in lots.rows.iter().zip(quantities).zip(origins) {
            let _ = write!(
                body,
                r#"<tr><td>{}</td><td class="muted">{}</td><td class="num">{}</td><td class="num" style="font-weight:800">{}</td><td class="num">{}</td><td class="num">{}</td></tr>"#,
                lot.date
                    .map_or_else(|| "Opening".to_owned(), alm_core::BillDate::display),
                esc(origin.from.as_deref().unwrap_or("—")),
                origin.bought.map_or_else(
                    || "—".to_owned(),
                    |bought| stock_label(bought.pieces, bought.pack.into())
                ),
                stock_label(quantity.pieces, quantity.pack.into()),
                lot.unit_cost.map_or_else(|| "—".to_owned(), money_r),
                lot.value.map_or_else(|| "—".to_owned(), money_r)
            );
        }
        let _ = write!(
            body,
            r#"</tbody></table></div><div class="row" style="justify-content:flex-end;margin-top:10px;font-weight:700">On hand {} pkt · FIFO value {}</div>"#,
            fixture.product_stock_quantity(role, id).map_or_else(
                || "—".to_owned(),
                |stock| signed_packets(stock.pieces, stock.pack.into()),
            ),
            lots.total_value
                .map_or_else(|| "Unknown".to_owned(), money_r)
        );
        html += &super::modal(
            "📅",
            &format!("Stock Lots — {}", name(id)),
            "stock_lots_close",
            true,
            &body,
        );
    }
    if let Some(id) = state.adjust {
        html += &adjust(fixture, role, name(id), id)?;
    }
    Ok(html)
}

/// The list alone, drawn again as the search is typed.
pub fn stock_list(
    projected: &ProjectionSnapshot,
    fixture: &ConfirmationFixture,
    role: Role,
    state: &StockState,
    counts: &BTreeMap<u64, StockCounts>,
) -> Result<String, ConfirmationError> {
    let list = projected.stock_view_with_inventory(fixture, role, &state.query, state.low_only)?;
    Ok(rows(&list, fixture, role, state, counts))
}

fn rows(
    list: &StockView<'_>,
    fixture: &ConfirmationFixture,
    role: Role,
    state: &StockState,
    counts: &BTreeMap<u64, StockCounts>,
) -> String {
    let mut html = format!(
        r#"<div id="stock-list" class="tbl-wrap" style="max-height:56vh" data-list="{} {}"><table><thead><tr><th>Item</th><th class="num">Purchased</th><th class="num">Sold</th><th class="num">Fridge</th><th class="num">On Hand</th><th class="num">Reorder</th><th>Status</th><th class="num">Actions</th></tr></thead><tbody>"#,
        state.low_only,
        esc(&state.query)
    );
    if list.rows.is_empty() {
        html += r#"<tr><td colspan="8"><div class="empty">🏬<br>No items</div></td></tr>"#;
    }
    for (row, status) in &list.rows {
        let quantity = fixture
            .product_stock_quantity(role, ProductId::new(row.product))
            .map_or_else(
                || "—".to_owned(),
                |stock| stock_label(stock.pieces, stock.pack.into()),
            );
        let counted = counts.get(&row.product).copied().unwrap_or_default();
        html += &stock_row((row, *status), role, &quantity, counted);
    }
    html + "</tbody></table></div>"
}

fn stock_row(
    (row, status): (&ProjectedStock, StockStatus),
    role: Role,
    quantity: &str,
    counts: StockCounts,
) -> String {
    let (class, label) = match status {
        StockStatus::Out => ("out", "OUT"),
        StockStatus::Low => ("low", "LOW"),
        StockStatus::Ok => ("ok", "OK"),
    };
    let lots = match role {
        Role::Owner => format!(
            r#"<button class="btn sm" data-action="stock_lots" data-id="{}">📅 Lots</button> "#,
            row.product
        ),
        Role::Manager => String::new(),
    };
    format!(
        r#"<tr><td><b>{}</b><div class="muted" style="font-size:11px">{}</div></td><td class="num">{}</td><td class="num">{}</td><td class="num">{}</td><td class="num" style="font-weight:800">{quantity}</td><td class="num">{}</td><td><span class="tag {class}">{label}</span></td><td class="num">{lots}<button class="btn sm" data-action="stock_adjust" data-id="{id}">Adjust</button></td></tr>"#,
        esc(&row.item),
        esc(&row.brand),
        packet_ratio(counts.purchased),
        packet_ratio(counts.sold),
        counts.fridge,
        indian_digits(u64::from(row.reorder_level)),
        id = row.product
    )
}

/// `adjustStock`: set the counted on-hand and the fridge display; the difference goes to the
/// permanent adjustment log with a reason.
fn adjust(
    fixture: &ConfirmationFixture,
    role: Role,
    name: &str,
    id: ProductId,
) -> Result<String, StockLotsError> {
    let count = fixture
        .open_physical_count(role, id)
        .map_err(|_| StockLotsError::ProductNotFound)?;
    let pack = NonZeroU64::new(u64::from(count.pack)).ok_or(StockLotsError::ProductNotFound)?;
    let mut reasons = String::new();
    for (code, label) in [
        ("count", "Count correction"),
        ("damage", "Damage / leakage"),
        ("expired", "Expired"),
        ("theft", "Theft / unknown"),
        ("own-use", "Own use / sample"),
        ("other", "Other"),
    ] {
        let _ = write!(reasons, r#"<option value="{code}">{label}</option>"#);
    }
    let quantities = if count.pack > 1 {
        format!(
            r#"<div class="f2"><div><label>Full packets <input class="inp num" name="counted" inputmode="numeric" value="{on_hand}"></label></div><div><label>Loose pieces <input class="inp num" name="loose" inputmode="numeric" value=""></label></div></div><div class="help">Leave Loose pieces blank to keep the current loose count. If you change Full packets, enter Loose pieces (0 if none).</div><div><label>In Fridge (display) <input class="inp num" name="fridge" inputmode="numeric" value="{fridge}"></label></div>"#,
            on_hand = count.on_hand,
            fridge = count.fridge,
        )
    } else {
        format!(
            r#"<div class="f2"><div><label>Set actual on-hand (physical count) <input class="inp num" name="counted" inputmode="numeric" value="{on_hand}"></label></div><div><label>In Fridge (display) <input class="inp num" name="fridge" inputmode="numeric" value="{fridge}"></label></div></div>"#,
            on_hand = count.on_hand,
            fridge = count.fridge,
        )
    };
    let body = format!(
        r#"<form data-action="stock_count" data-payload="terms"><p class="help" style="margin-bottom:12px">Current on-hand: <b>{shown}</b>{suffix}. Set the counted quantity — the difference is saved to the permanent adjustment log with a reason.</p><input type="hidden" name="product" value="{id}"><input type="hidden" name="on_hand" value="{on_hand}"><input type="hidden" name="on_hand_pieces" value="{on_hand_pieces}"><input type="hidden" name="pack" value="{pack}">{quantities}<div class="f2"><div><label>Reason <select class="inp" name="reason">{reasons}</select></label></div><div><label>Note <input class="inp" name="note" placeholder="optional note"></label></div></div><div class="row" style="justify-content:flex-end;margin-top:12px"><button class="btn" type="button" data-action="stock_adjust_close">Cancel</button><button class="btn primary" data-once type="submit">Save</button></div></form>"#,
        shown = stock_label(count.on_hand_pieces, pack),
        suffix = if count.pack > 1 { "" } else { " packets" },
        id = id.value(),
        on_hand = count.on_hand,
        on_hand_pieces = count.on_hand_pieces,
        pack = count.pack,
    );
    Ok(super::guarded_modal(
        "🔧",
        &format!("Adjust — {name}"),
        "stock_adjust_close",
        false,
        &body,
        "stock_adjust",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alm_core::Money;
    use alm_core::projection::OwnerValues;

    fn projected_row() -> ProjectedStock {
        ProjectedStock {
            product: 1,
            item: "Synthetic item".into(),
            brand: "Synthetic brand".into(),
            on_hand: 9,
            reorder_level: 4,
        }
    }

    /// D5: counts from before the save order was kept sort as they did, by date and then by
    /// their place in their product's list.
    #[test]
    fn an_adjust_log_from_before_the_save_order_lists_a_day_by_each_items_list() {
        let mut fixture = alm_core::confirmation::demo_fixture::fixture().unwrap();
        for (product, counted) in [(1, "49"), (2, "38"), (2, "41")] {
            let input = alm_core::confirmation::PhysicalCountInput {
                product: ProductId::new(product),
                counted,
                loose: Some("0"),
                on_hand_pieces: None,
                pack: None,
                fridge: None,
                date: alm_core::BillDate::new(2025, 4, 30).unwrap(),
                reason: None,
                note: None,
            };
            fixture.submit_physical_count(Role::Owner, input).unwrap();
        }
        let cashbook = alm_core::confirmation::manual_cashbook::ManualCashBook::default();
        let mut book = fixture.owner_book(Role::Owner, &cashbook).unwrap();
        for count in book.products.iter_mut().flat_map(|p| &mut p.counts) {
            count.seq = None;
        }
        let html = adjust_log(&book);
        let at = |change: &str| {
            html.find(change)
                .unwrap_or_else(|| panic!("{change}: {html}"))
        };
        let (lime, soda, again) = (at("50 → 49"), at("40 → 38"), at("38 → 41"));
        assert!(again < lime && lime < soda, "{html}");
    }

    #[test]
    fn manager_stock_row_shows_loose_pieces_without_costs_or_lots() {
        let row = projected_row();
        let quantity = stock_label(93, NonZeroU64::new(10).unwrap());

        let html = stock_row(
            (&row, StockStatus::Ok),
            Role::Manager,
            &quantity,
            StockCounts::default(),
        );

        assert!(html.contains(">9 + 3pc</td>"), "{html}");
        assert!(
            !html.contains("stock_lots") && !html.contains('₹'),
            "{html}"
        );
        assert!(html.contains("stock_adjust"), "{html}");
    }

    #[test]
    fn manager_stock_screen_keeps_whole_packets_and_hides_owner_values() {
        let projected = ProjectionSnapshot {
            stock: vec![projected_row()],
            owner: Some(OwnerValues {
                stock_value: Some(Money::from_minor_units(123_400)),
                ..OwnerValues::default()
            }),
            ..ProjectionSnapshot::default()
        };
        let fixture =
            ConfirmationFixture::new(ProductId::new(1), 9, Money::from_minor_units(100)).unwrap();

        let counts = fixture.stock_counts(Role::Manager).unwrap();
        let html = stock_screen(
            &projected,
            &fixture,
            Role::Manager,
            &StockState::default(),
            &counts,
        )
        .unwrap();

        assert!(html.contains(">9</td>"), "{html}");
        assert!(
            !html.contains("Stock Value") && !html.contains("stock_lots"),
            "{html}"
        );
        assert!(!html.contains('₹') && !html.contains("1,234"), "{html}");
    }
}
