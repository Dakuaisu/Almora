//! The searches that filter as they are typed (ALM_Business_Manager.html L6003-6027 Sales,
//! L7122-7156 Customers, L7215 Products, L7527 Stock, L11029 Godown), and what Sales shows over
//! its list: the cards, the lists behind them, Export and each row's buttons (L5975-6161).
use std::sync::Mutex;

use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use alm_core::Money;

use crate::billing::{sales_filter, sales_filter_live};
use crate::commands::{sales_detail, sales_detail_close};
use crate::counter_dashboard_tests::{busy_shop, cmd, dialog};
use crate::customers::{customers_filter, customers_filter_live};
use crate::godown::godown_filter_live;
use crate::ipc::State;
use crate::outputs::export::Export;
use crate::products::{products_filter, products_filter_live};
use crate::screen_tests::Root;
use crate::stock::{stock_filter, stock_filter_live};
use crate::views::SalesFilter;

fn terms<T: DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).unwrap()
}

/// A shop whose screens were drawn once: a search is over what the device then holds.
fn shop(root: &Root) -> crate::Trial {
    let mut trial = busy_shop(root);
    trial.render("sales").unwrap();
    trial
}

/// The parts of `text` between `open` and `close`.
fn between<'a>(text: &'a str, open: &str, close: &str) -> Vec<&'a str> {
    text.split(open)
        .skip(1)
        .map(|rest| &rest[..rest.find(close).unwrap()])
        .collect()
}

fn paise(text: &str) -> i64 {
    let rupees = text.trim_start_matches('₹').replace(',', "");
    Money::parse_rupees(&rupees).unwrap().minor_units()
}

