//! One press on Save Bill (DEC-044): New Bill's payment part (ALM_Business_Manager.html
//! L3524-3533, L3829-3938), the press that keeps the bill and posts it with its payment
//! (L3964-3984, L4022-4038), a lost answer, a refusal, and the number above the form.
use std::num::NonZeroU32;
use std::sync::Mutex;

use alm_core::confirmation::PaymentMode;
use alm_core::{DraftId, Money, ProductId, Role};
use alm_sync::{Intent, RequestId, SalesAuthority};
use serde_json::{Value, json};

use crate::Trial;
use crate::billing_tests::day;
use crate::ipc::State;
use crate::screen_tests::Root;

const CUSTOMER: &str = "batch1-customer";
const LOST: &str = "it may or may not have been saved";

/// `#bill-header` as the page sends it, for the listed customer.
fn form(paid: &str, mode: &str) -> Value {
    json!({
        "customer": CUSTOMER, "customer_q": "Synthetic Customer", "date": "2025-04-30",
        "paid": paid, "mode": mode
    })
}

fn walk_in(mode: &str) -> Value {
    let mut form = form("0", mode);
    form["customer"] = json!("walk-in");
    form["customer_q"] = json!("Local - Neighbor");
    form
}

fn press(state: &Mutex<Trial>, form: &Value, intent: &str) -> Result<String, String> {
    let mut form = form.clone();
    form["intent"] = json!(intent);
    crate::bill_entry::commands::bill_header(
        State::for_test(state, "bill_header").unwrap(),
        serde_json::from_value(form).unwrap(),
    )
}

fn save(state: &Mutex<Trial>, form: &Value) -> Result<String, String> {
    press(state, form, "save")
}

fn typed(state: &Mutex<Trial>, form: &Value) -> Result<String, String> {
    crate::bill_entry::commands::bill_header_live(
        State::for_test(state, "bill_header_live").unwrap(),
        serde_json::from_value(form.clone()).unwrap(),
    )
}

/// The first line's quantity as it is typed.
fn quantity(state: &Mutex<Trial>, qty: &str) -> String {
    crate::bill_entry::commands::bill_live(
        State::for_test(state, "bill_live").unwrap(),
        serde_json::from_value(json!({ "line": "1", "qty": qty, "_changed": "qty" })).unwrap(),
    )
    .unwrap()
}

fn draw(state: &Mutex<Trial>) -> String {
    state.lock().unwrap().draw("bill").unwrap()
}

fn add(state: &Mutex<Trial>, packets: u32) {
    let mut trial = state.lock().unwrap();
    trial.render("bill").unwrap();
    let packets = NonZeroU32::new(packets).unwrap();
    trial.bill_add(ProductId::new(1), packets).unwrap();
    trial.draw("bill").unwrap();
}

/// New Bill with one packet at ₹120.50.
fn opened(root: &Root, owner: bool) -> Mutex<Trial> {
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.set_owner(owner).unwrap();
    let state = Mutex::new(trial);
    add(&state, 1);
    state
}

/// New Bill with one saved crate at ₹400.
fn crated(root: &Root, owner: bool) -> Mutex<Trial> {
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial
        .send(&Intent::SaveCrate(alm_sync::CrateTerms {
            id: None,
            name: "Party".into(),
            price: Money::from_minor_units(40_000),
            components: vec![(1, 2.into(), false)],
        }))
        .unwrap();
    trial.set_owner(owner).unwrap();
    trial.render("bill").unwrap();
    let template = trial.bill_crates()[0].0;
    trial.bill_crate_add(template, NonZeroU32::MIN).unwrap();
    trial.draw("bill").unwrap();
    Mutex::new(trial)
}

fn posted_count(state: &Mutex<Trial>) -> usize {
    state.lock().unwrap().authority.posted_count()
}

/// What the server holds for a bill: its total, what was paid and how.
fn held(state: &Mutex<Trial>, id: DraftId) -> (i64, Option<i64>, PaymentMode) {
    let trial = state.lock().unwrap();
    let (review, receipt) = trial
        .authority
        .fixture()
        .current_sale(Role::Owner, id)
        .unwrap();
    (
        receipt.total.minor_units(),
        receipt.received.map(Money::minor_units),
        review.mode(),
    )
}

