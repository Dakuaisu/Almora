//! The manual Godown list as the HTML has it (VIEWS.godown L10932-11129): what a save says, the
//! row put back in the form (✎), and a row removed (✕) once, whatever becomes of the answer.
use std::sync::Mutex;

use alm_core::confirmation::GODOWN_ROW_GONE;
use alm_core::{ProductId, Role};
use alm_sync::{Intent, RequestId, SalesAuthority};
use serde_json::json;

use crate::billing_tests::day;
use crate::godown::{Form, Row, godown_delete, godown_delete_close, godown_save, save};
use crate::screen_tests::Root;
use crate::{Trial, ipc::State};

const QUESTION: &str = "Remove Rack &amp; &quot;Bins&quot; from the godown list?";
const ITEM: &str = r#"Rack & "Bins""#;

fn row(item: &str, cases: &str, note: &str) -> Row {
    Row {
        item: item.into(),
        cases: cases.into(),
        note: note.into(),
    }
}

/// What a row's ✕ sends: the form above the list as it is typed, and the row's name.
fn remove(item: &str, typed: [&str; 3]) -> Form {
    serde_json::from_value(json!({
        "item": typed[0], "cases": typed[1], "note": typed[2], "remove": item
    }))
    .unwrap()
}

fn shop(root: &Root) -> Trial {
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    save(&mut trial, &row(ITEM, "1200", "back rack")).unwrap();
    save(&mut trial, &row("Synthetic Soda", "4", "")).unwrap();
    trial.message.clear();
    trial
}

fn names(trial: &Trial) -> Vec<String> {
    let list = trial.posted.manual_godown_list(Role::Owner, "").unwrap();
    list.rows.iter().map(|row| row.item.clone()).collect()
}

fn pressed<T>(trial: Trial, press: impl FnOnce(&Mutex<Trial>) -> T) -> (Trial, T) {
    let state = Mutex::new(trial);
    let answer = press(&state);
    (state.into_inner().unwrap(), answer)
}

