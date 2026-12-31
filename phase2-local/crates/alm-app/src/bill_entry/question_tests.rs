//! The "Unsaved bill" question (`openNewBill`, L3369-3410) before each press that would throw the
//! open bill away.
use std::num::NonZeroU32;

use super::*;
use crate::billing_tests::day;
use crate::counter_dashboard_tests::{cmd, dialog};
use crate::screen_tests::Root;
use crate::{AppState, dev_authority::RestConfig};
use serde_json::{from_value, json};

const CUSTOMER: &str = "batch1-customer";

/// What a person would lose: the draft, whether it is as saved, and what the blank rows hold.
type Work = (ProvisionalDraft, bool, String);

fn blank_row(product_q: &str) -> impl Fn(&mut Trial) {
    let product_q = product_q.to_owned();
    move |trial| {
        trial.render("bill").unwrap();
        trial.bill_row_add(false).unwrap();
        let html = trial.render("bill").unwrap();
        let (_, last) = html.rsplit_once(r#"<form id="bill-item-"#).unwrap();
        trial
            .bill_row_typed(&Line {
                row: last.split('"').next().unwrap().to_owned(),
                product_q: product_q.clone(),
                product: String::new(),
                quantity: String::new(),
            })
            .unwrap();
    }
}

/// A shop with one saved draft (2 of item 1), and a fresh bill open.
fn shop(name: &str) -> (Root, Trial, DraftId) {
    let root = Root::new(name);
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.render("bill").unwrap();
    trial
        .bill_add(ProductId::new(1), NonZeroU32::new(2).unwrap())
        .unwrap();
    trial
        .bill_header(Header::new(CUSTOMER, "2025-04-30", None, Intent::Save))
        .unwrap();
    let saved = trial.current.as_ref().unwrap().0.id();
    trial.start_bill(None).unwrap();
    trial.render("bill").unwrap();
    (root, trial, saved)
}

fn add(trial: &mut Trial) {
    trial.bill_add(ProductId::new(2), NonZeroU32::MIN).unwrap();
}

fn work(state: &AppState) -> Work {
    let mut trial = state.lock().unwrap();
    let rows = trial.render("bill").unwrap();
    let rows = rows
        .split(r#"id="bill-item-q-"#)
        .skip(1)
        .map(|row| row[..row.find('>').unwrap()].to_owned())
        .collect();
    let (draft, saved) = trial.current.clone().unwrap();
    (draft, saved, rows)
}

fn open_draft(state: &AppState, id: DraftId) -> String {
    commands::bill_open(
        cmd(state, "bill_open"),
        from_value(json!(id.to_string())).unwrap(),
    )
    .unwrap()
}

fn cancel(state: &AppState) -> String {
    commands::bill_new_close(cmd(state, "bill_new_close")).unwrap()
}

fn discard(state: &AppState) -> Result<String, String> {
    commands::bill_new_discard(cmd(state, "bill_new_discard"))
}

fn open_id(state: &AppState) -> DraftId {
    state.lock().unwrap().current.as_ref().unwrap().0.id()
}

/// Signs `trial` in at a server nothing listens for, on this machine.
fn sign_in(trial: &mut Trial) {
    let url = "http://127.0.0.1:9";
    trial.rest_config = Some(RestConfig {
        url: url.into(),
        auth: url.into(),
        apikey: String::new(),
    });
    trial.session = Some(alm_sync::GoTrueSession::from_stored(
        url,
        "",
        "refresh",
        "00000000-0000-4000-8000-000000000001",
        "staff@alm.test",
        alm_core::Role::Owner,
    ));
    let now = trial.now_ms();
    trial.mark_synced(now);
}

#[test]
fn opening_a_saved_draft_asks_before_an_unsaved_bill_goes() {
    let (_root, mut trial, saved) = shop("question-open");
    add(&mut trial);
    let state = std::sync::Mutex::new(trial);
    let before = work(&state);
    assert_ne!(before.0.id(), saved);

    let html = open_draft(&state, saved);
    let asked = dialog(&html);
    let number = before.0.id().value();
    for part in [
        "Unsaved bill".to_owned(),
        format!(
            "Draft #{number} (1 item) was started but not saved. Opening draft #{} would throw it away.",
            saved.value()
        ),
        format!(
            r#"data-action="bill_new_discard">Discard it &amp; open #{}</button>"#,
            saved.value()
        ),
        r#"data-action="bill_new_continue">Continue that bill</button>"#.to_owned(),
    ] {
        assert!(asked.contains(&part), "{part}\n{asked}");
    }
    assert!(html.contains(r#"data-tab="bill""#), "asked over New Bill");
    assert_eq!(work(&state), before);

    assert_eq!(dialog(&cancel(&state)), "");
    assert_eq!(work(&state), before);
    open_draft(&state, saved);
    let kept = commands::bill_new_continue(cmd(&state, "bill_new_continue")).unwrap();
    assert_eq!(dialog(&kept), "");
    assert_eq!(work(&state), before);

    open_draft(&state, saved);
    assert_eq!(dialog(&discard(&state).unwrap()), "");
    let (draft, is_saved, _) = work(&state);
    assert_eq!((draft.id(), is_saved), (saved, true));
    assert_eq!(draft.lines()[0].quantity(), 2);
}

#[test]
fn text_in_a_blank_row_alone_is_asked_about_too() {
    let (_root, mut trial, saved) = shop("question-row");
    blank_row("half <typed>")(&mut trial);
    let state = std::sync::Mutex::new(trial);
    let before = work(&state);
    assert!(before.2.contains("half &lt;typed&gt;"), "{}", before.2);
    assert!(dialog(&open_draft(&state, saved)).contains("(0 items) was started but not saved."));
    cancel(&state);
    assert_eq!(work(&state), before);
    open_draft(&state, saved);
    discard(&state).unwrap();
    assert_eq!(open_id(&state), saved);
    assert!(!work(&state).2.contains("half"));

    // Also over a bill that is itself saved: opening it again would empty the row.
    blank_row("lime")(&mut state.lock().unwrap());
    let before = work(&state);
    assert!(before.1);
    let html = open_draft(&state, saved);
    let asked = dialog(&html);
    let expected = format!(
        "(1 item) has changes that are not saved. Opening draft #{} would throw them away.",
        saved.value()
    );
    assert!(asked.contains(&expected), "{asked}");
    assert!(asked.contains("Discard changes &amp; open #"), "{asked}");
    cancel(&state);
    assert_eq!(work(&state), before);
}

#[test]
fn a_bill_without_unsaved_work_goes_without_a_question() {
    let (_root, trial, saved) = shop("question-none");
    let state = std::sync::Mutex::new(trial);
    assert_eq!(dialog(&open_draft(&state, saved)), "");
    assert_eq!(open_id(&state), saved);
    assert_eq!(dialog(&open_draft(&state, saved)), "");
    let html = commands::bill_fresh(cmd(&state, "bill_fresh")).unwrap();
    assert_eq!(dialog(&html), "");
    assert_ne!(open_id(&state), saved);
}

/// "＋ Fresh Bill", Clear and Next Bill are one command.
#[test]
fn a_fresh_bill_asks_first_and_names_the_customer_escaped() {
    let (_root, mut trial, _) = shop("question-fresh");
    add(&mut trial);
    let (draft, _) = trial.current.take().unwrap();
    trial.current = Some((
        draft.with_customer(alm_core::DraftCustomer::Typed("<i>Asha".into())),
        false,
    ));
    let state = std::sync::Mutex::new(trial);
    let before = work(&state);
    let html = commands::bill_fresh(cmd(&state, "bill_fresh")).unwrap();
    let asked = dialog(&html);
    assert!(
        asked.contains(
            "for &lt;i&gt;Asha (1 item) was started but not saved. A new bill would throw it away."
        ),
        "{asked}"
    );
    assert!(
        asked.contains("Discard it &amp; start new</button>"),
        "{asked}"
    );
    cancel(&state);
    assert_eq!(work(&state), before);
    commands::bill_fresh(cmd(&state, "bill_fresh")).unwrap();
    discard(&state).unwrap();
    let (draft, _, _) = work(&state);
    assert!(!has_work(&draft));
}

/// A draft that can no longer be opened leaves the open bill, and the question, where they are.
#[test]
fn a_discard_that_is_refused_loses_nothing() {
    let (_root, mut trial, _) = shop("question-refused");
    add(&mut trial);
    let state = std::sync::Mutex::new(trial);
    let before = work(&state);
    open_draft(&state, DraftId::new(9_999));
    assert_eq!(discard(&state), Err("Draft not found.".to_owned()));
    assert!(state.lock().unwrap().bill_question.is_some());
    assert_eq!(work(&state), before);
}

#[test]
fn the_simulations_role_and_account_ask_before_they_empty_new_bill() {
    let (_root, mut trial, _) = shop("question-role");
    add(&mut trial);
    let state = std::sync::Mutex::new(trial);
    let before = work(&state);
    let role = |owner| crate::commands::review_role(cmd(&state, "review_role"), owner).unwrap();
    let account = |to: &str| {
        crate::device::account::account_switch(cmd(&state, "account_switch"), to.into()).unwrap()
    };

    // The role already shown changes nothing.
    assert_eq!(dialog(&role(true)), "");
    assert_eq!(work(&state), before);
    let html = role(false);
    assert!(html.contains(r#"data-tab="review""#));
    assert!(dialog(&html).contains("Changing the role would throw it away."));
    assert!(state.lock().unwrap().owner);
    cancel(&state);
    assert_eq!(work(&state), before);
    role(false);
    discard(&state).unwrap();
    assert!(!state.lock().unwrap().owner);

    state.lock().unwrap().render("bill").unwrap();
    add(&mut state.lock().unwrap());
    let before = work(&state);
    assert!(dialog(&account("trial-b")).contains("Switching the account would throw it away."));
    assert_eq!(state.lock().unwrap().account, "trial");
    cancel(&state);
    assert_eq!(work(&state), before);
    account("trial-b");
    discard(&state).unwrap();
    assert_eq!(state.lock().unwrap().account, "trial-b");
}

#[test]
fn signing_out_asks_before_an_unsaved_bill_goes() {
    let (_root, mut trial, _) = shop("question-out");
    add(&mut trial);
    sign_in(&mut trial);
    let state = std::sync::Mutex::new(trial);
    let sign_out = || crate::dev_authority::rest_logout(cmd(&state, "rest_logout")).unwrap();
    let html = sign_out();
    let asked = dialog(&html);
    assert!(
        asked.contains("Signing out would throw it away."),
        "{asked}"
    );
    assert!(asked.contains("Discard it &amp; sign out</button>"));
    assert!(!state.lock().unwrap().signed_out());
    cancel(&state);
    assert_eq!(
        state
            .lock()
            .unwrap()
            .current
            .as_ref()
            .unwrap()
            .0
            .lines()
            .len(),
        1
    );
    sign_out();
    let html = discard(&state).unwrap();
    assert!(state.lock().unwrap().signed_out());
    assert!(html.contains(r#"data-action="rest_login""#) && dialog(&html).is_empty());
}

/// DEC-043: the locked page offers a sign-out, and shows nothing of the shop while it asks.
#[test]
fn the_locked_page_asks_before_a_sign_out_without_naming_the_bill() {
    let (_root, mut trial, saved) = shop("question-locked");
    add(&mut trial);
    trial
        .bill_header(Header::new(CUSTOMER, "2025-04-30", None, Intent::Select))
        .unwrap();
    sign_in(&mut trial);
    trial.sync.last_answered_ms = Some(1);
    assert!(trial.offline_locked());
    let number = trial.current.as_ref().unwrap().0.id().value();
    let state = std::sync::Mutex::new(trial);

    let html = crate::dev_authority::rest_logout(cmd(&state, "rest_logout")).unwrap();
    let asked = dialog(&html);
    assert!(
        asked.contains(
            "The open bill has changes that are not saved. Signing out would throw them away."
        ),
        "{html}"
    );
    for hidden in [
        "Synthetic".to_owned(),
        format!("#{number}"),
        " item".to_owned(),
        "bill_new_continue".to_owned(),
    ] {
        assert!(!asked.contains(&hidden), "{hidden}\n{asked}");
    }
    let html = cancel(&state);
    assert!(html.contains("Connection needed") && dialog(&html).is_empty());
    assert!(state.lock().unwrap().current.is_some());

    // A question asked before the lock neither shows nor opens anything behind it.
    state.lock().unwrap().bill_question = Some(question::BillQuestion {
        from: "bill",
        next: question::Next::Open(saved),
    });
    let html = state.lock().unwrap().draw("bill").unwrap();
    assert_eq!(dialog(&html), "");
    assert_eq!(
        discard(&state),
        Err(crate::session_policy::OFFLINE_LOCKED.to_owned())
    );
    assert_ne!(open_id(&state), saved);

    crate::dev_authority::rest_logout(cmd(&state, "rest_logout")).unwrap();
    discard(&state).unwrap();
    assert!(state.lock().unwrap().signed_out());
}
