//! The Counter and the Dashboard as the HTML draws them: headers, what each figure opens, the
//! lists behind the cards, and a ledger that opens over the Dashboard and closes back to it.
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex};

use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::confirmation::owner_billing::{
    ReceiptTerms, SaleTerms, post_saved_sale_at, save_receipt_at,
};
use alm_core::confirmation::{
    ConfirmationFixture, PaymentMode, PurchaseDraft, PurchaseLine, PurchaseSupplier, ReceiptMode,
};
use alm_core::projection::book::BookCustomerRef;
use alm_core::{
    BillDate, DraftCustomer, DraftCustomerId, DraftId, DraftLine, Money, ProductId,
    ProvisionalDraft, Role,
};

use crate::billing_tests::day;
use crate::commands::{dash_detail, dash_detail_close, dash_period};
use crate::customers::customer_open;
use crate::ipc::State;
use crate::screen_tests::Root;
use crate::views::{self, DashDetail};
use crate::{AppState, Trial};

const TODAY: &str = "2025-04-30";
/// Midnight UTC of that day; the shop's clock is 5 hours 30 minutes ahead.
const MIDNIGHT: u64 = 1_745_971_200_000;
const IST: i32 = 330;
const MARKET: &str = "batch1-market";

const fn at(hour: u64, minute: u64) -> u64 {
    MIDNIGHT + (hour * 60 + minute) * 60_000
}

fn shop(root: &Root, now: u64) -> Trial {
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.utc_offset_minutes = IST;
    trial.clock = Some(Arc::new(move || now));
    trial
}

/// A bill of `product`, made at `ms`, for the listed customer or for Synthetic Market.
fn sell(
    trial: &mut Trial,
    (id, market): (u64, bool),
    (product, quantity): (u64, u32),
    (date, ms): (&str, u64),
    (paid, mode): (&str, PaymentMode),
) {
    let (customer, name) = if market {
        (MARKET, "Synthetic Market")
    } else {
        ("batch1-customer", "Synthetic Customer")
    };
    let line = DraftLine::new(ProductId::new(product), NonZeroU32::new(quantity).unwrap());
    let draft = ProvisionalDraft::new(DraftId::new(id), vec![line])
        .with_bill_date(date.parse().ok())
        .with_customer(DraftCustomer::Selected {
            id: DraftCustomerId::new(customer.into()),
            name: name.into(),
        });
    post_saved_sale_at(
        &mut trial.authority,
        &trial.directory,
        Role::Owner,
        &draft,
        SaleTerms { date, paid, mode },
        Some(ms),
    )
    .unwrap();
}

fn order(trial: &mut Trial) {
    trial
        .authority
        .save_purchase_order(
            Role::Owner,
            &PurchaseDraft {
                supplier: Some(PurchaseSupplier {
                    id: None,
                    name: "Synthetic Wholesale".into(),
                }),
                date: Some(day()),
                note: String::new(),
                items: vec![PurchaseLine {
                    item: "Synthetic Soda".into(),
                    product_id: Some(ProductId::new(2)),
                    ordered: NonZeroU32::new(5).unwrap(),
                    rate: Money::from_minor_units(3_000),
                }],
            },
        )
        .unwrap();
}

pub(crate) fn cmd<'a>(state: &'a AppState, name: &str) -> State<'a, AppState> {
    State::for_test(state, name).unwrap()
}

