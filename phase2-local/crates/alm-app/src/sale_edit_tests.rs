//! Cancel with its Reason, Undo's question and Edit Bill on the whole bill, on the Sales screen
//! (ALM_Business_Manager.html `cancelSale` L6190-6226, `undoCancelSale` L6228-6239, `editBill`
//! L4137-4198 over `buildBillForm` and `saveBill`, the form guard L1536-1595).
use std::collections::HashMap;
use std::num::NonZeroU32;

use alm_core::confirmation::PaymentMode;
use alm_core::projection::ProjectedSale;
use alm_core::projection::book::ActivityRow;
use alm_core::{BillDate, DraftId, Money, ProductId, Role};
use alm_sync::Intent;

use crate::Trial;
use crate::bill_entry::{Header, HeaderIntent};
use crate::billing::Terms;
use crate::billing_tests::day;
use crate::sale_edit::STALE_EDIT;
use crate::screen_tests::Root;

const DATE: &str = "2025-04-30";
const CUSTOMER: &str = "batch1-customer";
const MARKET: &str = "batch1-market";

fn map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

/// The Owner posts `packets` of Synthetic Lime (₹120.50) for the Synthetic Customer.
fn post(trial: &mut Trial, packets: u32, paid: &str) -> DraftId {
    trial.current = None;
    trial.render("bill").unwrap();
    trial
        .bill_add(ProductId::new(1), NonZeroU32::new(packets).unwrap())
        .unwrap();
    trial
        .bill_header(Header::new(CUSTOMER, DATE, None, HeaderIntent::Save))
        .unwrap();
    let id = trial.current.as_ref().unwrap().0.id();
    trial
        .sale_prepare(&Terms {
            date: DATE.into(),
            paid: paid.into(),
            mode: String::new(),
        })
        .unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    trial.sale_confirm(serial).unwrap();
    trial.refresh().unwrap();
    id
}

fn sale(trial: &mut Trial, id: DraftId) -> ProjectedSale {
    trial
        .projected()
        .unwrap()
        .snapshot
        .sales
        .into_iter()
        .find(|sale| sale.draft_id == id)
        .unwrap()
}

fn on_hand(trial: &mut Trial, product: u64) -> i64 {
    trial
        .projected()
        .unwrap()
        .snapshot
        .stock
        .iter()
        .find(|row| row.product == product)
        .unwrap()
        .on_hand
}

fn activity(trial: &mut Trial) -> Vec<ActivityRow> {
    trial
        .projected()
        .unwrap()
        .snapshot
        .owner
        .unwrap()
        .book
        .activity
}

fn row(trial: &mut Trial, invoice: u64) -> String {
    let html = trial.render("sales").unwrap();
    let start = html
        .find(&format!("<b>#{invoice}</b>"))
        .unwrap_or_else(|| panic!("bill #{invoice} in Sales: {html}"));
    html[start..start + html[start..].find("</tr>").unwrap()].to_owned()
}

