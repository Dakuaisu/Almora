//! New Bill's crate builder (HTML `openCrateBuilder` L10115-10352): a one-off crate, one loaded
//! from a saved crate and changed, its price, "Save as a reusable crate template", and a crate
//! row already on the bill opened again; such bills post as any other bill.
use std::collections::HashMap;
use std::num::NonZeroU32;

use alm_core::Role;

use crate::Trial;
use crate::bill_entry::{Header, HeaderIntent};
use crate::billing::Terms;
use crate::billing_tests::day;
use crate::counter_dashboard_tests::{cmd, dialog};
use crate::screen_tests::Root;

fn map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

fn new_bill(trial: &mut Trial) {
    trial.current = None;
    trial.render("bill").unwrap();
    trial
        .bill_header(Header::new(
            "batch1-customer",
            "2025-04-30",
            None,
            HeaderIntent::Select,
        ))
        .unwrap();
}

/// Whether Save Bill posts the open bill through the crate-sale command.
fn is_crate_sale(trial: &Trial) -> bool {
    let (draft, _) = trial.current.as_ref().unwrap();
    crate::bill_entry::crate_row::single_crate(&trial.posted, trial.role(), draft).is_some()
}

fn party_crate(trial: &mut Trial) -> u64 {
    let lime = [(1, "2", "Case")];
    crate::total_invariant_tests::save_template(trial, "Party Crate", "400", &lime)
}

