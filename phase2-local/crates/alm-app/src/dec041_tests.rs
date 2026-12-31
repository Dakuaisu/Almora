//! DEC-041 on the screens: every way of billing posts beyond the stock for both roles, and stock
//! below zero reads as the HTML's `stockLabel` wherever stock is shown.
use std::collections::HashMap;
use std::num::NonZeroU32;

use alm_core::{DraftId, Money, ProductId, Role};
use alm_sync::Intent;

use crate::Trial;
use crate::bill_entry::{Header, HeaderIntent};
use crate::billing::Terms;
use crate::billing_tests::day;
use crate::screen_tests::Root;

const DATE: &str = "2025-04-30";
const CUSTOMER: &str = "batch1-customer";
const LIME: u64 = 1;
const SODA: u64 = 2;

fn map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

pub(crate) fn saved(trial: &mut Trial, product: u64, packets: u32) -> DraftId {
    trial.current = None;
    trial.render("bill").unwrap();
    trial
        .bill_add(ProductId::new(product), NonZeroU32::new(packets).unwrap())
        .unwrap();
    trial
        .bill_header(Header::new(CUSTOMER, DATE, None, HeaderIntent::Save))
        .unwrap();
    trial.current.as_ref().unwrap().0.id()
}

pub(crate) fn confirm(trial: &mut Trial) {
    trial
        .sale_prepare(&Terms {
            date: DATE.into(),
            paid: "0".into(),
            mode: String::new(),
        })
        .unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    trial.sale_confirm(serial).unwrap();
}

pub(crate) fn on_hand(trial: &mut Trial, product: u64) -> i64 {
    let stored = trial.projected().unwrap();
    let rows = &trial.screen_rows(&stored).stock;
    rows.iter().find(|r| r.product == product).unwrap().on_hand
}

/// The table row that starts with `start`.
fn row<'a>(html: &'a str, start: &str) -> &'a str {
    let at = html
        .find(start)
        .unwrap_or_else(|| panic!("{start} in {html}"));
    &html[at..at + html[at..].find("</tr>").unwrap()]
}