/// The dialog the Sales screen shows, if any.
fn dialog(trial: &mut Trial) -> Option<String> {
    let html = trial.render("sales").unwrap();
    let start = html.find(r#"<template id="screen-modal">"#)?;
    Some(html[start..start + html[start..].find("</template>").unwrap()].to_owned())
}

fn has_all(html: &str, parts: &[&str]) {
    for part in parts {
        assert!(html.contains(part), "{part}: {html}");
    }
}

#[test]
fn cancel_asks_for_an_optional_reason_and_the_cancelled_tag_carries_it() {
    let root = Root::new("cancel-reason");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    // An unpaid bill: any bill that is not cancelled may be cancelled.
    let id = post(&mut trial, 2, "0");
    assert_eq!(on_hand(&mut trial, 1), 48);
    assert_eq!(trial.posted.customer_due(CUSTOMER).minor_units(), 24_100);
    let listed = row(&mut trial, 1);
    assert!(
        listed.contains(&format!(
            r#"data-action="sale_cancel_open" data-id="{id}">🚫 Cancel</button>"#
        )),
        "{listed}"
    );

    trial.sale_cancel_open(id).unwrap();
    has_all(
        &dialog(&mut trial).unwrap(),
        &[
            r#"aria-label="Cancel Bill #1""#,
            "Bill #1 (Synthetic Customer, ₹241) will be marked CANCELLED.",
            r#"name="reason" value="""#,
            r#"placeholder="e.g. entry mistake / order returned""#,
            r#"value="cancel">Cancel this bill</button>"#,
            r#"data-action="sale_cancel_close">Close</button>"#,
            r#"data-guard="sale_cancel""#,
            r#"<template data-discard>"#,
        ],
    );
    let bill = id.to_string();
    let reason = "Order returned <2 \"crates\">";
    trial
        .sale_cancel(&map(&[
            ("id", &bill),
            ("intent", "cancel"),
            ("reason", "  Order returned <2 \"crates\">  "),
        ]))
        .unwrap();
    assert_eq!(trial.sale_cancel, None);
    let sales = trial.render("sales").unwrap();
    assert!(sales.contains("Bill #1 cancelled"), "{sales}");
    assert!(dialog(&mut trial).is_none());
    let listed = row(&mut trial, 1);
    assert!(
        listed.contains(r#"<span class="tag out" title="Order returned &lt;2 &quot;crates&quot;&gt;" aria-label="CANCELLED: Order returned &lt;2 &quot;crates&quot;&gt;">CANCELLED</span>"#),
        "{listed}"
    );
    let cancelled = sale(&mut trial, id);
    assert!(cancelled.cancelled);
    assert_eq!(cancelled.cancel_reason.as_deref(), Some(reason));
    assert_eq!(on_hand(&mut trial, 1), 50);
    assert_eq!(trial.posted.customer_due(CUSTOMER).minor_units(), 0);
    let log = activity(&mut trial);
    let last = log.last().unwrap();
    assert_eq!(
        (last.kind.as_str(), last.detail.as_str()),
        ("bill-cancel", reason)
    );
    // A cancelled bill is neither cancelled again nor edited.
    assert_eq!(
        trial.sale_cancel_open(id),
        Err("This bill is cancelled.".into())
    );
    assert_eq!(
        trial.sale_edit_open(id),
        Err("This bill is cancelled.".into())
    );

    // A blank Reason is no Reason: the tag has no title.
    let second = post(&mut trial, 1, "120.50");
    trial.sale_cancel_open(second).unwrap();
    trial
        .sale_cancel(&map(&[
            ("id", &second.to_string()),
            ("intent", "cancel"),
            ("reason", "   "),
        ]))
        .unwrap();
    let listed = row(&mut trial, 2);
    assert!(
        listed.contains(r#"<span class="tag out">CANCELLED</span>"#),
        "{listed}"
    );
    assert_eq!(sale(&mut trial, second).cancel_reason, None);
    assert_eq!(activity(&mut trial).last().unwrap().detail, "");
}

#[test]
fn undo_asks_first_restores_the_bill_and_is_the_owners_alone() {
    let root = Root::new("restore-confirm");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = post(&mut trial, 2, "50");
    trial
        .send(&Intent::CancelSale {
            draft: id,
            reason: Some("entry mistake".into()),
        })
        .unwrap();
    let listed = row(&mut trial, 1);
    assert!(
        listed.contains(&format!(
            r#"data-action="sale_restore_open" data-id="{id}">↩ Undo</button>"#
        )),
        "{listed}"
    );
    trial.sale_restore_open(id).unwrap();
    has_all(
        &dialog(&mut trial).unwrap(),
        &[
            r#"aria-label="Restore bill #1?""#,
            "Removes the CANCELLED mark — stock and balance count again.",
            &format!(r#"data-action="sale_restore" data-id="{id}">Yes, continue</button>"#),
            r#"data-action="sale_restore_close" data-dismiss>Cancel</button>"#,
        ],
    );
    trial.sale_restore_close().unwrap();
    assert!(dialog(&mut trial).is_none());
    assert!(
        sale(&mut trial, id).cancelled,
        "closing the question restores nothing"
    );

    trial.set_owner(false).unwrap();
    let listed = row(&mut trial, 1);
    assert!(!listed.contains("sale_restore"), "no Undo: {listed}");
    assert_eq!(
        trial.sale_restore_open(id),
        Err(crate::refusals::OWNER_ONLY.into())
    );
    assert_eq!(
        trial.sale_restore(id),
        Err(crate::refusals::OWNER_ONLY.into())
    );
    trial.set_owner(true).unwrap();

    trial.sale_restore_open(id).unwrap();
    trial.sale_restore(id).unwrap();
    assert_eq!(trial.sale_restore, None);
    let sales = trial.render("sales").unwrap();
    assert!(sales.contains("Bill #1 restored ✓"), "{sales}");
    let restored = sale(&mut trial, id);
    assert!(!restored.cancelled);
    assert_eq!(
        restored.cancel_reason, None,
        "the Reason goes with the mark"
    );
    assert_eq!(on_hand(&mut trial, 1), 48);
    assert_eq!(trial.posted.customer_due(CUSTOMER).minor_units(), 19_100);
    assert_eq!(activity(&mut trial).last().unwrap().kind, "bill-restore");
}

/// DEC-041: Undo is never refused for stock; the bill takes its pieces back and stock goes below
/// zero until goods are received or counted.
#[test]
fn undo_takes_stock_below_zero_when_the_stock_it_needs_is_sold() {
    let root = Root::new("restore-stock");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let first = post(&mut trial, 10, "0");
    trial
        .send(&Intent::CancelSale {
            draft: first,
            reason: None,
        })
        .unwrap();
    post(&mut trial, 45, "0");
    assert_eq!(on_hand(&mut trial, 1), 5);
    trial.sale_restore_open(first).unwrap();
    trial.sale_restore(first).unwrap();
    assert_eq!(trial.sale_restore, None, "the question closes");
    assert!(!sale(&mut trial, first).cancelled);
    assert_eq!(on_hand(&mut trial, 1), -5);
    let stock = trial.render("stock").unwrap();
    assert!(stock.contains(">-5</td>"), "{stock}");
}

#[test]
fn edit_bill_changes_lines_customer_date_mode_and_paid_of_a_posted_bill() {
    let root = Root::new("edit-whole-bill");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = post(&mut trial, 2, "50");
    let bill = id.to_string();
    let market = trial.posted.customer_due(MARKET).minor_units();
    trial.sale_edit_open(id).unwrap();
    has_all(
        &dialog(&mut trial).unwrap(),
        &[
            r#"aria-label="Edit Bill #1""#,
            "Any bill you were building on the New Bill tab is untouched.",
            r#"name="customer" value="batch1-customer""#,
            r#"name="date" value="2025-04-30""#,
            r#"<option value="Cash" selected>Cash</option>"#,
            r#"name="qty_0" inputmode="decimal" value="2" aria-label="Quantity for item 1""#,
            r#"name="rate_0" inputmode="decimal" value="120.50""#,
            r#"name="paid" inputmode="decimal" value="50.00""#,
            r#"data-set="paid=241.00">Paid Full</button>"#,
            "No old balance",
            r#"value="save">Save Changes</button>"#,
        ],
    );
    // Live typing: the line's amount and the bill's totals follow.
    let body = trial
        .sale_edit_live(&map(&[("qty_0", "3"), ("_changed", "qty_0")]))
        .unwrap();
    assert!(
        body.starts_with(r#"<div class="help" id="edit-note">"#),
        "{body}"
    );
    assert!(
        body.contains(r#"<div class="card" id="edit-items">"#),
        "{body}"
    );
    assert!(
        !body.contains(r#"id="edit-date""#),
        "the date box is not drawn again"
    );
    assert!(body.contains("<b>₹361.50</b>"), "{body}");
    // A new line: Synthetic Soda at its current sell rate.
    trial
        .sale_edit_save(map(&[
            ("id", &bill),
            ("intent", "add"),
            ("add_product", "2"),
            ("add_qty", "2"),
        ]))
        .unwrap();
    has_all(
        &dialog(&mut trial).unwrap(),
        &[
            r#"name="qty_0" inputmode="decimal" value="3""#,
            r#"name="rate_1" inputmode="decimal" value="62.50""#,
            r#"name="qty_1" inputmode="decimal" value="2""#,
        ],
    );
    trial
        .sale_edit_save(map(&[
            ("id", &bill),
            ("intent", "save"),
            ("customer", MARKET),
            ("customer_q", "Synthetic Market"),
            ("date", "2025-04-29"),
            ("mode", "Online"),
            ("loading", "0.00"),
            ("paid", "100"),
            ("unit_0", "Packet"),
            ("rate_0", "118"),
            ("qty_0", "3"),
            ("unit_1", "Packet"),
            ("rate_1", "62.50"),
            ("qty_1", "2"),
        ]))
        .unwrap();
    assert_eq!(trial.sale_edit, None);
    assert_eq!(trial.bill_edit, None);
    let sales = trial.render("sales").unwrap();
    assert!(sales.contains("Bill #1 saved ✓"), "{sales}");
    let listed = row(&mut trial, 1);
    has_all(
        &listed,
        &[
            "Synthetic Market",
            ">Online</span>",
            "₹479",
            "2 items · 5 pkt",
        ],
    );
    let edited = sale(&mut trial, id);
    assert_eq!(edited.customer, "Synthetic Market");
    assert_eq!(edited.date, "2025-04-29".parse::<BillDate>().unwrap());
    assert_eq!(edited.mode, PaymentMode::Online);
    assert_eq!(edited.total, Money::from_minor_units(47_900));
    assert_eq!(edited.paid, Money::from_minor_units(10_000));
    assert_eq!((on_hand(&mut trial, 1), on_hand(&mut trial, 2)), (47, 38));
    assert_eq!(trial.posted.customer_due(CUSTOMER).minor_units(), 0);
    assert_eq!(
        trial.posted.customer_due(MARKET).minor_units() - market,
        37_900
    );

    // Removing a line gives its stock back.
    trial.sale_edit_open(id).unwrap();
    trial
        .sale_edit_save(map(&[("id", &bill), ("intent", "remove:0")]))
        .unwrap();
    let form = dialog(&mut trial).unwrap();
    assert!(!form.contains("Synthetic Lime"), "{form}");
    trial
        .sale_edit_save(map(&[
            ("id", &bill),
            ("intent", "save"),
            ("qty_0", "2"),
            ("rate_0", "62.50"),
            ("paid", "100.00"),
        ]))
        .unwrap();
    assert_eq!(sale(&mut trial, id).total, Money::from_minor_units(12_500));
    assert_eq!((on_hand(&mut trial, 1), on_hand(&mut trial, 2)), (50, 38));
    assert_eq!(
        trial.posted.customer_due(MARKET).minor_units() - market,
        2_500
    );
    let kinds: Vec<_> = activity(&mut trial).into_iter().map(|a| a.kind).collect();
    assert_eq!(kinds, ["bill-save", "bill-edit", "bill-edit"]);
}

#[test]
fn a_save_from_an_older_copy_is_refused_and_a_cancel_closes_the_open_edit() {
    let root = Root::new("edit-stale");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = post(&mut trial, 2, "50");
    let bill = id.to_string();
    let save = |qty: &str, rate: &str| {
        map(&[
            ("id", &bill),
            ("intent", "save"),
            ("qty_0", qty),
            ("rate_0", rate),
            ("paid", "50.00"),
        ])
    };
    trial.sale_edit_open(id).unwrap();
    // Another device's edit lands first.
    trial
        .send(&Intent::EditSale {
            draft: id,
            lines: vec![(3, 11_800)],
        })
        .unwrap();
    let before = sale(&mut trial, id);
    assert_eq!(before.total, Money::from_minor_units(35_400));
    assert_eq!(
        trial.sale_edit_save(save("5", "120.50")),
        Err(STALE_EDIT.to_owned())
    );
    assert_eq!(sale(&mut trial, id), before);
    assert_eq!(trial.sale_edit, Some(id), "the dialog keeps what was typed");

    // Opened again from the bill as it now is, the save lands.
    trial.sale_edit_close();
    trial.sale_edit_open(id).unwrap();
    let form = dialog(&mut trial).unwrap();
    assert!(
        form.contains(r#"name="qty_0" inputmode="decimal" value="3""#),
        "{form}"
    );
    trial.sale_edit_save(save("5", "118.00")).unwrap();
    assert_eq!(sale(&mut trial, id).total, Money::from_minor_units(59_000));

    // A bill cancelled while its edit is open closes the dialog.
    trial.sale_edit_open(id).unwrap();
    trial
        .send(&Intent::CancelSale {
            draft: id,
            reason: None,
        })
        .unwrap();
    let sales = trial.render("sales").unwrap();
    assert!(!sales.contains("screen-modal"), "{sales}");
    assert!(sales.contains("This bill is cancelled."), "{sales}");
    assert_eq!(trial.sale_edit, None);
}

#[test]
fn closing_a_changed_dialog_by_esc_or_the_backdrop_asks_first() {
    let root = Root::new("edit-discard");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = post(&mut trial, 2, "50");
    let bill = id.to_string();
    // Clean Edit Bill is guarded without data-dirty.
    trial.sale_edit_open(id).unwrap();
    let clean = dialog(&mut trial).unwrap();
    has_all(
        &clean,
        &[
            r#" data-guard="sale_edit">"#,
            r#"<template data-discard>"#,
            r#"data-discard="no">Keep editing</button>"#,
            r#"data-discard="yes">Discard changes</button>"#,
        ],
    );
    assert!(!clean.contains("data-dirty"), "{clean}");
    // Once unsaved (including after another dialog like Crate Builder draws over it), it carries data-dirty.
    trial
        .sale_edit_live(&map(&[("qty_0", "5"), ("_changed", "qty_0")]))
        .unwrap();
    let dirty = dialog(&mut trial).unwrap();
    has_all(&dirty, &[r#" data-guard="sale_edit" data-dirty>"#]);
    trial
        .sale_edit_save(map(&[("id", &bill), ("intent", "build_crate")]))
        .unwrap();
    trial.crate_builder = None;
    let redrawn = dialog(&mut trial).unwrap();
    has_all(
        &redrawn,
        &[
            r#" data-guard="sale_edit" data-dirty>"#,
            r#"name="qty_0" inputmode="decimal" value="5""#,
        ],
    );
    trial.sale_edit_close();
    assert!(dialog(&mut trial).is_none());
    assert_eq!(sale(&mut trial, id).total, Money::from_minor_units(24_100));

    // Cancel Bill is guarded on the page with its discard template.
    trial.sale_cancel_open(id).unwrap();
    let cancel = dialog(&mut trial).unwrap();
    has_all(
        &cancel,
        &[
            r#" data-guard="sale_cancel">"#,
            r#"<template data-discard>"#,
            r#"data-discard="no">Keep editing</button>"#,
            r#"data-discard="yes">Discard changes</button>"#,
        ],
    );
    trial.sale_cancel_close().unwrap();
    assert!(dialog(&mut trial).is_none());
    assert!(!sale(&mut trial, id).cancelled);
}

#[test]
fn the_manager_edits_and_cancels_any_bill_but_does_not_undo() {
    let root = Root::new("edit-manager");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = post(&mut trial, 2, "50");
    let bill = id.to_string();
    trial.set_owner(false).unwrap();
    let listed = row(&mut trial, 1);
    has_all(&listed, &["sale_edit_open", "sale_cancel_open"]);
    trial.sale_edit_open(id).unwrap();
    assert!(
        dialog(&mut trial)
            .unwrap()
            .contains(r#"aria-label="Edit Bill #1""#)
    );
    trial
        .sale_edit_save(map(&[
            ("id", &bill),
            ("intent", "save"),
            ("qty_0", "3"),
            ("rate_0", "120.50"),
            ("paid", "50.00"),
        ]))
        .unwrap();
    trial.sale_cancel_open(id).unwrap();
    trial
        .sale_cancel(&map(&[
            ("id", &bill),
            ("intent", "cancel"),
            ("reason", "wrong customer"),
        ]))
        .unwrap();
    let listed = row(&mut trial, 1);
    assert!(
        listed.contains(r#"title="wrong customer""#) && !listed.contains("sale_restore"),
        "{listed}"
    );
    trial.set_owner(true).unwrap();
    let cancelled = sale(&mut trial, id);
    assert_eq!(
        (
            cancelled.total,
            cancelled.cancelled,
            cancelled.cancel_reason.as_deref()
        ),
        (
            Money::from_minor_units(36_150),
            true,
            Some("wrong customer")
        )
    );
    let kinds: Vec<_> = activity(&mut trial).into_iter().map(|a| a.kind).collect();
    assert_eq!(kinds, ["bill-save", "bill-edit", "bill-cancel"]);
}

#[test]
fn editing_a_posted_bill_leaves_the_new_bill_draft_untouched() {
    let root = Root::new("edit-new-bill");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = post(&mut trial, 2, "50");
    trial.current = None;
    trial.render("bill").unwrap();
    trial
        .bill_add(ProductId::new(2), NonZeroU32::new(4).unwrap())
        .unwrap();
    let building = trial.current.clone();
    assert!(building.is_some());
    let bill = id.to_string();
    trial.sale_edit_open(id).unwrap();
    trial
        .sale_edit_save(map(&[
            ("id", &bill),
            ("intent", "add"),
            ("add_product", "2"),
            ("add_qty", "1"),
        ]))
        .unwrap();
    trial
        .sale_edit_save(map(&[("id", &bill), ("intent", "remove:0")]))
        .unwrap();
    trial
        .sale_edit_save(map(&[
            ("id", &bill),
            ("intent", "save"),
            ("qty_0", "1"),
            ("rate_0", "62.50"),
            ("paid", "50.00"),
        ]))
        .unwrap();
    assert_eq!(sale(&mut trial, id).total, Money::from_minor_units(6_250));
    assert_eq!(trial.current, building);
}

/// `saveBill` (L4026-4038): the items, then the customer, then the date.
#[test]
fn edit_bill_asks_for_the_items_then_the_customer_then_the_date() {
    let root = Root::new("edit-order");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = post(&mut trial, 2, "50");
    let bill = id.to_string();
    trial.sale_edit_open(id).unwrap();
    let mut ask = |intent: &str, customer: &str, date: &str| {
        trial.sale_edit_save(map(&[
            ("id", &bill),
            ("intent", intent),
            ("customer", ""),
            ("customer_q", customer),
            ("date", date),
        ]))
    };
    let no_customer = "Select a listed customer.";
    let no_date = "FIELD\tedit-date\tPick the bill date";
    assert_eq!(ask("save", "Bina", "").unwrap_err(), no_customer);
    assert_eq!(ask("save", "Synthetic Customer", "").unwrap_err(), no_date);
    ask("remove:0", "Synthetic Customer", DATE).unwrap();
    for (customer, date) in [("Bina", ""), ("Synthetic Customer", DATE)] {
        assert_eq!(
            ask("save", customer, date).unwrap_err(),
            crate::refusals::NO_ITEM
        );
    }
}

/// `showCustBal` (L3506-3515) in Edit Bill: the phone, the old balance without this bill and
/// the customers of the same name; both roles see it.
#[test]
fn edit_bill_notes_the_customers_phone_old_balance_and_namesakes() {
    let root = Root::new("edit-note");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    post(&mut trial, 2, "50");
    let id = post(&mut trial, 1, "0");
    for owner in [true, false] {
        trial.set_owner(owner).unwrap();
        trial.render("sales").unwrap();
        // A second customer of the name, as legacy data can hold (the authority adds none).
        let mut twin = trial.directory.customers[0].clone();
        assert_eq!(twin.id, CUSTOMER);
        twin.id = "twin-customer".into();
        let twin_id = alm_core::DraftCustomerId::new(twin.id.clone());
        let held = &mut trial.posted.fixture;
        held.register_customer(Role::Owner, &twin_id).unwrap();
        trial.directory.customers.push(twin);
        trial.sale_edit_open(id).unwrap();
        let note = |html: &str| -> String {
            let note = html
                .split_once(r#"<div class="help" id="edit-note">"#)
                .unwrap()
                .1;
            let note = note.split_once("</div>").unwrap().0;
            // A phone has its picture before it.
            note.split_once("</svg>")
                .map_or_else(|| note.to_owned(), |(_, phone)| format!("☎{phone}"))
        };
        let listed = r#"☎ 90000 00001 · <b class="neg">Old balance: ₹191</b> · <b class="neg">2 customers have this name — check the mobile</b>"#;
        assert_eq!(note(&trial.draw("sales").unwrap()), listed, "owner {owner}");
        let mut typed = |name: &str, id: &str| {
            let body = trial
                .sale_edit_live(&map(&[("customer", id), ("customer_q", name)]))
                .unwrap();
            note(&body)
        };
        assert_eq!(typed("Bina", ""), "New / cash customer (not in list)");
        assert_eq!(typed("Synthetic Market", MARKET), "No old balance");
        assert_eq!(typed("Synthetic Customer", CUSTOMER), listed);
    }
}

/// Review 5: a name typed over the bill's customer names the customer Save keeps; a name that
/// names no one stays in the box, and Save refuses it.
#[test]
fn a_name_typed_over_the_customer_in_edit_bill_names_the_customer_saved() {
    let root = Root::new("edit-typed-customer");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = post(&mut trial, 2, "50");
    let bill = id.to_string();
    let fields = |intent: &str, customer: &str, typed: &str| {
        map(&[
            ("id", &bill),
            ("intent", intent),
            ("customer", customer),
            ("customer_q", typed),
            ("date", DATE),
            ("mode", "Cash"),
            ("loading", "0.00"),
            ("paid", "50.00"),
            ("unit_0", "Packet"),
            ("rate_0", "120.50"),
            ("qty_0", "2"),
        ])
    };
    let save = |customer: &str, typed: &str| fields("save", customer, typed);
    let refused = "Select a listed customer.";
    let dues = |trial: &Trial| {
        (
            trial.authority.customer_due(CUSTOMER),
            trial.authority.customer_due(MARKET),
        )
    };
    let due = Money::from_minor_units(19_100);
    let nothing = Money::from_minor_units(0);
    assert_eq!(dues(&trial), (due, nothing));
    trial.sale_edit_open(id).unwrap();

    for picked in [CUSTOMER, ""] {
        assert_eq!(
            trial.sale_edit_save(save(picked, "Bina")).unwrap_err(),
            refused,
            "an unlisted name"
        );
    }
    let mut typing = fields("save", CUSTOMER, "Bina");
    typing.insert("qty_0".into(), "3".into());
    typing.insert("_changed".into(), "qty_0".into());
    let body = trial.sale_edit_live(&typing).unwrap();
    // The customer box is outside what typing draws again (review 1, item 2).
    has_all(&body, &["<b>₹361.50</b>"]);
    assert!(!body.contains(r#"id="edit-customer""#), "{body}");
    assert!(!body.contains("No old balance"), "{body}");
    let redrawn = dialog(&mut trial).unwrap();
    assert!(redrawn.contains(r#" data-guard="sale_edit" data-dirty>"#));
    assert!(redrawn.contains(r#"value="Bina"><input type="hidden" name="customer" value="">"#));

    // An edit never makes a bill a walk-in (DEC-038).
    assert_eq!(
        trial
            .sale_edit_save(save(CUSTOMER, alm_core::confirmation::WALK_IN))
            .unwrap_err(),
        refused
    );

    // A second listed "Synthetic Market", as legacy data can hold (the authority adds none).
    trial
        .posted
        .fixture
        .register_customer(
            Role::Owner,
            &alm_core::DraftCustomerId::new("twin-market".to_owned()),
        )
        .unwrap();
    let mut twin = trial.directory.customers[1].clone();
    assert_eq!(twin.id, MARKET);
    twin.id = "twin-market".into();
    trial.directory.customers.push(twin);
    for picked in ["", CUSTOMER] {
        assert_eq!(
            trial
                .sale_edit_save(save(picked, "Synthetic Market"))
                .unwrap_err(),
            refused,
            "two customers of one name"
        );
    }
    trial
        .sale_edit_live(&fields("save", MARKET, "Synthetic Market"))
        .unwrap();
    let shown = dialog(&mut trial).unwrap();
    assert!(
        shown.contains(
            r#"value="Synthetic Market"><input type="hidden" name="customer" value="batch1-market">"#
        ),
        "the id's own name: {shown}"
    );
    assert_eq!(dues(&trial), (due, nothing), "nothing saved yet");
    trial
        .sale_edit_save(save(MARKET, "Synthetic Market"))
        .unwrap();
    assert_eq!(dues(&trial), (nothing, due));

    trial.sale_edit_open(id).unwrap();
    trial
        .sale_edit_save(save(MARKET, " Synthetic Customer "))
        .unwrap();
    assert_eq!(dues(&trial), (due, nothing), "a different listed name");
}

/// A bill's note (L3834-3840): typed with New Bill's header, so a changed note leaves the bill
/// unsaved; posted with the bill and a Manager's crate bill; Edit Bill shows it, sends no `note`
/// when it is untouched, and changes or clears it.
#[test]
fn a_bill_note_is_posted_with_the_bill_and_kept_changed_or_cleared_by_edit_bill() {
    use crate::bill_entry::HeaderTyped;
    let root = Root::new("bill-note");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let html = trial.render("bill").unwrap();
    has_all(
        &html,
        &[
            r#"<label for="bill-note">Note (optional)</label><input id="bill-note" class="inp" form="bill-header" name="note" placeholder="e.g. delivered by …" value="">"#,
        ],
    );
    trial
        .bill_add(ProductId::new(1), NonZeroU32::new(2).unwrap())
        .unwrap();
    let header = || Header::new(CUSTOMER, DATE, Some("0"), HeaderIntent::Save);
    let typed =
        |note: &str| HeaderTyped::new(CUSTOMER, "Synthetic Customer", DATE, "0").noted(note);
    let saved = |trial: &Trial| trial.current.as_ref().unwrap().1;
    trial
        .bill_header(header().noted("delivered by Ravi"))
        .unwrap();
    trial.bill_header_live(&typed("delivered by Ravi")).unwrap();
    assert!(saved(&trial), "the note as saved changes nothing");
    let body = trial.bill_header_live(&typed("delivered by Ram")).unwrap();
    assert!(!saved(&trial), "a changed note leaves the bill unsaved");
    assert!(body.contains(r#"value="delivered by Ram">"#), "{body}");
    trial
        .bill_header(header().noted("delivered by Ravi"))
        .unwrap();
    let id = trial.current.as_ref().unwrap().0.id();
    trial
        .sale_prepare(&Terms {
            date: DATE.into(),
            paid: "0".into(),
            mode: String::new(),
        })
        .unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    trial.sale_confirm(serial).unwrap();
    trial.refresh().unwrap();
    let note = |trial: &mut Trial, id: DraftId| {
        let book = trial.projected().unwrap().snapshot.owner.unwrap().book;
        book.sales.into_iter().find(|s| s.draft == id).unwrap().note
    };
    let sent = |trial: &Trial, kind: &str| {
        let entries = trial.outbox.entries().unwrap();
        entries
            .into_iter()
            .rev()
            .find(|e| e.intent.starts_with(kind))
            .unwrap()
            .intent
    };
    assert_eq!(note(&mut trial, id), "delivered by Ravi");
    assert!(sent(&trial, "sale ").ends_with(" note=delivered%20by%20Ravi"));

    // A Manager's crate bill, its note beside the loading charge.
    trial
        .send(&Intent::SaveCrate(alm_sync::CrateTerms {
            id: None,
            name: "Party".into(),
            price: Money::from_minor_units(40_000),
            components: vec![(1, 2.into(), false)],
        }))
        .unwrap();
    trial.set_owner(false).unwrap();
    trial.current = None;
    trial.render("bill").unwrap();
    let template = trial.bill_crates()[0].0;
    trial.bill_crate_add(template, NonZeroU32::MIN).unwrap();
    trial.bill_header(header().noted("by tempo")).unwrap();
    assert!(
        trial
            .render("bill")
            .unwrap()
            .contains(r#"value="by tempo">"#)
    );
    let crated = trial.current.as_ref().unwrap().0.id();
    trial.bill_crate_post("0").unwrap();
    assert!(sent(&trial, "cratesale ").ends_with(" note=by%20tempo"));
    trial.set_owner(true).unwrap();
    assert_eq!(note(&mut trial, crated), "by tempo");

    let bill = id.to_string();
    let save = |trial: &mut Trial, note: &str, paid: &str| {
        trial.sale_edit_open(id).unwrap();
        trial
            .sale_edit_save(map(&[
                ("id", &bill),
                ("intent", "save"),
                ("note", note),
                ("paid", paid),
            ]))
            .unwrap();
    };
    trial.sale_edit_open(id).unwrap();
    has_all(
        &dialog(&mut trial).unwrap(),
        &[
            r#"<label for="edit-bill-note">Note (optional)</label><input id="edit-bill-note" class="inp" name="note" placeholder="e.g. delivered by …" value="delivered by Ravi">"#,
        ],
    );
    save(&mut trial, "delivered by Ravi", "10");
    assert!(!sent(&trial, "editbill ").contains(" note="), "untouched");
    assert_eq!(note(&mut trial, id), "delivered by Ravi");
    save(&mut trial, "by Ram, gate 2", "10");
    assert!(sent(&trial, "editbill ").ends_with(" note=by%20Ram%2C%20gate%202"));
    assert_eq!(note(&mut trial, id), "by Ram, gate 2");
    save(&mut trial, "", "10");
    assert!(sent(&trial, "editbill ").ends_with(" note="));
    assert_eq!(note(&mut trial, id), "");

    // `draftHasWork` (L3370): a note alone is work for the "Unsaved bill" question.
    let alone = |note: &str| HeaderTyped::new("", "", DATE, "0").noted(note);
    trial.current = None;
    trial.render("bill").unwrap();
    trial.bill_header_live(&alone("  ")).unwrap();
    assert_eq!(trial.bill_new("counter", None).unwrap(), "bill");
    assert!(trial.bill_question.is_none(), "a blank note is no work");
    trial.bill_header_live(&alone("by Ram")).unwrap();
    assert_eq!(trial.bill_new("counter", None).unwrap(), "counter");
    assert!(trial.bill_question.is_some());
}

#[test]
fn edit_bill_refuses_bad_qty_and_rate_live_and_on_every_button_except_close_and_removing_that_line()
{
    let root = Root::new("edit-strict");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = post(&mut trial, 2, "50");
    let bill = id.to_string();
    trial.sale_edit_open(id).unwrap();
    // Add a second line so we can test removing the other line vs removing the bad line.
    trial
        .sale_edit_save(map(&[
            ("id", &bill),
            ("intent", "add"),
            ("add_product", "2"),
            ("add_qty", "1"),
        ]))
        .unwrap();
    // Also check data-focus on the newly added line (one draw only), data-keep, data-select, data-drop.
    let form = dialog(&mut trial).unwrap();
    assert!(
        form.contains(r#"id="edit-qty-1" name="qty_1" inputmode="decimal" value="1" aria-label="Quantity for item 2" placeholder="crates" required data-select data-focus>"#),
        "{form}"
    );
    assert!(form.contains(r#"id="edit-rate-0" name="rate_0" inputmode="decimal" value="120.50" aria-label="Rate for item 1" data-select>"#));
    assert!(form.contains(r#"id="edit-item-q" name="add_q" data-search="sale_edit_item_search" placeholder="Type item…" aria-label="Add an item" autocomplete="off" data-keep>"#));
    assert!(form.contains(r#"id="edit-add-qty" name="add_qty" inputmode="decimal" value="1" aria-label="New item quantity" data-keep>"#));
    assert!(form.contains(r#"data-drop data-action="sale_edit_close">Cancel</button>"#));
    assert!(form.contains(r#"aria-label="Close" data-action="sale_edit_close" data-drop"#));
    assert!(
        !dialog(&mut trial).unwrap().contains("data-focus"),
        "data-focus is for one draw only"
    );

    let before = trial.bill_edit.clone();
    // Live typing refuses bad qty and bad rate, naming the exact wrong box without mutating the copy.
    for (bad, field) in [
        (
            vec![("qty_0", "2.5005"), ("_changed", "qty_0")],
            "edit-qty-0",
        ),
        (vec![("qty_0", "0"), ("_changed", "qty_0")], "edit-qty-0"),
        (vec![("qty_0", ""), ("_changed", "qty_0")], "edit-qty-0"),
        (
            vec![
                ("qty_0", "2.5005"),
                ("note", "back gate"),
                ("_changed", "qty_0 note"),
            ],
            "edit-qty-0",
        ),
        (
            vec![("rate_0", "-1"), ("_changed", "rate_0")],
            "edit-rate-0",
        ),
        (
            vec![("rate_0", "abc"), ("_changed", "rate_0")],
            "edit-rate-0",
        ),
    ] {
        assert_eq!(
            trial.sale_edit_live(&map(&bad)).unwrap_err(),
            crate::field_error(field, crate::sale_edit::BAD_LINE),
            "{bad:?}"
        );
        assert_eq!(trial.bill_edit, before, "{bad:?}");
    }
    // A quantity that splits a piece names the item in the same box.
    let split = alm_core::confirmation::splits_piece("Synthetic Lime", NonZeroU32::MIN);
    assert_eq!(
        trial
            .sale_edit_live(&map(&[("qty_0", "2.5"), ("_changed", "qty_0")]))
            .unwrap_err(),
        crate::field_error("edit-qty-0", &split)
    );
    assert_eq!(trial.bill_edit, before);
    // Every button except closing and removing that very line is refused while qty_0 is bad, naming edit-qty-0.
    for intent in ["save", "add", "crate", "build_crate", "pick", "remove:1"] {
        for (bad, words) in [
            ("2.5005", crate::sale_edit::BAD_LINE),
            ("2.5", split.as_str()),
        ] {
            let err = trial
                .sale_edit_save(map(&[
                    ("id", &bill),
                    ("intent", intent),
                    ("qty_0", bad),
                    ("note", "back gate"),
                    ("qty_1", "1"),
                    ("add_product", "2"),
                    ("add_qty", "1"),
                    ("_changed", "qty_0 note"),
                ]))
                .unwrap_err();
            assert_eq!(err, crate::field_error("edit-qty-0", words), "{intent}");
        }
    }
    assert!(form.contains(r#" data-guard="sale_edit" data-dirty>"#));
    // Removing line 0 itself succeeds even while line 0's quantity is bad.
    trial
        .sale_edit_save(map(&[
            ("id", &bill),
            ("intent", "remove:0"),
            ("qty_0", "2.5"),
            ("qty_1", "1"),
        ]))
        .unwrap();
    assert_eq!(trial.bill_edit.as_ref().unwrap().edit.lines.len(), 1);
    assert_eq!(
        trial.bill_edit.as_ref().unwrap().edit.lines[0]
            .line
            .product_id(),
        ProductId::new(2)
    );
}

#[test]
fn edit_bill_changed_list_handles_unit_and_rate_order_and_ignores_unnamed_rates() {
    let root = Root::new("edit-changed-list");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = crate::dec039_tests::six_pack(&mut trial);
    trial.current = None;
    trial.render("bill").unwrap();
    trial.bill_add(id, NonZeroU32::new(2).unwrap()).unwrap();
    trial
        .bill_header(Header::new(CUSTOMER, DATE, None, HeaderIntent::Save))
        .unwrap();
    let draft = trial.current.as_ref().unwrap().0.id();
    trial
        .sale_prepare(&Terms {
            date: DATE.into(),
            paid: "0".into(),
            mode: String::new(),
        })
        .unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    trial.sale_confirm(serial).unwrap();
    trial.refresh().unwrap();
    trial.sale_edit_open(draft).unwrap();

    // Rate 66 then qty 5 keeps both.
    trial
        .sale_edit_live(&map(&[
            ("unit_0", "Packet"),
            ("rate_0", "66"),
            ("qty_0", "5"),
            ("_changed", "rate_0 qty_0"),
        ]))
        .unwrap();
    let edited = trial.bill_edit.as_ref().unwrap().edit.lines[0];
    assert_eq!(
        (edited.line.quantity(), edited.price),
        (5.into(), Money::from_minor_units(6_600))
    );

    // Qty alone ignores a stale rate_0.
    trial
        .sale_edit_live(&map(&[
            ("rate_0", "99"),
            ("qty_0", "4"),
            ("_changed", "qty_0"),
        ]))
        .unwrap();
    let edited = trial.bill_edit.as_ref().unwrap().edit.lines[0];
    assert_eq!(
        (edited.line.quantity(), edited.price),
        (4.into(), Money::from_minor_units(6_600))
    );

    // Unit changed to Piece then rate 55 keeps Piece and 55 (as a new line, keep: None).
    trial
        .sale_edit_live(&map(&[
            ("unit_0", "Piece"),
            ("rate_0", "55"),
            ("qty_0", "4"),
            ("_changed", "unit_0 rate_0"),
        ]))
        .unwrap();
    let edited = trial.bill_edit.as_ref().unwrap().edit.lines[0];
    assert_eq!(
        (edited.keep, edited.line.unit(), edited.price),
        (
            None,
            alm_core::SaleUnit::Piece,
            Money::from_minor_units(5_500)
        )
    );

    // Rate typed before unit change resets to the unit's normal rate (₹60 for Packet).
    trial
        .sale_edit_live(&map(&[
            ("unit_0", "Packet"),
            ("rate_0", "44"),
            ("qty_0", "4"),
            ("_changed", "rate_0 unit_0"),
        ]))
        .unwrap();
    let edited = trial.bill_edit.as_ref().unwrap().edit.lines[0];
    assert_eq!(
        (edited.keep, edited.line.unit(), edited.price),
        (
            None,
            alm_core::SaleUnit::Case,
            Money::from_minor_units(6_000)
        )
    );

    // Named unit_0 ending where it began resets to normal rate and makes it a new line.
    trial
        .sale_edit_live(&map(&[
            ("unit_0", "Packet"),
            ("rate_0", "44"),
            ("_changed", "rate_0"),
        ]))
        .unwrap();
    assert_eq!(
        trial.bill_edit.as_ref().unwrap().edit.lines[0].price,
        Money::from_minor_units(4_400)
    );
    trial
        .sale_edit_live(&map(&[
            ("unit_0", "Packet"),
            ("rate_0", "44"),
            ("_changed", "unit_0"),
        ]))
        .unwrap();
    let edited = trial.bill_edit.as_ref().unwrap().edit.lines[0];
    assert_eq!(
        (edited.keep, edited.line.unit(), edited.price),
        (
            None,
            alm_core::SaleUnit::Case,
            Money::from_minor_units(6_000)
        )
    );
}
