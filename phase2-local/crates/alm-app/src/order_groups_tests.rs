//! The Order Planner's groups (HTML VIEWS.order L10607-10816): By Brand or By Supplier, Low /
//! Out only or All products, the search, and a group's "➕ Add all".
use crate::Trial;
use crate::billing_tests::day;
use crate::screen_tests::Root;

#[test]
fn the_planner_groups_by_brand_or_supplier_filters_and_adds_a_group() {
    let root = Root::new("order-groups");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.order.low_only = false;
    let html = trial.render("order").unwrap();
    for pill in [
        r#"<button class="pill on" type="button" data-action="order_mode" data-q="brand">🏷 By Brand</button>"#,
        r#"<button class="pill" type="button" data-action="order_mode" data-q="supplier">🏭 By Supplier</button>"#,
        r#"<button class="pill" type="button" data-action="order_low" data-q="on">Low / Out only</button>"#,
        r#"<button class="pill on" type="button" data-action="order_low" data-q="off">All products</button>"#,
        r#"placeholder="Search item / brand…""#,
        r#"<th>Item</th><th class="num">Stock</th><th class="num">Reorder</th><th class="num">Suggest</th><th class="num">Rate ₹</th><th>Order Qty</th><th class="num">Add</th>"#,
    ] {
        assert!(html.contains(pill), "{pill}\n{html}");
    }
    let planner = trial.order.planner.clone().unwrap_or_else(|| {
        trial
            .posted
            .open_order_planner(alm_core::Role::Owner)
            .unwrap()
    });
    let brands = crate::views::order_groups(&trial.posted, &planner, &trial.order);
    let names: Vec<_> = brands.iter().map(|(n, _)| n.as_str()).collect();
    let mut sorted = names.clone();
    sorted.sort_by_key(|n| n.to_lowercase());
    assert_eq!(names, sorted, "groups by name");
    for (name, rows) in &brands {
        assert!(html.contains(&format!(
            "🏷 {} · {}",
            crate::gst_print::esc(name),
            rows.len()
        )));
        let stock: Vec<_> = rows.iter().map(|(r, _)| r.stock).collect();
        assert!(
            stock
                .windows(2)
                .all(|w| w[0].cmp_packets(w[1]) != std::cmp::Ordering::Greater),
            "fewest packets first"
        );
    }

    trial.order.by_supplier = true;
    let html = trial.render("order").unwrap();
    assert!(html.contains("🏭 Synthetic Wholesale · "), "{html}");
    let suppliers = crate::views::order_groups(&trial.posted, &planner, &trial.order);
    let wholesale = suppliers
        .iter()
        .find(|(n, _)| n == "Synthetic Wholesale")
        .map(|(_, rows)| rows.len())
        .unwrap();
    trial.order_add_all("Synthetic Wholesale").unwrap();
    assert_eq!(trial.message, "Synthetic Wholesale added to cart");
    assert_eq!(
        trial.order.planner.as_ref().unwrap().cart().len(),
        wholesale
    );
    assert!(
        trial
            .render("order")
            .unwrap()
            .contains(&format!("🛒 Cart: {wholesale} item"))
    );

    trial.order.query = "lime".into();
    let html = trial.render("order").unwrap();
    assert!(html.contains("<b>Synthetic Lime</b>") && !html.contains("<b>Synthetic Soda</b>"));
    trial.order.query = "zzz".into();
    assert!(trial.render("order").unwrap().contains("No items match."));
    trial.order.low_only = true;
    trial.order.query.clear();
    let html = trial.render("order").unwrap();
    if !html.contains("<b>Synthetic ") {
        assert!(html.contains("Nothing low right now — switch to All products to order anyway."));
    }
}