#[test]
fn a_crate_is_built_priced_saved_as_a_template_and_changed_on_the_bill() {
    let root = Root::new("crate-builder");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let template = party_crate(&mut trial);
    new_bill(&mut trial);
    let html = trial.render("bill").unwrap();
    assert!(html.contains(r#"<button type="button" class="btn sm" data-action="bill_crate_build" aria-label="Build a crate">📦 Add Crate</button>"#));
    assert!(
        html.contains(r#"data-action="bill_crate_add""#),
        "the quick Add Crate stays"
    );

    trial.bill_crate_build(None).unwrap();
    let html = trial.render("bill").unwrap();
    for part in [
        r#"aria-label="Build a Crate""#,
        r#"<option value="">— Load a saved crate —</option>"#,
        r#"<input id="crate-name" class="inp" name="name" value="Mixed Crate""#,
        r#"name="qty_0" inputmode="numeric" value="6""#,
        r#"<option value="Piece" selected>Piece</option><option value="Case">Case</option>"#,
        "Suggested price (sum of contents): ₹0",
        "Pieces sell near MRP, Cases at your sell rate. Edit the price if you give a deal.",
        "Save as a reusable crate template",
        r#"name="intent" value="save">Add to Bill</button>"#,
    ] {
        assert!(html.contains(part), "{part}\n{html}");
    }
    assert_eq!(
        trial.bill_crate_builder(map(&[("name", "Mixed Crate"), ("intent", "save")])),
        Err("Add at least one item to the crate".into())
    );
    assert_eq!(
        trial.bill_crate_builder(map(&[
            ("product_q_0", "Nothing"),
            ("product_0", ""),
            ("qty_0", "6"),
            ("intent", "save"),
        ])),
        Err("Unknown item: Nothing".into())
    );
    // Six Lime pieces at its MRP and two Soda cases at its sell rate; the price follows.
    trial
        .bill_crate_builder(map(&[
            ("name", "Lunch Crate"),
            ("product_q_0", "Synthetic Lime"),
            ("product_0", "1"),
            ("qty_0", "6"),
            ("unit_0", "Piece"),
            ("intent", "add"),
        ]))
        .unwrap();
    let live = trial
        .bill_crate_live(map(&[
            ("product_q_1", "Synthetic Soda"),
            ("product_1", "2"),
            ("qty_1", "2"),
            ("unit_1", "Case"),
            ("_changed", "qty_1"),
        ]))
        .unwrap();
    let suggested = trial
        .crate_builder
        .as_ref()
        .map(|b| b.price.clone())
        .unwrap();
    assert!(live.starts_with(r#"<div id="crate-builder">"#));
    assert!(live.contains(&format!(
        r#"name="price" inputmode="decimal" value="{suggested}""#
    )));
    // A typed price is kept from then on.
    trial
        .bill_crate_live(map(&[("price", "250"), ("_changed", "price")]))
        .unwrap();
    trial
        .bill_crate_live(map(&[("qty_0", "12"), ("_changed", "qty_0")]))
        .unwrap();
    assert_eq!(trial.crate_builder.as_ref().unwrap().price, "250");
    trial
        .bill_crate_builder(map(&[("save_template", "1"), ("intent", "save")]))
        .unwrap();
    assert!(trial.crate_builder.is_none());
    assert_eq!(trial.message, "Crate template saved ✓");
    let draft = &trial.current.as_ref().unwrap().0;
    let row = &draft.crate_rows()[0];
    assert_eq!(
        (
            row.name(),
            row.rate().map(alm_core::Money::minor_units),
            row.quantity().get()
        ),
        (Some("Lunch Crate"), Some(25_000), 1)
    );
    assert_eq!(row.components().len(), 2);
    let saved = trial.projected().unwrap().snapshot.crates;
    assert!(
        saved
            .iter()
            .any(|c| c.name == "Lunch Crate" && c.price.minor_units() == 25_000)
    );

    // The row's "✎ edit" opens it again; a saved crate loads and is changed on the bill only.
    let html = trial.render("bill").unwrap();
    assert!(html.contains(r#"data-action="bill_crate_build" data-line="0" aria-label="Edit crate Lunch Crate">12pc Synthetic Lime + 2 Synthetic Soda · ✎ edit</button>"#), "{html}");
    trial.bill_crate_build(Some(0)).unwrap();
    assert!(
        trial
            .render("bill")
            .unwrap()
            .contains(r#"aria-label="Edit Crate""#)
    );
    trial
        .bill_crate_live(map(&[
            ("template", &template.to_string()),
            ("_changed", "template"),
        ]))
        .unwrap();
    let builder = trial.crate_builder.clone().unwrap();
    assert_eq!(
        (
            builder.name.as_str(),
            builder.price.as_str(),
            builder.rows.len()
        ),
        ("Party Crate", "400", 1)
    );
    trial
        .bill_crate_builder(map(&[("qty_0", "3"), ("intent", "save")]))
        .unwrap();
    let draft = &trial.current.as_ref().unwrap().0;
    assert_eq!(
        draft.crate_rows().len(),
        1,
        "the row was changed, not added"
    );
    assert_eq!(draft.crate_rows()[0].components()[0].quantity.get(), 3);
    assert_eq!(
        trial.projected().unwrap().snapshot.crates.len(),
        2,
        "the saved crate itself is unchanged"
    );

    // A changed crate is no saved crate: the bill goes through Owner review and posts.
    trial
        .bill_header(Header::new(
            "batch1-customer",
            "2025-04-30",
            None,
            HeaderIntent::Save,
        ))
        .unwrap();
    let html = trial.render("bill").unwrap();
    assert!(!is_crate_sale(&trial) && html.contains(">Owner review</button>"));
    trial
        .sale_prepare(&Terms {
            date: "2025-04-30".into(),
            paid: "0".into(),
            mode: String::new(),
        })
        .unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    trial.sale_confirm(serial).unwrap();
    let estimate = trial.render("estimate").unwrap();
    assert!(estimate.contains("Crate: Party Crate"), "{estimate}");
}

#[test]
fn a_manager_builds_a_crate_and_posts_it_and_an_unchanged_saved_crate_stays_a_crate_sale() {
    let root = Root::new("crate-builder-manager");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let template = party_crate(&mut trial);
    new_bill(&mut trial);
    trial.bill_crate_add(template, NonZeroU32::MIN).unwrap();
    trial
        .bill_header(Header::new(
            "batch1-customer",
            "2025-04-30",
            None,
            HeaderIntent::Save,
        ))
        .unwrap();
    let html = trial.render("bill").unwrap();
    assert!(
        is_crate_sale(&trial) && !html.contains(">Owner review</button>"),
        "the quick saved crate posts as a crate sale"
    );

    trial.set_owner(false).unwrap();
    new_bill(&mut trial);
    trial.bill_crate_build(None).unwrap();
    trial
        .bill_crate_builder(map(&[
            ("name", "Manager Crate"),
            ("product_q_0", "Synthetic Lime"),
            ("product_0", "1"),
            ("qty_0", "2"),
            ("unit_0", "Case"),
            ("price", "230"),
            ("intent", "save"),
        ]))
        .unwrap();
    trial
        .bill_header(Header::new(
            "batch1-customer",
            "2025-04-30",
            None,
            HeaderIntent::Save,
        ))
        .unwrap();
    let html = trial.render("bill").unwrap();
    assert!(
        !is_crate_sale(&trial) && html.contains("Save Bill</button>"),
        "{html}"
    );
    assert!(!html.contains("Buy") && !html.contains("cost"));
    let invoice = trial.bill_post("0").unwrap();
    assert!(trial.invoice_fresh, "the saved bill opens");
    let estimate = trial.render("estimate").unwrap();
    assert!(
        estimate.contains(&format!("Estimate-{invoice}-")),
        "{estimate}"
    );
    assert!(estimate.contains("Crate: Manager Crate"), "{estimate}");
}

/// A price typed and sent at once (Enter before the live update) is the price, and an item
/// typed over a picked one is found by its exact name or refused (HTML L10236, `prodByItem`).
#[test]
fn a_typed_price_sent_at_once_is_kept_and_a_typed_over_item_is_not_the_picked_one() {
    let root = Root::new("crate-builder-typed");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    new_bill(&mut trial);
    trial.bill_crate_build(None).unwrap();
    trial
        .bill_crate_builder(map(&[
            ("product_q_0", "Synthetic Lime"),
            ("product_0", "1"),
            ("qty_0", "6"),
            ("unit_0", "Piece"),
            ("intent", "pick"),
        ]))
        .unwrap();
    let suggested = trial.crate_builder.as_ref().unwrap().price.clone();
    assert_ne!(suggested, "250");
    // No live update came: the form's own fields carry the typed price.
    trial
        .bill_crate_builder(map(&[
            ("product_q_0", "Synthetic Lime"),
            ("product_0", "1"),
            ("qty_0", "6"),
            ("unit_0", "Piece"),
            ("price", "250"),
            ("intent", "save"),
        ]))
        .unwrap();
    let draft = &trial.current.as_ref().unwrap().0;
    assert_eq!(
        draft.crate_rows()[0]
            .rate()
            .map(alm_core::Money::minor_units),
        Some(25_000)
    );

    // Soda typed over the picked Lime, not chosen from the list: the Soda, by its name.
    trial.bill_crate_build(None).unwrap();
    trial
        .bill_crate_builder(map(&[
            ("product_q_0", "Synthetic Soda"),
            ("product_0", "1"),
            ("qty_0", "2"),
            ("unit_0", "Case"),
            ("price", "100"),
            ("intent", "save"),
        ]))
        .unwrap();
    let draft = &trial.current.as_ref().unwrap().0;
    assert_eq!(
        draft.crate_rows()[1].components()[0].product,
        alm_core::ProductId::new(2)
    );
    // A name no product has is refused, whatever ID the box held.
    trial.bill_crate_build(None).unwrap();
    assert_eq!(
        trial.bill_crate_builder(map(&[
            ("product_q_0", "Synthetic Lim"),
            ("product_0", "1"),
            ("qty_0", "2"),
            ("unit_0", "Case"),
            ("intent", "save"),
        ])),
        Err("Unknown item: Synthetic Lim".into())
    );
}

/// `+priceIn.value || Math.round(suggestedPrice())` (HTML L10312): a price that is no number is
/// the suggestion. One below zero, or with part of a paisa, is a number and is refused.
#[test]
fn a_price_that_is_no_number_is_the_suggestion() {
    let root = Root::new("crate-builder-bad-price");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    new_bill(&mut trial);
    let build = |trial: &mut Trial, price: &str| {
        trial.bill_crate_build(None).unwrap();
        trial.bill_crate_builder(map(&[
            ("product_q_0", "Synthetic Lime"),
            ("product_0", "1"),
            ("qty_0", "6"),
            ("unit_0", "Piece"),
            ("product_q_1", "Synthetic Soda"),
            ("product_1", "2"),
            ("qty_1", "00"),
            ("unit_1", "Case"),
            ("price", price),
            ("intent", "save"),
        ]))
    };
    for price in ["", "0", "abc", "₹250"] {
        build(&mut trial, price).unwrap();
    }
    let rates: Vec<_> = trial
        .current
        .as_ref()
        .unwrap()
        .0
        .crate_rows()
        .iter()
        .map(|row| row.rate().unwrap())
        .collect();
    assert_eq!(rates.len(), 4);
    assert!(rates[0].minor_units() > 0);
    assert!(rates.iter().all(|rate| *rate == rates[0]), "{rates:?}");
    for price in ["-5", "12.345"] {
        assert_eq!(
            build(&mut trial, price),
            Err("Enter the crate price in rupees.".into()),
            "{price}"
        );
    }
}

/// Item 13: Edit Bill is the same form as New Bill (`buildBillForm` L3603, L3765, L4179): it
/// builds a crate, and a crate row's "✎ edit" opens it again. A crate changed only in price stays
/// the posted crate; one with other contents goes as a new row (`keep: None`).
#[test]
fn edit_bill_builds_a_crate_and_changes_one() {
    let root = Root::new("edit-crate-builder");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    new_bill(&mut trial);
    trial
        .bill_add(alm_core::ProductId::new(1), NonZeroU32::MIN)
        .unwrap();
    trial
        .bill_header(Header::new(
            "batch1-customer",
            "2025-04-30",
            None,
            HeaderIntent::Save,
        ))
        .unwrap();
    let id = trial.current.as_ref().unwrap().0.id();
    trial
        .sale_prepare(&Terms {
            date: "2025-04-30".into(),
            paid: "0".into(),
            mode: String::new(),
        })
        .unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    trial.sale_confirm(serial).unwrap();
    trial.refresh().unwrap();
    let lime = |trial: &mut Trial| {
        trial.refresh().unwrap();
        trial
            .posted
            .product_stock_pieces(alm_core::ProductId::new(1))
            .unwrap()
    };
    let posted = lime(&mut trial);
    let save = |trial: &mut Trial, intent: &str| {
        trial
            .sale_edit_save(map(&[("id", &id.to_string()), ("intent", intent)]))
            .unwrap();
    };

    trial.sale_edit_open(id).unwrap();
    let html = trial.render("sales").unwrap();
    assert!(html.contains(r#"<button class="btn sm" type="submit" name="intent" value="build_crate" aria-label="Build a crate" formnovalidate>📦 Add Crate</button>"#), "{html}");
    save(&mut trial, "build_crate");
    let html = trial.render("sales").unwrap();
    assert!(html.contains(r#"aria-label="Build a Crate""#), "{html}");
    assert!(html.contains(r#"<form data-action="sale_edit_crate_builder" data-payload="terms""#));
    assert!(html.contains(r#"data-action="sale_edit_crate_close""#));
    trial
        .bill_crate_builder(map(&[
            ("name", "Lunch Crate"),
            ("product_q_0", "Synthetic Lime"),
            ("product_0", "1"),
            ("qty_0", "6"),
            ("unit_0", "Piece"),
            ("price", "90"),
            ("intent", "save"),
        ]))
        .unwrap();
    assert!(trial.crate_builder.is_none());
    let crates = trial.bill_edit.as_ref().unwrap().edit.crates.clone();
    assert_eq!((crates.len(), crates[0].keep), (1, None));
    let html = trial.render("sales").unwrap();
    assert!(
        html.contains(r#"value="edit_crate:0""#) && html.contains("6pc Synthetic Lime · ✎ edit"),
        "{html}"
    );
    save(&mut trial, "save");
    assert_eq!(lime(&mut trial), posted - 6);
    let (review, _) = trial.posted.current_sale(Role::Owner, id).unwrap();
    assert_eq!(
        review.draft().crate_rows()[0].rate(),
        Some(alm_core::Money::from_minor_units(9_000))
    );

    // Only the price: the posted crate is kept, and no stock moves.
    trial.sale_edit_open(id).unwrap();
    save(&mut trial, "edit_crate:0");
    assert_eq!(
        trial.crate_builder.as_ref().map(|b| (b.row, b.edit)),
        Some((Some(0), true))
    );
    trial
        .bill_crate_builder(map(&[("price", "95"), ("intent", "save")]))
        .unwrap();
    assert_eq!(
        trial.bill_edit.as_ref().unwrap().edit.crates[0].keep,
        Some(0)
    );
    save(&mut trial, "save");
    assert_eq!(lime(&mut trial), posted - 6);
    let (review, _) = trial.posted.current_sale(Role::Owner, id).unwrap();
    assert_eq!(
        review.draft().crate_rows()[0].rate(),
        Some(alm_core::Money::from_minor_units(9_500))
    );

    // Other contents: a new crate row, and three pieces go back.
    trial.sale_edit_open(id).unwrap();
    save(&mut trial, "edit_crate:0");
    trial
        .bill_crate_builder(map(&[("qty_0", "3"), ("intent", "save")]))
        .unwrap();
    assert_eq!(trial.bill_edit.as_ref().unwrap().edit.crates[0].keep, None);
    save(&mut trial, "save");
    assert_eq!(lime(&mut trial), posted - 3);
}

#[test]
fn crate_builder_changed_list_respects_template_and_price_order() {
    let root = Root::new("crate-builder-changed-list");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let template = party_crate(&mut trial);
    new_bill(&mut trial);
    trial.bill_crate_build(None).unwrap();

    // Old price on screen does NOT freeze the suggestion when _changed does not name price.
    trial
        .bill_crate_live(map(&[
            ("product_q_0", "Synthetic Lime"),
            ("product_0", "1"),
            ("qty_0", "2"),
            ("unit_0", "Case"),
            ("price", "0"),
            ("_changed", "qty_0"),
        ]))
        .unwrap();
    let b = trial.crate_builder.as_ref().unwrap();
    assert!(!b.touched, "old price must not freeze suggestion");
    assert_ne!(b.price, "0");

    // Choosing a template and pressing Add to Bill straight away loads the template.
    trial
        .bill_crate_builder(map(&[
            ("template", &template.to_string()),
            ("price", "99"),
            ("_changed", "price template"),
            ("intent", "save"),
        ]))
        .unwrap();
    let row = &trial.current.as_ref().unwrap().0.crate_rows()[0];
    assert_eq!(row.name(), Some("Party Crate"));
    assert_eq!(
        row.rate(),
        Some(alm_core::Money::from_minor_units(40_000)),
        "price typed before template does not win"
    );

    // A price typed after the template wins.
    trial.bill_crate_build(None).unwrap();
    trial
        .bill_crate_builder(map(&[
            ("template", &template.to_string()),
            ("price", "350"),
            ("_changed", "template price"),
            ("intent", "save"),
        ]))
        .unwrap();
    let row = &trial.current.as_ref().unwrap().0.crate_rows()[1];
    assert_eq!(row.name(), Some("Party Crate"));
    assert_eq!(
        row.rate(),
        Some(alm_core::Money::from_minor_units(35_000)),
        "price typed after template wins"
    );
}

#[test]
fn read_builder_keeps_open_crate_when_template_is_missing() {
    let root = Root::new("crate-builder-keep-on-error");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    new_bill(&mut trial);
    trial.bill_crate_build(None).unwrap();
    trial
        .bill_crate_live(map(&[("name", "Weekend Crate"), ("_changed", "name")]))
        .unwrap();
    let before = trial.crate_builder.clone();
    assert_eq!(
        trial.bill_crate_live(map(&[
            ("name", "Broken"),
            ("template", "99999"),
            ("_changed", "name template"),
        ])),
        Err("Choose a saved crate.".into())
    );
    assert_eq!(
        trial.crate_builder, before,
        "dialog must stay open as before"
    );
    let body = trial
        .bill_crate_live(map(&[("name", "Weekend Crate 2"), ("_changed", "name")]))
        .unwrap();
    assert!(body.contains("Weekend Crate 2"), "{body}");
}

#[test]
fn crate_builder_cancel_matches_close_on_new_bill_and_edit_bill() {
    let root = Root::new("crate-builder-cancel-close");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    new_bill(&mut trial);

    // On New Bill, both × and Cancel send bill_crate_builder_close.
    trial.bill_crate_build(None).unwrap();
    let html = trial.render("bill").unwrap();
    assert!(
        html.contains(r#"aria-label="Close" data-action="bill_crate_builder_close""#),
        "{html}"
    );
    assert!(
        html.contains(r#"data-drop data-action="bill_crate_builder_close">Cancel</button>"#),
        "{html}"
    );
    assert!(!html.contains("sale_edit_crate_close"), "{html}");
    let live = trial
        .bill_crate_live(map(&[("name", "New Bill Crate"), ("_changed", "name")]))
        .unwrap();
    assert!(
        live.contains(r#"data-drop data-action="bill_crate_builder_close">Cancel</button>"#),
        "{live}"
    );
    assert!(!live.contains("sale_edit_crate_close"), "{live}");
    trial.crate_builder = None;

    // Post a bill, open Edit Bill, then open Crate Builder over Edit Bill:
    // both × and Cancel must send sale_edit_crate_close.
    trial
        .bill_add(alm_core::ProductId::new(1), NonZeroU32::MIN)
        .unwrap();
    trial
        .bill_header(Header::new(
            "batch1-customer",
            "2025-04-30",
            None,
            HeaderIntent::Save,
        ))
        .unwrap();
    let id = trial.current.as_ref().unwrap().0.id();
    trial
        .sale_prepare(&Terms {
            date: "2025-04-30".into(),
            paid: "0".into(),
            mode: String::new(),
        })
        .unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    trial.sale_confirm(serial).unwrap();
    trial.refresh().unwrap();

    trial.sale_edit_open(id).unwrap();
    trial
        .sale_edit_save(map(&[("id", &id.to_string()), ("intent", "build_crate")]))
        .unwrap();
    let html = trial.render("sales").unwrap();
    assert!(
        html.contains(r#"aria-label="Close" data-action="sale_edit_crate_close""#),
        "{html}"
    );
    assert!(
        html.contains(r#"data-drop data-action="sale_edit_crate_close">Cancel</button>"#),
        "{html}"
    );
    assert!(!html.contains("bill_crate_builder_close"), "{html}");
    let live = trial
        .bill_crate_live(map(&[("name", "Edit Bill Crate"), ("_changed", "name")]))
        .unwrap();
    assert!(
        live.contains(r#"data-drop data-action="sale_edit_crate_close">Cancel</button>"#),
        "{live}"
    );
    assert!(!live.contains("bill_crate_builder_close"), "{live}");
}

/// The Crates screen's builder (ALM_Business_Manager.html L7957-8016, `opts.template`) keeps New
/// Bill's rules and saves the crate itself.
#[test]
fn the_crates_screen_builds_a_crate_by_new_bills_rules() {
    let root = Root::new("crates-builder");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let html = trial.render("crates").unwrap();
    assert!(
        html.contains("No crates yet — press New Crate above to build your first mixed crate"),
        "{html}"
    );
    assert_eq!(dialog(&html), "");
    trial.crate_open(None).unwrap();
    let html = trial.render("crates").unwrap();
    let open = dialog(&html);
    for part in [
        r#"<div class="modal lg" role="dialog" aria-modal="true" aria-label="New Crate" data-guard="crate_builder"><h3>📦 New Crate"#,
        // The first submit button is a dead one, so Enter does nothing.
        r#"<form data-action="crate_submit" data-payload="terms" data-live="bill_crate_live" data-target="crate-builder"><button type="submit" disabled hidden"#,
        r#"name="name" value="Mixed Crate""#,
        r#"name="qty_0" inputmode="numeric" value="6""#,
        r#"<option value="Piece" selected>Piece</option><option value="Case">Case</option>"#,
        r#"name="intent" value="remove:0" aria-label="Remove crate item 1" formnovalidate>×</button>"#,
        "Suggested price (sum of contents): ₹0",
        "Pieces sell near MRP, Cases at your sell rate. Edit the price if you give a deal.",
        r#"data-once type="submit" name="intent" value="save">Save Crate</button>"#,
    ] {
        assert!(open.contains(part), "{part}: {open}");
    }
    assert!(!open.contains("save_template") && !open.contains("Saved Templates"));
    assert_eq!(
        trial.crate_submit(map(&[("qty_0", "6"), ("intent", "save")])),
        Err("Add at least one item to the crate".into())
    );

    // Two cases of Lime by its exact name, a row of nothing, one of none and one taken out.
    trial
        .crate_submit(map(&[
            ("product_q_0", "Synthetic Lime"),
            ("qty_0", "2"),
            ("unit_0", "Case"),
            ("intent", "add"),
        ]))
        .unwrap();
    for _ in 0..2 {
        trial.crate_submit(map(&[("intent", "add")])).unwrap();
    }
    trial
        .crate_submit(map(&[
            ("product_q_1", "Synthetic Soda"),
            ("qty_1", "0"),
            ("product_q_2", "Synthetic Soda"),
            ("qty_2", ""),
            ("product_q_3", "Not An Item"),
            ("intent", "remove:3"),
        ]))
        .unwrap();
    assert_eq!(trial.crate_builder.as_ref().unwrap().rows.len(), 3);
    let html = trial.render("crates").unwrap();
    let open = dialog(&html);
    assert!(
        open.contains(r#"name="price" inputmode="decimal" value="241""#)
            && open.contains("Suggested price (sum of contents): ₹241"),
        "the price follows the contents: {open}"
    );
    // A cleared name and price are "Crate" and the suggestion.
    trial
        .crate_submit(map(&[("name", " "), ("price", "0"), ("intent", "save")]))
        .unwrap();
    assert_eq!(trial.message, "Crate saved ✓");
    assert!(trial.crate_builder.is_none());
    let held = trial.projected().unwrap().snapshot.crates;
    assert_eq!(
        (held[0].name.as_str(), held[0].price.minor_units()),
        ("Crate", 24_100)
    );
    let first = held[0].id;

    // Another crate starts from a saved one, and stays another crate.
    trial.crate_open(None).unwrap();
    let live = trial
        .bill_crate_live(map(&[
            ("template", &first.to_string()),
            ("_changed", "template"),
        ]))
        .unwrap();
    assert!(
        live.contains(r#"<label for="crate-template">Saved Templates</label>"#)
            && live.contains(r#"aria-label="Crate item 1" value="Synthetic Lime""#),
        "{live}"
    );
    trial
        .crate_submit(map(&[
            ("name", "Party"),
            ("price", "200"),
            ("_changed", "name price"),
            ("intent", "save"),
        ]))
        .unwrap();
    let held = trial.projected().unwrap().snapshot.crates;
    assert_eq!(held.len(), 2);
    let party = held.iter().find(|held| held.name == "Party").unwrap().id;
    // ✎ Edit changes the crate it was opened for.
    trial.crate_open(Some(party)).unwrap();
    let html = trial.render("crates").unwrap();
    assert!(dialog(&html).contains(r#"aria-label="Edit Crate""#));
    trial
        .crate_submit(map(&[("qty_0", "3"), ("intent", "save")]))
        .unwrap();
    let held = trial.projected().unwrap().snapshot.crates;
    let changed = held.iter().find(|held| held.id == party).unwrap();
    assert_eq!((held.len(), changed.price.minor_units()), (2, 20_000));
}

/// A piece without an MRP counts as nothing (L7969-7973); a Manager gets the suggestion too, as it
/// is made of selling rates.
#[test]
fn a_piece_without_an_mrp_counts_as_nothing_and_a_manager_gets_the_suggestion() {
    let root = Root::new("crates-no-mrp");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let pieces = [(2, "4", "Piece"), (1, "1", "Case")];
    crate::total_invariant_tests::save_template(&mut trial, "Mixed", "150", &pieces);
    let html = trial.render("crates").unwrap();
    assert!(
        html.contains(r#"<td class="num" title="Sum of contents at today's rates">₹121</td>"#),
        "{html}"
    );
    trial.set_owner(false).unwrap();
    trial.crate_open(None).unwrap();
    let live = trial
        .bill_crate_live(map(&[
            ("product_q_0", "Synthetic Lime"),
            ("qty_0", "2"),
            ("unit_0", "Case"),
            ("_changed", "product_q_0 qty_0 unit_0"),
        ]))
        .unwrap();
    assert!(live.contains("(sum of contents): ₹241<"), "{live}");
    assert!(!live.contains("cost") && !live.contains("Buy"), "{live}");
}

#[test]
fn deleting_a_saved_crate_asks_in_a_dialog() {
    let root = Root::new("crates-delete");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = party_crate(&mut trial);
    let html = trial.render("crates").unwrap();
    assert!(html.contains(&format!(r#"data-action="crate_delete_open" data-id="{id}" aria-label="Delete Party Crate">✕</button>"#)), "{html}");
    assert!(!html.contains(r#"data-action="crate_delete""#));
    trial.crate_delete_open(id).unwrap();
    let html = trial.render("crates").unwrap();
    let question = dialog(&html);
    for part in [
        "⚠️ Delete crate 'Party Crate'?",
        "Only removes the template — old bills that used it are not affected.",
    ] {
        assert!(question.contains(part), "{part}: {question}");
    }
    let state = std::sync::Mutex::new(trial);
    let kept = crate::crates::crate_close(cmd(&state, "crate_close")).unwrap();
    assert!(dialog(&kept).is_empty() && kept.contains("<b>Party Crate</b>"));
    let mut trial = state.into_inner().unwrap();
    trial.crate_delete_open(id).unwrap();
    trial.crate_delete(id).unwrap();
    let html = trial.render("crates").unwrap();
    assert!(!html.contains("Party Crate"), "{html}");
}
