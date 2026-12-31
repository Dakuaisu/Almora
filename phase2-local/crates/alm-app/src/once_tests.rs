//! A second tap never saves twice: the controls that save carry `data-once` (the page drops a press
//! while the same one is on its way), and Cash Book and Receive Goods save only from the form or
//! dialog that is open.
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use alm_core::{ProductId, Role};

use crate::Trial;
use crate::billing_tests::day;
use crate::screen_tests::{Root, entry};

/// The commands that save, with the intents that do; "" is a button without one.
const SAVES: &[(&str, &[&str])] = &[
    ("backup_create", &[""]),
    ("backup_fill", &[""]),
    ("backup_restore", &[""]),
    ("bill_crate_builder", &["save"]),
    ("bill_header", &["save"]),
    ("cash_entry", &["save"]),
    ("customer_save", &["save", ""]),
    ("folder_save", &[""]),
    ("folder_stop", &[""]),
    ("godown_save", &[""]),
    ("gst_submit", &["save"]),
    ("legacy_import_confirm", &[""]),
    ("legacy_resolve", &[""]),
    ("outbox_another", &[""]),
    ("outbox_remove", &[""]),
    ("outbox_retry", &[""]),
    ("po_form", &["save"]),
    ("po_receive_save", &["receive"]),
    ("price_supplier_add", &[""]),
    ("product_save", &[""]),
    ("receipt_save", &["save"]),
    ("sale_cancel", &["cancel"]),
    ("sale_confirm", &[""]),
    ("sale_edit_save", &["save"]),
    ("settings_profile", &[""]),
    ("stock_count", &[""]),
    ("supplier_save", &["save"]),
];

/// The page's markup as the views write it, tests left out.
fn sources(dir: &Path, found: &mut Vec<String>) {
    for file in std::fs::read_dir(dir).unwrap() {
        let path = file.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            sources(&path, found);
        } else if name.ends_with(".rs") && !name.contains("test") {
            found.push(std::fs::read_to_string(&path).unwrap());
        }
    }
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let start = tag.find(&key)? + key.len();
    Some(&tag[start..start + tag[start..].find('"')?])
}

fn tag(text: &str, at: usize) -> &str {
    &text[at..at + text[at..].find('>').unwrap()]
}

/// The command of the form a submit button at `at` belongs to: the one it names, else the one it
/// stands in.
fn form_command<'a>(text: &'a str, at: usize, button: &str) -> Option<&'a str> {
    let start = match attr(button, "form") {
        Some(id) => text.find(&format!("<form id=\"{id}\""))?,
        None => text[..at]
            .rfind("<form ")
            .filter(|start| !text[*start..at].contains("</form>"))?,
    };
    attr(tag(text, start), "data-action")
}

#[test]
fn every_control_that_saves_answers_once_and_the_others_keep_every_press() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut texts = Vec::new();
    for dir in ["views", "device"] {
        sources(&src.join(dir), &mut texts);
    }
    let mut seen = BTreeSet::new();
    let mut questions = 0;
    for text in &texts {
        for (at, _) in text.match_indices("<button ") {
            let button = tag(text, at);
            let once = button.contains(" data-once");
            if button.contains("{yes}") {
                assert!(once, "a question is answered once: {button}");
                questions += 1;
                continue;
            }
            let command = match attr(button, "type") {
                Some("submit") => form_command(text, at, button)
                    .or(Some("bill_crate_builder"))
                    // The crate builder's form is of New Bill, Edit Bill or Crates.
                    .map(|command| {
                        if command == "{submit}" {
                            "bill_crate_builder"
                        } else {
                            command
                        }
                    }),
                _ => attr(button, "data-action"),
            };
            let intent = attr(button, "value").or(attr(button, "data-q").filter(|q| *q != "{0}"));
            let saves = !button.contains(" disabled")
                && SAVES.iter().any(|(name, intents)| {
                    command == Some(*name) && intents.contains(&intent.unwrap_or(""))
                });
            assert_eq!(once, saves, "{command:?} {intent:?}: {button}");
            if saves {
                seen.insert(command.unwrap().to_owned());
            }
        }
    }
    assert_eq!(
        questions, 1,
        "the one question every confirmation is built from"
    );
    let named: BTreeSet<_> = SAVES.iter().map(|(name, _)| (*name).to_owned()).collect();
    assert_eq!(seen, named, "every saving command has its control");
}

