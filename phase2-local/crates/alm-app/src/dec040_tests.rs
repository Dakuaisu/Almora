//! DEC-040 on the screens: the bill's Payment Mode (Cash, Online, Credit) with Paid Now, Paid
//! Full, Full + Old, On Credit and the Old Balance, Paid and New Balance that follow the typed
//! amount (HTML L3524-3533, L3853-3939), for the Owner's review, the Manager's Post and a crate
//! bill's Post; online money on the Cash Book, Dashboard, Sales, Counter and exports; payments
//! above the bill; walk-ins paid in full in cash or online; kept across a restart.
use std::collections::HashMap;
use std::num::NonZeroU32;

use alm_core::confirmation::{PaymentMode, WALK_IN_CASH_OR_ONLINE, WALK_IN_PAID_IN_FULL};
use alm_core::{DraftId, ProductId, Role};

use crate::Trial;
use crate::bill_entry::{Header, HeaderIntent};
use crate::billing::Terms;
use crate::billing_tests::day;
use crate::screen_tests::{Root, entry};
use crate::walk_in_tests::walk_in_bill;

const DATE: &str = "2025-04-30";
const CUSTOMER: &str = "batch1-customer";
const MODES: &str = r#"<option value="Cash" selected>Cash</option><option value="Online">Online</option><option value="Credit">Credit</option>"#;

fn bill(trial: &mut Trial, packets: u32) -> DraftId {
    trial.current = None;
    trial.render("bill").unwrap();
    trial
        .bill_add(ProductId::new(1), NonZeroU32::new(packets).unwrap())
        .unwrap();
    trial
        .bill_header(Header::new(CUSTOMER, DATE, None, HeaderIntent::Save))
        .unwrap();
    trial.current.as_ref().unwrap().0.id()
}

fn terms(paid: &str, mode: &str) -> Terms {
    Terms {
        date: DATE.into(),
        paid: paid.into(),
        mode: mode.into(),
    }
}

fn confirm(trial: &mut Trial, paid: &str, mode: &str) -> u64 {
    trial.sale_prepare(&terms(paid, mode)).unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    let invoice = trial.sale_confirm(serial).unwrap();
    trial.refresh().unwrap();
    invoice
}

/// The Cash Book's "System total" line for the bill day.
fn system_total(trial: &mut Trial) -> String {
    trial.cash_entry(entry("", DATE, "0", "check")).unwrap();
    let html = trial.render("expenses").unwrap();
    trial.cash_form = None;
    let start = html.find("System total for").expect("the day-close card");
    html[start..].split(" — ").next().unwrap().to_owned()
}

fn balance(trial: &Trial) -> i64 {
    trial.posted.customer_due(CUSTOMER).minor_units()
}

