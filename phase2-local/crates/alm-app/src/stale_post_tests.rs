//! Review 2, points 4 and 5: a post the authority refuses as stale (a rate changed or the
//! customer renamed on another device since this one pulled) pulls, posts nothing and draws the
//! same page again with the refusal, keeping the Paid and Mode entered; the next press posts.
use std::num::NonZeroU32;
use std::sync::Mutex;

use alm_core::confirmation::owner_billing::{CustomerContact, priced_draft};
use alm_core::{DraftCustomer, DraftId, Money, ProductId, Role};
use alm_sync::{Intent, ProductTerms, RequestId, SalesAuthority};

use crate::Trial;
use crate::bill_entry::{Header, HeaderIntent};
use crate::billing_tests::day;
use crate::ipc::State;
use crate::screen_tests::Root;

const STALE: &str = "review again. The bill shows the current terms.";
const RENAMED: &str = "Synthetic Customer Two";

/// A change made on another device: it reaches the authority, not this device's projection.
fn elsewhere(trial: &mut Trial, request: &str, intent: &Intent) {
    trial
        .authority
        .submit(Role::Owner, &RequestId::new(request).unwrap(), intent)
        .unwrap();
}

fn reprice(trial: &mut Trial, sell: i64) {
    let pricing = trial
        .authority
        .fixture()
        .open_product_entry(Role::Owner, ProductId::new(1))
        .unwrap()
        .pricing();
    elsewhere(
        trial,
        "other-price",
        &Intent::SaveProduct(ProductTerms {
            id: 1,
            new: false,
            item: "Synthetic Lime".into(),
            brand: String::new(),
            buy: pricing.buy(),
            sell: Money::from_minor_units(sell),
            reorder: None,
            reviewed: Some((pricing.buy(), pricing.sell())),
            pack: None,
            label: None,
            tax: None,
            costs: None,
        }),
    );
}

fn rename(trial: &mut Trial) {
    elsewhere(
        trial,
        "other-rename",
        &Intent::SaveCustomer(CustomerContact {
            id: Some("batch1-customer".into()),
            name: RENAMED.into(),
            mobile: "90000 00001".into(),
            addr1: "12 Synthetic Lane".into(),
            addr2: "Kanpur".into(),
            was: Some("Synthetic Customer".into()),
            ..Default::default()
        }),
    );
}

/// Two packets of product 1 for the listed customer, saved.
fn saved_bill(trial: &mut Trial) -> DraftId {
    trial.current = None;
    trial.render("bill").unwrap();
    trial
        .bill_add(ProductId::new(1), NonZeroU32::new(2).unwrap())
        .unwrap();
    trial
        .bill_header(Header::new(
            "batch1-customer",
            "2025-04-30",
            None,
            HeaderIntent::Save,
        ))
        .unwrap();
    trial.current.as_ref().unwrap().0.id()
}

/// Save Bill with ₹50 paid online and the customer's name as the page shows it.
fn post(state: &Mutex<Trial>) -> String {
    let name = match state.lock().unwrap().current.as_ref().unwrap().0.customer() {
        DraftCustomer::Selected { name, .. } => name.clone(),
        other => panic!("{other:?}"),
    };
    crate::bill_entry::commands::bill_header(
        State::for_test(state, "bill_header").unwrap(),
        serde_json::from_value(serde_json::json!({
            "customer": "batch1-customer", "customer_q": name, "date": "2025-04-30",
            "paid": "50", "mode": "Online", "intent": "save"
        }))
        .unwrap(),
    )
    .unwrap()
}

fn posted(state: &Mutex<Trial>, id: DraftId) -> Option<Money> {
    let trial = state.lock().unwrap();
    let posted = trial.authority.fixture().current_sale(Role::Owner, id);
    posted.ok().map(|(_, receipt)| receipt.total)
}

fn has_all(page: &str, parts: &[&str]) {
    for part in parts {
        assert!(page.contains(part), "{part}: {page}");
    }
}

/// The Paid and Mode boxes of Owner review as entered: 50 rupees, Online.
const ENTERED: [&str; 2] = [
    r#"name="paid" inputmode="decimal" value="50.00""#,
    r#"<option value="Online" selected>Online</option>"#,
];
/// Paid Now on New Bill, which keeps what was typed.
const TYPED: &str = r#"name="paid" inputmode="decimal" value="50""#;

#[test]
fn a_managers_bill_refused_for_a_new_rate_is_drawn_at_it_and_posts_with_the_next_press() {
    let root = Root::new("stale-rate");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.set_owner(false).unwrap();
    let id = saved_bill(&mut trial);
    let draft = trial.current.clone().unwrap().0;
    let at = |trial: &Trial| {
        priced_draft(trial.authority.fixture(), Role::Manager, &draft)
            .unwrap()
            .total
    };
    let old = at(&trial);
    reprice(&mut trial, 13_000);
    let new = at(&trial);
    assert_ne!(old, new);
    let state = Mutex::new(trial);
    let page = post(&state);
    let shown = format!(
        r#"data-set="paid={}">Paid Full</button>"#,
        new.to_rupee_text()
    );
    has_all(&page, &[STALE, &shown, TYPED, ENTERED[1]]);
    assert_eq!(posted(&state, id), None, "nothing posted");
    let page = post(&state);
    assert!(page.contains("posted ✓"), "{page}");
    assert_eq!(posted(&state, id), Some(new));
}

