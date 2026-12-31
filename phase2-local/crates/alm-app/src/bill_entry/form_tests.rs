//! New Bill's form as the HTML has it: its blank rows (L3553-3592, L3602-3609, L3644-3648), the
//! item suggestions (L3663-3670), Pcs/Pkt (L3695-3698) and what Save asks for first (L4026-4038).
use std::num::NonZeroU32;

use super::*;
use crate::billing_tests::day;
use crate::refusals::{NO_BILL_DATE, NO_CUSTOMER, NO_ITEM};
use crate::screen_tests::Root;

const DATE: &str = "2025-04-30";
const CUSTOMER: &str = "batch1-customer";

fn opened(name: &str) -> (Root, Trial) {
    let root = Root::new(name);
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.render("bill").unwrap();
    (root, trial)
}

/// A blank row's form as the page sends it.
fn typed(row: u64, item: &str, product: &str, quantity: &str) -> Line {
    Line {
        row: row.to_string(),
        product_q: item.into(),
        product: product.into(),
        quantity: quantity.into(),
    }
}

/// The blank rows as drawn: each one's number, item text and quantity.
fn drawn(html: &str) -> Vec<(u64, String, String)> {
    html.split(r#"<form id="bill-item-"#)
        .skip(1)
        .map(|form| {
            let form = &form[..form.find("</form>").unwrap()];
            let value = |id: &str| {
                let tag = &form[form.find(id).unwrap()..];
                let value = &tag[tag.find(r#" value=""#).unwrap() + 8..];
                value[..value.find('"').unwrap()].to_owned()
            };
            (
                form[..form.find('"').unwrap()].parse().unwrap(),
                value(r#"id="bill-item-q-"#),
                value(r#"id="bill-item-qty-"#),
            )
        })
        .collect()
}

fn numbers(trial: &mut Trial) -> Vec<u64> {
    let html = trial.render("bill").unwrap();
    drawn(&html)
        .into_iter()
        .map(|(number, ..)| number)
        .collect()
}

fn lines(trial: &Trial) -> Vec<(u64, u32)> {
    let (draft, _) = trial.current.as_ref().unwrap();
    draft
        .lines()
        .iter()
        .map(|line| (line.product_id().value(), line.quantity().whole().unwrap()))
        .collect()
}

fn save(trial: &mut Trial) -> Result<(), String> {
    trial.bill_header(Header::new(CUSTOMER, DATE, None, Intent::Save))
}

#[test]
fn a_fresh_bill_has_one_blank_row_and_add_item_adds_one_above_or_below_the_lines() {
    let (_root, mut trial) = opened("form-add");
    trial.fresh_bill(&[]).unwrap();
    let html = trial.render("bill").unwrap();
    let first = drawn(&html);
    assert_eq!(first.len(), 1, "{html}");
    assert_eq!((first[0].1.as_str(), first[0].2.as_str()), ("", ""));
    assert!(!html.contains(" data-focus"), "nothing takes the focus");
    // Both buttons above and below the lines, in the HTML's order (L3553-3592).
    assert_eq!(html.matches("＋ Add Item</button>").count(), 2);
    assert_eq!(html.matches(r#"data-action="bill_crate_build""#).count(), 2);
    let at = |text: &str| html.find(text).unwrap();
    assert!(at(r#"data-action="bill_crate_build""#) < at(r#"data-action="bill_row_add">"#));
    assert!(at(r#"data-action="bill_row_add">"#) < at(r#"id="bill-item-"#));
    let below = at(r#"data-action="bill_row_add" data-q="focus">"#);
    assert!(at("</form>") < below && html.rfind(r#"data-action="bill_crate_build""#) > Some(below));

    trial.bill_row_add(false).unwrap();
    let html = trial.render("bill").unwrap();
    assert_eq!(drawn(&html).len(), 2);
    assert!(!html.contains(" data-focus"), "the upper button: {html}");
    trial.bill_row_add(true).unwrap();
    let html = trial.render("bill").unwrap();
    let rows = drawn(&html);
    assert_eq!(rows.len(), 3);
    let last = &html[html
        .find(&format!(r#"id="bill-item-q-{}""#, rows[2].0))
        .unwrap()..];
    assert!(last[..last.find('>').unwrap()].contains(" data-focus"));
    assert_eq!(html.matches(" data-focus").count(), 1);
    let again = trial.render("bill").unwrap();
    assert!(!again.contains(" data-focus"), "on one draw only");
}

#[test]
fn a_picked_item_or_a_crate_takes_the_place_of_a_blank_row() {
    let (_root, mut trial) = opened("form-pick");
    trial.bill_row_add(false).unwrap();
    let rows = numbers(&mut trial);
    assert_eq!(rows.len(), 2);
    trial
        .bill_row_pick(&typed(rows[0], "Synthetic Lime", "1", ""))
        .unwrap();
    trial
        .bill_row_pick(&typed(rows[1], "Synthetic Soda", "2", "4"))
        .unwrap();
    assert_eq!(lines(&trial), [(1, 1), (2, 4)], "1 when none is typed");
    assert!(numbers(&mut trial).is_empty(), "no row was added");

    // A crate takes an empty last row, and leaves one with something typed in it (L3602-3609).
    trial
        .send(&alm_sync::Intent::SaveCrate(alm_sync::CrateTerms {
            id: None,
            name: "Party".into(),
            price: alm_core::Money::from_minor_units(40_000),
            components: vec![(1, 2.into(), false)],
        }))
        .unwrap();
    let template = trial.bill_crates()[0].0;
    trial.bill_row_add(false).unwrap();
    trial.bill_crate_add(template, NonZeroU32::MIN).unwrap();
    trial.render("bill").unwrap();
    assert!(numbers(&mut trial).is_empty());
    trial.bill_row_add(false).unwrap();
    let row = numbers(&mut trial)[0];
    trial.bill_row_typed(&typed(row, "lim", "", "")).unwrap();
    trial.bill_crate_add(template, NonZeroU32::MIN).unwrap();
    trial.render("bill").unwrap();
    assert_eq!(numbers(&mut trial), [row]);
}

#[test]
fn removing_a_row_leaves_one_on_an_empty_bill_and_none_beside_a_line() {
    let (_root, mut trial) = opened("form-remove");
    let row = numbers(&mut trial)[0];
    trial.bill_row_remove(row).unwrap();
    let next = numbers(&mut trial);
    assert_eq!(next.len(), 1, "a bill without lines keeps one (L3646)");
    assert_ne!(next[0], row, "never the same row again");
    trial.bill_add(ProductId::new(1), NonZeroU32::MIN).unwrap();
    trial.bill_row_remove(next[0]).unwrap();
    assert!(numbers(&mut trial).is_empty());
}

#[test]
fn what_is_typed_in_a_row_stays_in_that_row_and_never_turns_up_in_another() {
    let (_root, mut trial) = opened("form-typed");
    trial.bill_row_add(false).unwrap();
    let rows = numbers(&mut trial);
    let reply = trial
        .bill_row_typed(&typed(rows[1], "Syn & \"co\"", "", "7"))
        .unwrap();
    assert_eq!(
        reply, r#"<span class="tag" id="bill-status">UNSAVED</span>"#,
        "the row itself is not drawn again while it is typed in"
    );
    let kept = |html: &str| {
        assert_eq!(
            drawn(html),
            [
                (rows[0], String::new(), String::new()),
                (rows[1], "Syn &amp; &quot;co&quot;".into(), "7".into()),
            ],
            "{html}"
        );
    };
    kept(&trial.render("bill").unwrap());
    // Another action, and a live answer, draw it as typed.
    trial
        .bill_header(Header::new(CUSTOMER, DATE, None, Intent::Select))
        .unwrap();
    kept(&trial.render("bill").unwrap());
    kept(
        &trial
            .bill_header_live(&HeaderTyped::new(CUSTOMER, "Synthetic Customer", DATE, "2"))
            .unwrap(),
    );
    trial.bill_row_remove(rows[1]).unwrap();
    trial.bill_row_add(false).unwrap();
    for (_, item, quantity) in drawn(&trial.render("bill").unwrap()) {
        assert_eq!((item.as_str(), quantity.as_str()), ("", ""));
    }
    for forged in ["", "0", "99", "x"] {
        let line = Line {
            row: forged.into(),
            ..typed(1, "x", "", "")
        };
        assert_eq!(trial.bill_row_typed(&line).unwrap_err(), "Unknown line.");
    }
    trial.start_bill(None).unwrap();
    assert_eq!(numbers(&mut trial).len(), 1, "a new bill starts anew");
}

#[test]
fn a_row_never_filled_is_dropped_at_save_and_one_with_text_stays_to_be_seen() {
    let (_root, mut trial) = opened("form-save");
    trial.bill_add(ProductId::new(1), NonZeroU32::MIN).unwrap();
    trial.bill_row_add(false).unwrap();
    trial.bill_row_add(false).unwrap();
    let rows = numbers(&mut trial);
    trial
        .bill_row_typed(&typed(rows[1], "Bina", "", ""))
        .unwrap();
    save(&mut trial).unwrap();
    // The answer still draws a row that is going, for the page to keep if it was typed in since.
    let html = trial.render("bill").unwrap();
    assert_eq!(
        drawn(&html).len(),
        2 + usize::from(rows.len() == 3),
        "{html}"
    );
    let leaving: Vec<_> = html.matches("data-flush data-leaving>").collect();
    assert_eq!(leaving.len(), rows.len() - 1, "{html}");
    assert_eq!(numbers(&mut trial), [rows[1]], "then only the typed one");
    assert!(trial.current.as_ref().unwrap().1, "the bill is saved");
    assert_eq!(lines(&trial), [(1, 1)]);

    // Typed in while the save was on its way: the row is back, with its text.
    trial
        .bill_row_typed(&typed(rows[0], "Soda", "", "3"))
        .unwrap();
    let html = trial.render("bill").unwrap();
    assert_eq!(
        drawn(&html),
        [
            (rows[0], "Soda".into(), "3".into()),
            (rows[1], "Bina".into(), String::new()),
        ]
    );
    let id = trial.current.as_ref().unwrap().0.id();
    trial.bill_open(id).unwrap();
    assert!(numbers(&mut trial).is_empty(), "a saved bill has no blanks");
}

#[test]
fn an_item_picked_before_its_quantity_could_be_read_is_added_once_it_can() {
    let (_root, mut trial) = opened("form-quantity");
    let row = numbers(&mut trial)[0];
    let split = alm_core::confirmation::splits_piece("Synthetic Soda", NonZeroU32::MIN);
    for (wrong, words) in [
        ("0", crate::refusals::BAD_QUANTITY),
        ("--1", crate::refusals::BAD_QUANTITY),
        ("-", crate::refusals::BAD_QUANTITY),
        ("1.0005", crate::refusals::BAD_QUANTITY),
        ("two", crate::refusals::BAD_QUANTITY),
        ("1.5", split.as_str()),
    ] {
        let line = typed(row, "Synthetic Soda", "2", wrong);
        let refused = trial.bill_row_typed(&line).unwrap_err();
        assert_eq!(
            refused,
            format!("FIELD\tbill-item-qty-{row}\t{words}"),
            "{wrong}"
        );
        assert_eq!(trial.bill_row_pick(&line).unwrap_err(), refused);
        assert_eq!(
            save(&mut trial).unwrap_err(),
            refused,
            "Save asks for it too"
        );
        assert!(lines(&trial).is_empty());
        let html = trial.render("bill").unwrap();
        assert_eq!(drawn(&html), [(row, "Synthetic Soda".into(), wrong.into())]);
        assert!(html.contains(r#"data-picked="product""#), "{html}");
    }
    trial
        .bill_row_typed(&typed(row, "Synthetic Soda", "2", "6"))
        .unwrap();
    save(&mut trial).unwrap();
    assert_eq!(lines(&trial), [(2, 6)]);
    assert!(numbers(&mut trial).is_empty());
}

#[test]
fn typing_in_a_blank_row_is_unsaved_work_and_a_blank_row_alone_is_not() {
    let (_root, mut trial) = opened("form-question");
    trial.bill_row_add(false).unwrap();
    assert_eq!(trial.bill_new("sales", None).unwrap(), "bill");
    assert!(trial.bill_question.is_none());
    let row = numbers(&mut trial)[0];
    trial.bill_row_typed(&typed(row, "lime", "", "")).unwrap();
    assert_eq!(trial.bill_new("sales", None).unwrap(), "sales");
    assert!(trial.bill_question.is_some());
}

/// `saveBill` (L4026-4038): the items, then the customer, then the date.
#[test]
fn save_asks_for_the_items_then_the_customer_then_the_date() {
    let (_root, mut trial) = opened("form-order");
    let ask = |trial: &mut Trial, customer: &str, date: &str, intent| {
        trial
            .bill_header(Header::new(customer, date, None, intent).typed(""))
            .unwrap_err()
    };
    let no_date = format!("FIELD\tbill-date\t{NO_BILL_DATE}");
    assert_eq!(NO_ITEM, "Add at least one item with quantity");
    assert_eq!(NO_CUSTOMER, "Choose a customer (or 'Local - Neighbor')");
    assert_eq!(NO_BILL_DATE, "Pick the bill date");
    assert_eq!(ask(&mut trial, "", "", Intent::Save), NO_ITEM);
    trial.bill_add(ProductId::new(1), NonZeroU32::MIN).unwrap();
    assert_eq!(ask(&mut trial, "", "", Intent::Save), NO_CUSTOMER);
    let header = |date: &str| Header::new(CUSTOMER, date, None, Intent::Save);
    assert_eq!(trial.bill_header(header("")).unwrap_err(), no_date);
    trial.bill_header(header(DATE)).unwrap();

    // The date and the loading charge can be set before a customer is chosen.
    trial.start_bill(None).unwrap();
    trial
        .bill_header(Header::new("", "2025-04-29", Some("2"), Intent::Select).typed(""))
        .unwrap();
    let draft = &trial.current.as_ref().unwrap().0;
    assert_eq!(draft.bill_date(), Some("2025-04-29".parse().unwrap()));
    assert_eq!(draft.loading_rate(), alm_core::Money::from_minor_units(200));
    assert_eq!(draft.customer(), &alm_core::DraftCustomer::Unassigned);
    assert_eq!(ask(&mut trial, "", "", Intent::Select), no_date);
}

/// "company · stock N" (L3663-3670) for both roles, below zero too (DEC-041), without a cost.
#[test]
fn each_item_suggestion_says_its_company_and_stock_to_both_roles() {
    let (_root, mut trial) = opened("form-stock");
    let six = crate::dec039_tests::six_pack(&mut trial);
    let sold = crate::dec039_tests::row("1", "34", "Piece", "10", "rate");
    crate::dec039_tests::bill(&mut trial, six, CUSTOMER, &sold);
    crate::dec041_tests::confirm(&mut trial);
    let id = crate::dec041_tests::saved(&mut trial, 1, 53);
    crate::dec041_tests::confirm(&mut trial);
    trial.sale_edit_open(id).unwrap();
    for owner in [true, false] {
        trial.set_owner(owner).unwrap();
        for found in [trial.bill_item_search(""), trial.sale_edit_item_search("")] {
            for note in [
                "<span>Synthetic Lime</span><small> · stock -3</small>",
                "<span>Synthetic Soda</span><small> · stock 40</small>",
                "<span>Synthetic Six Pack</span><small>Synthetic Co · stock -1 + 2pc</small>",
            ] {
                assert!(found.contains(note), "owner {owner}, {note}: {found}");
            }
            assert!(!found.contains('₹'), "{found}");
        }
    }
}

/// L3695-3698: "—" for a product without pieces per packet, on New Bill and Edit Bill.
#[test]
fn pieces_per_packet_reads_as_a_dash_when_the_product_has_none() {
    let (_root, mut trial) = opened("form-pack");
    let six = crate::dec039_tests::six_pack(&mut trial);
    trial.start_bill(None).unwrap();
    trial.bill_add(ProductId::new(1), NonZeroU32::MIN).unwrap();
    trial.bill_add(six, NonZeroU32::MIN).unwrap();
    let packs = |html: &str| -> Vec<String> {
        html.split(r#"<span class="num muted" style="font-size:12px">"#)
            .skip(1)
            .map(|cell| cell[..cell.find("</span>").unwrap()].to_owned())
            .collect()
    };
    assert_eq!(packs(&trial.render("bill").unwrap()), ["—", "6"]);
    save(&mut trial).unwrap();
    let id = trial.current.as_ref().unwrap().0.id();
    crate::dec041_tests::confirm(&mut trial);
    trial.sale_edit_open(id).unwrap();
    let edit = trial.render("sales").unwrap();
    assert_eq!(packs(&edit), ["—", "6"], "{edit}");
}
