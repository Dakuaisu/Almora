//! Products' GST %, Cess %, HSN, Avg Cost and Opening Stock Cost on the form (HTML `editProduct`
//! L7657-7684, L7700-7714), saved through the authority; the Products list's "avg" line.
use alm_core::{ProductId, Role};

use crate::Trial;
use crate::billing_tests::day;
use crate::screen_tests::Root;

const LIME: ProductId = ProductId::new(1);

fn form(gst: &str, cess: &str, hsn: &str, avg: &str, opening: &str) -> crate::products::Form {
    crate::products::Form {
        item: "Synthetic Lime".into(),
        brand: "Synthetic".into(),
        buy: "69".into(),
        sell: "120.50".into(),
        reorder: "5".into(),
        gst: Some(gst.into()),
        cess: Some(cess.into()),
        hsn: Some(hsn.into()),
        avg: Some(avg.into()),
        opening: Some(opening.into()),
        ..Default::default()
    }
}

fn open(trial: &mut Trial) {
    let entry = trial.posted.open_product_entry(Role::Owner, LIME).unwrap();
    trial.products.extra = trial.product_extra(&entry).unwrap();
    trial.products.form = Some(entry);
}

#[test]
fn the_form_shows_and_saves_tax_and_costs_as_the_html_and_a_manager_sees_none() {
    let root = Root::new("product-tax");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let list = trial.render("products").unwrap();
    let buy = trial
        .posted
        .open_product_entry(Role::Owner, LIME)
        .unwrap()
        .pricing()
        .buy();
    assert!(list.contains(&format!(
        r#"<div class="muted" style="font-size:10px">avg {}</div>"#,
        crate::views::money_r(buy)
    )));
    open(&mut trial);
    let html = trial.render("products").unwrap();
    for field in [
        r#"<label>MRP ₹ <input class="inp num" id="product-mrp""#,
        r#"<label>Last Buy Price ₹ <input class="inp num" id="product-buy""#,
        r#"<label>Avg Cost ₹ <input class="inp num" id="product-avg" name="avg" inputmode="decimal" value="0">"#,
        r#"<label>Opening Stock Cost ₹ (FIFO) <input class="inp num" id="product-opening" name="opening" inputmode="decimal" value=""#,
        r#"<label>Reorder Level (pkt) <input"#,
        r#"<label>GST % (blank = auto) <input class="inp num" id="product-gst" name="gst" inputmode="decimal" value="" placeholder="auto">"#,
        r#"<label>Cess % (blank = auto) <input class="inp num" id="product-cess" name="cess" inputmode="decimal" value="" placeholder="auto">"#,
        r#"<label>HSN / SAC (blank = auto) <input class="inp" id="product-hsn" name="hsn" value="" placeholder="auto">"#,
        "Avg Cost auto-updates on goods receipt (weighted average) and is kept for reference only.",
    ] {
        assert!(html.contains(field), "{field}\n{html}");
    }
    for (bad, message) in [
        (
            form("12%", "", "", "69", ""),
            "GST % and Cess % must be percentages (0 or more), or blank.",
        ),
        (
            form("", "", "", "-1", ""),
            "Costs must be amounts in rupees (0 or more), or blank.",
        ),
    ] {
        open(&mut trial);
        assert_eq!(trial.product_save(&bad), Err(message.to_owned()));
    }

    open(&mut trial);
    trial
        .product_save(&form("12.5", "1", " 2202 99 ", "55.50", "40"))
        .unwrap();
    let (avg, opening) = trial.posted.product_costs(Role::Owner, LIME).unwrap();
    assert_eq!(
        (avg.minor_units(), opening.map(alm_core::Money::minor_units)),
        (5_550, Some(4_000))
    );
    let fill = trial
        .posted
        .fill_gst_item(Role::Owner, "Synthetic Lime", Some(LIME))
        .unwrap();
    assert_eq!(
        (fill.gst_basis_points, fill.hsn.as_str()),
        (1_350, "2202 99")
    );
    open(&mut trial);
    let html = trial.render("products").unwrap();
    for value in [
        r#"name="gst" inputmode="decimal" value="12.5""#,
        r#"name="cess" inputmode="decimal" value="1""#,
        r#"name="hsn" value="2202 99""#,
        r#"name="avg" inputmode="decimal" value="55.5""#,
        r#"name="opening" inputmode="decimal" value="40""#,
    ] {
        assert!(html.contains(value), "{value}");
    }
    assert!(html.contains("avg ₹56"), "the list's avg line");

    // Kept across a restart; blank is automatic again and a 0 average falls back to the buy.
    drop(trial);
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    open(&mut trial);
    trial.product_save(&form("", "", "", "0", "")).unwrap();
    let fill = trial
        .posted
        .fill_gst_item(Role::Owner, "Synthetic Lime", Some(LIME))
        .unwrap();
    assert_ne!(fill.hsn, "2202 99");
    let (avg, opening) = trial.posted.product_costs(Role::Owner, LIME).unwrap();
    assert_eq!(
        (avg.minor_units(), opening.map(alm_core::Money::minor_units)),
        (6_900, Some(6_900)),
        "a cleared Opening Stock Cost is the average again (L7806, L1234)"
    );

    // DEC-034: a Manager has no Products and no costs.
    trial.set_owner(false).unwrap();
    assert!(
        trial
            .product_extra(&trial.posted.open_product_entry(Role::Owner, LIME).unwrap())
            .is_err()
    );
    let html = trial.render("products").unwrap();
    assert!(!html.contains("avg ₹") && !html.contains("Avg Cost"));
}