#[test]
fn a_bill_refused_for_a_renamed_customer_takes_the_name_and_posts_with_the_next_press() {
    let root = Root::new("stale-rename");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.set_owner(false).unwrap();
    let id = saved_bill(&mut trial);
    rename(&mut trial);
    let state = Mutex::new(trial);
    let page = post(&state);
    has_all(
        &page,
        &[STALE, &format!(r#"value="{RENAMED}""#), TYPED, ENTERED[1]],
    );
    assert_eq!(posted(&state, id), None, "nothing posted");
    {
        let trial = state.lock().unwrap();
        let (draft, saved) = trial.current.as_ref().unwrap();
        assert!(*saved, "the draft stays saved under the new name");
        assert!(matches!(
            draft.customer(),
            DraftCustomer::Selected { name, .. } if name == RENAMED
        ));
    }
    let page = post(&state);
    assert!(page.contains("posted ✓"), "{page}");
    assert!(posted(&state, id).is_some());
}

#[test]
fn a_crate_bill_refused_as_stale_pulls_and_is_drawn_again_for_the_next_press() {
    let root = Root::new("stale-crate");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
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
    trial
        .bill_header(Header::new(
            "batch1-customer",
            "2025-04-30",
            None,
            HeaderIntent::Select,
        ))
        .unwrap();
    let template = trial.bill_crates()[0].0;
    trial.bill_crate_add(template, NonZeroU32::MIN).unwrap();
    trial
        .bill_header(Header::new(
            "batch1-customer",
            "2025-04-30",
            None,
            HeaderIntent::Save,
        ))
        .unwrap();
    let id = trial.current.as_ref().unwrap().0.id();
    rename(&mut trial);
    let state = Mutex::new(trial);
    let page = post(&state);
    has_all(
        &page,
        &[
            STALE,
            r#"data-set="paid=400.00">Paid Full</button>"#,
            &format!(r#"value="{RENAMED}""#),
            TYPED,
            ENTERED[1],
        ],
    );
    assert_eq!(posted(&state, id), None, "nothing posted");
    let page = post(&state);
    assert!(page.contains("Crate bill #"), "{page}");
    assert_eq!(posted(&state, id), Some(Money::from_minor_units(40_000)));
}

#[test]
fn a_confirm_refused_as_stale_draws_owner_review_again_with_the_terms_entered() {
    let root = Root::new("stale-review");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = saved_bill(&mut trial);
    let review = |trial: &mut Trial| {
        trial
            .sale_prepare(&crate::billing::Terms {
                date: "2025-04-29".into(),
                paid: "50".into(),
                mode: "Online".into(),
            })
            .unwrap();
        trial.posting.pending(Role::Owner).unwrap().serial()
    };
    let serial = review(&mut trial);
    reprice(&mut trial, 13_000);
    let state = Mutex::new(trial);
    let confirm = |serial: u64| {
        crate::billing::sale_confirm(
            State::for_test(&state, "sale_confirm").unwrap(),
            serde_json::from_value(serde_json::json!(serial.to_string())).unwrap(),
        )
        .unwrap()
    };
    let page = confirm(serial);
    has_all(
        &page,
        &[
            STALE,
            r#"data-action="sale_prepare""#,
            r#"type="date" name="date" value="2025-04-29""#,
            ENTERED[0],
            ENTERED[1],
        ],
    );
    assert!(
        !page.contains(r#"data-action="sale_confirm""#),
        "the old review is gone: {page}"
    );
    assert_eq!(posted(&state, id), None, "nothing posted");
    // One Review is enough: it is made from the pulled rates.
    let serial = review(&mut state.lock().unwrap());
    let page = confirm(serial);
    assert!(page.contains("posted ✓</template>"), "{page}");
    assert!(posted(&state, id).is_some());
}

/// Point 5: Owner review draws the customer's current name, and a review of the old one goes.
#[test]
fn owner_review_follows_a_rename_and_drops_the_review_of_the_old_name() {
    let root = Root::new("review-rename");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    saved_bill(&mut trial);
    trial
        .sale_prepare(&crate::billing::Terms {
            date: "2025-04-30".into(),
            paid: "0".into(),
            mode: String::new(),
        })
        .unwrap();
    rename(&mut trial);
    let page = trial.render("review").unwrap();
    assert!(page.contains(RENAMED), "{page}");
    assert!(!page.contains(r#"data-action="sale_confirm""#), "{page}");
    assert!(trial.posting.pending(Role::Owner).is_none());
    let (draft, saved) = trial.current.as_ref().unwrap();
    assert!(*saved);
    assert!(matches!(
        draft.customer(),
        DraftCustomer::Selected { name, .. } if name == RENAMED
    ));
}

/// Review 3: the customer form says in plain words that the customer was renamed or is no longer
/// on file when another device changed it since the form was opened, whether this device pulled
/// that first or the authority refuses the save; Delete refused for a payment made elsewhere
/// gives the HTML's balance words.
#[test]
fn the_customer_form_says_when_another_device_renamed_or_deleted_the_customer() {
    const RENAMED_HERE: &str =
        "This customer was renamed since the form was opened — open it again.";
    const GONE_HERE: &str = "This customer is no longer on file — open the form again.";
    let save = |trial: &mut Trial, id: &str, name: &str| {
        trial.customer_save(crate::customers::Contact {
            id: id.into(),
            name: name.into(),
            intent: "save".into(),
            ..Default::default()
        })
    };
    for pulled in [false, true] {
        let root = Root::new(if pulled {
            "form-renamed-pulled"
        } else {
            "form-renamed"
        });
        let mut trial = Trial::open(&root.0, Some(day())).unwrap();
        trial.customer_edit("batch1-customer").unwrap();
        rename(&mut trial);
        if pulled {
            trial.refresh().unwrap();
        }
        assert_eq!(
            save(&mut trial, "batch1-customer", "Synthetic Buyer"),
            Err(RENAMED_HERE.into()),
            "pulled first: {pulled}"
        );

        let root = Root::new(if pulled {
            "form-gone-pulled"
        } else {
            "form-gone"
        });
        let mut trial = Trial::open(&root.0, Some(day())).unwrap();
        trial.customer_edit("batch1-market").unwrap();
        let delete = Intent::DeleteCustomer {
            id: "batch1-market".into(),
        };
        elsewhere(&mut trial, "other-delete", &delete);
        if pulled {
            trial.refresh().unwrap();
        }
        assert_eq!(
            save(&mut trial, "batch1-market", "Synthetic Market"),
            Err(GONE_HERE.into()),
            "pulled first: {pulled}"
        );
    }

    // The question was asked; then another device deletes the customer, or records a payment.
    for (case, change) in [
        (
            "deleted",
            Intent::DeleteCustomer {
                id: "batch1-market".into(),
            },
        ),
        (
            "paid",
            Intent::RecordReceipt {
                customer: "batch1-market".into(),
                date: day(),
                amount: Money::from_minor_units(1_300),
                online: false,
                note: String::new(),
            },
        ),
    ] {
        let root = Root::new(&format!("form-delete-{case}"));
        let mut trial = Trial::open(&root.0, Some(day())).unwrap();
        trial.customer_edit("batch1-market").unwrap();
        trial
            .customer_save(crate::customers::Contact {
                id: "batch1-market".into(),
                name: "Synthetic Market".into(),
                intent: "delete".into(),
                ..Default::default()
            })
            .unwrap();
        elsewhere(&mut trial, "other-change", &change);
        let refused = trial.customer_delete("batch1-market").unwrap_err();
        let want = if case == "deleted" {
            GONE_HERE
        } else {
            "Synthetic Market has an advance of ₹13 — settle it first (Receive Payment or a bill), then delete"
        };
        assert_eq!(refused, want, "{case}");
    }
}

/// Review 4: a save or delete whose answer was lost may have been made, so the form keeps the
/// unknown outcome's words. A pull would read a new customer as a name already taken, a rename
/// as made elsewhere and a deleted customer as gone.
#[test]
fn a_customer_change_with_its_answer_lost_keeps_the_unknown_outcome() {
    const UNKNOWN: &str = "No answer from the server: it may or may not have been saved. Press again: it will not be saved twice.";
    let root = Root::new("form-lost");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let contact = |id: &str, name: &str, intent: &str| crate::customers::Contact {
        id: id.into(),
        name: name.into(),
        intent: intent.into(),
        ..Default::default()
    };
    let last = |trial: &Trial| trial.outbox.entries().unwrap().pop().unwrap();
    for (opened, id, name) in [
        ("new", "", "Synthetic Newcomer"),
        ("batch1-customer", "batch1-customer", "Synthetic Buyer"),
    ] {
        trial.customer_edit(opened).unwrap();
        trial.authority.lose_next_response();
        assert_eq!(
            trial.customer_save(contact(id, name, "save")),
            Err(UNKNOWN.into()),
            "{name}"
        );
        assert_eq!(last(&trial).status, alm_store::OutboxStatus::Unknown);
        assert!(trial.customers.form.is_some(), "the form stays open");
    }
    trial.customer_edit("batch1-market").unwrap();
    trial
        .customer_save(contact("batch1-market", "Synthetic Market", "delete"))
        .unwrap();
    trial.authority.lose_next_response();
    assert_eq!(trial.customer_delete("batch1-market"), Err(UNKNOWN.into()));
    assert_eq!(last(&trial).status, alm_store::OutboxStatus::Unknown);
    // The authority made all three: a pull now shows them.
    trial.refresh().unwrap();
    let names: Vec<String> = trial
        .directory
        .customers(&trial.posted)
        .map(|c| c.name)
        .collect();
    assert!(names.iter().any(|n| n == "Synthetic Newcomer"), "{names:?}");
    assert!(names.iter().any(|n| n == "Synthetic Buyer"), "{names:?}");
    assert!(!names.iter().any(|n| n == "Synthetic Market"), "{names:?}");
}