fn tag(mode: &str, class: &str) -> String {
    format!(r#"<span class="tag {class}">{mode}</span>"#)
}

fn map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

#[test]
fn the_owner_review_takes_the_payment_mode_and_full_plus_old_and_it_survives_a_restart() {
    let root = Root::new("dec040-owner");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    bill(&mut trial, 1);
    confirm(&mut trial, "20", "");
    assert_eq!(balance(&trial), 10_050, "the old balance");

    bill(&mut trial, 2);
    let review = trial.render("review").unwrap();
    for part in [
        MODES,
        r#"name="paid" inputmode="decimal" value="0""#,
        r#"data-set="paid=241.00">Paid Full</button>"#,
        r#"data-set="paid=341.50">Full + Old</button>"#,
        r#"data-set="paid=0">On Credit</button>"#,
        r#"data-live="pay_live" data-target="pay-totals""#,
        r#"<span class="muted">Bill Amount</span><b>₹241</b>"#,
        r#"<span class="muted">Old Balance</span><b class="neg">₹101</b>"#,
        r#"<span class="muted">Paid</span><b class="pos">₹0</b>"#,
        r#"<b>New Balance</b><b class="neg" style="font-size:18px">₹342</b>"#,
    ] {
        assert!(review.contains(part), "{part}: {review}");
    }
    // Typing the amount updates Paid and New Balance only; a non-amount counts as 0.
    let live = trial.pay_live("341.50").unwrap();
    assert!(live.starts_with(r#"<div id="pay-totals""#), "{live}");
    assert!(live.contains(r#"<b class="pos">₹342</b>"#), "{live}");
    assert!(
        live.contains(r#"<b>New Balance</b><b class="pos" style="font-size:18px">₹0</b>"#),
        "{live}"
    );
    assert!(
        trial
            .pay_live("abc")
            .unwrap()
            .contains(r#"<b class="pos">₹0</b>"#)
    );

    // The review keeps the mode and amount it was given; confirming posts them.
    trial.sale_prepare(&terms("341.50", "Online")).unwrap();
    let review = trial.render("review").unwrap();
    assert!(review.contains(r#"<option value="Online" selected>Online</option>"#));
    assert!(review.contains(r#"name="paid" inputmode="decimal" value="341.50""#));
    assert!(review.contains("Paid (Online) <b>₹341.50</b>"), "{review}");
    assert_eq!(
        trial.sale_prepare(&terms("1", "UPI")),
        Err(crate::refusals::PAYMENT_MODE.into())
    );
    assert!(trial.posting.pending(Role::Owner).is_none());
    confirm(&mut trial, "341.50", "Online");
    assert_eq!(balance(&trial), 0, "Full + Old cleared the old balance");

    let check = |trial: &mut Trial| {
        assert_eq!(
            system_total(trial),
            "System total for 30-Apr-2025: Cash ₹20 · Online ₹342"
        );
        let sales = trial.render("sales").unwrap();
        assert!(sales.contains(&tag("Online", "cash")), "{sales}");
        assert!(sales.contains(&tag("Cash", "cash")), "{sales}");
        let counter = trial.render("counter").unwrap();
        let online = counter
            .find(&tag("Online", "cash"))
            .expect("bill #2 online");
        assert!(
            online < counter.find(&tag("Cash", "cash")).unwrap(),
            "{counter}"
        );
        let dashboard = trial.render("dashboard").unwrap();
        assert!(
            dashboard.contains(r#"<span>Cash</span><b class="priv">₹20</b></div><div class="mini"><span>Online</span><b class="priv">₹342</b>"#),
            "{dashboard}"
        );
        let (_, csv) = trial.export(crate::outputs::Export::SalesCsv).unwrap();
        assert!(
            csv.contains("\n2025-04-30,2,Synthetic Customer,Online,"),
            "{csv}"
        );
        assert!(
            csv.contains("\n2025-04-30,1,Synthetic Customer,Cash,"),
            "{csv}"
        );
        let name = trial.backup_create().unwrap();
        let backup = std::fs::read_to_string(trial.backup_dir().join(name)).unwrap();
        assert!(backup.contains(r#""mode":"Online""#) && backup.contains(r#""mode":"Cash""#));
    };
    check(&mut trial);
    drop(trial);
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.refresh().unwrap();
    check(&mut trial);
}

#[test]
fn a_manager_posts_online_with_balances_and_no_costs() {
    let root = Root::new("dec040-manager");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    bill(&mut trial, 1);
    confirm(&mut trial, "20", "");
    trial.set_owner(false).unwrap();
    bill(&mut trial, 1);
    let html = trial.render("bill").unwrap();
    for part in [
        "Set below, when the bill is posted",
        MODES,
        r#"data-action="bill_post" data-payload="terms" data-live="pay_live" data-target="pay-totals""#,
        r#"data-set="paid=120.50">Paid Full</button>"#,
        r#"data-set="paid=221.00">Full + Old</button>"#,
        r#"data-set="paid=0">On Credit</button>"#,
        r#"<span class="muted">Old Balance</span><b class="neg">₹101</b>"#,
        r#"<b>New Balance</b><b class="neg" style="font-size:18px">₹221</b>"#,
    ] {
        assert!(html.contains(part), "{part}: {html}");
    }
    assert!(
        trial
            .pay_live("221")
            .unwrap()
            .contains("₹0</b></div></div>")
    );
    trial.bill_post_in("221", PaymentMode::Online).unwrap();
    trial.refresh().unwrap();
    assert_eq!(balance(&trial), 0);
    assert_eq!(
        system_total(&mut trial),
        "System total for 30-Apr-2025: Cash ₹20 · Online ₹221"
    );
    assert!(
        trial
            .render("sales")
            .unwrap()
            .contains(&tag("Online", "cash"))
    );
    // DEC-034: the Manager's rows hold the mode and no cost.
    let stored = trial.projected().unwrap().snapshot;
    assert!(stored.owner.is_none());
    let book = stored.manager.unwrap().book;
    assert!(
        book.sales
            .iter()
            .all(|s| s.cost.is_none() && s.allocations.is_empty())
    );
    assert_eq!(book.sales[1].mode, PaymentMode::Online);
    for screen in crate::screen_tests::MANAGER_SCREENS {
        let html = trial.render(screen).unwrap();
        assert!(
            !html.contains("Est. Profit") && !html.contains("Buy ₹"),
            "{screen}"
        );
    }
}

#[test]
fn walk_ins_pay_in_full_in_cash_or_online_and_never_on_credit() {
    let root = Root::new("dec040-walk-in");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    walk_in_bill(&mut trial, 1);
    let review = trial.render("review").unwrap();
    assert!(review.contains(
        r#"<option value="Cash" selected>Cash</option><option value="Online">Online</option></select>"#
    ));
    assert!(review.contains(r#"data-set="paid=120.50">Paid Full</button>"#));
    for absent in [
        "Credit</option>",
        "Full + Old",
        "On Credit",
        "Old Balance",
        "New Balance",
    ] {
        assert!(!review.contains(absent), "{absent}: {review}");
    }
    assert!(review.contains("Local - Neighbor is a walk-in bill: paid in full, in cash or online"));
    assert!(!review.contains("walk-in cash bill"));
    assert_eq!(
        trial.sale_prepare(&terms("120.50", "Credit")),
        Err(WALK_IN_CASH_OR_ONLINE.to_owned())
    );
    for paid in ["1", "120.51"] {
        assert_eq!(
            trial.sale_prepare(&terms(paid, "Online")),
            Err(WALK_IN_PAID_IN_FULL.to_owned())
        );
    }
    confirm(&mut trial, "120.50", "Online");
    assert_eq!(
        system_total(&mut trial),
        "System total for 30-Apr-2025: Cash ₹0 · Online ₹121"
    );
    let sales = trial.render("sales").unwrap();
    assert!(sales.contains(&tag("Online", "cash")), "{sales}");

    trial.set_owner(false).unwrap();
    walk_in_bill(&mut trial, 1);
    let html = trial.render("bill").unwrap();
    assert!(
        !html.contains("Credit</option>") && !html.contains("Full + Old"),
        "{html}"
    );
    let refused = [
        trial.bill_post_in("120.50", PaymentMode::Credit),
        trial.bill_post_in("100", PaymentMode::Online),
        trial.bill_post_in("130", PaymentMode::Online),
    ];
    assert_eq!(
        refused,
        [
            Err(WALK_IN_CASH_OR_ONLINE.to_owned()),
            Err(WALK_IN_PAID_IN_FULL.to_owned()),
            Err(WALK_IN_PAID_IN_FULL.to_owned()),
        ]
    );
    trial.bill_post_in("120.50", PaymentMode::Cash).unwrap();
    trial.refresh().unwrap();
    assert_eq!(
        system_total(&mut trial),
        "System total for 30-Apr-2025: Cash ₹121 · Online ₹121"
    );
}

#[test]
fn an_advance_shows_on_sales_customers_the_estimate_and_edit_and_moves_on_cancel() {
    let root = Root::new("dec040-advance");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    bill(&mut trial, 1);
    confirm(&mut trial, "300", "Online");
    assert_eq!(balance(&trial), -17_950);
    let sales = trial.render("sales").unwrap();
    assert!(
        // A listed customer's balance is whole rupees (L6112-6115): `Math.round(-179.5)` is -179.
        sales.contains(r#"<td class="num">₹121</td><td class="num pos" title="Customer's current balance (all bills &amp; payments)">₹179 adv</td>"#),
        "{sales}"
    );
    let customers = trial.render("customers").unwrap();
    // Whole rupees on Customers (`custBalanceMap` L1125): `Math.round(-179.5)` is -179.
    assert!(customers.contains("₹179 adv"), "{customers}");
    let id = trial.local_draft(1);
    let estimate = trial.estimate_html(id).unwrap();
    assert!(
        estimate.contains("Paid") && estimate.contains("300"),
        "{estimate}"
    );
    assert!(
        estimate.contains("-179.5"),
        "a negative balance due: {estimate}"
    );
    let (_, png) = trial.bill_image_png(id).unwrap();
    assert!(png.starts_with(b"\x89PNG"), "the bill image of an advance");
    trial.sale_edit = Some(id);
    let form = trial.render("sales").unwrap();
    assert!(
        form.contains(r#"name="paid" inputmode="decimal" value="300.00""#)
            && form.contains(r#"<option value="Online" selected>Online</option>"#),
        "{form}"
    );
    // An edit below what was paid grows the advance.
    trial
        .sale_edit_save(map(&[
            ("id", &id.to_string()),
            ("qty_0", "1"),
            ("rate_0", "100"),
        ]))
        .unwrap();
    trial.refresh().unwrap();
    assert_eq!(balance(&trial), -20_000);
    assert_eq!(
        system_total(&mut trial),
        "System total for 30-Apr-2025: Cash ₹0 · Online ₹300"
    );
    trial
        .send(&alm_sync::Intent::CancelSale {
            draft: id,
            reason: None,
        })
        .unwrap();
    trial.refresh().unwrap();
    assert_eq!(balance(&trial), 0);
    assert_eq!(
        system_total(&mut trial),
        "System total for 30-Apr-2025: Cash ₹0 · Online ₹0"
    );
    trial
        .send(&alm_sync::Intent::RestoreSale { draft: id })
        .unwrap();
    trial.refresh().unwrap();
    assert_eq!(balance(&trial), -20_000);
    assert_eq!(
        system_total(&mut trial),
        "System total for 30-Apr-2025: Cash ₹0 · Online ₹300"
    );
}

#[test]
fn a_credit_bill_is_tagged_credit_and_its_payment_counts_as_cash() {
    let root = Root::new("dec040-credit");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    bill(&mut trial, 1);
    confirm(&mut trial, "50", "Credit");
    assert_eq!(
        system_total(&mut trial),
        "System total for 30-Apr-2025: Cash ₹50 · Online ₹0"
    );
    assert!(
        trial
            .render("sales")
            .unwrap()
            .contains(&tag("Credit", "credit"))
    );
    assert!(
        trial
            .render("counter")
            .unwrap()
            .contains(&tag("Credit", "credit"))
    );
    let (_, csv) = trial.export(crate::outputs::Export::SalesCsv).unwrap();
    assert!(
        csv.contains("\n2025-04-30,1,Synthetic Customer,Credit,"),
        "{csv}"
    );
}

#[test]
fn a_crate_bill_posts_from_new_bill_in_its_payment_mode() {
    let root = Root::new("dec040-crate");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.crate_form = Some(crate::views::CrateForm {
        rows: vec![(String::new(), "1".into(), "Case".into())],
        ..Default::default()
    });
    trial
        .crate_submit(map(&[
            ("name", "Pay Crate"),
            ("price", "200"),
            ("product_0", "1"),
            ("qty_0", "1"),
            ("unit_0", "Case"),
            ("intent", "save"),
        ]))
        .unwrap();
    let template = trial.projected().unwrap().snapshot.crates[0].id;
    trial.current = None;
    trial.render("bill").unwrap();
    trial
        .bill_header(Header::new(CUSTOMER, DATE, None, HeaderIntent::Select))
        .unwrap();
    trial.bill_crate_add(template, NonZeroU32::MIN).unwrap();
    trial
        .bill_header(Header::new(CUSTOMER, DATE, None, HeaderIntent::Save))
        .unwrap();
    let html = trial.render("bill").unwrap();
    for part in [
        "Set below, when the bill is posted",
        r#"data-action="bill_crate_post" data-payload="terms" data-live="pay_live""#,
        MODES,
        r#"data-set="paid=200.00">Paid Full</button>"#,
    ] {
        assert!(html.contains(part), "{part}: {html}");
    }
    trial
        .bill_crate_post_in("250", PaymentMode::Online)
        .unwrap();
    trial.refresh().unwrap();
    assert_eq!(balance(&trial), -5_000, "paid above the crate: an advance");
    assert_eq!(
        system_total(&mut trial),
        "System total for 30-Apr-2025: Cash ₹0 · Online ₹250"
    );
    assert!(
        trial
            .render("sales")
            .unwrap()
            .contains(&tag("Online", "cash"))
    );
}