#[test]
fn every_way_of_billing_posts_beyond_the_stock_for_the_owner_and_a_manager() {
    let root = Root::new("dec041-billing");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let first = saved(&mut trial, LIME, 53);
    confirm(&mut trial);
    assert_eq!(on_hand(&mut trial, LIME), -3, "the Owner's review");
    trial
        .send(&Intent::SaveCrate(alm_sync::CrateTerms {
            id: None,
            name: "Soda Pair".into(),
            price: Money::from_minor_units(12_000),
            components: vec![(SODA, 2.into(), false)],
        }))
        .unwrap();

    trial.set_owner(false).unwrap();
    saved(&mut trial, LIME, 2);
    trial.bill_post("0").unwrap();
    assert_eq!(on_hand(&mut trial, LIME), -5, "a Manager's Post");
    let template = trial
        .bill_crates()
        .into_iter()
        .find(|(_, name)| name == "Soda Pair")
        .unwrap()
        .0;
    trial.current = None;
    trial.render("bill").unwrap();
    trial
        .bill_crate_add(template, NonZeroU32::new(30).unwrap())
        .unwrap();
    trial
        .bill_header(Header::new(CUSTOMER, DATE, None, HeaderIntent::Save))
        .unwrap();
    trial.bill_crate_post("0").unwrap();
    assert_eq!(on_hand(&mut trial, SODA), -20, "a crate bill");
    crate::walk_in_tests::walk_in_bill(&mut trial, 10);
    let total = trial.walk_in_total().unwrap();
    trial.bill_post(&total.to_rupee_text()).unwrap();
    assert_eq!(on_hand(&mut trial, LIME), -15, "a walk-in");
    let bill = first.to_string();
    trial.sale_edit_open(first).unwrap();
    trial
        .sale_edit_save(map(&[
            ("id", &bill),
            ("intent", "save"),
            ("qty_0", "60"),
            ("rate_0", "120.50"),
            ("paid", "0.00"),
        ]))
        .unwrap();
    assert_eq!(on_hand(&mut trial, LIME), -22, "Edit Bill");

    let statuses: Vec<_> = trial
        .outbox
        .entries()
        .unwrap()
        .into_iter()
        .map(|entry| entry.status)
        .collect();
    assert!(
        statuses
            .iter()
            .all(|status| *status == alm_store::OutboxStatus::Confirmed),
        "{statuses:?}"
    );
    let stock = trial.render("stock").unwrap();
    assert!(!stock.contains(r#"role="alert""#), "{stock}");
}

#[test]
fn stock_below_zero_reads_as_the_html_on_every_screen_and_a_manager_sees_no_cost() {
    let root = Root::new("dec041-screens");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let six = crate::dec039_tests::six_pack(&mut trial);
    let dead = |html: &str| html[html.find("Slow-moving / Dead Stock").unwrap()..].to_owned();
    let reports = trial.render("reports").unwrap();
    assert!(dead(&reports).contains("Synthetic Soda"), "{reports}");

    // 45 pieces of the six-pack against 30, 53 packets of Lime against 50, Soda counted to -2.
    let piece = crate::dec039_tests::row("1", "45", "Piece", "", "unit");
    crate::dec039_tests::bill(&mut trial, six, CUSTOMER, &piece);
    confirm(&mut trial);
    saved(&mut trial, LIME, 53);
    confirm(&mut trial);
    let count = |product: &str, shown: (&str, &str, &str), counted: &str, loose: &str| {
        crate::stock::Count {
            product: product.into(),
            on_hand: shown.0.into(),
            on_hand_pieces: shown.1.into(),
            pack: shown.2.into(),
            counted: counted.into(),
            loose: loose.into(),
            fridge: String::new(),
            reason: "count".into(),
            note: String::new(),
        }
    };
    trial
        .stock_count(&count("2", ("40", "40", "1"), "-2", ""))
        .unwrap();

    // The Stock screen, its Lots and its Adjust dialog, and a count below zero from it.
    trial.stock.lots = Some(six);
    let stock = trial.render("stock").unwrap();
    for part in [
        r#"<td class="num" style="font-weight:800">-3 + 3pc</td>"#,
        r#"<td class="num" style="font-weight:800">-3</td>"#,
        r#"<td class="num" style="font-weight:800">-2</td>"#,
        r#"<span class="tag out">OUT</span>"#,
        r#"<div class="label">Stock Value</div><div class="val">₹0</div>"#,
        r#"<div class="label">SKUs in stock</div><div class="val">0</div><div class="sub">of 3</div>"#,
        r#"<div class="label">Out of Stock</div><div class="val">3</div>"#,
        // showLots (L1339-1395): every lot is empty below zero.
        r#"<td colspan="6"><div class="empty"><div class="big">📭</div>No unsold lots</div></td>"#,
        "On hand -2.5 pkt · FIFO value ₹0",
    ] {
        assert!(stock.contains(part), "{part}: {stock}");
    }
    trial.stock.lots = None;
    trial.stock.adjust = Some(six);
    let adjust = trial.render("stock").unwrap();
    for part in [
        "Current on-hand: <b>-3 + 3pc</b>.",
        r#"name="counted" inputmode="numeric" value="-3""#,
        r#"<input type="hidden" name="on_hand_pieces" value="-15">"#,
    ] {
        assert!(adjust.contains(part), "{part}: {adjust}");
    }
    trial
        .stock_count(&count(
            &six.value().to_string(),
            ("-3", "-15", "6"),
            "-4",
            "2",
        ))
        .unwrap();
    assert_eq!(trial.stock.adjust, None);
    let stock = trial.render("stock").unwrap();
    assert!(stock.contains(">-4 + 2pc</td>"), "{stock}");

    // Products, Reorder and the Order Planner: `stockLabel`, and `suggestQty` from the floor.
    let products = trial.render("products").unwrap();
    let listed = row(&products, "<tr><td><b>Synthetic Six Pack</b>");
    assert!(
        listed.contains(r#"<span class="neg">-4 + 2pc</span><span class="tag low" "#),
        "{listed}"
    );
    let stored = trial.projected().unwrap();
    let reorder = |product: u64| {
        let rows = &stored.snapshot.stock;
        i64::from(
            rows.iter()
                .find(|r| r.product == product)
                .unwrap()
                .reorder_level,
        )
    };
    let (lime, six_level) = (reorder(LIME), reorder(six.value()));
    let planner = trial.render("reorder").unwrap();
    for (item, shown, suggested) in [
        ("Synthetic Lime", "-3", 3 * lime + 3),
        ("Synthetic Six Pack", "-4 + 2pc", 3 * six_level + 4),
    ] {
        let listed = row(&planner, &format!("<tr><td><b>{item}</b>"));
        assert!(
            listed.contains(&format!(r#"<td class="num neg">{shown}</td>"#))
                && listed.contains(&format!(">{suggested} pkt</td>")),
            "{listed}"
        );
    }
    trial.order.planner = None;
    let order = trial.render("order").unwrap();
    let listed = row(&order, "<tr><td><b>Synthetic Lime</b>");
    assert!(
        listed.contains(r#"<td class="num neg">-3</td>"#)
            && listed.contains(&format!(">{} pkt</td>", 3 * lime + 3)),
        "{listed}"
    );
    let counter = trial.render("counter").unwrap();
    assert!(
        counter.contains("<b>3</b> items need reordering"),
        "{counter}"
    );

    // Reports: no dead stock below zero; the day's movement ends below zero.
    let reports = trial.render("reports").unwrap();
    assert!(
        dead(&reports).contains("No dead stock 👍"),
        "{}",
        dead(&reports)
    );
    trial.reports.change("daily", day()).unwrap();
    let movement = trial.render("reports").unwrap();
    let listed = row(&movement, "<tr><td>Synthetic Lime</td>");
    assert!(
        // J2 (2): below zero as Stock and the HTML's `stockLabel` write it.
        listed.ends_with("<td class=\"num\"><b>-3</b></td>"),
        "{listed}"
    );
    trial.reports.change("overview", day()).unwrap();

    // The Rate List and the workbook.
    let rates = trial.render("ratelist").unwrap();
    assert!(
        rates.contains("Synthetic Six Pack") && !rates.contains(r#"role="alert""#),
        "{rates}"
    );
    let (_, workbook) = trial.export(crate::outputs::Export::Workbook).unwrap();
    for part in [
        // -4 + 2pc of 6, as the number the HTML writes.
        r#"<Data ss:Type="Number">-3.666667</Data>"#,
        r#"<Data ss:Type="Number">-3</Data>"#,
        r#"<Data ss:Type="Number">-2</Data>"#,
    ] {
        assert!(workbook.contains(part), "{part}: {workbook}");
    }

    // A Manager: the same stock, no value, no lots, no cost.
    trial.set_owner(false).unwrap();
    let stock = trial.render("stock").unwrap();
    for part in [">-4 + 2pc</td>", ">-3</td>", ">-2</td>"] {
        assert!(stock.contains(part), "{part}: {stock}");
    }
    assert!(!stock.contains("Stock Value") && !stock.contains("stock_lots"));
    let planner = trial.render("reorder").unwrap();
    assert!(
        planner.contains(r#"<td class="num neg">-3</td>"#) && !planner.contains("Est. Cost"),
        "{planner}"
    );
    let counter = trial.render("counter").unwrap();
    assert!(
        counter.contains("<b>3</b> items need reordering"),
        "{counter}"
    );
    for tab in crate::screen_tests::MANAGER_SCREENS.iter().chain(&["bill"]) {
        let html = trial.render(tab).unwrap_or_else(|e| panic!("{tab}: {e}"));
        assert!(!html.contains(r#"role="alert""#), "{tab}: {html}");
        for cost in [
            "₹70",
            "70.00",
            "₹38",
            "38.00",
            "₹30",
            "30.00",
            "Stock Value",
        ] {
            assert!(!html.contains(cost), "{tab} shows {cost}");
        }
    }
}