fn has_all(page: &str, parts: &[&str]) {
    for part in parts {
        assert!(page.contains(part), "{part}: {page}");
    }
}

fn has_none(page: &str, parts: &[&str]) {
    for part in parts {
        assert!(!page.contains(part), "{part}: {page}");
    }
}

/// The saved bill's own page, reached by the press.
fn is_open(page: &str, words: &str) {
    has_all(page, &[r#"data-tab="estimate""#, words, "Next Bill"]);
}

#[test]
fn new_bill_takes_the_payment_as_the_html_form_does_for_both_roles() {
    for owner in [true, false] {
        let root = Root::new(&format!("press-form-{owner}"));
        let state = opened(&root, owner);
        save(&state, &form("20", "Cash")).unwrap();
        add(&state, 1);
        let page = press(&state, &form("0", "Cash"), "select").unwrap();
        has_all(
            &page,
            &[
                r#"name="mode"><option value="Cash" selected>Cash</option><option value="Online">Online</option><option value="Credit">Credit</option></select>"#,
                r#"name="paid" inputmode="decimal" value="0""#,
                r#"data-set="paid=120.50">Paid Full</button>"#,
                r#"data-set="paid=221.00">Full + Old</button>"#,
                r#"data-set="paid=0">On Credit</button>"#,
                r#"<span class="muted">Items total (1 pkt)</span><b>₹120.50</b>"#,
                r#"<span class="muted">Bill Amount</span><b>₹121</b>"#,
                r#"<span class="muted">Old Balance</span><b class="neg">₹101</b>"#,
                r#"<span class="muted">Paid</span><b class="pos">₹0</b>"#,
                r#"<b>New Balance</b><b class="neg" style="font-size:18px">₹221</b>"#,
                "Save Bill</button>",
            ],
        );
        has_none(
            &page,
            &[
                "as Draft",
                "bill_post",
                "Set below",
                "Set during",
                "Post bill",
            ],
        );
        if !owner {
            has_none(&page, &["Profit", "Buy ₹", "Cost", "Margin", "FIFO"]);
        }

        let live = typed(&state, &form("50", "Online")).unwrap();
        assert!(live.starts_with(r#"<div id="bill-body""#), "{live}");
        has_all(
            &live,
            &[
                r#"<span class="muted">Paid</span><b class="pos">₹50</b>"#,
                r#"style="font-size:18px">₹171</b>"#,
                r#"name="paid" inputmode="decimal" value="50""#,
            ],
        );
        // As `+draft.paid || 0`, but it is refused where the HTML would save 0.
        let live = typed(&state, &form("abc", "Online")).unwrap();
        has_all(&live, &[r#"style="font-size:18px">₹221</b>"#, "abc"]);
        assert_eq!(
            save(&state, &form("abc", "Online")),
            Err("FIELD\tpay-paid\tEnter the amount paid in rupees.".into())
        );
        assert_eq!(posted_count(&state), 1);
    }
}

#[test]
fn one_press_posts_the_bill_with_its_payment_and_opens_it() {
    for owner in [true, false] {
        let root = Root::new(&format!("press-posts-{owner}"));
        let state = opened(&root, owner);
        let page = save(&state, &form("50", "Online")).unwrap();
        is_open(&page, "Bill #1 posted ✓");
        let id = state.lock().unwrap().local_draft(1);
        assert_eq!(
            held(&state, id),
            (12_050, Some(5_000), PaymentMode::Online),
            "owner: {owner}"
        );
        // `DRAFT = null`: the next bill starts unpaid, in cash (L3980).
        let page = draw(&state);
        has_all(
            &page,
            &[
                "Draft #2",
                r#"<option value="Cash" selected>"#,
                r#"name="paid" inputmode="decimal" value="0""#,
            ],
        );
        assert_eq!(posted_count(&state), 1);
    }
}

#[test]
fn one_press_posts_a_bill_of_one_crate_too() {
    for owner in [true, false] {
        let root = Root::new(&format!("press-crate-{owner}"));
        let state = crated(&root, owner);
        let page = press(&state, &form("0", "Cash"), "select").unwrap();
        has_all(
            &page,
            &[
                r#"data-set="paid=400.00">Paid Full</button>"#,
                r#"<span class="muted">Bill Amount</span><b>₹400</b>"#,
                r#"style="font-size:18px">₹400</b>"#,
            ],
        );
        let page = save(&state, &form("250", "Online")).unwrap();
        is_open(&page, "Crate bill #1 posted");
        let id = state.lock().unwrap().local_draft(1);
        assert_eq!(
            held(&state, id),
            (40_000, Some(25_000), PaymentMode::Online)
        );
    }
}

/// The amount above the button is the amount that posts: a typed rate, a Piece line, a crate and
/// a loading charge together.
#[test]
fn the_bill_amount_on_the_form_is_the_one_that_posts() {
    let root = Root::new("press-amount");
    let state = crated(&root, false);
    add(&state, 3);
    let line = |unit: &str, rate: &str, changed: &str| {
        crate::bill_entry::commands::bill_live(
            State::for_test(&state, "bill_live").unwrap(),
            serde_json::from_value(
                json!({ "line": "1", "qty": "3", "unit": unit, "rate": rate, "_changed": changed }),
            )
            .unwrap(),
        )
        .unwrap()
    };
    line("Piece", "7.25", "unit rate");
    let mut terms = form("0", "Cash");
    terms["loading"] = json!("1.50");
    let page = press(&state, &terms, "select").unwrap();
    let end = page.find("\">Paid Full</button>").expect("Paid Full");
    let start = page[..end].rfind("paid=").unwrap() + "paid=".len();
    let shown = Money::parse_rupees(&page[start..end]).unwrap();
    assert!(shown.minor_units() > 40_000 + 3 * 725, "{shown:?}");
    save(&state, &terms).unwrap();
    let id = state.lock().unwrap().local_draft(1);
    assert_eq!(held(&state, id).0, shown.minor_units());
}

/// DEC-040: a walk-in pays the whole bill in cash or online; its total is never taken for what a
/// listed customer paid.
#[test]
fn a_walk_in_pays_the_whole_bill_as_it_changes_and_never_on_credit() {
    let root = Root::new("press-walk-in");
    let state = opened(&root, false);
    typed(&state, &form("30", "Credit")).unwrap();
    let page = press(&state, &walk_in("Credit"), "select").unwrap();
    has_all(
        &page,
        &[
            r#"name="mode"><option value="Cash" selected>Cash</option><option value="Online">Online</option></select>"#,
            r#"name="paid" inputmode="decimal" value="120.50""#,
            "Local - Neighbor is a walk-in bill",
        ],
    );
    has_none(
        &page,
        &[
            "Credit</option>",
            "Full + Old",
            "On Credit",
            "Old Balance",
            "New Balance",
        ],
    );
    let live = quantity(&state, "2");
    has_all(&live, &[r#"value="241.00""#, "readonly"]);

    // The box still shows the walk-in's total when the customer is changed.
    let mut listed = form("241.00", "Cash");
    let page = press(&state, &listed, "select").unwrap();
    has_all(&page, &[r#"name="paid" inputmode="decimal" value="30""#]);
    listed["paid"] = json!("30");

    let refused = save(&state, &walk_in("Credit")).unwrap_err();
    assert_eq!(
        refused,
        format!(
            "FIELD\tpay-mode\t{}",
            alm_core::confirmation::WALK_IN_CASH_OR_ONLINE
        )
    );
    assert_eq!(posted_count(&state), 0);
    let page = save(&state, &walk_in("Online")).unwrap();
    is_open(&page, "Bill #1 posted ✓");
    let id = state.lock().unwrap().local_draft(1);
    assert_eq!(
        held(&state, id),
        (24_100, Some(24_100), PaymentMode::Online)
    );
}

#[test]
fn a_press_after_a_lost_answer_makes_no_second_bill_also_when_the_app_was_opened_again() {
    for crate_bill in [false, true] {
        for reopened in [false, true] {
            let root = Root::new(&format!("press-lost-{crate_bill}-{reopened}"));
            let mut state = if crate_bill {
                crated(&root, true)
            } else {
                opened(&root, true)
            };
            state.lock().unwrap().authority.lose_next_response();
            let page = save(&state, &form("50", "Online")).unwrap();
            has_all(
                &page,
                &[
                    LOST,
                    r#"data-tab="bill""#,
                    "not known",
                    r#"<option value="Online" selected>"#,
                    r#"name="paid" inputmode="decimal" value="50""#,
                ],
            );
            has_none(&page, &["Not posted yet"]);
            let id = state.lock().unwrap().local_draft(1);
            let mut again = form("50", "Online");
            if reopened {
                drop(state.into_inner().unwrap());
                let mut trial = Trial::open(&root.0, Some(day())).unwrap();
                trial.bill_open(id).unwrap();
                state = Mutex::new(trial);
                has_all(
                    &draw(&state),
                    &[
                        r#"<option value="Online" selected>"#,
                        r#"name="paid" inputmode="decimal" value="50.00""#,
                    ],
                );
                again = form("50.00", "Online");
            }
            let page = save(&state, &again).unwrap();
            is_open(
                &page,
                if crate_bill {
                    "Crate bill #1 posted"
                } else {
                    "Bill #1 posted ✓"
                },
            );
            assert_eq!(posted_count(&state), 1, "{crate_bill} {reopened}");
        }
    }
}

/// What the bill was changed to after the lost answer cannot post a second bill either: the bill
/// that posted opens, and the page says that the change is not in it.
#[test]
fn a_bill_changed_after_a_lost_answer_opens_as_it_was_posted() {
    for crate_bill in [false, true] {
        let root = Root::new(&format!("press-lost-changed-{crate_bill}"));
        let state = if crate_bill {
            crated(&root, false)
        } else {
            opened(&root, false)
        };
        state.lock().unwrap().authority.lose_next_response();
        save(&state, &form("50", "Cash")).unwrap();
        let id = state.lock().unwrap().local_draft(1);
        let before = held(&state, id);
        let page = save(&state, &form("70", "Cash")).unwrap();
        is_open(&page, "Bill #1 was already posted");
        assert_eq!(posted_count(&state), 1);
        assert_eq!(held(&state, id), before);
    }
}

#[test]
fn a_refused_bill_stays_a_draft_with_its_payment_and_the_page_says_why() {
    let root = Root::new("press-refused");
    let state = opened(&root, false);
    let mut terms = form("50", "Online");
    terms["customer"] = json!("batch1-market");
    terms["customer_q"] = json!("Synthetic Market");
    press(&state, &terms, "select").unwrap();
    // Deleted on another device; this one has not pulled it.
    state
        .lock()
        .unwrap()
        .authority
        .submit(
            Role::Owner,
            &RequestId::new("other-delete").unwrap(),
            &Intent::DeleteCustomer {
                id: "batch1-market".into(),
            },
        )
        .unwrap();
    let page = save(&state, &terms).unwrap();
    has_all(
        &page,
        &[
            r#"data-kind="warn""#,
            "draft #1",
            "Not posted yet",
            r#"<option value="Online" selected>"#,
            r#"name="paid" inputmode="decimal" value="50""#,
        ],
    );
    assert_eq!(posted_count(&state), 0);
    // To a customer on file it posts.
    let page = save(&state, &form("50", "Online")).unwrap();
    is_open(&page, "Bill #1 posted ✓");
    assert_eq!(posted_count(&state), 1);
}

/// A draft from before New Bill had a payment opens as unpaid, in cash, and posts with one press.
#[test]
fn an_older_draft_opens_and_posts_with_one_press() {
    let root = Root::new("press-older");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = trial.local_draft(1);
    let line = alm_core::DraftLine::new(ProductId::new(1), NonZeroU32::MIN);
    trial
        .drafts
        .save_draft(
            alm_core::ProvisionalDraft::new(id, vec![line])
                .with_bill_date(Some(day()))
                .with_customer(alm_core::DraftCustomer::Selected {
                    id: alm_core::DraftCustomerId::new(CUSTOMER.to_owned()),
                    name: "Synthetic Customer".into(),
                }),
        )
        .unwrap();
    let state = Mutex::new(trial);
    let page = draw(&state);
    assert!(page.contains("Open #1"), "{page}");
    state.lock().unwrap().bill_open(id).unwrap();
    let page = draw(&state);
    has_all(
        &page,
        &[
            r#"<option value="Cash" selected>"#,
            r#"name="paid" inputmode="decimal" value="0""#,
        ],
    );
    let page = save(&state, &form("120.50", "Cash")).unwrap();
    is_open(&page, "Bill #1 posted ✓");
    assert_eq!(held(&state, id), (12_050, Some(12_050), PaymentMode::Cash));
}

/// Owner review starts from the payment typed on New Bill.
#[test]
fn owner_review_takes_the_payment_kept_with_the_draft() {
    let root = Root::new("press-review");
    let state = opened(&root, true);
    state.lock().unwrap().authority.lose_next_response();
    save(&state, &form("50", "Online")).unwrap();
    let page = state.lock().unwrap().draw("review").unwrap();
    has_all(
        &page,
        &[
            r#"<option value="Online" selected>"#,
            r#"name="paid" inputmode="decimal" value="50.00""#,
        ],
    );
}

/// `setHead("New Bill", "Estimate #" + DRAFT.no)` (L3949): the number the next bill gets, while
/// this device is up to date.
#[test]
fn new_bill_names_the_next_number_and_the_saved_bill_keeps_the_servers() {
    for owner in [true, false] {
        let root = Root::new(&format!("press-number-{owner}"));
        let state = opened(&root, owner);
        let number = |n: u64| format!(r#"data-title="New Bill" data-subtitle="Estimate #{n}""#);
        assert!(draw(&state).contains(&number(1)), "{}", draw(&state));
        save(&state, &form("0", "Cash")).unwrap();
        add(&state, 1);
        assert!(draw(&state).contains(&number(2)), "{}", draw(&state));

        // Another device takes number 2 while this page says 2.
        {
            let mut trial = state.lock().unwrap();
            let (draft, _) = trial.current.clone().unwrap();
            let line = draft.lines().to_vec();
            let elsewhere = DraftId::scoped("other:device", 1).unwrap();
            let sale = alm_sync::SaleIntent {
                date: day(),
                paid: Money::from_minor_units(0),
                draft: alm_core::ProvisionalDraft::new(elsewhere, line)
                    .with_bill_date(Some(day()))
                    .with_customer(alm_core::DraftCustomer::Selected {
                        id: alm_core::DraftCustomerId::new(CUSTOMER.to_owned()),
                        name: "Synthetic Customer".into(),
                    }),
                prices: vec![Money::from_minor_units(12_050)],
                mode: PaymentMode::Cash,
            };
            let request = RequestId::new("other-bill").unwrap();
            trial
                .authority
                .submit(Role::Owner, &request, &Intent::PostSale(sale))
                .unwrap();
        }
        let page = save(&state, &form("0", "Cash")).unwrap();
        is_open(&page, "Bill #3 posted ✓");

        state.lock().unwrap().mark_offline();
        let page = draw(&state);
        has_none(&page, &["Estimate #"]);
        assert!(page.contains(r#"data-title="New Bill""#), "{page}");
    }
}

/// The number above a form being typed in follows the background check, which does not draw it.
#[test]
fn the_background_check_brings_the_number_of_new_bill_only() {
    let root = Root::new("press-number-sync");
    let state = opened(&root, true);
    let reply = |tab: &str| {
        let state = State::for_test(&state, "sync_pull").unwrap();
        serde_json::to_value(crate::commands::sync_pull(state, tab.into()).unwrap()).unwrap()
    };
    assert_eq!(reply("bill")["subtitle"], json!("Estimate #1"));
    assert_eq!(reply("sales")["subtitle"], Value::Null);
}
