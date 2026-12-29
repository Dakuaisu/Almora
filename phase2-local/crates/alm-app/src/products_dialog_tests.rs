//! The supplier price comparison (ALM_Business_Manager.html L7835-7920), the product form
//! (L7582-7833) and the notice on names two products share (L7447-7461).
use std::collections::HashMap;
use std::sync::Mutex;

use serde_json::{Value, json};

use alm_core::confirmation::ConfirmationFixture;
use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::{Money, ProductId, Role};
use alm_sync::{Intent, RequestId, SalesAuthority as _};

use crate::billing_tests::day;
use crate::compare::{
    compare_close, compare_open, price_supplier_add, price_supplier_ask, price_supplier_close,
    supplier_quotes,
};
use crate::counter_dashboard_tests::{cmd, dialog};
use crate::ipc::IpcId;
use crate::products::{
    Form, product_close, product_delete, product_delete_close, product_delete_open, product_edit,
    product_new, product_preview, product_save,
};
use crate::screen_tests::Root;
use crate::{AppState, Trial};

const LIME: ProductId = ProductId::new(1);
const SODA: ProductId = ProductId::new(2);
/// The first product a test adds.
const NEW: ProductId = ProductId::new(3);

fn shop(root: &Root) -> AppState {
    Mutex::new(Trial::open(&root.0, Some(day())).unwrap())
}

fn map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

fn id(product: ProductId) -> IpcId {
    serde_json::from_value(json!(product.value().to_string())).unwrap()
}

fn edit(state: &AppState, product: ProductId) -> String {
    product_edit(cmd(state, "product_edit"), id(product)).unwrap()
}

fn compare(state: &AppState, product: &str, from: &str) -> Result<String, String> {
    compare_open(cmd(state, "compare_open"), product.into(), from.into())
}