#[test]
fn rows_that_save_on_their_own_are_told_apart() {
    let root = Root::new("once-rows");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.compare_open("", "suppliers").unwrap();
    let html = trial.render("suppliers").unwrap();
    for cell in ["1-0", "1-1", "2-0", "2-1"] {
        let form = format!(r#"<form id="price-{cell}-form" data-live="supplier_quotes""#);
        assert_eq!(html.matches(&form).count(), 1, "{form}\n{html}");
    }
}

fn days(trial: &Trial) -> usize {
    trial.posted.cashbook().rows(Role::Owner).unwrap().len()
}

#[test]
fn cash_book_saves_only_from_its_open_form_and_a_day_entered_again_is_a_second_one() {
    let root = Root::new("once-cash");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let save = |trial: &mut Trial| trial.cash_entry(entry("", "2025-04-30", "20", "save"));
    assert_eq!(
        save(&mut trial).unwrap_err(),
        "This entry form is closed — nothing was saved. Open it again."
    );
    assert_eq!(days(&trial), 0);
    trial.cash_new().unwrap();
    save(&mut trial).unwrap();
    save(&mut trial).unwrap_err();
    assert_eq!(days(&trial), 1, "the second tap saved nothing");
    trial.cash_new().unwrap();
    save(&mut trial).unwrap();
    assert_eq!(days(&trial), 2, "entered twice on purpose");
    // A form open for another row takes nothing from this one.
    trial.cash_edit_for_test(0);
    save(&mut trial).unwrap_err();
    assert_eq!(days(&trial), 2);
    // A lost answer keeps its form, so the same press still finds what it saved.
    trial.cash_new().unwrap();
    trial.authority.lose_next_response();
    save(&mut trial).unwrap_err();
    save(&mut trial).unwrap();
    assert!(trial.message.contains("first time"), "{}", trial.message);
    assert_eq!(days(&trial), 3);
}

#[test]
fn receive_goods_saves_only_from_the_dialog_that_is_open() {
    let root = Root::new("once-receive");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    for _ in 0..2 {
        trial
            .order_add_line(&crate::order::Line {
                product: "2".into(),
                qty: "10".into(),
            })
            .unwrap();
        trial.order_checkout().unwrap();
        trial
            .po_form_save_as("Synthetic Depot", "2025-04-30", "")
            .unwrap();
    }
    let soda = |trial: &Trial| trial.posted.product_stock(ProductId::new(2)).unwrap();
    let before = soda(&trial);
    let press = |trial: &mut Trial, intent: &str| {
        let terms = [("po", "0"), ("qty_0", "3"), ("intent", intent)];
        trial.po_receive_save(HashMap::from(
            terms.map(|(name, value)| (name.to_owned(), value.to_owned())),
        ))
    };
    let closed = "Receive Goods is closed — nothing was saved. Open it again.";
    assert_eq!(press(&mut trial, "receive").unwrap_err(), closed);
    assert_eq!(press(&mut trial, "close").unwrap_err(), closed);
    assert!(trial.receiving.is_none(), "it does not open by itself");
    trial.po_receive_open(1).unwrap();
    assert_eq!(press(&mut trial, "receive").unwrap_err(), closed);
    trial.po_receive_open(0).unwrap();
    press(&mut trial, "close").unwrap();
    assert_eq!(
        press(&mut trial, "receive").unwrap_err(),
        closed,
        "Close Remaining's question is what is open"
    );
    assert_eq!(soda(&trial), before);
    trial.po_receive_open(0).unwrap();
    press(&mut trial, "receive").unwrap();
    assert_eq!(press(&mut trial, "receive").unwrap_err(), closed);
    assert_eq!(soda(&trial), before + 3, "received once");
}
