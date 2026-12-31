use std::collections::HashMap;
use std::sync::Mutex;

use alm_core::{Role, permissions::Capability};

use crate::ipc::State;
use crate::session_policy::{Access, classify};
use crate::{Trial, billing_tests::day, screen_tests::Root};

#[test]
fn gst_live_is_registered_and_refreshes_the_rendered_lines_and_totals_without_saving() {
    let registration = include_str!("../lib.rs")
        .split_once("= tauri::generate_handler![")
        .unwrap()
        .1
        .split_once("];")
        .unwrap()
        .0;
    assert!(
        registration
            .split(',')
            .any(|handler| handler.trim() == "gst_sales::gst_live"),
        "gst_live is missing from the Tauri handler list"
    );
    assert_eq!(
        classify("gst_live"),
        Some(Access::Gate(Capability::GstSales))
    );

    let root = Root::new("gst-live");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.gst_new_form().unwrap();
    let html = trial.render("gstsales").unwrap();
    let editor = html
        .split("<form ")
        .skip(1)
        .filter_map(|part| part.split_once('>').map(|(tag, _)| tag))
        .find(|tag| tag.contains(r#"data-action="gst_submit""#))
        .expect("GST editor form");
    assert!(editor.contains(r#"data-live="gst_live""#));
    assert!(editor.contains(r#"data-target="gst-lines""#));
    assert!(editor.contains(r#"data-payload="terms""#));
    assert!(html.contains(r#"<div id="gst-lines">"#));
    let form_before = trial.gst_form.clone();
    let ledger_before = trial.authority.gst_bill_ledger(Role::Owner).unwrap();
    let state = Mutex::new(trial);
    let terms = HashMap::from([
        ("item_0".into(), "Synthetic Soda".into()),
        ("qty_0".into(), "2".into()),
        ("rate_0".into(), "118".into()),
        ("gst_0".into(), "18".into()),
        ("_changed".into(), "qty_0".into()),
    ]);

    let fragment = super::gst_live(State::for_test(&state, "gst_live").unwrap(), terms).unwrap();

    assert!(fragment.starts_with(r#"<div class="help" id="gst-gstin-note""#));
    assert!(fragment.contains(r#"<div id="gst-lines">"#));
    for kept in ["gst-date", "gst-email", "gst-customer", "gst-gstin"] {
        assert!(
            !fragment.contains(&format!(r#"id="{kept}""#)),
            "{kept} is not drawn again"
        );
    }
    assert!(fragment.contains(
        r#"<span class="num" style="font-weight:700;padding:9px 4px" id="gst-amount-0">₹236</span>"#
    ));
    assert!(fragment.contains(r#"<b>Invoice Total</b><b style="font-size:18px">₹236</b>"#));
    for (id, value) in [
        ("gst-qty-0", "2"),
        ("gst-rate-0", "118"),
        ("gst-gst-0", "18"),
    ] {
        let input = fragment
            .split("<input ")
            .find(|tag| tag.contains(&format!(r#"id="{id}""#)))
            .unwrap_or_else(|| panic!("{id} keeps its id for the caret"));
        assert!(input.contains(&format!(r#"value="{value}""#)), "{id}");
    }
    assert!(!fragment.contains("<form"));
    let trial = state.lock().unwrap();
    assert_eq!(trial.gst_form, form_before);
    assert_eq!(
        trial.authority.gst_bill_ledger(Role::Owner).unwrap(),
        ledger_before
    );
}

fn id(n: u64) -> crate::ipc::IpcId {
    serde_json::from_value(serde_json::json!(n.to_string())).unwrap()
}

fn terms(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

fn soda(extra: &[(&str, &str)]) -> HashMap<String, String> {
    let mut all = terms(&[
        ("customer", "Synthetic GST Buyer B"),
        ("date", "2025-04-30"),
        ("pay_mode", "Cash"),
        ("reverse_charge", "No"),
        ("cust_state", "Uttar Pradesh"),
        ("cust_state_code", "09"),
        ("pos_state", "Uttar Pradesh"),
        ("pos_code", "09"),
        ("item_0", "Synthetic Soda"),
        ("unit_0", "Case"),
        ("qty_0", "2"),
        ("rate_0", "62.50"),
        ("gst_0", "18"),
        ("pack_0", "1"),
    ]);
    all.extend(terms(extra));
    all
}

fn input_tag<'a>(html: &'a str, id: &str) -> &'a str {
    html.split("<input ")
        .find(|tag| tag.contains(&format!(r#"id="{id}""#)))
        .and_then(|tag| tag.split_once('>'))
        .map(|(tag, _)| tag)
        .unwrap_or_else(|| panic!("no {id}"))
}

/// The GSTIN is upper-cased; its first two digits set State, State Code and the Place of Supply
/// and lock the first two, with `applyGstin`'s notes and the live 15-character warning
/// (L5421-5455); an unknown code unlocks them (rows 70, 73).
#[test]
fn a_typed_gstin_sets_and_locks_the_buyer_state_with_the_htmls_notes() {
    let root = Root::new("gst-state");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.gst_new_form().unwrap();
    let form = trial.render("gstsales").unwrap();
    assert!(form.contains("Tip: enter the GSTIN and the buyer state fills in automatically."));
    assert!(input_tag(&form, "gst-gstin").contains("data-upper"));
    assert!(input_tag(&form, "gst-gstin").contains(r#"placeholder="e.g. 09ABCDE1234F1Z5""#));
    let state = Mutex::new(trial);
    let live = |extra: &[(&str, &str)]| {
        super::gst_live(State::for_test(&state, "gst_live").unwrap(), soda(extra)).unwrap()
    };
    let body = live(&[
        ("gstin", "27aaapl1234c1z"),
        ("gstin_seen", ""),
        ("_changed", "gstin"),
    ]);
    assert!(body.contains(r#"<input type="hidden" name="gstin_seen" value="27AAAPL1234C1Z">"#));
    for (id, value) in [("gst-state", "Maharashtra"), ("gst-state-code", "27")] {
        let tag = input_tag(&body, id);
        assert!(tag.contains(&format!(r#"value="{value}""#)), "{tag}");
        assert!(tag.contains(" disabled"), "{tag}");
    }
    for (id, value) in [("gst-pos", "Maharashtra"), ("gst-pos-code", "27")] {
        let tag = input_tag(&body, id);
        assert!(tag.contains(&format!(r#"value="{value}""#)), "{tag}");
        assert!(!tag.contains("disabled"), "{tag}");
    }
    assert!(body.contains(r#"<input type="hidden" name="cust_state_code" value="27">"#));
    assert!(body.contains(
        r#"🔒 Buyer state auto-set: <b>Maharashtra (27)</b>. <span style="color:var(--bad)">⚠ GSTIN must be 15 characters (currently 14).</span>"#
    ));
    assert!(body.contains(r#"name="typed" value="g""#));
    // A Place of Supply typed after the GSTIN stays: the GSTIN did not change.
    let body = live(&[
        ("gstin", "27AAAPL1234C1ZV"),
        ("gstin_seen", "27AAAPL1234C1ZV"),
        ("typed", "g"),
        ("cust_state", "Maharashtra"),
        ("cust_state_code", "27"),
        ("pos_state", "Goa"),
        ("pos_code", "30"),
        ("_changed", "pos_state"),
    ]);
    assert!(input_tag(&body, "gst-pos").contains(r#"value="Goa""#));
    assert!(body.contains(
        r#"🔒 Buyer state auto-set: <b>Maharashtra (27)</b>.<input type="hidden" name="gstin_seen""#
    ));
    let body = live(&[
        ("gstin", "XX"),
        ("gstin_seen", "27AAAPL1234C1ZV"),
        ("_changed", "gstin"),
    ]);
    assert!(!input_tag(&body, "gst-state").contains("disabled"));
    assert!(body.contains(
        r#"State code not recognised — type the state manually below. <span style="color:var(--bad)">⚠ GSTIN must be 15 characters (currently 2).</span>"#
    ));
    let body = live(&[("gstin", ""), ("gstin_seen", "XX"), ("_changed", "gstin")]);
    assert!(body.contains("Enter GSTIN to auto-set the buyer state."));
    assert!(
        state
            .lock()
            .unwrap()
            .gst_form
            .as_ref()
            .unwrap()
            .gstin
            .is_empty()
    );
}

/// Saving a GSTIN typed just before Save sets its state too; the saved invoice opens with the
/// HTML's message (row 81), and opening the bill again shows the form's own note (L5575-5579).
#[test]
fn save_opens_the_invoice_and_a_bill_with_a_gstin_opens_locked() {
    let root = Root::new("gst-save-view");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.gst_new_form().unwrap();
    let saved = trial
        .gst_submit(
            soda(&[
                ("gstin", "27aaapl1234c1zv"),
                ("gstin_seen", ""),
                ("intent", "save"),
            ]),
            7,
        )
        .unwrap()
        .expect("saved");
    assert_eq!(
        trial.message,
        "GST invoice saved ✓  (stock & dues unchanged)"
    );
    assert!(trial.gst_form.is_none());
    assert_eq!(trial.gst_view, saved);
    let view = trial.render("gst").unwrap();
    assert!(
        view.contains(r#"data-title="GST Tax Invoice — INV-2""#),
        "{view}"
    );
    assert!(view.contains(
        r#"<button class="btn" data-action="screen" data-tab="gstsales">Close</button>"#
    ));
    assert!(view.contains(r#"<button class="btn" data-action="share">Share</button>"#));
    assert!(view.contains("Tally-style tax invoice — <b>GST 2.0 rates (Sept 2025)</b>"));
    assert!(view.contains("Maharashtra (27)"), "the Place of Supply");
    assert!(
        view.contains(">IGST</td>"),
        "a Maharashtra buyer of an Uttar Pradesh shop"
    );
    let role = trial.require_owner().unwrap();
    trial.gst_form = Some(trial.posted.edit_gst_bill_fields(role, saved).unwrap());
    let form = trial.render("gstsales").unwrap();
    assert!(form.contains("🔒 Buyer state auto-set from GSTIN: <b>Maharashtra (27)</b>."));
    assert!(input_tag(&form, "gst-state").contains(" disabled"));
    assert!(form.contains(r#"data-title="GST Invoice" data-subtitle="ALM/25-26/2  ·  not linked to stock or dues""#), "{form}");
    assert!(form.contains(r#"data-action="gst_back">← Back to list</button>"#));
    assert!(!form.contains("＋ New GST Invoice</button>"));
    assert!(form.contains("Save &amp; View Invoice</button>"));
    assert!(form.contains(r#"value="add">＋ Add Item</button>"#));
    assert!(form.contains(r#"<div class="num">Rate ₹</div>"#));
    assert!(
        form.contains(r#"<div class="num">Pack</div>"#),
        "the Pack column stays"
    );
}

/// The E-Way Bill box warns as it is typed in (row 77); a form opened with a bad number shows
/// the shorter note (L5541).
#[test]
fn the_eway_number_warns_while_it_is_not_twelve_digits() {
    let root = Root::new("gst-eway");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.gst_new_form().unwrap();
    trial.gst_form.as_mut().unwrap().eway_number = "12345".into();
    let form = trial.render("gstsales").unwrap();
    assert!(
        form.contains(r#"<span style="color:var(--bad)">⚠ E-Way Bill must be 12 digits.</span>"#)
    );
    let state = Mutex::new(trial);
    let body = super::gst_live(
        State::for_test(&state, "gst_live").unwrap(),
        soda(&[
            ("eway_number", "1234"),
            ("eway_seen", "12345"),
            ("_changed", "eway_number"),
        ]),
    )
    .unwrap();
    assert!(body.contains(
        r#"<span style="color:var(--bad)">⚠ E-Way Bill must be 12 digits (currently 4).</span>"#
    ));
    let body = super::gst_live(
        State::for_test(&state, "gst_live").unwrap(),
        soda(&[
            ("eway_number", "1234 5678 9012"),
            ("eway_seen", "1234"),
            ("typed", "e"),
        ]),
    )
    .unwrap();
    assert!(body.contains(
        r#"<div class="help" id="gst-eway-note" style="margin-top:-2px"><input type="hidden" name="eway_seen""#
    ));
}

/// Leaving the form drops it: GST Sales always shows the list (row 80, `VIEWS.gstsales`).
#[test]
fn going_to_gst_sales_drops_the_form() {
    let root = Root::new("gst-leave");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.gst_new_form().unwrap();
    let state = Mutex::new(trial);
    let html =
        crate::commands::screen(State::for_test(&state, "screen").unwrap(), "counter".into())
            .unwrap();
    assert!(!html.contains("Save &amp; View Invoice"));
    assert!(
        state.lock().unwrap().gst_form.is_some(),
        "another screen keeps it"
    );
    let html = crate::commands::screen(
        State::for_test(&state, "screen").unwrap(),
        "gstsales".into(),
    )
    .unwrap();
    assert!(state.lock().unwrap().gst_form.is_none());
    assert!(html.contains(
        "never changes stock, dues, or the dashboard. Day-to-day billing stays in New Bill / Sales."
    ));
}

/// Cancel and Delete ask the HTML's questions (rows 85, 86); Cancel on the question keeps the
/// bill and "Yes, continue" acts.
#[test]
fn cancel_and_delete_ask_first() {
    use alm_core::confirmation::GstBillId;
    let root = Root::new("gst-ask");
    let trial = Trial::open(&root.0, Some(day())).unwrap();
    let state = Mutex::new(trial);
    let html =
        super::gst_cancel_open(State::for_test(&state, "gst_cancel_open").unwrap(), id(1)).unwrap();
    assert!(html.contains(r#"aria-label="Cancel this GST invoice?""#));
    assert!(html.contains("It will be marked CANCELLED but kept in the list (the invoice number stays used, for a clean sequence). Stock and dues are not affected."));
    assert!(html.contains(r#"<button class="btn danger" type="button" data-once data-action="gst_cancel" data-id="1">Yes, continue</button>"#));
    let html = super::gst_ask_close(State::for_test(&state, "gst_ask_close").unwrap()).unwrap();
    assert!(!html.contains("screen-modal"));
    let html =
        super::gst_delete_open(State::for_test(&state, "gst_delete_open").unwrap(), id(1)).unwrap();
    assert!(html.contains(r#"aria-label="Delete this GST invoice permanently?""#));
    assert!(html.contains("This removes it completely from the list and cannot be undone. Use Cancel instead if you just want to void it but keep the record."));
    let html = super::gst_cancel(State::for_test(&state, "gst_cancel").unwrap(), id(1)).unwrap();
    assert!(!html.contains("screen-modal"));
    let trial = state.lock().unwrap();
    assert!(trial.gst_question.is_none());
    let rows = trial.posted.gst_bill_list(Role::Owner).unwrap();
    assert!(
        rows.iter()
            .find(|row| row.id == GstBillId(1))
            .unwrap()
            .cancelled
    );
    for command in ["gst_cancel_open", "gst_delete_open", "gst_ask_close"] {
        assert_eq!(classify(command), Some(Access::Gate(Capability::GstSales)));
    }
}

/// A total with paise saves; the invoice prints the Round Off row and the rounded total in
/// figures and words (row 68); a Maharashtra shop taxes a Maharashtra buyer CGST and SGST and
/// prints its own state (254); the bill's blank address and phone print the linked
/// customer's (72); half of an odd rate prints exactly (84).
#[test]
fn the_invoice_rounds_off_follows_the_shops_state_and_the_linked_customer() {
    let root = Root::new("gst-print-parity");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let form = crate::settings::Profile {
        name: "Synthetic Mumbai Traders".into(),
        gstin: "27AAAPL1234C1ZV".into(),
        fssai: String::new(),
        reorder: "5".into(),
        version: "0".into(),
        ..Default::default()
    };
    trial.settings_profile(&form).unwrap();
    trial.gst_new_form().unwrap();
    trial
        .gst_submit(soda(&[("pick", "batch1-customer"), ("intent", "pick")]), 8)
        .unwrap();
    let picked = trial.gst_form.clone().unwrap();
    assert_eq!(picked.customer_id, "batch1-customer");
    let saved = trial
        .gst_submit(
            soda(&[
                ("customer", picked.customer.as_str()),
                ("cust_addr", ""),
                ("cust_phone", ""),
                ("gstin", "27BBBPL1234C1ZV"),
                ("gstin_seen", ""),
                ("rate_0", "62.75"),
                ("gst_0", "0.25"),
                ("intent", "save"),
            ]),
            9,
        )
        .unwrap()
        .unwrap();
    assert_eq!(trial.gst_view, saved);
    let view = trial.render("gst").unwrap();
    assert!(
        view.contains("State Name : Maharashtra, Code : 27</div>"),
        "{view}"
    );
    assert!(
        view.contains(">CGST</td>"),
        "a buyer in the shop's own state"
    );
    assert!(!view.contains(">IGST</td>"));
    assert!(view.contains(">Round Off</td><td style=\"padding:3px 7px;border-bottom:1px solid #eaedf1;text-align:right\">(+) 0.50</td>"), "{view}");
    assert!(view.contains("&#8377; 126.00</td>"));
    assert!(view.contains("<b>INR One Hundred Twenty Six Only</b>"));
    assert!(
        view.contains("<br>12 Synthetic Lane, Kanpur<br>Ph: 90000 00001"),
        "{view}"
    );
    assert!(view.contains(">0.125%</td>"), "{view}");
    let list = trial.render("gstsales").unwrap();
    assert!(
        list.contains(r#"<td class="num">₹126</td>"#),
        "the list rounds the total"
    );
    // A name typed over the picked customer drops the link: no one else's details print (74).
    let role = trial.require_owner().unwrap();
    trial.gst_form = Some(trial.posted.edit_gst_bill_fields(role, saved).unwrap());
    trial
        .gst_submit(
            soda(&[
                ("customer", "Someone Else"),
                ("cust_addr", ""),
                ("cust_phone", ""),
                ("gstin", "27BBBPL1234C1ZV"),
                ("gstin_seen", "27BBBPL1234C1ZV"),
                ("cust_state", "Maharashtra"),
                ("cust_state_code", "27"),
                ("pos_state", "Maharashtra"),
                ("pos_code", "27"),
                ("intent", "save"),
            ]),
            10,
        )
        .unwrap();
    let view = trial.render("gst").unwrap();
    assert!(!view.contains("12 Synthetic Lane"), "{view}");
}

/// Review 1, item 3: a save whose refresh gets no answer closes the form and shows the list with
/// the saved message and when the invoice appears (as `after_post`), new or edited; the device
/// does not open the version it does not hold yet. Back online, the list has it.
#[test]
fn a_gst_invoice_saved_while_the_connection_drops_shows_the_list_and_appears_later() {
    const LATER: &str = "The invoice appears here when the connection is back.";
    let root = Root::new("gst-offline");
    let trial = Trial::open(&root.0, Some(day())).unwrap();
    let held = |trial: &Trial| -> Vec<(u64, u64)> {
        let ledger = trial.posted.gst_bill_ledger(Role::Owner).unwrap();
        ledger
            .bills
            .iter()
            .map(|bill| (bill.id.0, bill.edit_version))
            .collect()
    };
    let before = held(&trial);
    let state = Mutex::new(trial);
    let offline = |pulls: u32| state.lock().unwrap().authority.fail_next_pulls(pulls);
    let submit = |extra: &[(&str, &str)]| {
        super::gst_submit(State::for_test(&state, "gst_submit").unwrap(), soda(extra)).unwrap()
    };
    let shows_the_list = |html: &str| {
        assert!(html.contains(LATER), "{html}");
        assert!(html.contains("＋ New GST Invoice</button>"), "{html}");
        assert!(
            !html.contains(r#"data-action="gst_submit""#),
            "the form is closed"
        );
        assert!(
            !html.contains("GST Tax Invoice —"),
            "the invoice is not opened"
        );
    };

    state.lock().unwrap().gst_new_form().unwrap();
    offline(1_000);
    shows_the_list(&submit(&[("intent", "save")]));
    assert!(state.lock().unwrap().gst_form.is_none());
    assert_eq!(held(&state.lock().unwrap()), before, "not held yet");
    offline(0);
    state.lock().unwrap().render("gstsales").unwrap();
    let after = held(&state.lock().unwrap());
    let new: Vec<_> = after.iter().filter(|bill| !before.contains(bill)).collect();
    assert_eq!(new.len(), 1, "{after:?}");
    let (bill, version) = *new[0];
    assert_eq!(version, 1);

    super::gst_edit(State::for_test(&state, "gst_edit").unwrap(), id(bill)).unwrap();
    offline(1_000);
    shows_the_list(&submit(&[("intent", "save"), ("qty_0", "3")]));
    assert!(
        held(&state.lock().unwrap()).contains(&(bill, 1)),
        "the old version"
    );
    offline(0);
    state.lock().unwrap().render("gstsales").unwrap();
    assert!(
        held(&state.lock().unwrap()).contains(&(bill, 2)),
        "the edit"
    );
}

/// Step 2a: saving a GST invoice pulls once (in `deliver`), not twice. When that single pull
/// gets no answer, the list shows with the "connection is back" message and the saved invoice
/// appears once a screen is opened.
#[test]
fn a_gst_invoice_saved_with_one_lost_pull_waits_for_the_next_screen_pull() {
    const LATER: &str = "The invoice appears here when the connection is back.";
    let root = Root::new("gst-one-lost");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.gst_new_form().unwrap();
    trial.authority.fail_next_pulls(1);
    let state = Mutex::new(trial);
    let html = super::gst_submit(
        State::for_test(&state, "gst_submit").unwrap(),
        soda(&[("intent", "save")]),
    )
    .unwrap();
    assert!(html.contains(LATER), "{html}");
    assert!(!html.contains("GST Tax Invoice —"), "{html}");
    let list = state.lock().unwrap().render("gstsales").unwrap();
    assert!(
        list.contains("Synthetic GST Buyer") || list.contains("INV-"),
        "{list}"
    );
}

/// A customer's GSTIN from Customers (DEC-042): the pick's second line shows it, picking fills it
/// and sets the state it names (L5371-5393), and a bill saved with no GSTIN prints the linked
/// customer's (L5049-5056).
#[test]
fn a_customers_gstin_is_offered_filled_and_printed_when_the_bill_has_none() {
    let root = Root::new("gst-customer-gstin");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial
        .send(&alm_sync::Intent::SaveCustomer(
            alm_core::confirmation::owner_billing::CustomerContact {
                id: Some("batch1-customer".into()),
                name: "Synthetic Customer".into(),
                mobile: "90000 00001".into(),
                addr1: "12 Synthetic Lane".into(),
                addr2: "Kanpur".into(),
                gstin: Some("27AAAPL1234C1ZV".into()),
                ..Default::default()
            },
        ))
        .unwrap();
    let options = trial.gst_customer_options("synthetic").unwrap();
    assert!(
        options.contains("<span>Synthetic Customer</span><small>27AAAPL1234C1ZV</small>"),
        "{options}"
    );
    trial.gst_new_form().unwrap();
    trial
        .gst_submit(soda(&[("pick", "batch1-customer"), ("intent", "pick")]), 8)
        .unwrap();
    let picked = trial.gst_form.clone().unwrap();
    assert_eq!(
        (picked.gstin.as_str(), picked.cust_state_code.as_str()),
        ("27AAAPL1234C1ZV", "27")
    );
    let saved = trial
        .gst_submit(
            soda(&[
                ("customer", picked.customer.as_str()),
                ("gstin", ""),
                ("gstin_seen", "27AAAPL1234C1ZV"),
                ("intent", "save"),
            ]),
            9,
        )
        .unwrap()
        .expect("saved");
    assert_eq!(trial.gst_view, saved);
    let view = trial.render("gst").unwrap();
    assert!(view.contains("27AAAPL1234C1ZV"), "{view}");
}