/// The dialog a page holds, or nothing.
pub(crate) fn dialog(html: &str) -> &str {
    html.split_once(r#"<template id="screen-modal">"#)
        .map_or("", |(_, rest)| rest.split_once("</template>").unwrap().0)
}

#[test]
fn the_counter_names_the_shop_and_the_day_and_greets_by_the_clock() {
    let root = Root::new("counter-head");
    // 06:29 UTC is 11:59 in the shop.
    let mut trial = shop(&root, at(6, 29));
    let html = trial.render("counter").unwrap();
    let shop_name = trial.shop_header().unwrap().0;
    let header = format!(
        r#"data-title="Counter" data-subtitle="{shop_name} · 30-Apr-2025" data-tab="counter""#
    );
    assert!(html.contains(&header), "{html}");
    assert!(html.contains("<h3>Good morning</h3><p>No bills yet today · 30-Apr-2025</p>"));
    for (now, greeting) in [
        (at(6, 30), "Good afternoon"),
        (at(11, 29), "Good afternoon"),
        (at(11, 30), "Good evening"),
    ] {
        trial.clock = Some(Arc::new(move || now));
        let html = trial.render("counter").unwrap();
        assert!(html.contains(&format!("<h3>{greeting}</h3>")), "{html}");
    }
}

#[test]
fn the_counter_opens_every_screen_the_html_does_for_both_roles() {
    let root = Root::new("counter-doors");
    let mut trial = shop(&root, at(6, 0));
    // Two packets left of an item reordered at five, and an order not received.
    sell(
        &mut trial,
        (1, false),
        (1, 48),
        (TODAY, at(4, 0)),
        ("0", PaymentMode::Credit),
    );
    order(&mut trial);
    for owner in [true, false] {
        trial.set_owner(owner).unwrap();
        let html = trial.render("counter").unwrap();
        let door = |tab: &str| format!(r#"type="button" data-action="screen" data-tab="{tab}">"#);
        let acts = html.split_once(r#"<div class="ctr-acts">"#).unwrap().1;
        let (acts, tiles) = acts.split_once(r#"<div class="ctr-tiles">"#).unwrap();
        assert!(acts.contains(&door("ratelist")), "{acts}");
        assert!(acts.contains(
            r#"<span class="an">Rate List</span><span class="ad">Send today's prices</span>"#
        ));
        let (tiles, flags) = tiles.split_once(r#"<div class="ctr-sec">"#).unwrap();
        let names = ["sales", "stock", "purchases", "customers"].map(|tab| tiles.find(&door(tab)));
        assert!(
            names.iter().all(Option::is_some) && names.is_sorted(),
            "{tiles}"
        );
        assert_eq!(tiles.matches("<button").count(), 4);
        assert!(tiles.contains("Purchase Orders"));
        for (class, tab, text) in [
            ("bad", "reorder", "<b>1</b> item needs reordering"),
            ("warn", "purchases", "<b>1</b> order awaiting goods"),
        ] {
            let flag = format!(r#"<button class="flag {class}" {}"#, door(tab));
            let (_, rest) = flags.split_once(&flag).unwrap_or_else(|| panic!("{flags}"));
            assert!(rest.split_once("</button>").unwrap().0.contains(text));
        }
        // The screens it opens are the role's own.
        for tab in ["ratelist", "stock", "purchases", "reorder"] {
            assert!(
                !trial.render(tab).unwrap().contains("role=\"alert\""),
                "{tab}"
            );
        }
        assert!(!html.contains('₹'), "counts only");
    }
}

#[test]
fn todays_bills_show_their_time_and_older_ones_their_date() {
    let root = Root::new("counter-when");
    let mut trial = shop(&root, at(12, 0));
    let unpaid = ("0", PaymentMode::Credit);
    sell(&mut trial, (1, false), (1, 1), (TODAY, at(3, 35)), unpaid);
    // Dated yesterday and typed in today: its own date.
    sell(
        &mut trial,
        (2, false),
        (1, 1),
        ("2025-04-29", at(4, 0)),
        unpaid,
    );
    let html = trial.render("counter").unwrap();
    assert!(
        html.contains(r#"<div class="rsub">#1 · 09:05 am</div>"#),
        "{html}"
    );
    assert!(html.contains(r#"<div class="rsub">#2 · 29-Apr-2025</div>"#));
    // The Manager's device is sent the time as well.
    trial.set_owner(false).unwrap();
    let html = trial.render("counter").unwrap();
    assert!(
        html.contains(r#"<div class="rsub">#1 · 09:05 am</div>"#),
        "{html}"
    );
}

#[test]
fn a_recent_bill_with_no_name_shows_a_dash_and_a_question_mark() {
    let root = Root::new("counter-name");
    let mut trial = shop(&root, at(12, 0));
    let unpaid = ("0", PaymentMode::Credit);
    sell(&mut trial, (1, false), (1, 1), (TODAY, at(3, 35)), unpaid);
    let mut book = trial
        .authority
        .owner_book(Role::Owner, &ManualCashBook::default())
        .unwrap();
    book.sales[0].customer = BookCustomerRef::Typed(String::new());
    let (fixture, _) = ConfirmationFixture::from_owner_book(&book).unwrap();
    let html = views::counter_screen(&fixture, Role::Owner, day(), (at(12, 0), IST)).unwrap();
    assert!(
        html.contains(
            r#"<span class="rav">?</span><span style="flex:1;min-width:0"><div class="rnm">—</div>"#
        ),
        "{html}"
    );
}

#[test]
fn the_dashboard_names_the_shop_and_the_period() {
    let root = Root::new("dash-head");
    let trial = shop(&root, at(12, 0));
    let shop_name = trial.shop_header().unwrap().0;
    let state = Mutex::new(trial);
    for (period, label) in [
        ("today", "today"),
        ("week", "last 7 days"),
        ("month", "this month"),
    ] {
        let html = dash_period(cmd(&state, "dash_period"), period.into()).unwrap();
        let header = format!(
            r#"data-title="Dashboard" data-subtitle="{shop_name} · {label}" data-tab="dashboard""#
        );
        assert!(html.contains(&header), "{html}");
        assert!(html.contains(r#"<template id="screen-actions">"#));
    }
}

/// Two bills and a payment today, one bill yesterday.
pub(crate) fn busy_shop(root: &Root) -> Trial {
    let mut trial = shop(root, at(12, 0));
    let sales = [
        (
            (1, false),
            (1, 2),
            (TODAY, at(3, 35)),
            ("100", PaymentMode::Credit),
        ),
        (
            (2, true),
            (2, 3),
            (TODAY, at(5, 0)),
            ("187.50", PaymentMode::Online),
        ),
        (
            (3, false),
            (1, 1),
            ("2025-04-29", at(5, 30)),
            ("20", PaymentMode::Cash),
        ),
    ];
    for (who, what, when, paid) in sales {
        sell(&mut trial, who, what, when, paid);
    }
    for (amount, note, ms) in [("50", "by <hand>", at(4, 0)), ("10", "", at(4, 30))] {
        save_receipt_at(
            &mut trial.authority,
            &trial.directory,
            Role::Owner,
            "batch1-customer",
            ReceiptTerms {
                date: TODAY,
                amount,
                mode: ReceiptMode::Cash,
                note,
            },
            ms,
        )
        .unwrap();
    }
    trial.dash_period = alm_core::confirmation::DashboardPeriod::Today;
    trial
}

#[test]
fn the_profit_card_opens_its_items_which_add_up_to_it() {
    let root = Root::new("dash-profit");
    let mut trial = busy_shop(&root);
    let html = trial.render("dashboard").unwrap();
    // 2 × (120.50 − 70) + 3 × (62.50 − 38) = ₹174.50 of ₹428.50.
    assert!(
        html.contains(r#"<button class="stat tapme" type="button" data-action="dash_detail" data-q="profit"><div class="sl">Profit</div><div class="sv"><span class="priv">₹175</span>"#),
        "{html}"
    );
    assert!(html.contains(r#"<div class="ss">40.7% margin · tap for breakdown</div></button>"#));
    let state = Mutex::new(trial);
    let html = dash_detail(cmd(&state, "dash_detail"), "profit".into()).unwrap();
    let list = dialog(&html);
    assert!(
        list.contains(r#"aria-label="Profit Breakdown"><h3>📈 Profit Breakdown"#),
        "{list}"
    );
    assert!(list.contains("Est. Profit = (Selling Price − Cost) × Qty."));
    let rows = [
        r#"<tr><td>Synthetic Lime</td><td class="num">2</td><td class="num">₹241</td><td class="num">₹140</td><td class="num pos">₹101</td></tr>"#,
        r#"<tr><td>Synthetic Soda</td><td class="num">3</td><td class="num">₹188</td><td class="num">₹114</td><td class="num pos">₹74</td></tr>"#,
    ];
    let places = rows.map(|row| list.find(row).unwrap_or_else(|| panic!("{list}")));
    assert!(places.is_sorted());
    assert!(list.contains(r#"<span class="muted">Revenue ₹429</span><span class="muted">Cost ₹254</span><span class="pos">Profit ₹175</span>"#));
    let closed = dash_detail_close(cmd(&state, "dash_detail_close")).unwrap();
    assert_eq!(dialog(&closed), "");

    // A loss is marked, a crate and a name are told apart, an item without a name is a dash.
    let quiet = BillDate::new(2025, 6, 1).unwrap();
    let mut trial = state.into_inner().unwrap();
    trial.clock = None;
    trial.today = Some(quiet);
    trial.dash_detail = DashDetail::parse("profit");
    let html = trial.render("dashboard").unwrap();
    assert!(
        dialog(&html).contains(r#"<tr><td colspan="5"><div class="empty"><div class="big">📭</div>No sales in view</div></td></tr>"#),
        "{html}"
    );
}

#[test]
fn the_collected_card_opens_every_rupee_newest_first() {
    let root = Root::new("dash-collected");
    let mut trial = busy_shop(&root);
    let html = trial.render("dashboard").unwrap();
    // ₹347.50 of ₹428.50; the card has one amount, its own.
    let card = html
        .split_once(r#"<button class="stat tapme" type="button" data-action="dash_detail" data-q="collected">"#)
        .unwrap_or_else(|| panic!("{html}"))
        .1;
    let card = card.split_once("</button>").unwrap().0;
    assert!(card.contains(r#"<span class="priv">₹348</span>"#), "{card}");
    assert!(card.contains(r#"<div class="ss">81% of what you billed · tap for detail</div>"#));
    assert_eq!(card.matches('₹').count(), 1);
    let state = Mutex::new(trial);
    let html = dash_detail(cmd(&state, "dash_detail"), "collected".into()).unwrap();
    let list = dialog(&html);
    assert!(
        list.contains(r#"aria-label="Collected — today"><h3>💵 Collected — today"#),
        "{list}"
    );
    let bill = |id: u64| {
        format!(
            r#"<button class="list-link" type="button" data-action="print_open" data-q="estimate" data-id="{}" data-from="dashboard">Bill #{id}</button>"#,
            DraftId::new(id)
        )
    };
    let rows = [
        format!(
            r#"<tr><td class="muted">30-Apr-2025 10:30 am</td><td>{}</td><td>Synthetic Market</td><td>Online</td><td class="muted">full bill</td><td class="num" style="font-weight:700">₹188</td></tr>"#,
            bill(2)
        ),
        r#"<tr><td class="muted">30-Apr-2025 10:00 am</td><td>Payment received</td><td>Synthetic Customer</td><td>Cash</td><td class="muted">udhaar collection</td><td class="num" style="font-weight:700">₹10</td></tr>"#.to_owned(),
        r#"<tr><td class="muted">30-Apr-2025 09:30 am</td><td>Payment received</td><td>Synthetic Customer</td><td>Cash</td><td class="muted">by &lt;hand&gt;</td><td class="num" style="font-weight:700">₹50</td></tr>"#.to_owned(),
        format!(
            r#"<tr><td class="muted">30-Apr-2025 09:05 am</td><td>{}</td><td>Synthetic Customer</td><td>Credit — part paid</td><td class="muted">of ₹241</td><td class="num" style="font-weight:700">₹100</td></tr>"#,
            bill(1)
        ),
    ];
    let places = rows.map(|row| list.find(&row).unwrap_or_else(|| panic!("{row}\n{list}")));
    assert!(places.is_sorted());
    assert_eq!(
        list.matches("<tr>").count(),
        5,
        "yesterday's bill is not among them"
    );
    assert!(list.contains(r#"<span class="muted">Cash ₹160</span><span class="muted">Online ₹188</span><span class="pos">Total ₹348</span>"#));

    let mut trial = state.into_inner().unwrap();
    trial.clock = None;
    trial.today = Some(BillDate::new(2025, 6, 1).unwrap());
    let html = trial.render("dashboard").unwrap();
    assert!(
        dialog(&html).contains(r#"<tr><td colspan="6"><div class="empty"><div class="big">📭</div>Nothing collected in this view</div></td></tr>"#),
        "{html}"
    );
}

#[test]
fn a_manager_opens_no_dashboard_list_and_no_ledger_over_it() {
    let root = Root::new("dash-manager");
    let mut trial = busy_shop(&root);
    trial.set_owner(false).unwrap();
    // Not even one left open from before the role changed is drawn.
    trial.dash_detail = Some(DashDetail::Profit);
    let html = trial.render("dashboard").unwrap();
    assert!(html.contains("role=\"alert\"") && dialog(&html).is_empty());
    assert!(!html.contains("margin ·") && !html.contains('₹'), "{html}");
    let state = Mutex::new(trial);
    for list in ["profit", "collected"] {
        let refused = State::for_test(&state, "dash_detail")
            .map_err(|error| error.to_string())
            .and_then(|state| dash_detail(state, list.into()));
        assert!(refused.is_err(), "{list}");
    }
    let refused = State::for_test(&state, "customer_open")
        .map_err(|error| error.to_string())
        .and_then(|state| customer_open(state, MARKET.into(), Some("dashboard".into())));
    assert!(refused.is_err());
}

#[test]
fn a_ledger_opened_on_the_dashboard_closes_back_to_it() {
    let root = Root::new("dash-ledger");
    let mut trial = busy_shop(&root);
    let id = "batch1-customer";
    let html = trial.render("dashboard").unwrap();
    // Top debtors and Top customers both open it over the Dashboard.
    let link = format!(
        r#"<button class="list-link" type="button" data-action="customer_open" data-id="{id}" data-from="dashboard">Synthetic Customer</button>"#
    );
    assert_eq!(html.matches(&link).count(), 2, "{html}");
    let state = Mutex::new(trial);
    let open = |from: Option<&str>| {
        customer_open(
            cmd(&state, "customer_open"),
            id.into(),
            from.map(Into::into),
        )
        .unwrap()
    };
    let html = open(Some("dashboard"));
    assert!(html.contains(r#"data-tab="dashboard""#) && html.contains(r#"<div id="dash">"#));
    let ledger = dialog(&html);
    assert!(
        ledger.contains(r#"aria-label="Synthetic Customer"><h3>👤 Synthetic Customer"#),
        "{ledger}"
    );
    assert!(ledger.contains(r#"data-action="dash_detail_close""#));
    assert!(ledger.contains("90000 00001 · 12 Synthetic Lane, Kanpur"));
    for action in ["bill_new", "receipt_open"] {
        assert!(ledger.contains(&format!(
            r#"data-action="{action}" data-from="dashboard" data-id="{id}""#
        )));
    }
    assert!(ledger.contains(r#"data-from="dashboard">Bill #1 (1 items)</button>"#));
    assert!(!ledger.contains("customers\"") && !ledger.contains("customer_close"));
    let closed = dash_detail_close(cmd(&state, "dash_detail_close")).unwrap();
    assert!(closed.contains(r#"data-tab="dashboard""#) && dialog(&closed).is_empty());
    assert_eq!(state.lock().unwrap().customers.open, None);

    // A bill opened from it closes to the Dashboard, a payment is taken over it.
    open(Some("dashboard"));
    let bill = DraftId::new(1).to_string();
    crate::outputs::export::print_open(
        cmd(&state, "print_open"),
        bill,
        "estimate".into(),
        Some("dashboard".into()),
    )
    .unwrap();
    let back = crate::outputs::export::invoice_close(cmd(&state, "invoice_close")).unwrap();
    assert!(back.contains(r#"data-tab="dashboard""#) && dialog(&back).is_empty());
    open(Some("dashboard"));
    let payment = crate::receipts::receipt_open(
        cmd(&state, "receipt_open"),
        Some("dashboard".into()),
        Some(id.into()),
    )
    .unwrap();
    assert!(payment.contains(r#"data-tab="dashboard""#));
    assert!(dialog(&payment).contains("Receive Payment"));
    crate::receipts::receipt_close(cmd(&state, "receipt_close")).unwrap();

    // From the lists behind the cards, the HTML goes to Customers first.
    let list = dash_detail(cmd(&state, "dash_detail"), "receivables".into()).unwrap();
    assert!(dialog(&list).contains(&link.replace(" data-from=\"dashboard\"", "")));
    let html = open(None);
    assert!(html.contains(r#"data-tab="customers""#));
    assert!(dialog(&html).contains(r#"data-action="customer_close""#));
}

#[test]
fn the_udhaar_card_explains_its_bands_and_only_amounts_are_masked() {
    let root = Root::new("dash-bands");
    let mut trial = busy_shop(&root);
    let html = trial.render("dashboard").unwrap();
    let card = html.split_once("How old is the udhaar</div>").unwrap().1;
    let help = r#"<div class="help" style="margin-top:12px">Tap a band to see exactly who owes it, from which bill and when. Payments clear the oldest bill first, so anything sitting in 60+ days has genuinely been outstanding that long.</div></div>"#;
    assert!(card.contains(help), "{card}");
    // The chart's axis is a scale, not a figure of the shop's: the HTML draws it in the open.
    let chart = html.split_once(r#"<svg class="chart""#).unwrap().1;
    let chart = chart.split_once("</svg>").unwrap().0;
    assert_eq!(chart.matches(r#"<text x="4""#).count(), 5, "{chart}");
    assert!(!chart.contains("priv"), "{chart}");

    // An age band emptied since it was opened, and nobody owing.
    trial.dash_detail = DashDetail::parse("old");
    let html = trial.render("dashboard").unwrap();
    assert!(
        dialog(&html).contains(r#"<tr><td colspan="7"><div class="empty"><div class="big">📭</div>Nothing in this band</div></td></tr>"#),
        "{html}"
    );
    let empty_root = Root::new("dash-nobody");
    let mut trial = shop(&empty_root, at(12, 0));
    trial.dash_detail = DashDetail::parse("receivables");
    let html = trial.render("dashboard").unwrap();
    assert!(
        dialog(&html).contains(r#"<tr><td colspan="5"><div class="empty"><div class="big">📭</div>No pending udhaar 🎉</div></td></tr>"#),
        "{html}"
    );
    assert!(html.contains("Nothing outstanding 🎉") && !html.contains(help));
}