/// The page draws the box outside what an answer draws, and the box alone starts it: no button.
#[test]
fn each_lists_search_is_typed_live_and_has_no_button_of_its_own() {
    let root = Root::new("lists-boxes");
    let mut trial = shop(&root);
    for (tab, extra) in [
        ("sales", vec!["Today", "This Month", "All"]),
        ("customers", vec!["Only Due", "All"]),
        ("products", vec!["All"]),
        ("stock", vec!["⚠️ Low/Out only"]),
        ("godown", vec![]),
    ] {
        let html = trial.render(tab).unwrap();
        let open = format!(
            r#"data-action="{tab}_filter" data-payload="terms" data-live="{tab}_filter_live" data-target="{tab}-list" data-flush><button type="submit" disabled hidden aria-hidden="true" tabindex="-1"></button>"#
        );
        let forms = between(&html, &open, "</form>");
        assert_eq!(forms.len(), 1, "{tab}: {html}");
        assert!(
            forms[0].contains(&format!(r#"<input id="{tab}-search" class="inp" name="q""#)),
            "{tab}: {}",
            forms[0]
        );
        let buttons: Vec<_> = between(forms[0], "<button", "</button>")
            .into_iter()
            .map(|button| button.rsplit('>').next().unwrap())
            .collect();
        assert!(buttons.starts_with(&extra), "{tab}: {buttons:?}");
        assert!(
            !["Search", "Filter"].iter().any(|own| buttons.contains(own)),
            "{tab}: {buttons:?}"
        );
        // One list, after the form, named by its filters: only another search starts at its top.
        let after = &html[html.find(&open).unwrap() + open.len() + forms[0].len()..];
        assert_eq!(html.matches(&format!(r#"id="{tab}-list""#)).count(), 1);
        assert_eq!(after.matches(&format!(r#"id="{tab}-list""#)).count(), 1);
        assert_eq!(after.matches(" data-list=").count(), 1, "{tab}");
    }
}

#[test]
fn a_search_as_it_is_typed_answers_with_its_list_alone() {
    let root = Root::new("lists-typed");
    let mut trial = shop(&root);
    for (item, cases) in [("Lime crates", "4"), ("Soda crates", "2")] {
        let row = json!({"item": item, "cases": cases, "note": ""});
        crate::godown::save(&mut trial, &terms(row)).unwrap();
    }
    let state = Mutex::new(trial);
    let key = |html: &str| between(html, r#" data-list=""#, "\"")[0].to_owned();
    let answers = |q: &str| {
        [
            sales_filter_live(
                cmd(&state, "sales_filter_live"),
                terms(json!({"q": q, "from": "", "to": ""})),
            ),
            customers_filter_live(cmd(&state, "customers_filter_live"), terms(json!({"q": q}))),
            products_filter_live(cmd(&state, "products_filter_live"), terms(json!({"q": q}))),
            stock_filter_live(cmd(&state, "stock_filter_live"), terms(json!({"q": q}))),
            godown_filter_live(cmd(&state, "godown_filter_live"), terms(json!({"q": q}))),
        ]
        .map(Result::unwrap)
    };
    let names = ["sales", "customers", "products", "stock", "godown"];
    for (name, html) in names.iter().zip(answers("LIME")) {
        assert!(
            html.contains(&format!(r#"id="{name}-list""#)),
            "{name}: {html}"
        );
        for drawn_once in ["data-tab=", "data-live=", "-search\"", "screen-modal"] {
            assert!(!html.contains(drawn_once), "{name}, {drawn_once}: {html}");
        }
        assert!(!html.contains("Synthetic Soda"), "{name}: {html}");
        if *name != "customers" && *name != "sales" {
            assert!(html.contains("Lime"), "{name}: {html}");
        }
        assert!(key(&html).ends_with("LIME"), "{name}: {}", key(&html));
    }
    // Two bills have it; the cards follow the list.
    let [sales, ..] = answers("lime");
    assert!(sales.starts_with(r#"<div class="kpis" id="sales-kpis""#));
    assert!(sales.contains(r#"<div class="label">Bills</div><div class="val">2</div>"#));
    assert_eq!(between(&sales, "<b>#", "</b>"), ["3", "1"], "newest first");

    // Kept for the next time the screen is drawn, with nothing cut from what was typed.
    answers("a & \"b\" ");
    let mut trial = state.lock().unwrap();
    for name in names {
        let html = trial.render(name).unwrap();
        assert!(
            html.contains(r#"value="a &amp; &quot;b&quot; ""#),
            "{name}: {html}"
        );
    }
}

/// L7155: name or mobile contains the text as typed, spaces too.
#[test]
fn spaces_in_a_search_are_looked_for_as_the_html_does() {
    let root = Root::new("lists-spaces");
    let state = Mutex::new(shop(&root));
    let found = |q: &str| {
        let html =
            customers_filter_live(cmd(&state, "customers_filter_live"), terms(json!({"q": q})))
                .unwrap();
        html.matches("Ledger</button>").count()
    };
    let all = found("");
    assert!(all >= 2);
    assert_eq!(found(" "), all, "every synthetic name has a space");
    assert_eq!(found("  "), 0);
    assert_eq!(found(" market"), 1);
    assert_eq!(found("market "), 0);
    assert_eq!(
        found("90000 0"),
        found("90000"),
        "a mobile as it is written"
    );
}

/// L7136-7140: "Only Due" keeps the text in the box; "All" starts anew.
#[test]
fn only_due_keeps_what_the_box_holds() {
    let root = Root::new("lists-due");
    let state = Mutex::new(shop(&root));
    let press = |mode: &str| {
        customers_filter(
            cmd(&state, "customers_filter"),
            terms(json!({"q": "synthetic", "mode": mode})),
        )
        .unwrap()
    };
    let due = press("due");
    assert!(due.contains(r#"placeholder="Search customers…" aria-label="Search customers by name or mobile" value="synthetic""#), "{due}");
    assert_eq!(due.matches("Ledger</button>").count(), 1, "one owes");
    let all = press("all");
    assert!(all.contains(r#"aria-label="Search customers by name or mobile" value="""#));
    assert!(all.matches("Ledger</button>").count() > 1);
}

#[test]
fn a_brand_and_low_only_stay_as_the_search_is_typed() {
    let root = Root::new("lists-kept");
    let mut trial = shop(&root);
    crate::dec039_tests::six_pack(&mut trial);
    let state = Mutex::new(trial);
    products_filter(
        cmd(&state, "products_filter"),
        terms(json!({"q": "", "brand": "Synthetic Co"})),
    )
    .unwrap();
    let products = |q: &str| {
        products_filter_live(cmd(&state, "products_filter_live"), terms(json!({"q": q}))).unwrap()
    };
    assert!(products("synthetic").contains("Synthetic Six Pack"));
    assert!(!products("synthetic").contains("Synthetic Lime"));
    assert!(products("lime").contains("No products"), "of that brand");
    stock_filter(
        cmd(&state, "stock_filter"),
        terms(json!({"q": "", "low": "toggle"})),
    )
    .unwrap();
    let stock =
        stock_filter_live(cmd(&state, "stock_filter_live"), terms(json!({"q": "s"}))).unwrap();
    assert!(state.lock().unwrap().stock.low_only);
    assert!(
        !stock.contains(r#"<span class="tag ok">OK</span>"#),
        "{stock}"
    );
}

/// L6014-6027: a date changed in the From or To box filters at once; a date that cannot be read
/// changes nothing.
#[test]
fn a_changed_date_draws_the_list_and_the_cards_at_once() {
    let root = Root::new("lists-dates");
    let state = Mutex::new(shop(&root));
    let changed = |q: &str, from: &str, to: &str| {
        sales_filter_live(
            cmd(&state, "sales_filter_live"),
            terms(json!({"q": q, "from": from, "to": to})),
        )
    };
    let bills = |html: &str| between(html, "<b>#", "</b>").join(" ");
    assert_eq!(bills(&changed("", "", "").unwrap()), "3 2 1");
    assert_eq!(bills(&changed("", "2025-04-30", "").unwrap()), "2 1");
    assert_eq!(bills(&changed("", "", "2025-04-29").unwrap()), "3");
    assert_eq!(bills(&changed("lime", "2025-04-30", "").unwrap()), "1");
    assert!(changed("", "30/04/2025", "").is_err());
    let html = state.lock().unwrap().render("sales").unwrap();
    assert!(html.contains(r#"name="from" value="2025-04-30""#), "{html}");
    assert_eq!(bills(&html), "1");
}

/// A Manager's answers hold no cost, profit or value of stock, and Products stays shut.
#[test]
fn a_managers_typed_searches_show_no_cost() {
    let root = Root::new("lists-manager");
    let mut trial = shop(&root);
    trial.set_owner(false).unwrap();
    let state = Mutex::new(trial);
    let sales = sales_filter_live(
        cmd(&state, "sales_filter_live"),
        terms(json!({"q": "", "from": "", "to": ""})),
    )
    .unwrap();
    assert!(
        sales.contains(r#"<div class="label">Collected</div>"#),
        "{sales}"
    );
    let stock =
        stock_filter_live(cmd(&state, "stock_filter_live"), terms(json!({"q": ""}))).unwrap();
    for html in [&sales, &stock] {
        for owners in [
            "Profit",
            "profit",
            "Cost",
            "Value</div><div class=\"val\">₹0",
            "FIFO",
            "Lots",
        ] {
            assert!(!html.contains(owners), "{owners}: {html}");
        }
    }
    let refused = State::for_test(&state, "products_filter_live")
        .and_then(|state| products_filter_live(state, terms(json!({"q": ""}))));
    assert!(refused.is_err());
}

/// L6097-6110: an icon on every card; Collected and Est. Profit open what is behind them.
#[test]
fn the_sales_cards_carry_their_icons_and_two_of_them_open() {
    let root = Root::new("sales-cards");
    let mut trial = shop(&root);
    let html = trial.render("sales").unwrap();
    let cards = between(&html, r#"<div class="ic">"#, "</div><div class=\"val\">");
    assert_eq!(
        cards,
        [
            r#"🧾</div><div class="label">Bills"#,
            r#"💰</div><div class="label">Sales Value"#,
            r#"📦</div><div class="label">Packets Sold"#,
            r#"💵</div><div class="label">Collected"#,
            r#"📈</div><div class="label">Est. Profit"#,
        ]
    );
    for card in [
        r#"<button class="kpi a privcard tap" type="button" title="Tap: every bill &amp; payment behind this number" data-action="sales_detail" data-q="collected">"#,
        r#"<button class="kpi w privcard tap" type="button" title="Click to see how profit is calculated" data-action="sales_detail" data-q="profit">"#,
        r#"<div class="sub">tap for breakdown ▸</div>"#,
        r#"<div class="sub">(₹308 bills · ₹60 received) ▸</div>"#,
    ] {
        assert!(html.contains(card), "{card}: {html}");
    }
    trial.set_owner(false).unwrap();
    let html = trial.render("sales").unwrap();
    assert!(
        html.contains(
            r#"<div class="kpi a privcard"><div class="ic">💵</div><div class="label">Collected</div><div class="val">₹368</div><div class="sub">(₹308 bills · ₹60 received)</div></div>"#
        ),
        "{html}"
    );
    assert!(!html.contains(r#"data-action="sales_detail""#), "{html}");
    assert!(
        !html.contains("Est. Profit") && !html.contains("📈"),
        "{html}"
    );
}

/// L3042, L3151: the lists behind the cards add up to them, with the search and the dates.
#[test]
fn the_lists_behind_the_sales_cards_add_up_to_them_with_the_search_and_the_dates() {
    let root = Root::new("sales-lists");
    let state = Mutex::new(shop(&root));
    let card = |html: &str, label: &str| {
        let label = format!(r#"<div class="label">{label}</div><div class="val">"#);
        paise(between(html, &label, "</div>")[0])
    };
    let open = |list: &str| sales_detail(cmd(&state, "sales_detail"), list.into()).unwrap();
    for (q, from, to, range, bills) in [
        ("", "", "", "all time", 3),
        ("lime", "", "", "all time", 2),
        ("", "2025-04-30", "", "30-Apr-2025 → today", 2),
        ("", "", "2025-04-29", "… → 29-Apr-2025", 1),
        (
            "market",
            "2025-04-30",
            "2025-04-30",
            "30-Apr-2025 → 30-Apr-2025",
            1,
        ),
        ("nobody", "", "", "all time", 0),
    ] {
        let case = format!("{q} {from} {to}");
        let screen = sales_filter(
            cmd(&state, "sales_filter"),
            terms(json!({"q": q, "from": from, "to": to})),
        )
        .unwrap();
        assert_eq!(dialog(&screen), "", "{case}");
        let html = open("collected");
        assert!(html.contains(r#"data-tab="sales""#), "over Sales: {case}");
        let list = dialog(&html);
        assert!(
            list.contains(&format!(r#"<h3>💵 Collected — {range}"#)),
            "{case}: {list}"
        );
        assert_eq!(
            list.matches(r#"data-from="sales">Bill #"#).count(),
            bills,
            "{case}"
        );
        let total = paise(between(list, r#"<span class="pos">Total "#, "</span>")[0]);
        assert_eq!(total, card(&screen, "Collected"), "{case}");
        assert!(list.contains(r#"data-action="sales_detail_close""#));
        let html = open("profit");
        let list = dialog(&html);
        assert!(list.contains("📈 Profit Breakdown"), "{case}: {list}");
        let foot = between(list, "\">Profit ", "</span>");
        assert_eq!(paise(foot[0]), card(&screen, "Est. Profit"), "{case}");
        assert!(
            list.contains(&format!(
                "Revenue {}<",
                between(
                    &screen,
                    r#"<div class="label">Sales Value</div><div class="val">"#,
                    "</div>"
                )[0]
            )),
            "{case}: {list}"
        );
        let closed = sales_detail_close(cmd(&state, "sales_detail_close")).unwrap();
        assert_eq!(dialog(&closed), "", "{case}");
    }
    assert!(sales_detail(cmd(&state, "sales_detail"), "udhaar".into()).is_err());

    // Closing a bill opened from the list comes back to Sales.
    open("collected");
    let bill = alm_core::DraftId::new(1).to_string();
    crate::outputs::export::print_open(
        cmd(&state, "print_open"),
        bill,
        "estimate".into(),
        Some("sales".into()),
    )
    .unwrap();
    let back = crate::outputs::export::invoice_close(cmd(&state, "invoice_close")).unwrap();
    assert!(back.contains(r#"data-tab="sales""#));
}

#[test]
fn a_manager_opens_neither_list_of_sales() {
    let root = Root::new("sales-manager");
    let mut trial = shop(&root);
    trial.set_owner(false).unwrap();
    // Not even one left open from before the role changed is drawn.
    for list in ["profit", "collected"] {
        trial.dash_detail = crate::views::DashDetail::parse(list);
        let html = trial.render("sales").unwrap();
        assert_eq!(dialog(&html), "", "{list}");
    }
    let state = Mutex::new(trial);
    for list in ["profit", "collected"] {
        let refused = sales_detail(cmd(&state, "sales_detail"), list.into());
        assert_eq!(refused.unwrap_err(), crate::refusals::OWNER_ONLY, "{list}");
    }
}

/// L5981-5984: "⬇ Export" gives the file Reports gives, every bill, for the Owner only.
#[test]
fn sales_exports_the_file_of_reports_for_the_owner_only() {
    let root = Root::new("sales-export");
    let mut trial = shop(&root);
    let export = r#"<button type="button" class="btn" data-action="share_file" data-command="export_file" data-q="csv" data-saved="Sales CSV downloaded ✓">⬇ Export</button>"#;
    let html = trial.render("sales").unwrap();
    let actions = between(&html, r#"<template id="screen-actions">"#, "</template>");
    assert!(actions[0].ends_with(export), "{html}");
    let every = trial.export(Export::SalesCsv).unwrap();
    let filter = json!({"q": "lime", "from": "", "to": ""});
    trial.sales_filter = terms::<SalesFilter>(filter).checked().unwrap();
    assert_eq!(
        trial.export(Export::SalesCsv).unwrap(),
        every,
        "whatever is in view"
    );
    trial.set_owner(false).unwrap();
    let html = trial.render("sales").unwrap();
    assert!(
        !html.contains("Export") && !html.contains("export_file"),
        "{html}"
    );
    assert!(trial.export(Export::SalesCsv).is_err());
}

/// L6138-6161: whose balance a row shows, and the row's buttons in the HTML's order.
#[test]
fn a_sales_row_says_whose_balance_it_shows_and_has_the_htmls_buttons() {
    let root = Root::new("sales-row");
    let mut trial = shop(&root);
    trial.set_owner(false).unwrap();
    crate::walk_in_tests::walk_in_bill(&mut trial, 1);
    let total = trial.walk_in_total().unwrap().to_rupee_text();
    trial.bill_post(&total).unwrap();
    trial.set_owner(true).unwrap();
    let html = trial.render("sales").unwrap();
    let row = |invoice: u64| {
        let start = html.find(&format!("<b>#{invoice}</b>")).unwrap();
        &html[start..start + html[start..].find("</tr>").unwrap()]
    };
    let buttons = |row: &str| -> Vec<String> {
        between(row, r#"<button class="btn sm"#, "</button>")
            .into_iter()
            .map(|button| button.rsplit('>').next().unwrap().to_owned())
            .collect()
    };
    assert!(
        row(1).contains(r#"title="Customer's current balance (all bills &amp; payments)""#),
        "{}",
        row(1)
    );
    assert_eq!(buttons(row(1)), ["View", "✎ Edit", "WA", "🚫 Cancel"]);
    let guest = html
        .split("<tr ")
        .find(|row| row.contains("Local - Neighbor"))
        .unwrap();
    assert!(
        guest.contains(r#"title="This bill's balance (guest / not in customer list)""#),
        "{guest}"
    );
    assert_eq!(buttons(guest), ["View", "WA", "🚫 Cancel"]);
}