/// The value a box named `name` was drawn with.
fn value_of<'a>(html: &'a str, name: &str) -> &'a str {
    let tag = html
        .split("<input ")
        .find(|tag| tag.contains(&format!(r#" name="{name}""#)))
        .unwrap_or_else(|| panic!("no box {name}: {html}"));
    let value = tag.split_once(r#"value=""#).unwrap().1;
    &value[..value.find('"').unwrap()]
}

/// The open form as the page sends it, with `typed` in its boxes.
fn sent(html: &str, typed: &[(&str, &str)]) -> Form {
    let mut fields = serde_json::Map::new();
    for tag in html.split("<input ").skip(1) {
        let Some((_, name)) = tag.split_once(r#"name=""#) else {
            continue;
        };
        let name = &name[..name.find('"').unwrap()];
        fields.insert(name.into(), value_of(html, name).into());
    }
    for (name, text) in typed {
        fields.insert((*name).into(), Value::from(*text));
    }
    serde_json::from_value(Value::Object(fields)).unwrap()
}

/// Adds a product no supplier has a rate for yet.
fn add(state: &AppState, item: &str, buy: &str, sell: &str) -> ProductId {
    let html = product_new(cmd(state, "product_new")).unwrap();
    let typed = [("item", item), ("buy", buy), ("sell", sell)];
    product_save(cmd(state, "product_save"), sent(&html, &typed)).unwrap();
    let trial = state.lock().unwrap();
    let list = trial.posted.product_list(Role::Owner, item, None).unwrap();
    list.rows[0].product
}

fn rates(trial: &Trial, product: ProductId) -> Vec<Option<i64>> {
    let held = trial
        .authority
        .compare_supplier_prices(Role::Owner, Some(product))
        .unwrap();
    held.rows[0]
        .prices
        .iter()
        .map(|rate| rate.map(Money::minor_units))
        .collect()
}

fn elsewhere(trial: &mut Trial, request: &str, intent: &Intent) {
    let request = RequestId::new(request).unwrap();
    trial
        .authority
        .submit(Role::Owner, &request, intent)
        .unwrap();
}

#[test]
fn one_comparison_opens_from_products_a_row_and_suppliers() {
    let root = Root::new("compare-open");
    let state = shop(&root);
    let tonic = add(&state, "Tonic", "20", "30").to_string();
    let products = state.lock().unwrap().render("products").unwrap();
    assert!(products.contains(r#"data-action="compare_open" data-id="" data-from="products">⚖️ Compare Suppliers</button>"#), "{products}");
    assert!(products.contains(&format!(r#"data-action="compare_open" data-id="{tonic}" data-from="products" aria-label="Compare supplier prices of Tonic">⚖</button>"#)), "{products}");
    let suppliers = state.lock().unwrap().render("suppliers").unwrap();
    assert!(suppliers.contains(r#"data-action="compare_open" data-id="" data-from="suppliers">⚖️ Compare Prices</button>"#), "{suppliers}");
    assert_eq!(dialog(&suppliers), "", "closed until it is asked for");

    for from in ["products", "suppliers"] {
        let html = compare(&state, "", from).unwrap();
        assert!(html.contains(&format!(r#"data-tab="{from}""#)), "{html}");
        let all = dialog(&html);
        for part in [
            r#"<div class="modal lg" role="dialog" aria-modal="true" aria-label="Supplier Price Comparison"><h3>⚖️ Supplier Price Comparison"#,
            "Edit any supplier's buy rate — saved automatically. Green = cheapest.",
            r#"data-action="price_supplier_ask">＋ Supplier</button>"#,
            r#"<tr><th>Product</th><th class="num">Our Buy</th><th class="num">Synthetic Wholesale</th><th class="num">Synthetic Depot</th><th class="num">Best</th></tr>"#,
            "<b>Synthetic Lime</b>",
            r#"<span class="tag ok">Synthetic Wholesale ₹69</span>"#,
        ] {
            assert!(all.contains(part), "{part}: {all}");
        }
        assert!(!all.contains("Tonic"), "no supplier has a rate: {all}");
        assert!(!all.contains("<button class=\"btn primary\""), "no Save");
        let closed = compare_close(cmd(&state, "compare_close")).unwrap();
        assert!(closed.contains(&format!(r#"data-tab="{from}""#)));
        assert_eq!(dialog(&closed), "");
    }

    // A row's ⚖ lists its product even before a supplier has a rate for it.
    let html = compare(&state, &tonic, "products").unwrap();
    let one = dialog(&html);
    assert!(one.contains("⚖️ Supplier Prices — Tonic"), "{one}");
    assert!(
        one.contains(&format!(r#"<span id="price-{tonic}-best">—</span>"#)),
        "{one}"
    );
    assert!(!one.contains("Synthetic Lime"));
    // Another screen draws nothing of it, and going there closes it.
    let mut trial = state.into_inner().unwrap();
    assert_eq!(dialog(&trial.render("suppliers").unwrap()), "");
    let state = Mutex::new(trial);
    crate::commands::screen(cmd(&state, "screen"), "stock".into()).unwrap();
    assert!(state.lock().unwrap().compare.is_none());
    assert!(compare(&state, "", "stock").is_err());
    assert!(compare(&state, "99", "products").is_err());
}

#[test]
fn a_cell_is_saved_when_it_is_left_and_says_so() {
    let root = Root::new("compare-cell");
    let state = shop(&root);
    assert_eq!(add(&state, "Tonic", "20", "30"), NEW);
    let html = compare(&state, "3", "products").unwrap();
    let cell = r#"<form id="price-3-0-form" data-live="supplier_quotes" data-payload="terms" data-target="compare-said" data-leave data-flush><input type="hidden" name="product" value="3"><input type="hidden" name="was_s0" value=""><input class="inp num" id="price-3-0" name="s0""#;
    assert!(dialog(&html).contains(cell), "{html}");
    let leave = |typed: &str, was: &str| {
        supplier_quotes(
            cmd(&state, "supplier_quotes"),
            map(&[("product", "3"), ("s0", typed), ("was_s0", was)]),
        )
    };
    // The first rate of a product, typed in the comparison.
    let row = leave("38.50", "").unwrap();
    assert_eq!(
        rates(&state.lock().unwrap(), NEW),
        [Some(3_850), None],
        "{row}"
    );
    for part in [
        r#"<div id="compare-said" class="help pos" role="status" style="margin-bottom:8px">Tonic — Synthetic Wholesale saved ✓</div>"#,
        r#"<input type="hidden" name="was_s0" value="38.5">"#,
        r#"color:var(--good);font-weight:800" value="38.5""#,
        r#"<span id="price-3-best"><span class="tag ok">Synthetic Wholesale ₹38.5</span></span>"#,
    ] {
        assert!(row.contains(part), "{part}: {row}");
    }
    assert!(!row.contains("<table") && !row.contains("<tr"), "{row}");
    // Left as it was: nothing is sent and nothing is said.
    let before = state.lock().unwrap().outbox.entries().unwrap().len();
    let row = leave("38.5 ", "38.5").unwrap();
    assert!(row.contains(r#"style="margin-bottom:8px"></div>"#), "{row}");
    assert_eq!(
        state.lock().unwrap().outbox.entries().unwrap().len(),
        before
    );
    // Cleared: no rate.
    leave("", "38.5").unwrap();
    assert_eq!(rates(&state.lock().unwrap(), NEW), [None, None]);
}

#[test]
fn a_refused_or_lost_cell_is_named_and_can_be_saved_again() {
    let root = Root::new("compare-refused");
    let state = shop(&root);
    let leave = |typed: &str| {
        supplier_quotes(
            cmd(&state, "supplier_quotes"),
            map(&[("product", "1"), ("s1", typed), ("was_s1", "72")]),
        )
    };
    assert_eq!(
        leave("7x").unwrap_err(),
        "FIELD\tprice-1-1\tSynthetic Lime — Synthetic Depot: enter exact rupees, or leave blank to clear."
    );
    state.lock().unwrap().authority.lose_next_response();
    let lost = leave("70").unwrap_err();
    assert!(
        lost.starts_with("FIELD\tprice-1-1\tSynthetic Lime — Synthetic Depot: "),
        "{lost}"
    );
    // The same cell left again is one save, not two.
    let row = leave("70").unwrap();
    assert!(
        row.contains("Synthetic Lime — Synthetic Depot saved ✓"),
        "{row}"
    );
    assert_eq!(
        rates(&state.lock().unwrap(), LIME),
        [Some(6_900), Some(7_000)]
    );
}

#[test]
fn our_buy_of_nothing_and_a_shop_without_rates_read_as_the_html() {
    let root = Root::new("compare-empty");
    let state = shop(&root);
    for product in 1..=2 {
        let clear = Intent::SetSupplierPrices {
            product,
            rates: vec![(0, None), (1, None)],
        };
        let request = format!("clear-{product}");
        elsewhere(&mut state.lock().unwrap(), &request, &clear);
    }
    state.lock().unwrap().refresh().unwrap();
    let html = compare(&state, "", "suppliers").unwrap();
    assert!(
        dialog(&html).contains(r#"<tr><td colspan="5"><div class="empty">No supplier price data — add prices via a product's edit screen</div></td></tr>"#),
        "{html}"
    );
    add(&state, "Free Sample", "0", "0");
    let html = compare(&state, "3", "products").unwrap();
    assert!(
        dialog(&html).contains(r#"<b>Free Sample</b></td><td class="num muted">—</td>"#),
        "{html}"
    );
}

#[test]
fn a_supplier_is_added_over_the_comparison_and_over_the_form() {
    let root = Root::new("compare-supplier");
    let state = shop(&root);
    let ask = || price_supplier_ask(cmd(&state, "price_supplier_ask"));
    let add = |name: &str| {
        price_supplier_add(
            cmd(&state, "price_supplier_add"),
            serde_json::from_value(json!({"name": name})).unwrap(),
        )
    };
    assert!(ask().is_err(), "nothing is open");
    compare(&state, "", "suppliers").unwrap();
    let html = ask().unwrap();
    let question = dialog(&html);
    assert!(question.contains("New supplier name:"), "{question}");
    assert!(
        question.contains(
            r#"<button class="btn primary" data-once type="submit">＋ Supplier</button>"#
        )
    );
    assert!(add("  ").is_err(), "a name is needed");
    let html = add("Third & Co").unwrap();
    assert!(
        dialog(&html).contains(r#"<th class="num">Third &amp; Co</th>"#),
        "a column of its own: {html}"
    );
    compare_close(cmd(&state, "compare_close")).unwrap();

    // Over the form, with what was typed in it.
    let html = edit(&state, SODA);
    product_preview(
        cmd(&state, "product_preview"),
        sent(&html, &[("item", "Half typ"), ("s0", "38.5")]),
    )
    .unwrap();
    assert!(dialog(&ask().unwrap()).contains("New supplier name:"));
    let back = price_supplier_close(cmd(&state, "price_supplier_close")).unwrap();
    let form = dialog(&back);
    assert_eq!(
        (value_of(form, "item"), value_of(form, "s0")),
        ("Half typ", "38.5")
    );
    ask().unwrap();
    let html = add("Fourth").unwrap();
    let form = dialog(&html);
    assert!(form.contains("<label>Fourth <input"), "{form}");
    assert_eq!(
        (value_of(form, "item"), value_of(form, "s0")),
        ("Half typ", "38.5")
    );
}

#[test]
fn the_form_saves_the_suppliers_rates_typed_in_it_and_no_other() {
    let root = Root::new("form-rates");
    let state = shop(&root);
    add(&state, "Tonic", "20", "30");
    let html = edit(&state, NEW);
    let form = dialog(&html);
    for part in [
        r#"<div class="sectit" style="margin:0">Supplier Buy Prices</div>"#,
        "Rates each supplier charges you — used in Compare &amp; Order Planner to find the cheapest.",
        r#"<label>Synthetic Wholesale <input class="inp num" id="product-rate-0" name="s0" inputmode="decimal" value="" placeholder="—"></label>"#,
    ] {
        assert!(form.contains(part), "{part}: {form}");
    }
    let saved = product_save(cmd(&state, "product_save"), sent(&html, &[("s1", "41.25")])).unwrap();
    assert!(saved.contains("Product saved ✓"), "{saved}");
    assert_eq!(rates(&state.lock().unwrap(), NEW), [None, Some(4_125)]);

    // A rate changed on another device beside the one typed here is not put back.
    let html = edit(&state, LIME);
    let moved = Intent::SetSupplierPrices {
        product: 1,
        rates: vec![(1, Some(Money::from_minor_units(9_900)))],
    };
    elsewhere(&mut state.lock().unwrap(), "other-rate", &moved);
    product_save(cmd(&state, "product_save"), sent(&html, &[("s0", "68")])).unwrap();
    assert_eq!(
        rates(&state.lock().unwrap(), LIME),
        [Some(6_800), Some(9_900)]
    );

    // One that cannot be read is named, and nothing at all is saved.
    let html = edit(&state, LIME);
    let refused = product_save(
        cmd(&state, "product_save"),
        sent(&html, &[("item", "Not This"), ("s0", "6o")]),
    )
    .unwrap_err();
    assert_eq!(
        refused,
        "FIELD\tproduct-rate-0\tSynthetic Wholesale: enter exact rupees, or leave blank to clear."
    );
    let trial = state.lock().unwrap();
    let held = trial.authority.open_product_entry(Role::Owner, LIME);
    assert_eq!(held.unwrap().item, "Synthetic Lime");
}

#[test]
fn a_new_product_is_saved_with_its_first_rates() {
    let root = Root::new("form-new-rates");
    let state = shop(&root);
    let html = product_new(cmd(&state, "product_new")).unwrap();
    let typed = [
        ("item", "Tonic"),
        ("buy", "20"),
        ("sell", "30"),
        ("s0", "19.5"),
    ];
    product_save(cmd(&state, "product_save"), sent(&html, &typed)).unwrap();
    assert_eq!(rates(&state.lock().unwrap(), NEW), [Some(1_950), None]);
}

#[test]
fn the_form_is_a_guarded_dialog_with_the_htmls_figures() {
    let root = Root::new("form-dialog");
    let state = shop(&root);
    let html = product_new(cmd(&state, "product_new")).unwrap();
    let form = dialog(&html);
    assert!(form.starts_with(r#"<div class="modal" role="dialog" aria-modal="true" aria-label="Add Product" data-guard="product"><h3>🥤 Add Product"#), "{form}");
    // The first submit button is a dead one, so Enter saves nothing.
    assert!(form.contains(r#"data-flush><button type="submit" disabled hidden aria-hidden="true" tabindex="-1"></button>"#));
    for (name, value) in [
        ("reorder", "5"),
        ("uom", "ml"),
        ("pack", "1"),
        ("mrp", "0"),
        ("buy", "0"),
        ("avg", "0"),
        ("opening", ""),
        ("margin", "0"),
        ("sell", "0"),
    ] {
        assert_eq!(value_of(form, name), value, "{name}: {form}");
    }
    assert!(!form.contains(">Delete</button>"));
    let html = edit(&state, SODA);
    let form = dialog(&html);
    assert!(form.contains("<h3>🥤 Edit Product") && form.contains(">Delete</button>"));
    // "Discard changes?" is asked for what was typed before a question of the form's own.
    product_preview(
        cmd(&state, "product_preview"),
        sent(&html, &[("item", "Half typed"), ("reorder", "x")]),
    )
    .unwrap();
    let html = state.lock().unwrap().draw("products").unwrap();
    assert!(
        dialog(&html).contains(r#" data-guard="product" data-dirty>"#),
        "{html}"
    );
    assert_eq!(value_of(&html, "reorder"), "x");
    let closed = product_close(cmd(&state, "product_close")).unwrap();
    assert_eq!(dialog(&closed), "");
    assert_eq!(value_of(&edit(&state, SODA), "item"), "Synthetic Soda");
}

#[test]
fn delete_asks_in_a_dialog_and_cancel_keeps_what_was_typed() {
    let root = Root::new("form-delete");
    let state = shop(&root);
    let html = product_new(cmd(&state, "product_new")).unwrap();
    assert!(product_delete_open(cmd(&state, "product_delete_open")).is_err());
    assert!(!html.contains("product_delete"), "not saved yet: {html}");
    add(&state, "Tonic", "20", "30");
    let html = edit(&state, NEW);
    product_preview(
        cmd(&state, "product_preview"),
        sent(&html, &[("item", "Half typed")]),
    )
    .unwrap();
    let html = product_delete_open(cmd(&state, "product_delete_open")).unwrap();
    let question = dialog(&html);
    assert!(question.contains("⚠️ Delete Tonic?"), "{question}");
    assert!(
        question.contains(r#"data-once data-action="product_delete">Yes, continue</button>"#),
        "{question}"
    );
    let html = product_delete_close(cmd(&state, "product_delete_close")).unwrap();
    assert_eq!(value_of(dialog(&html), "item"), "Half typed");
    product_delete_open(cmd(&state, "product_delete_open")).unwrap();
    let html = product_delete(cmd(&state, "product_delete")).unwrap();
    assert!(
        !html.contains("Tonic") && !html.contains("deleted"),
        "{html}"
    );
    assert_eq!(dialog(&html), "");
}

#[test]
fn a_blank_or_zero_opening_cost_is_the_average_again() {
    for typed in ["", "0"] {
        let root = Root::new("form-opening");
        let state = shop(&root);
        let costs = |state: &AppState| {
            let trial = state.lock().unwrap();
            let (avg, opening) = trial.authority.product_costs(Role::Owner, LIME).unwrap();
            (avg.minor_units(), opening.map(Money::minor_units))
        };
        let html = edit(&state, LIME);
        let own = [("avg", "55"), ("opening", "40")];
        product_save(cmd(&state, "product_save"), sent(&html, &own)).unwrap();
        assert_eq!(costs(&state), (5_500, Some(4_000)));
        let html = edit(&state, LIME);
        assert_eq!(value_of(&html, "opening"), "40");
        let auto = [("opening", typed)];
        product_save(cmd(&state, "product_save"), sent(&html, &auto)).unwrap();
        assert_eq!(costs(&state), (5_500, Some(5_500)), "{typed:?}");
        assert_eq!(value_of(&edit(&state, LIME), "opening"), "", "automatic");
    }
}

#[test]
fn a_renamed_product_is_renamed_in_the_godown_too() {
    let root = Root::new("form-godown");
    let state = shop(&root);
    let row = json!({"item": "Synthetic Lime", "cases": "4", "note": "Shelf"});
    let row = serde_json::from_value(row).unwrap();
    crate::godown::godown_save(cmd(&state, "godown_save"), row).unwrap();
    let html = edit(&state, LIME);
    let typed = [("item", "Fresh Lime")];
    product_save(cmd(&state, "product_save"), sent(&html, &typed)).unwrap();
    let godown = state.lock().unwrap().render("godown").unwrap();
    assert!(
        godown.contains("Fresh Lime") && !godown.contains("Synthetic Lime"),
        "{godown}"
    );
}

#[test]
fn the_list_colours_a_gain_and_a_short_stock() {
    let root = Root::new("list-colours");
    let state = shop(&root);
    add(&state, "Tonic", "30", "20");
    add(&state, "Cola", "20", "30");
    let html = state.lock().unwrap().render("products").unwrap();
    let row = |item: &str| {
        let start = html.find(&format!("<td><b>{item}</b>")).unwrap();
        &html[start..start + html[start..].find("</tr>").unwrap()]
    };
    let tonic = row("Tonic");
    assert!(tonic.contains(r#"<td class="num">-33.3%</td>"#), "{tonic}");
    assert!(
        tonic.contains(
            r#"<span class="neg">0</span><span class="tag low" style="margin-left:6px">low</span>"#
        ),
        "{tonic}"
    );
    let cola = row("Cola");
    assert!(cola.contains(r#"<td class="num pos">50.0%</td>"#), "{cola}");
    let lime = row("Synthetic Lime");
    assert!(
        lime.contains(r#"<td class="num"><span>50</span></td>"#),
        "{lime}"
    );
    assert!(!html.contains(" pkt"));
    // "All" is lit until a brand is picked (L7497-7503).
    let all = |html: &str| {
        html.contains(r#"<button class="pill on" type="submit" name="brand" value="">All</button>"#)
    };
    assert!(all(&html), "{html}");
    let mut trial = state.lock().unwrap();
    trial.products.brand = Some("Synthetic Co".into());
    assert!(!all(&trial.render("products").unwrap()));
}

#[test]
fn a_name_two_products_share_is_told_over_products_and_stock() {
    let root = Root::new("duplicate-names");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    for tab in ["products", "stock"] {
        let html = trial.render(tab).unwrap();
        assert!(!html.contains("Duplicate product names"), "{tab}");
    }
    let twice = |trial: &mut Trial| {
        let cashbook = ManualCashBook::default();
        let mut book = trial.posted.owner_book(Role::Owner, &cashbook).unwrap();
        let mut twin = book.products[0].clone();
        twin.id = 9;
        if let Some(details) = &mut twin.details {
            details.item = "synthetic LIME & co".into();
        }
        if let Some(details) = &mut book.products[0].details {
            details.item = "Synthetic Lime & Co ".into();
        }
        book.products.push(twin);
        trial.posted.fixture = ConfirmationFixture::from_owner_book(&book).unwrap().0;
    };
    twice(&mut trial);
    for tab in ["products", "stock"] {
        let html = trial.draw(tab).unwrap();
        let notice = html
            .split_once(r#"<div class="card" id="duplicate-products""#)
            .unwrap_or_else(|| panic!("{tab}: {html}"))
            .1;
        assert!(
            notice.contains("<b>⚠ Duplicate product names: synthetic LIME &amp; co</b>"),
            "{tab}: {notice}"
        );
    }
    // A Manager's Stock counts by name too.
    trial.set_owner(false).unwrap();
    trial.render("stock").unwrap();
    twice(&mut trial);
    let html = trial.draw("stock").unwrap();
    assert!(html.contains(r#"id="duplicate-products""#), "{html}");
}

/// DEC-034: a Manager has no way to a supplier's rate, not even one left open.
#[test]
fn a_manager_opens_no_comparison() {
    let root = Root::new("compare-manager");
    let state = shop(&root);
    compare(&state, "", "suppliers").unwrap();
    state.lock().unwrap().set_owner(false).unwrap();
    for tab in ["suppliers", "products", "stock"] {
        let html = state.lock().unwrap().render(tab).unwrap();
        assert_eq!(dialog(&html), "", "{tab}");
        for owners in ["price-1", "Synthetic Wholesale", "₹69", "⚖</button>"] {
            assert!(!html.contains(owners), "{tab}, {owners}: {html}");
        }
    }
    let mut trial = state.lock().unwrap();
    assert!(trial.compare_open("", "suppliers").is_err());
    let typed = map(&[("product", "1"), ("s0", "1"), ("was_s0", "69")]);
    assert!(trial.supplier_quotes(typed).is_err());
    assert!(trial.price_supplier_ask(true).is_err());
}