fn sell_lime(trial: &mut Trial, packets: u32) {
    use crate::bill_entry::{Header, HeaderIntent};
    trial.current = None;
    trial.render("bill").unwrap();
    trial
        .bill_add(
            alm_core::ProductId::new(1),
            std::num::NonZeroU32::new(packets).unwrap(),
        )
        .unwrap();
    trial
        .bill_header(Header::new(
            "batch1-customer",
            "2025-04-30",
            None,
            HeaderIntent::Save,
        ))
        .unwrap();
    trial
        .sale_prepare(&crate::billing::Terms {
            date: "2025-04-30".into(),
            paid: "0".into(),
            mode: String::new(),
        })
        .unwrap();
    let serial = trial
        .posting
        .pending(alm_core::Role::Owner)
        .unwrap()
        .serial();
    trial.sale_confirm(serial).unwrap();
}

/// Item 11: rows by packets on hand (`a.st.onHand - b.st.onHand`), "— no supplier price —"
/// first (`localeCompare`), and Add all and ＋ Add take the quantity typed in each row
/// (`+ORDERQ[item] || suggestQty`).
#[test]
fn rows_sort_by_packets_and_add_all_takes_the_typed_quantities() {
    let root = Root::new("order-typed");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let six = crate::products_pack_tests::sell_four_pieces_of_a_new_pack(&mut trial, "6");
    sell_lime(&mut trial, 45);
    trial.order = Default::default();
    trial.order.low_only = false;
    trial.render("order").unwrap();
    let planner = trial
        .posted
        .open_order_planner(alm_core::Role::Owner)
        .unwrap();
    let groups = crate::views::order_groups(&trial.posted, &planner, &trial.order);
    let other: Vec<_> = groups
        .iter()
        .find(|(name, _)| name == "Other")
        .unwrap()
        .1
        .iter()
        .map(|(row, _)| (row.item.as_str(), row.stock.pieces))
        .collect();
    // 26 pieces of six are 4⅓ packets, fewer than the Lime's 5 pieces of one.
    assert_eq!(
        other[..2],
        [("Synthetic Six Pack", 26), ("Synthetic Lime", 5)],
        "{other:?}"
    );

    // A product with no supplier price yet.
    let unpriced = trial.posted.next_product_id(alm_core::Role::Owner).unwrap();
    trial.products.form = Some(
        trial
            .posted
            .begin_product_entry(alm_core::Role::Owner, unpriced)
            .unwrap(),
    );
    trial
        .product_save(&crate::products::Form {
            item: "Synthetic Unpriced".into(),
            ..crate::products_pack_tests::form("")
        })
        .unwrap();
    trial.order = Default::default();
    trial.order.low_only = false;
    trial.order.by_supplier = true;
    let planner = trial
        .posted
        .open_order_planner(alm_core::Role::Owner)
        .unwrap();
    let names: Vec<_> = crate::views::order_groups(&trial.posted, &planner, &trial.order)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(names[0], "— no supplier price —", "{names:?}");
    let html = trial.render("order").unwrap();
    assert!(html.contains(
        r#"<button class="btn sm" type="submit" name="add" value="group:Synthetic Wholesale">➕ Add all</button>"#
    ));
    assert!(
        html.contains(r#"<input id="order-qty-1" class="inp num" name="qty_1" placeholder=""#),
        "{html}"
    );

    // Add all sends every row's typed quantity: the group's two rows at 7 and 3, and the
    // Soda's 4 is kept for its own row.
    let terms = |pairs: &[(&str, &str)]| {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect::<std::collections::HashMap<_, _>>()
    };
    let six_qty = format!("qty_{}", six.value());
    let unpriced_qty = format!("qty_{}", unpriced.value());
    trial
        .order_add(&terms(&[
            ("add", "group:Synthetic Wholesale"),
            ("qty_1", "7"),
            (&six_qty, "3"),
            ("qty_2", "4"),
            (&unpriced_qty, ""),
        ]))
        .unwrap();
    let cart = |trial: &Trial| {
        let mut cart: Vec<_> = trial
            .order
            .planner
            .as_ref()
            .unwrap()
            .cart()
            .iter()
            .map(|l| (l.product.value(), l.quantity))
            .collect();
        cart.sort_unstable();
        cart
    };
    assert_eq!(cart(&trial), [(1, 7.into()), (six.value(), 3.into())]);
    let html = trial.render("order").unwrap();
    assert!(
        html.contains(r#"name="qty_2" placeholder="1" value="4" inputmode="decimal""#),
        "{html}"
    );
    trial
        .order_add(&terms(&[("add", "2"), ("qty_2", "4")]))
        .unwrap();
    assert!(cart(&trial).contains(&(2, 4.into())));
    // 0 or blank is the suggestion.
    let suggested = planner
        .rows(false)
        .find(|r| r.product == unpriced)
        .unwrap()
        .suggested_quantity;
    trial
        .order_add(&terms(&[
            ("add", &unpriced.value().to_string()),
            (&unpriced_qty, "0"),
        ]))
        .unwrap();
    assert!(cart(&trial).contains(&(unpriced.value(), suggested)));
}

/// "📋 Copy Plan" (L10821), "🗑 Clear" (L10601) and "best: X @ ₹68.5" with its paise (L10776). A
/// buy rate without a supplier's price is not in the copied lines, as in the HTML.
#[test]
fn the_plan_is_copied_the_cart_cleared_and_the_best_rate_keeps_its_paise() {
    let root = Root::new("order-copy-clear");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let quote = [("product", "1"), ("s0", "68.5"), ("was_s0", "")]
        .map(|(name, value)| (name.to_owned(), value.to_owned()));
    trial.supplier_quotes(quote.into()).unwrap();
    // Nobody quotes the other product: the plan names no supplier or rate for it.
    let none =
        [("product", "2"), ("s0", ""), ("s1", "")].map(|(name, value)| (name.into(), value.into()));
    trial.supplier_quotes(none.into()).unwrap();
    let depot = trial
        .posted
        .purchase_suppliers(alm_core::Role::Owner)
        .unwrap()[0]
        .name
        .clone();
    trial.order.low_only = false;
    let html = trial.render("order").unwrap();
    assert!(
        html.contains(&format!("best: {depot} @ ₹68.5</div>")),
        "{html}"
    );
    assert!(html.contains(r#"<button type="button" class="btn" data-copy="order_copy_text" data-copied="Order plan copied ✓">📋 Copy Plan</button>"#), "{html}");
    assert!(html.contains(r#"→ Create Purchase</button><button class="btn" type="button" data-action="order_clear">🗑 Clear</button>"#), "{html}");

    let line = |product: &str, qty: &str| crate::order::Line {
        product: product.into(),
        qty: qty.into(),
    };
    trial.order_add_line(&line("1", "2")).unwrap();
    trial.order_add_line(&line("2", "3")).unwrap();
    let cart = trial.order.planner.as_ref().unwrap().cart().to_vec();
    let total = trial
        .order
        .planner
        .as_ref()
        .unwrap()
        .cart_total()
        .unwrap()
        .rounded_rupees();
    assert!(cart[1].best_supplier.is_none() && !cart[1].unit_rate.is_zero());
    assert_eq!(
        trial.order_copy_text().unwrap(),
        format!(
            "*ALM Order Plan* (30-Apr-2025)\n\nSynthetic Lime — 2 pkt ({depot} ₹68.5)\nSynthetic Soda — 3 pkt\n\nTotal ₹{total}"
        )
    );

    let state = std::sync::Mutex::new(trial);
    let cmd = |name| crate::ipc::State::for_test(&state, name).unwrap();
    let html = crate::order::order_clear(cmd("order_clear")).unwrap();
    assert!(html.contains("🛒 Cart: 0 items · ₹0"), "{html}");
    assert!(!html.contains(r#"<div class="sectit">Cart</div>"#));
    // With an empty cart the plan is what is low.
    let low = crate::order::order_copy_text(cmd("order_copy_text")).unwrap();
    assert!(low.starts_with("*ALM Order Plan* (30-Apr-2025)\n\n") && !low.contains("Total"));
    let mut trial = state.into_inner().unwrap();
    trial.set_owner(false).unwrap();
    assert!(trial.order_copy_text().is_err());
    assert!(!trial.draw("order").unwrap().contains("order_copy_text"));
}

/// Item 11: both searches filter as they are typed, replacing only their list so the box
/// keeps its focus and caret (L10653, L11344).
#[test]
fn the_order_and_rate_searches_filter_as_they_are_typed() {
    let root = Root::new("live-search");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.order.low_only = false;
    let html = trial.render("order").unwrap();
    assert!(html.contains(r#"data-action="order_search" data-payload="terms" data-live="order_search_live" data-target="order-groups" data-flush>"#));
    assert!(html.contains(r#"<div id="order-groups">"#));
    let state = std::sync::Mutex::new(trial);
    let list = crate::order::order_search_live(
        crate::ipc::State::for_test(&state, "order_search_live").unwrap(),
        serde_json::from_str(r#"{"q": "lim", "_changed": "q"}"#).unwrap(),
    )
    .unwrap();
    assert!(list.starts_with(r#"<div id="order-groups">"#) && list.ends_with("</form></div>"));
    assert!(list.contains("<b>Synthetic Lime</b>") && !list.contains("<b>Synthetic Soda</b>"));
    assert!(
        !list.contains("order-search"),
        "the box is outside the list"
    );
    let mut trial = state.into_inner().unwrap();
    assert_eq!(trial.order.query, "lim");

    let html = trial.render("ratelist").unwrap();
    assert!(html.contains(r#"data-action="rate_search" data-payload="terms" data-live="rate_search_live" data-target="rate-picker" data-flush>"#));
    let state = std::sync::Mutex::new(trial);
    let list = crate::commands::rate_search_live(
        crate::ipc::State::for_test(&state, "rate_search_live").unwrap(),
        serde_json::from_str(r#"{"q": "soda", "_changed": "q"}"#).unwrap(),
    )
    .unwrap();
    assert!(list.starts_with(r#"<div id="rate-picker""#) && list.ends_with("</div>"));
    assert!(
        list.contains("Synthetic Soda") && !list.contains("Synthetic Lime"),
        "{list}"
    );
}

/// Item 11: a quantity typed in a row is kept as it is typed (`ORDERQ`, L10747), so the list
/// drawn again by the search or by By Brand / By Supplier and Low / Out / All still shows it.
#[test]
fn a_typed_quantity_survives_the_list_drawn_again() {
    let root = Root::new("order-typed-live");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.order.low_only = false;
    let html = trial.render("order").unwrap();
    assert!(html.contains(r#"<form data-action="order_add" data-payload="terms" data-live="order_typed" data-target="order-typed" data-flush>"#), "{html}");
    assert!(html.contains(r#"<input id="order-qty-1" class="inp num" name="qty_1""#));
    let state = std::sync::Mutex::new(trial);
    let typed = crate::order::order_typed(
        crate::ipc::State::for_test(&state, "order_typed").unwrap(),
        std::collections::HashMap::from([
            ("qty_1".to_owned(), "7".to_owned()),
            ("_changed".to_owned(), "qty_1".to_owned()),
        ]),
    )
    .unwrap();
    assert_eq!(typed, r#"<span id="order-typed" hidden></span>"#);
    let shown = r#"name="qty_1" placeholder="1" value="7""#;
    for q in ["lim", ""] {
        let list = crate::order::order_search_live(
            crate::ipc::State::for_test(&state, "order_search_live").unwrap(),
            serde_json::from_str(&format!(r#"{{"q": "{q}"}}"#)).unwrap(),
        )
        .unwrap();
        assert!(list.contains(shown), "{q:?}: {list}");
    }
    let mut trial = state.into_inner().unwrap();
    trial.order.by_supplier = true;
    assert!(trial.render("order").unwrap().contains(shown));
    trial.order.low_only = true;
    trial.order.low_only = false;
    let html = trial.render("order").unwrap();
    assert!(html.contains(shown));
    assert!(
        html.contains(r#"id="order-qty-1" class="inp num" name="qty_1" placeholder="1" value="7" inputmode="decimal" aria-label="Order quantity Synthetic Lime" style="width:80px" data-select>"#),
        "{html}"
    );
}
