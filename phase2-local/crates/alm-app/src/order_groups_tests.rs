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
        let stock: Vec<_> = rows.iter().map(|(r, _)| r.stock.pieces).collect();
        assert!(stock.windows(2).all(|w| w[0] <= w[1]), "lowest stock first");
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