/// Opens the question a ✕ asks, with nothing typed above the list.
fn asked(trial: Trial, item: &str) -> Trial {
    let (trial, html) = pressed(trial, |state| {
        let terms = remove(item, ["", "", ""]);
        godown_save(State::for_test(state, "godown_save").unwrap(), terms).unwrap()
    });
    assert!(html.contains(r#"data-action="godown_delete""#), "{html}");
    trial
}

#[test]
fn a_save_says_whether_the_row_is_new_and_the_list_says_when_it_is_empty() {
    let root = Root::new("godown-said");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let html = trial.render("godown").unwrap();
    assert!(html.contains(r#"<tr><td colspan="4"><div class="empty"><div class="big">🏪</div>Nothing recorded yet — add items above</div></td></tr>"#), "{html}");
    assert_eq!(
        trial.godown_copy_text(),
        Err("Godown list is empty".to_owned())
    );
    save(&mut trial, &row(" Ice Bags ", "12", "")).unwrap();
    assert_eq!(trial.message, "Ice Bags added ✓");
    save(&mut trial, &row("ice bags", "0120000", "front")).unwrap();
    assert_eq!(trial.message, "ice bags updated → 1,20,000 cases");
    let html = trial.draw("godown").unwrap();
    assert!(html.contains(r#"<template id="screen-toast" data-kind="good">ice bags updated → 1,20,000 cases</template>"#), "{html}");
}

#[test]
fn a_brand_is_not_an_item_of_the_godown() {
    let root = Root::new("godown-items");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let soda = ProductId::new(2);
    let mut entry = trial.posted.open_product_entry(Role::Owner, soda).unwrap();
    entry.brand = "Fizz Co".into();
    let shop = trial.authority.fixture_mut();
    shop.save_product_entry(Role::Owner, &entry).unwrap();
    trial.refresh().unwrap();
    let found = |trial: &Trial, q| trial.item_options(q, "item", None).unwrap();
    assert_eq!(found(&trial, "fizz"), "");
    assert!(found(&trial, "SODA").contains("<small>Fizz Co</small>"));
    // A GST line still looks in brands.
    let line = trial.item_options("fizz", "item_0", Some("fill")).unwrap();
    assert!(line.contains("Synthetic Soda"), "{line}");
}

#[test]
fn edit_puts_the_row_in_the_form_and_remove_is_the_owners() {
    let root = Root::new("godown-actions");
    let mut trial = shop(&root);
    let edit = r#"<button class="btn sm" type="button" form="godown-form" data-set="item=Rack%20%26%20%22Bins%22&amp;cases=1200&amp;note=back%20rack" data-enter="cases" title="Edit" aria-label="Edit Rack &amp; &quot;Bins&quot;">✎</button>"#;
    let gone = r#"<button class="btn sm danger" type="submit" form="godown-form" formnovalidate name="remove" value="Rack &amp; &quot;Bins&quot;" title="Remove" aria-label="Remove Rack &amp; &quot;Bins&quot;">✕</button>"#;
    let html = trial.render("godown").unwrap();
    assert!(
        html.contains(&format!(r#"<td class="num">{edit} {gone}</td>"#)),
        "{html}"
    );
    assert!(html.contains(r#"<form id="godown-form" data-action="godown_save""#));

    trial.set_owner(false).unwrap();
    let html = trial.render("godown").unwrap();
    assert!(html.contains(edit) && !html.contains("✕"), "{html}");
    let (_, refused) = pressed(trial, |state| {
        let terms = remove(ITEM, ["", "", ""]);
        godown_save(State::for_test(state, "godown_save").unwrap(), terms)
    });
    assert_eq!(refused, Err(alm_core::permissions::OWNER_ONLY.to_owned()));
}

#[test]
fn a_row_is_removed_after_a_question_that_keeps_what_is_typed() {
    let root = Root::new("godown-remove");
    let trial = shop(&root);
    let typed = r#"placeholder="Item…" value="Half &lt;typed&gt;" required"#;
    let (trial, html) = pressed(trial, |state| {
        let terms = remove(ITEM, ["Half <typed>", "", "x"]);
        godown_save(State::for_test(state, "godown_save").unwrap(), terms).unwrap()
    });
    assert!(html.contains(QUESTION), "{html}");
    assert!(html.contains("Only removes it from this list — billing stock is not affected."));
    assert!(html.contains(r#"data-once data-action="godown_delete" data-q="Rack &amp; &quot;Bins&quot;">Yes, continue</button>"#), "{html}");
    assert_eq!(names(&trial).len(), 2, "a question removes nothing");

    let (trial, html) = pressed(trial, |state| {
        godown_delete_close(State::for_test(state, "godown_delete_close").unwrap()).unwrap()
    });
    assert!(!html.contains("screen-modal"), "{html}");
    assert!(
        html.contains(typed) && html.contains(r#"data-payload="terms" data-busy "#),
        "{html}"
    );
    let stock = trial.posted.product_stock(ProductId::new(2));

    let trial = asked(trial, ITEM);
    let delete = |state: &Mutex<Trial>| {
        godown_delete(
            State::for_test(state, "godown_delete").unwrap(),
            ITEM.into(),
        )
    };
    let (mut trial, html) = pressed(trial, delete);
    let html = html.unwrap();
    assert!(
        !html.contains("screen-modal") && !html.contains("screen-toast"),
        "{html}"
    );
    assert!(
        !html.contains("Bins") && !html.contains("data-busy"),
        "{html}"
    );
    assert_eq!(names(&trial), ["Synthetic Soda"]);
    assert_eq!(trial.posted.product_stock(ProductId::new(2)), stock);

    // The same press once more finds no question to answer.
    let (again, refused) = pressed(trial, delete);
    assert_eq!(refused, Err(GODOWN_ROW_GONE.to_owned()));
    trial = again;
    assert_eq!(names(&trial), ["Synthetic Soda"]);
    save(&mut trial, &row(ITEM, "1", "")).unwrap();
    assert_eq!(names(&trial).len(), 2, "the name can be used again");
}

#[test]
fn a_removal_whose_answer_was_lost_is_done_on_the_next_press() {
    let root = Root::new("godown-lost");
    let mut trial = asked(shop(&root), ITEM);
    trial.authority.lose_next_response();
    trial.godown_delete(ITEM).unwrap_err();
    let html = trial.draw("review").unwrap();
    assert!(
        html.contains("Outcome unknown: the removal of the godown row may or may not be saved"),
        "{html}"
    );
    trial.godown_delete(ITEM).unwrap();
    assert_eq!(trial.message, "");
    assert_eq!(names(&trial), ["Synthetic Soda"]);
    assert!(trial.outbox.unresolved().unwrap().is_empty());
}

#[test]
fn a_row_removed_on_another_device_leaves_this_list_too() {
    let root = Root::new("godown-elsewhere");
    let mut trial = asked(shop(&root), ITEM);
    let elsewhere = |trial: &mut Trial, request: &str, intent: &Intent| {
        let request = RequestId::new(request).unwrap();
        let answer = trial.authority.submit(Role::Owner, &request, intent);
        answer.unwrap();
    };
    let intent = Intent::DeleteGodown { item: ITEM.into() };
    elsewhere(&mut trial, "elsewhere-1", &intent);
    assert_eq!(names(&trial).len(), 2, "not pulled yet");
    trial.godown_delete(ITEM).unwrap();
    assert_eq!(
        (trial.message.as_str(), trial.warns),
        (GODOWN_ROW_GONE, true)
    );
    assert_eq!(names(&trial), ["Synthetic Soda"]);

    // Pulled while the question was open: nothing is left to send.
    let mut trial = asked(trial, "Synthetic Soda");
    let intent = Intent::DeleteGodown {
        item: "Synthetic Soda".into(),
    };
    elsewhere(&mut trial, "elsewhere-2", &intent);
    trial.refresh().unwrap();
    assert!(!trial.render("godown").unwrap().contains("screen-modal"));
    let sent = trial.outbox.entries().unwrap().len();
    trial.godown_delete("Synthetic Soda").unwrap();
    assert_eq!(trial.message, GODOWN_ROW_GONE);
    assert_eq!(trial.outbox.entries().unwrap().len(), sent);
    assert!(names(&trial).is_empty());
}
