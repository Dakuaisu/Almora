//! Rendered-HTML checks for the batch 1 book screens against core values.
use alm_core::confirmation::demo_fixture::{directory, fixture};
use alm_core::confirmation::owner_billing::{CustomerFilter, ReceiptTerms, save_receipt};
use alm_core::confirmation::{ConfirmationFixture, OpeningBalance, ReceiptMode};
use alm_core::{DraftCustomerId, Money, Role};

use crate::billing_tests::{day, posted, projected};
use crate::views::{self, CustomersState, money_r};

#[path = "stock_count_tests.rs"]
mod stock_count_tests;
#[path = "stock_count_view_tests.rs"]
mod stock_count_view_tests;

/// The screens a Manager opens in this build (DEC-034), each without costs or profit.
pub(crate) const MANAGER_SCREENS: &[&str] = &[
    "sales",
    "crates",
    "customers",
    "expenses",
    "stock",
    "reorder",
    "godown",
    "ratelist",
    "purchases",
    "counter",
];

pub(crate) fn books() -> ConfirmationFixture {
    let mut fixture = fixture().expect("synthetic fixture");
    posted(&mut fixture);
    save_receipt(
        &mut fixture,
        &directory(),
        Role::Owner,
        "batch1-customer",
        ReceiptTerms {
            date: "2025-05-01",
            amount: "30.50",
            mode: ReceiptMode::Online,
            note: "",
        },
    )
    .expect("receipt");
    fixture
        .save_customer_opening(
            Role::Owner,
            &DraftCustomerId::new("batch1-market".into()),
            OpeningBalance {
                amount: Some(Money::from_minor_units(25_050)),
                date: None,
            },
        )
        .expect("opening");
    fixture
}

#[test]
fn customers_render_core_balances_totals_and_ledger() {
    let fixture = books();
    let core = directory()
        .customer_book(&fixture, Role::Owner, &CustomerFilter::All)
        .expect("book");
    // Whole rupees per customer (`custBalanceMap` L1125): ₹250.50 due is ₹251.
    assert_eq!(core.receivable.minor_units(), 7_000 + 25_100);
    let state = CustomersState {
        open: Some("batch1-customer".into()),
        ..CustomersState::default()
    };
    let html = views::customers_screen(
        &projected(&fixture),
        &fixture,
        &directory(),
        Role::Owner,
        &state,
    )
    .expect("customers");
    assert!(html.contains(&format!(
        r#"<div class="label">Total Receivable</div><div class="val">{}</div><div class="sub">2 customers</div>"#,
        money_r(core.receivable)
    )));
    assert!(html.contains("₹321"));
    assert!(html.contains(r#"<td class="num neg">₹70</td>"#));
    assert!(html.contains(r#"<td class="num neg">₹251</td>"#));
    assert!(html.contains(
        "\" data-from=\"customers\">Bill #1 (1 items)</button></td><td class=\"num\">₹121</td><td class=\"num pos\">₹20</td>"
    ));
    assert!(html.contains("<td>Payment (Online)</td><td class=\"num\"></td><td class=\"num pos\">₹31</td><td class=\"num neg\">₹70</td>"));
    let due = CustomersState {
        due_only: true,
        ..CustomersState::default()
    };
    let html = views::customers_screen(
        &projected(&fixture),
        &fixture,
        &directory(),
        Role::Owner,
        &due,
    )
    .expect("due");
    assert_eq!(html.matches("data-action=\"customer_open\"").count(), 4);
}

#[test]
/// DEC-034: a Manager sees balances, mobiles and addresses, without the ledger or the opening
/// balance.
fn manager_sees_customer_balances_without_the_ledger() {
    let fixture = books();
    let state = CustomersState {
        open: Some("batch1-customer".into()),
        ..CustomersState::default()
    };
    let html = views::customers_screen(
        &projected(&fixture),
        &fixture,
        &directory(),
        Role::Manager,
        &state,
    )
    .expect("customers");
    assert!(!html.contains("role=\"alert\""), "{html}");
    assert!(
        html.contains("Synthetic Customer") && html.contains('₹'),
        "{html}"
    );
    assert!(
        !html.contains("customer_open") && !html.contains("customer_opening"),
        "{html}"
    );
}

#[test]
fn opening_balance_input_uses_the_core_parser_and_owner_gate() {
    let root = scratch_retry::create(&std::env::temp_dir(), "alm-opening-").unwrap();
    let mut trial = crate::Trial::open(&root, Some(day())).unwrap();
    let terms = |amount: &str| crate::customers::Opening {
        customer: "batch1-market".into(),
        amount: amount.into(),
        date: "2025-04-01".into(),
    };
    crate::customers::save_opening(&mut trial, terms("-5")).unwrap();
    assert_eq!(
        trial.authority.customer_due("batch1-market").minor_units(),
        -500
    );
    for bad in ["--5", "- 5", "5-", "-5.001", "1e3"] {
        assert!(crate::customers::save_opening(&mut trial, terms(bad)).is_err());
    }
    assert_eq!(
        trial.authority.customer_due("batch1-market").minor_units(),
        -500
    );
    trial.set_owner(false).unwrap();
    assert!(crate::customers::save_opening(&mut trial, terms("5")).is_err());
    trial.set_owner(true).unwrap();
    crate::customers::save_opening(&mut trial, terms("250.50")).unwrap();
    let due = trial.authority.customer_due("batch1-market");
    drop(trial);
    std::fs::remove_dir_all(root).unwrap();
    assert_eq!(due.minor_units(), 25_050);
}

pub(crate) struct Root(pub std::path::PathBuf);

mod scratch_retry {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../alm-store/tests/common/scratch_retry.rs"
    ));
}

impl Root {
    pub(crate) fn new(label: &str) -> Self {
        let path = scratch_retry::create(&std::env::temp_dir(), &format!("alm-{label}-")).unwrap();
        Self(path)
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn entry(id: &str, date: &str, cash: &str, intent: &str) -> crate::cashbook::Entry {
    crate::cashbook::Entry {
        id: id.into(),
        date: date.into(),
        cash: cash.into(),
        paytm: String::new(),
        phonepe: "".into(),
        debt: "".into(),
        salary: "150".into(),
        goods: "".into(),
        misc: "0.50".into(),
        intent: intent.into(),
        goods_note: String::new(),
        misc_note: String::new(),
    }
}

#[test]
fn cash_book_renders_core_system_figures_differences_and_month_totals() {
    let root = Root::new("cashbook");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    *trial.authority = books();
    trial
        .cash_entry(entry("", "2025-04-30", "18", "check"))
        .unwrap();
    let html = trial.render("expenses").unwrap();
    assert!(
        html.contains("System total for 30-Apr-2025: Cash ₹20 · Online ₹0 — from 1 bills/receipts")
    );
    assert!(html.contains(r#"Cash difference: <b class="neg">−₹2</b>"#));
    trial
        .cash_entry(entry("", "2025-04-30", "18", "system"))
        .unwrap();
    let html = trial.render("expenses").unwrap();
    assert!(html.contains(r#"name="cash" inputmode="decimal" value="20.00""#));
    assert!(html.contains(r#"Cash difference: <b class="pos">₹0</b>"#));
    trial
        .cash_entry(entry("", "2025-04-30", "20.00", "save"))
        .unwrap();
    let month = trial
        .authority
        .cashbook()
        .month(Role::Owner, day())
        .unwrap();
    assert_eq!(
        (
            month.income.minor_units(),
            month.expenses.minor_units(),
            month.net.minor_units()
        ),
        (2_000, 15_050, -13_050)
    );
    let html = trial.render("expenses").unwrap();
    assert!(html.contains(&format!(
        r#"<div class="label">Net (month)</div><div class="val">{}</div>"#,
        money_r(month.net)
    )));
    assert!(html.contains("<td>30-Apr-2025</td><td class=\"num pos\">₹20</td>"));
    trial
        .cash_entry(entry("0", "2025-04-30", "20", "delete"))
        .unwrap();
    trial.cash_delete(0).unwrap();
    assert!(
        trial
            .authority
            .cashbook()
            .rows(Role::Owner)
            .unwrap()
            .is_empty()
    );

    trial.set_owner(false).unwrap();
    trial.cash_new().unwrap();
    assert!(
        trial
            .cash_entry(entry("", "2025-04-30", "1", "save"))
            .is_err()
    );
    trial.cash_form = None;
    // DEC-034: a Manager's Cash Book is today's: no month totals and no edit of a closed day.
    let html = trial.render("expenses").unwrap();
    assert!(!html.contains("role=\"alert\""), "{html}");
    assert!(
        !html.contains("(month)") && !html.contains("cash_edit"),
        "{html}"
    );
}

#[test]
fn dashboard_renders_core_window_totals_profit_receivables_and_ageing() {
    use alm_core::confirmation::{DashboardPeriod, SalesPeriod};
    let fixture = books();
    let core = fixture
        .dashboard(Role::Owner, day(), DashboardPeriod::Month)
        .expect("dashboard");
    assert_eq!(
        (
            core.current.sales.minor_units(),
            core.current.collected.minor_units()
        ),
        (12_050, 2_000)
    );
    let profit = fixture
        .sales_history(
            Role::Owner,
            day(),
            SalesPeriod::Custom((Some(core.current.window.start), Some(day()))),
            "",
        )
        .expect("history")
        .profit
        .expect("profit")
        .profit;
    assert_eq!(profit.minor_units(), 5_050);
    let ageing = fixture.customer_ageing(Role::Owner, day()).expect("ageing");
    let html = views::dashboard_screen(
        &fixture,
        &directory(),
        Role::Owner,
        day(),
        DashboardPeriod::Month,
        None,
    )
    .expect("dashboard");
    assert!(html.contains(
        r#"<div class="hl">Sales · this month</div><div class="hv"><span class="priv">₹121</span>"#
    ));
    assert!(html.contains(
        "1 bill · 1 pkt · avg <span class=\"priv\">₹121</span> per bill · last month <span class=\"priv\">₹0</span>"
    ));
    assert!(html.contains(r#"<div class="help">01-Apr-2025 to 30-Apr-2025</div>"#));
    assert!(html.contains(&format!(
        r#"<div class="sl">Profit</div><div class="sv"><span class="priv">{}</span>"#,
        money_r(profit)
    )));
    assert!(html.contains(
        r#"<div class="sl">Collected</div><div class="sv"><span class="priv">₹20</span>"#
    ));
    assert!(html.contains(r#"<button class="stat tapme" type="button" data-action="dash_detail" data-q="receivables"><div class="sl">Receivables</div><div class="sv"><span class="priv">₹321</span></div><div class="ss">2 customers owe · tap for the list</div></button>"#));
    // ₹70 and ₹250.50 of ₹320.50, as bars; an empty band has none and opens nothing.
    assert_eq!(
        (ageing.d15.minor_units(), ageing.old.minor_units()),
        (7_000, 25_050)
    );
    let bar = |width: &str, color: &str| {
        format!(
            r#"<span class="ab"><span style="width:{width}%;background:var(--{color})"></span></span>"#
        )
    };
    assert!(html.contains(&format!(
        r#"<span class="al">0–15 days</span>{}<span class="av priv">{}</span>"#,
        bar("21.84", "good"),
        money_r(ageing.d15)
    )));
    assert!(html.contains(&format!(
        r#"<div class="agerow"><span class="al">31–60 days</span>{}<span class="av priv">₹0</span></div>"#,
        bar("0.00", "warn")
    )));
    assert!(html.contains(&format!(
        r#"<span class="al">60+ days</span>{}<span class="av priv">₹251</span></button>"#,
        bar("78.16", "bad")
    )));
    assert!(html.find("Synthetic Market").unwrap() < html.find("Synthetic Customer").unwrap());

    let next = alm_core::BillDate::new(2025, 5, 1).unwrap();
    let html = views::dashboard_screen(
        &fixture,
        &directory(),
        Role::Owner,
        next,
        DashboardPeriod::Today,
        None,
    )
    .expect("today");
    // Nothing was billed, so there is no rate; the sub-line has no amount to mask.
    assert!(html.contains(
        r#"<div class="sl">Collected</div><div class="sv"><span class="priv">₹31</span><span class="delta "#
    ));
    assert!(html.contains(r#"<div class="ss">0% of what you billed · tap for detail</div>"#));
    assert!(html.contains(r#"<span>Online</span><b class="priv">₹31</b>"#));

    let manager = views::dashboard_screen(
        &fixture,
        &directory(),
        Role::Manager,
        day(),
        DashboardPeriod::Month,
        None,
    )
    .expect("denial");
    assert!(manager.contains("role=\"alert\""));
    assert!(!manager.contains("Profit"));
    assert!(!manager.contains('₹'));
}

#[test]
fn reorder_renders_core_rows_and_hides_costs_from_the_manager() {
    use alm_core::ProductId;
    use alm_core::confirmation::ProductPriceInput;
    let mut fixture = fixture().expect("synthetic fixture");
    let mut form = fixture
        .open_product_entry(Role::Owner, ProductId::new(1))
        .unwrap();
    form.reorder_level = Some(60);
    form.apply_price(ProductPriceInput::Buy(Money::from_minor_units(7_000)))
        .unwrap();
    fixture.save_product_entry(Role::Owner, &form).unwrap();
    let rows = fixture.open_reorder_planner(Role::Owner).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].suggested_quantity.get(), 130);
    assert_eq!(rows[0].estimated_cost.minor_units(), 910_000);
    let html = views::reorder_screen(&fixture, Role::Owner).unwrap();
    assert!(html.contains("<b>⚠️ 1 item(s) at or below reorder level.</b>"));
    assert!(html.contains(r#"<td class="num">50</td><td class="num">60</td><td class="num" style="font-weight:700;color:var(--accent)">130 pkt</td><td><span class="muted">buy ₹70</span></td><td class="num">₹9,100</td><td><span class="tag low">LOW</span>"#), "{html}");
    // DEC-034: a Manager's list holds the quantities without a supplier or cost.
    let manager = views::reorder_screen(&fixture, Role::Manager).unwrap();
    assert!(!manager.contains("role=\"alert\""));
    assert!(
        manager.contains("Synthetic Lime") && manager.contains("130 pkt"),
        "{manager}"
    );
    assert!(
        !manager.contains('₹') && !manager.contains("Best Supplier"),
        "{manager}"
    );
    // The cheapest supplier and its rate as `fmtN` writes it (L8370).
    let depot = fixture
        .add_comparison_supplier(Role::Owner, "Depot & Co")
        .unwrap()
        .unwrap();
    let quote = alm_core::confirmation::SupplierPriceEdit {
        product: ProductId::new(1),
        supplier: depot.id,
        rate: Some(Money::from_minor_units(3_850)),
    };
    fixture.edit_comparison_price(Role::Owner, quote).unwrap();
    let html = views::reorder_screen(&fixture, Role::Owner).unwrap();
    assert!(
        html.contains(r#"<span><b class="pos">Depot &amp; Co</b> @ ₹38.5</span>"#),
        "{html}"
    );
}

#[test]
fn stock_renders_core_status_and_fifo_value_for_the_owner_only() {
    use alm_core::ProductId;
    let fixture = books();
    let list = fixture.stock_list(Role::Owner, "", false).unwrap();
    let value = list.value.unwrap();
    assert_eq!(value.minor_units(), 49 * 7_000 + 40 * 3_800);
    let state = views::StockState {
        lots: Some(ProductId::new(1)),
        ..views::StockState::default()
    };
    let counts = fixture.stock_counts(Role::Owner).unwrap();
    let html =
        views::stock_screen(&projected(&fixture), &fixture, Role::Owner, &state, &counts).unwrap();
    // D3 (L8125-8131): Purchased, Sold and Fridge before On Hand, for both roles. The seeded
    // stock is opening stock, and one packet is sold.
    let head = r#"<th>Item</th><th class="num">Purchased</th><th class="num">Sold</th><th class="num">Fridge</th><th class="num">On Hand</th>"#;
    let lime = r#"<td class="num">0</td><td class="num">1</td><td class="num">0</td><td class="num" style="font-weight:800">49</td>"#;
    assert!(html.contains(head) && html.contains(lime), "{html}");
    assert!(html.contains(&format!(
        r#"<div class="label">Stock Value</div><div class="val">{}</div>"#,
        money_r(value)
    )));
    // D4, showLots (L1339-1395): the seeded opening lot, 50 bought and 49 left.
    for part in [
        r#"<tr><td>Opening</td><td class="muted">Opening stock</td><td class="num">50</td><td class="num" style="font-weight:800">49</td><td class="num">₹70</td><td class="num">₹3,430</td></tr>"#,
        r#"<div class="modal lg" role="dialog" aria-modal="true" aria-label="Stock Lots — Synthetic Lime">"#,
        "Oldest stock sells first (FIFO). Each new bill freezes its cost from these lots",
        r#"<th>Received</th><th>From</th><th class="num">Bought</th><th class="num">Left</th><th class="num">Rate ₹</th><th class="num">Value</th>"#,
        "On hand 49 pkt · FIFO value ₹3,430",
    ] {
        assert!(html.contains(part), "{part}: {html}");
    }
    // DEC-034: a Manager sees the quantities, without the value or the lots.
    let state = views::StockState::default();
    let counts = fixture.stock_counts(Role::Manager).unwrap();
    let manager = views::stock_screen(
        &projected(&fixture),
        &fixture,
        Role::Manager,
        &state,
        &counts,
    )
    .unwrap();
    assert!(
        manager.contains(head) && manager.contains(lime),
        "{manager}"
    );
    assert!(!manager.contains("role=\"alert\""));
    assert!(
        manager.contains(r#"<td class="num" style="font-weight:800">49</td>"#),
        "{manager}"
    );
    assert!(
        !manager.contains('₹') && !manager.contains("Stock Value"),
        "{manager}"
    );
    assert!(!manager.contains("FIFO") && !manager.contains("stock_lots"));
}

#[test]
fn godown_renders_the_core_manual_list_and_leaves_billing_stock_alone() {
    use alm_core::ProductId;
    let root = Root::new("godown");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    let row = |item: &str, cases: &str| crate::godown::Row {
        item: item.into(),
        cases: cases.into(),
        note: "back rack".into(),
    };
    assert!(crate::godown::save(&mut trial, &row("Synthetic Soda", "1.5")).is_err());
    crate::godown::save(&mut trial, &row("Synthetic Soda", "12")).unwrap();
    crate::godown::save(&mut trial, &row("Synthetic Lime", "1000")).unwrap();
    let list = trial.authority.manual_godown_list(Role::Owner, "").unwrap();
    assert_eq!(list.total_cases, 1_012);
    let html = trial.render("godown").unwrap();
    assert!(html.contains("2 items · 1,012 cases"));
    assert!(html.contains(r#"<td><b>Synthetic Lime</b></td><td class="num" style="font-weight:800">1,000</td><td class="muted">back rack</td>"#));
    assert_eq!(trial.authority.product_stock(ProductId::new(2)), Some(40));
    // DEC-034: a Manager keeps the same list.
    trial.set_owner(false).unwrap();
    crate::godown::save(&mut trial, &row("Synthetic Ice", "1")).unwrap();
    let html = trial.render("godown").unwrap();
    assert!(!html.contains("role=\"alert\""));
    assert!(html.contains("3 items · 1,013 cases"), "{html}");
}

#[test]
fn gst_sales_list_form_cancel_delete_persist_and_deny_the_manager() {
    use alm_core::confirmation::{GstBillId, GstBillNumber};
    use std::collections::HashMap;
    let root = Root::new("gstsales");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    let ordinary = trial.authority.without_gst_bills();
    let next = trial.authority.next_gst_bill_number(Role::Owner).unwrap();
    assert_eq!(next, GstBillNumber(2));
    trial.gst_form = Some(
        trial
            .authority
            .new_gst_bill_fields(Role::Owner, day())
            .unwrap(),
    );
    let form = trial.render("gstsales").unwrap();
    assert!(form.contains(r#"<label>GST Invoice No <input class="inp" value="2" readonly>"#));
    assert!(form.contains(r#"name="cust_state" value="Uttar Pradesh""#));
    let terms = |intent: &str, qty: &str| -> HashMap<String, String> {
        [
            ("customer", "Synthetic GST Buyer B"),
            ("gstin", "09ABCDE1234F1Z5"),
            ("date", "2025-04-30"),
            ("pay_mode", "UPI"),
            ("reverse_charge", "No"),
            ("eway_number", "123456789012"),
            ("transporter", "Self Delivery"),
            ("item_0", "Synthetic Soda"),
            ("unit_0", "Case"),
            ("qty_0", qty),
            ("rate_0", ""),
            ("gst_0", ""),
            ("pack_0", ""),
            ("intent", intent),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
    };
    trial.gst_submit(terms("fill", "2"), 50).unwrap();
    let form = trial.render("gstsales").unwrap();
    assert!(
        form.contains(r#"name="rate_0" inputmode="decimal" aria-label="Rate 1" value="62.50""#)
    );
    assert!(form.contains(
        "<span class=\"num\" style=\"font-weight:700;padding:9px 4px\" id=\"gst-amount-0\">₹125</span>"
    ));
    assert!(
        form.contains(r#"<b>Invoice Total</b><b style="font-size:18px">₹125</b>"#),
        "{form}"
    );
    let mut save = terms("save", "2");
    save.insert("rate_0".into(), "62.50".into());
    save.insert("gst_0".into(), "18".into());
    trial.gst_submit(save, 50).unwrap();
    let list = trial.render("gstsales").unwrap();
    let rows = trial.authority.gst_bill_list(Role::Owner).unwrap();
    assert_eq!(rows[0].number, "ALM/25-26/2");
    assert!(list.find("ALM/25-26/2").unwrap() < list.find("ALM/25-26/1").unwrap());
    assert!(list.contains(
        r#"<td>Synthetic GST Buyer B</td><td class="num">1</td><td class="num">₹125</td>"#
    ));

    trial.gst_cancel_bill(GstBillId(2)).unwrap();
    let list = trial.render("gstsales").unwrap();
    assert!(list.contains(
        r#"<tr style="opacity:.5"><td>30-Apr-2025</td><td><b>ALM/25-26/2</b><span class="tag""#
    ));
    assert_eq!(
        trial.authority.next_gst_bill_number(Role::Owner).unwrap(),
        GstBillNumber(3)
    );
    trial.gst_delete_bill(GstBillId(2)).unwrap();
    assert_eq!(trial.authority.without_gst_bills(), ordinary);
    drop(trial);

    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    let ledger = trial.authority.gst_bill_ledger(Role::Owner).unwrap();
    assert_eq!(ledger.deleted, [GstBillId(2)]);
    assert_eq!(
        trial.authority.next_gst_bill_id(Role::Owner).unwrap(),
        GstBillId(3)
    );
    trial.gst_delete_bill(GstBillId(1)).unwrap();
    drop(trial);
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    assert!(
        trial
            .authority
            .gst_bill_list(Role::Owner)
            .unwrap()
            .is_empty()
    );
    trial.set_owner(false).unwrap();
    let html = trial.render("gstsales").unwrap();
    assert!(html.contains("role=\"alert\""));
    assert!(!html.contains('₹'));
    assert!(trial.gst_submit(HashMap::new(), 1).is_err());
}

#[test]
fn products_render_core_prices_margins_and_hide_them_from_the_manager() {
    use alm_core::ProductId;
    let root = Root::new("products");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    trial.products.form = Some(
        trial
            .authority
            .open_product_entry(Role::Owner, ProductId::new(1))
            .unwrap(),
    );
    let form = crate::products::Form {
        item: "Synthetic Lime".into(),
        brand: "Synthetic Co".into(),
        buy: "70".into(),
        margin: String::new(),
        sell: "".into(),
        reorder: "60".into(),
        pack: String::new(),
        changed: String::new(),
        pack_size: String::new(),
        uom: String::new(),
        mrp: String::new(),
        ..Default::default()
    };
    trial.product_save(&form).unwrap();
    let row = trial
        .authority
        .product_list(Role::Owner, "lime", None)
        .unwrap()
        .rows
        .remove(0);
    assert_eq!(
        (row.buy.minor_units(), row.sell.minor_units()),
        (7_000, 19_050)
    );
    assert_eq!(row.margin_percent.as_deref(), Some("172.1%"));
    let html = trial.render("products").unwrap();
    assert!(html.contains(r#"<td class="num">₹70<div class="muted" style="font-size:10px">avg ₹70</div></td><td class="num">₹191</td><td class="num pos">172.1%</td><td class="num"><span class="neg">50</span><span class="tag low" style="margin-left:6px">low</span>"#), "{html}");
    assert!(html.contains(r#"value="Synthetic Co">Synthetic Co</button>"#));
    trial.products.form = Some(
        trial
            .authority
            .open_product_entry(Role::Owner, ProductId::new(2))
            .unwrap(),
    );
    let dup = crate::products::Form {
        item: "synthetic lime".into(),
        ..form
    };
    assert!(
        trial
            .product_save(&dup)
            .unwrap_err()
            .contains("already exists")
    );
    trial.set_owner(false).unwrap();
    trial.products.form = None;
    let html = trial.render("products").unwrap();
    assert!(html.contains("role=\"alert\""));
    for hidden in ["₹", "%", "Synthetic Lime"] {
        assert!(!html.contains(hidden), "{hidden}");
    }
}

#[test]
fn suppliers_render_core_quotes_best_and_hide_buy_rates_from_the_manager() {
    use alm_core::ProductId;
    use std::collections::HashMap;
    let root = Root::new("suppliers");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    trial.compare_open("", "suppliers").unwrap();
    let html = trial.render("suppliers").unwrap();
    assert!(
        html.contains(
            r#"<th class="num">Synthetic Wholesale</th><th class="num">Synthetic Depot</th>"#
        ),
        "{html}"
    );
    assert!(html.contains(r#"color:var(--good);font-weight:800" value="69""#));
    assert!(html.contains(r#"<span class="tag ok">Synthetic Wholesale ₹69</span>"#));
    let depot = trial.authority.purchase_suppliers(Role::Owner).unwrap()[1]
        .id
        .index();
    let terms: HashMap<String, String> = [
        ("product".to_owned(), "1".to_owned()),
        (format!("s{depot}"), "68.50".to_owned()),
    ]
    .into();
    trial.supplier_quotes(terms).unwrap();
    let row = trial
        .authority
        .compare_supplier_prices(Role::Owner, Some(ProductId::new(1)))
        .unwrap()
        .rows
        .remove(0);
    assert_eq!(row.best.unwrap().1.minor_units(), 6_850);
    let html = trial.render("suppliers").unwrap();
    assert!(html.contains(r#"<span class="tag ok">Synthetic Depot ₹68.5</span>"#));
    assert!(html.contains(
        "<td><b>Synthetic Depot</b></td><td class=\"muted\">—</td><td class=\"muted\">—</td><td class=\"num\">0</td><td class=\"num\">₹0</td>"
    ));
    let bad: HashMap<String, String> = [
        ("product".to_owned(), "1".to_owned()),
        (format!("s{depot}"), "-1".to_owned()),
    ]
    .into();
    assert!(trial.supplier_quotes(bad).is_err());
    trial.set_owner(false).unwrap();
    let html = trial.render("suppliers").unwrap();
    assert!(html.contains("role=\"alert\""));
    for hidden in ["₹", "68.5", "Synthetic Depot"] {
        assert!(!html.contains(hidden), "{hidden}");
    }
}

#[test]
fn order_planner_cart_and_its_po_form_follow_core_without_stock() {
    let root = Root::new("order");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    // The HTML opens on Low / Out only; the Lime is not low.
    assert!(
        !trial
            .render("order")
            .unwrap()
            .contains("<b>Synthetic Lime</b>")
    );
    trial.order.low_only = false;
    let html = trial.render("order").unwrap();
    assert!(html.contains(r#"<td><b>Synthetic Lime</b><div class="muted" style="font-size:11px">best: Synthetic Wholesale @ ₹69</div></td><td class="num">50</td><td class="num">5</td><td class="num" style="font-weight:700;color:var(--accent)">1 pkt</td><td class="num">₹69</td>"#), "{html}");
    let line = |product: &str, qty: &str| crate::order::Line {
        product: product.into(),
        qty: qty.into(),
    };
    trial.order_add_line(&line("1", "6")).unwrap();
    trial.order_add_line(&line("2", "")).unwrap();
    assert!(trial.order_add_line(&line("1", "1")).is_err());
    let total = trial.order.planner.as_ref().unwrap().cart_total().unwrap();
    assert_eq!(total.minor_units(), 6 * 6_900 + 3_600);
    let html = trial.render("order").unwrap();
    assert!(html.contains("🛒 Cart: 2 items · ₹450"));
    trial.order_checkout().unwrap();
    // "→ Create Purchase" is the PO form over Purchases, with the cart's lines (L10546).
    let form = trial.po_form.clone().unwrap();
    assert_eq!(
        (form.from, form.supplier.as_str(), form.date.as_str()),
        ("purchases", "", "2025-04-30"),
        "mixed best suppliers leave the supplier blank"
    );
    let lines: Vec<_> = (form.rows.iter())
        .map(|row| (row.item.as_str(), row.rate.as_str(), row.ordered.as_str()))
        .collect();
    assert_eq!(
        lines,
        [("Synthetic Lime", "69", "6"), ("Synthetic Soda", "36", "1")]
    );
    let stock = (
        trial.authority.product_stock(alm_core::ProductId::new(1)),
        trial.authority.product_stock(alm_core::ProductId::new(2)),
    );
    let save = |trial: &mut crate::Trial, supplier: &str| {
        trial.po_form_save_as(supplier, "2025-04-30", "")
    };
    assert_eq!(save(&mut trial, "").unwrap_err(), "Enter supplier");
    let cart = |trial: &crate::Trial| trial.order.planner.as_ref().unwrap().cart().len();
    assert_eq!(cart(&trial), 2, "kept until its order is saved");
    save(&mut trial, "Synthetic Depot").unwrap();
    assert_eq!((cart(&trial), &trial.po_form), (0, &None));
    let orders = trial.authority.purchase_orders(Role::Owner).unwrap();
    assert_eq!(orders.len(), 1);
    assert_eq!(orders[0].supplier_name, "Synthetic Depot");
    assert_eq!(
        (
            trial.authority.product_stock(alm_core::ProductId::new(1)),
            trial.authority.product_stock(alm_core::ProductId::new(2))
        ),
        stock
    );
    trial.set_owner(false).unwrap();
    let html = trial.render("order").unwrap();
    assert!(html.contains("role=\"alert\""));
    assert!(!html.contains('₹'));
}

/// E5 (L6342-6356): ✕ asks the HTML's question, with its warning when goods were received;
/// Yes deletes the order, whose goods leave stock; a Manager has no ✕.
#[test]
fn purchases_delete_asks_the_htmls_question_and_takes_the_goods_back_out() {
    use alm_core::ProductId;
    let root = Root::new("purchases-delete");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    let order = |trial: &mut crate::Trial| {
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
    };
    order(&mut trial);
    let terms = [
        ("po", "0"),
        ("date", "2025-04-30"),
        ("qty_0", "3"),
        ("rate_0", "36"),
    ];
    trial.po_receive_open(0).unwrap();
    trial
        .po_receive_save(
            terms
                .iter()
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect(),
        )
        .unwrap();
    assert_eq!(trial.authority.product_stock(ProductId::new(2)), Some(43));
    let html = trial.render("purchases").unwrap();
    assert!(
        html.contains(r#"<button class="btn sm danger" data-action="po_delete_open" data-id="0" aria-label="Delete PO-001">✕</button>"#),
        "{html}"
    );
    trial.po_delete_open(0).unwrap();
    let html = trial.render("purchases").unwrap();
    for part in [
        "Delete PO-001?",
        "⚠ 3 case(s) were received on this PO. Deleting it removes those receipts from the records, so stock goes back DOWN by 3 case(s) — as if the goods were never received. Only delete a PO that was entered by mistake.",
        r#"data-action="po_delete""#,
    ] {
        assert!(html.contains(part), "{part}: {html}");
    }
    trial.po_delete().unwrap();
    assert_eq!(trial.authority.product_stock(ProductId::new(2)), Some(40));
    let html = trial.render("purchases").unwrap();
    assert!(
        !html.contains("PO-001") && !html.contains("Delete PO-001?"),
        "{html}"
    );

    order(&mut trial);
    trial.po_delete_open(1).unwrap();
    let html = trial.render("purchases").unwrap();
    assert!(
        html.contains("Delete PO-002?"),
        "the number is kept: {html}"
    );
    assert!(html.contains(
        "Removes this purchase order. Nothing was received on it, so stock is not affected."
    ));
    // Received on another device meanwhile, it is refused and the question stays with its
    // order: the same press gives the same answer.
    trial
        .send(&alm_sync::Intent::ReceivePurchaseOrder {
            po: 1,
            date: None,
            today: day(),
            lines: vec![(1, alm_core::Money::from_minor_units(0))],
            remaining: vec![10],
        })
        .unwrap();
    for _ in 0..2 {
        let refused = trial.po_delete().unwrap_err();
        assert_eq!(refused, "This purchase order changed — open it again.");
    }
    // It closes with the screen, and no Manager is asked it.
    let state = std::sync::Mutex::new(trial);
    let go = |tab: &str| {
        let state = crate::ipc::State::for_test(&state, "screen").unwrap();
        crate::commands::screen(state, tab.into()).unwrap()
    };
    go("counter");
    assert!(!go("purchases").contains("Delete PO-002?"));
    let mut trial = state.into_inner().unwrap();
    trial.po_delete_open(1).unwrap();
    trial.set_owner(false).unwrap();
    assert_eq!(trial.po_delete, None);
    let html = trial.render("purchases").unwrap();
    assert!(
        !html.contains("po_delete_open") && !html.contains("Delete PO-002?"),
        "{html}"
    );
}

#[test]
fn purchases_receive_dated_partials_close_remaining_and_deny_the_manager() {
    use alm_core::ProductId;
    use std::collections::HashMap;
    let root = Root::new("purchases");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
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
    let html = trial.render("purchases").unwrap();
    // E4: the HTML's badge and "left", and no Value column.
    assert!(html.contains(r#"<td><b>PO-001</b></td><td>Synthetic Depot</td><td><span class="tag" style="background:#fef3c7;color:#92400e;font-size:10px">Pending</span></td><td class="num">0 / 10 · 10 left</td><td class="num"><button class="btn sm" data-action="po_view" data-id="0">View</button> <button class="btn sm primary" data-action="po_receive" data-id="0">Receive</button> <button class="btn sm" data-action="po_edit" data-id="0">Edit</button> <button class="btn sm danger" data-action="po_delete_open" data-id="0" aria-label="Delete PO-001">✕</button></td>"#), "{html}");
    let receive = |date: &str, qty: &str, rate: &str| -> HashMap<String, String> {
        [
            ("po", "0"),
            ("date", date),
            ("qty_0", qty),
            ("rate_0", rate),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
    };
    trial.po_receive_open(0).unwrap();
    trial
        .po_receive_save(receive("2025-05-01", "3", "36"))
        .unwrap();
    trial.po_receive_open(0).unwrap();
    trial
        .po_receive_save(receive("2025-05-03", "4", "37.50"))
        .unwrap();
    trial.po_receive_open(0).unwrap();
    assert!(
        trial
            .po_receive_save(receive("2025-05-03", "0", ""))
            .is_err()
    );
    let lots = trial
        .authority
        .open_stock_lots(Role::Owner, ProductId::new(2))
        .unwrap();
    let layers: Vec<_> = lots
        .rows
        .iter()
        .map(|lot| (lot.remaining.get(), lot.unit_cost.map(|c| c.minor_units())))
        .collect();
    assert_eq!(
        layers,
        [(40, Some(3_800)), (3, Some(3_600)), (4, Some(3_750))]
    );
    let html = trial.render("purchases").unwrap();
    assert!(html.contains(r#"background:#dbeafe;color:#1e40af;font-size:10px">Partially Received</span></td><td class="num">7 / 10 · 3 left</td>"#), "{html}");
    assert!(!html.contains("po_edit"), "only a Pending order is edited");
    // Close Remaining asks from inside Receive Goods; Cancel brings the dialog back as typed.
    let mut typed = receive("2025-05-04", "2", "38");
    typed.insert("intent".into(), "close".into());
    trial.po_receive_save(typed).unwrap();
    let html = trial.render("purchases").unwrap();
    for part in [
        "Close remaining quantity?",
        "Marks all not-yet-received cases as Cancelled (supplier won't supply them). The PO becomes Completed. Stock is not changed.",
        r#"data-action="po_close_keep""#,
    ] {
        assert!(html.contains(part), "{part}: {html}");
    }
    trial.receiving.as_mut().unwrap().closing = false;
    let html = trial.render("purchases").unwrap();
    assert!(
        html.contains(r#"name="date" value="2025-05-04""#)
            && html.contains(r#"name="rate_0" inputmode="decimal" aria-label="Rate ₹, Synthetic Soda" value="38">"#)
            && html.contains(r#"name="qty_0" inputmode="numeric" aria-label="Receive now, Synthetic Soda" value="2">"#),
        "{html}"
    );
    assert!(trial.po_close().is_err(), "only once it is asked");
    trial.receiving.as_mut().unwrap().closing = true;
    trial.po_close().unwrap();
    assert_eq!(trial.message, "Remaining closed — PO completed");
    let html = trial.render("purchases").unwrap();
    assert!(html.contains(r#"background:#dcfce7;color:#166534;font-size:10px">Completed</span></td><td class="num">7 / 10</td>"#), "{html}");
    assert_eq!(trial.authority.product_stock(ProductId::new(2)), Some(47));
    // DEC-034: a Manager lists the orders without values, printing or closing, and receives
    // quantities only; a completed order takes nothing more.
    trial.set_owner(false).unwrap();
    let html = trial.render("purchases").unwrap();
    assert!(!html.contains("role=\"alert\""));
    assert!(!html.contains('₹') && !html.contains("po_close") && !html.contains("poprint"));
    assert!(
        trial
            .po_receive_save(receive("2025-05-04", "1", ""))
            .is_err()
    );
}

#[test]
fn crates_render_core_contents_and_value_and_deny_the_manager() {
    use std::collections::HashMap;
    let root = Root::new("crates");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    trial.crate_open(None).unwrap();
    let terms = |intent: &str| -> HashMap<String, String> {
        [
            ("name", "Party Crate"),
            ("price", "400"),
            ("product_q_0", "Synthetic Lime"),
            ("product_0", "1"),
            ("qty_0", "2"),
            ("unit_0", "Case"),
            ("product_q_1", "Synthetic Soda"),
            ("product_1", "2"),
            ("qty_1", "3"),
            ("unit_1", "Case"),
            ("intent", intent),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
    };
    trial.crate_submit(terms("add")).unwrap();
    assert_eq!(trial.crate_builder.as_ref().unwrap().rows.len(), 2);
    trial.crate_submit(terms("save")).unwrap();
    let rows = trial.authority.crate_template_list(Role::Owner).unwrap();
    assert_eq!(rows[0].value, Ok(alm_core::Money::from_minor_units(42_850)));
    let html = trial.render("crates").unwrap();
    assert!(html.contains(r#"<td><b>Party Crate</b></td><td class="muted">2cs Synthetic Lime + 3cs Synthetic Soda</td><td class="num">2</td><td class="num">₹400</td><td class="num" title="Sum of contents at today's rates">₹429</td>"#), "{html}");
    let mut bad = terms("save");
    bad.insert("qty_0".into(), "1.5".into());
    trial.crate_open(None).unwrap();
    assert!(trial.crate_submit(bad).is_err());
    trial.crate_builder = None;
    // DEC-034: a Manager sees and edits the templates at selling rates, without deleting them.
    trial.set_owner(false).unwrap();
    let html = trial.render("crates").unwrap();
    assert!(!html.contains("role=\"alert\""), "{html}");
    assert!(
        html.contains("Party Crate") && html.contains("₹400"),
        "{html}"
    );
    assert!(!html.contains("crate_delete"), "{html}");
}

#[test]
fn rate_list_renders_core_rows_ticks_and_text_and_denies_the_manager() {
    let root = Root::new("ratelist");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    let html = trial.render("ratelist").unwrap();
    assert!(
        html.contains(
            // DEC-039: the picker shows each product's Pack (L11451).
            r#"<span style="flex:1">Synthetic Lime</span><span class="muted" style="font-size:12px;min-width:82px;text-align:right">600 ml Crate</span><b style="min-width:74px;text-align:right">₹121</b>"#
        ),
        "{html}"
    );
    assert!(
        trial
            .rate_copy_text()
            .unwrap()
            .contains("Synthetic Lime — ₹120.5\nSynthetic Soda — ₹62.5")
    );
    let print = trial.render("rateprint").unwrap();
    // The rate list's print window has no margin rule or padding (L11535): plain paper.
    assert!(print.contains(
        r#"<div id="printable" data-paper="plain"><div style="background:#fff;color:#1a1a1a"#
    ));
    assert!(print.contains("font-weight:700\">₹62.5</td>"));
    trial.rates.toggle(alm_core::ProductId::new(2));
    let html = trial.render("ratelist").unwrap();
    assert!(html.contains("☐"));
    assert!(
        !trial
            .rate_copy_text()
            .unwrap()
            .contains("Synthetic Soda — ₹")
    );
    // DEC-034: a Manager views and shares the Rate List (selling rates).
    trial.set_owner(false).unwrap();
    let html = trial.render("ratelist").unwrap();
    assert!(!html.contains("role=\"alert\""));
    assert!(
        html.contains("Synthetic Soda") && html.contains('₹'),
        "{html}"
    );
}

#[test]
fn reports_render_core_months_and_dead_stock_and_deny_the_manager() {
    use alm_core::confirmation::{dead_stock_cutoff, manual_cashbook::ManualCashBook};
    let fixture = books();
    let book = ManualCashBook::default();
    let today = alm_core::BillDate::new(2025, 6, 15).unwrap();
    let months = fixture
        .monthly_profit_report(Role::Owner, &book, today)
        .unwrap();
    let april = months.iter().find(|m| m.month == 4).unwrap();
    assert_eq!(
        (april.revenue.minor_units(), april.gross.minor_units()),
        (12_050, 5_050)
    );
    let cutoff = dead_stock_cutoff(today).unwrap();
    assert_eq!(cutoff, alm_core::BillDate::new(2025, 5, 16).unwrap());
    let dead = fixture.dead_stock_report(Role::Owner, cutoff).unwrap();
    let html = views::reports_screen(&fixture, &directory(), &book, Role::Owner, today).unwrap();
    assert!(html.contains(r#"<tr><td>Apr 25</td><td class="num">1</td><td class="num">₹121</td><td class="num pos">₹51</td>"#), "{html}");
    assert!(html.contains("<th class=\"num\">Other Expenses</th><th class=\"num\">Net</th>"));
    assert!(html.contains(&format!(
        r#"<td class="num neg">{}</td>"#,
        money_r(april.other_expenses().unwrap())
    )));
    // The HTML's months run from the oldest, and its stock figures carry no unit or cutoff line.
    let at = |month: &str| html.find(&format!("<tr><td>{month}</td>")).expect(month);
    assert!(at("Jan 25") < at("Apr 25") && at("Apr 25") < at("Jun 25"));
    assert!(!html.contains("Last sold before") && !html.contains(" pkt</td>"));
    assert!(!dead.is_empty());
    for row in dead {
        let stock = fixture
            .product_stock_quantity(Role::Owner, row.product)
            .unwrap();
        let line = format!(
            r#"<tr><td>{}</td><td class="num">{}</td>"#,
            row.item.unwrap(),
            crate::quantity_display::stock_label(stock.pieces, stock.pack.into())
        );
        assert!(html.contains(&line), "{line}: {html}");
        assert!(html.contains(&money_r(row.locked_value)));
    }
    assert!(html.contains("<td class=\"muted\">30-Apr-2025</td>"));
    let manager =
        views::reports_screen(&fixture, &directory(), &book, Role::Manager, today).unwrap();
    assert!(manager.contains("role=\"alert\""));
    assert!(!manager.contains('₹'));
}

/// The lists of Reports are the ones other screens show: the Dashboard's products and customers
/// where its period holds every bill, the Customers screen's dues, the Suppliers screen's totals.
#[test]
fn reports_lists_add_up_to_the_other_screens() {
    use alm_core::confirmation::manual_cashbook::ManualCashBook;
    use alm_core::confirmation::{
        DashboardPeriod, PurchaseDraft, PurchaseLine, PurchaseSupplier, ReceiveLine, ReceiveRequest,
    };
    let mut fixture = books();
    let day = alm_core::BillDate::new(2025, 4, 30).unwrap();
    let order = fixture
        .save_purchase_order(
            Role::Owner,
            &PurchaseDraft {
                supplier: Some(PurchaseSupplier {
                    id: None,
                    name: "Depot <1>".into(),
                }),
                date: Some(day),
                note: String::new(),
                items: vec![PurchaseLine {
                    item: "Synthetic Soda".into(),
                    product_id: Some(alm_core::ProductId::new(2)),
                    ordered: std::num::NonZeroU32::new(5).unwrap(),
                    rate: Money::from_minor_units(3_050),
                }],
            },
        )
        .unwrap();
    fixture
        .receive_purchase_order(ReceiveRequest {
            role: Role::Owner,
            id: order,
            date: Some(day),
            today: day,
            lines: &[ReceiveLine {
                quantity: 3,
                rate: Money::from_minor_units(3_050),
            }],
        })
        .unwrap();
    let html = views::reports_screen(
        &fixture,
        &directory(),
        &ManualCashBook::default(),
        Role::Owner,
        day,
    )
    .unwrap();
    let card = |title: &str| {
        let from = html
            .find(&format!(r#"<div class="sectit">{title}</div>"#))
            .unwrap_or_else(|| panic!("{title}: {html}"));
        let rest = &html[from..];
        rest[..rest.find("</table>").unwrap()].to_owned()
    };
    let insights = fixture
        .dashboard_insights(Role::Owner, day, DashboardPeriod::Month)
        .unwrap();
    let products = card("Top Products (all time)");
    assert!(
        products.contains(r#"<th>Product</th><th class="num">Pkt</th><th class="num">Value</th>"#)
    );
    assert!(!insights.top_products.is_empty());
    assert_eq!(
        products.matches("<tr><td>").count(),
        insights.top_products.len()
    );
    for row in &insights.top_products {
        let line = format!(
            r#"<tr><td>{}</td><td class="num">{}</td><td class="num">{}</td></tr>"#,
            row.item,
            crate::quantity_display::packet_ratio(row.exact_packets),
            money_r(row.amount)
        );
        assert!(products.contains(&line), "{line}: {products}");
    }
    let customers = card("Top Customers (all time)");
    assert_eq!(
        customers.matches("<tr><td>").count(),
        insights.top_customers.len()
    );
    for (name, total) in &insights.top_customers {
        let line = format!(
            r#"<tr><td>{name}</td><td class="num">{}</td></tr>"#,
            money_r(*total)
        );
        assert!(customers.contains(&line), "{line}: {customers}");
    }
    let due = card("Outstanding Customers");
    assert!(due.contains(r#"Total receivable: <b class="neg">₹321</b> from 2 customers"#));
    let (first, second) = (
        due.find("₹251</td>").unwrap(),
        due.find("₹70</td>").unwrap(),
    );
    assert!(first < second, "the largest first: {due}");
    let suppliers = card("Supplier-wise Purchases");
    let bought = fixture
        .supplier_book(Role::Owner)
        .unwrap()
        .into_iter()
        .find(|row| row.name == "Depot <1>")
        .unwrap()
        .bought;
    assert_eq!(bought.minor_units(), 3 * 3_050);
    assert!(
        suppliers.contains(&format!(
            r#"<tr><td>Depot &lt;1&gt;</td><td class="num">{}</td></tr>"#,
            money_r(bought)
        )),
        "{suppliers}"
    );
}

/// A shop with nothing sold, owed or bought says so in each card.
#[test]
fn empty_reports_lists_say_so() {
    use alm_core::confirmation::manual_cashbook::ManualCashBook;
    let fixture = fixture().unwrap();
    let html = views::reports_screen(
        &fixture,
        &directory(),
        &ManualCashBook::default(),
        Role::Owner,
        day(),
    )
    .unwrap();
    for (columns, words) in [
        (2, "Nothing here yet"),
        (3, "Nothing here yet"),
        (2, "All clear 🎉"),
        (2, "No purchases yet"),
    ] {
        let row = format!(
            r#"<tr><td colspan="{columns}"><div class="empty"><div class="big">📭</div>{words}</div></td></tr>"#
        );
        assert!(html.contains(&row), "{row}: {html}");
    }
    assert!(html.contains(r#"<b class="neg">₹0</b> from 0 customers"#));
}

#[test]
fn products_margin_preview_comes_from_core() {
    use alm_core::ProductId;
    let root = Root::new("product-preview");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    trial.products.form = Some(
        trial
            .authority
            .open_product_entry(Role::Owner, ProductId::new(2))
            .unwrap(),
    );
    let form = |buy: &str, margin: &str, sell: &str, changed: &str| crate::products::Form {
        item: "Synthetic Soda".into(),
        brand: String::new(),
        buy: buy.into(),
        margin: margin.into(),
        sell: sell.into(),
        reorder: String::new(),
        pack: String::new(),
        changed: changed.into(),
        pack_size: String::new(),
        uom: String::new(),
        mrp: String::new(),
        ..Default::default()
    };
    let html = trial
        .product_preview(&form("38", "24.50", "62.50", "margin buy"))
        .unwrap();
    assert!(html.starts_with(r#"<div id="product-form""#));
    assert!(
        html.contains(r#"name="sell" inputmode="decimal" value="62.5""#),
        "{html}"
    );
    let html = trial
        .product_preview(&form("40", "24.50", "62.50", "buy"))
        .unwrap();
    assert!(html.contains(r#"name="sell" inputmode="decimal" value="64.5""#));
    let html = trial
        .product_preview(&form("40", "", "30", "sell"))
        .unwrap();
    assert!(html.contains(r#"name="margin" inputmode="decimal" value="-10""#));
    assert!(trial.product_preview(&form("x", "", "", "buy")).is_err());
    trial.set_owner(false).unwrap();
    assert!(trial.product_preview(&form("40", "", "", "buy")).is_err());
}

#[test]
fn modals_live_fragments_searches_and_clipboard_text_come_from_rust() {
    use alm_core::ProductId;
    let root = Root::new("glue");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    *trial.authority = books();
    trial.customers.open = Some("batch1-customer".into());
    let html = trial.render("customers").unwrap();
    assert!(html.contains(r#"<template id="screen-modal"><div class="modal lg" role="dialog" aria-modal="true" aria-label="Synthetic Customer"><h3>👤 Synthetic Customer<button class="x" type="button" aria-label="Close" data-action="customer_close""#));
    trial.stock.lots = Some(ProductId::new(1));
    assert!(
        trial
            .render("stock")
            .unwrap()
            .contains(r#"data-action="stock_lots_close""#)
    );
    trial
        .cash_entry(entry("", "2025-04-30", "18", "check"))
        .unwrap();
    let html = trial.render("expenses").unwrap();
    assert!(html.contains(r#"data-live="cash_live" data-target="cash-system""#));
    let live = trial.cash_live(&entry("", "2025-04-30", "25", "")).unwrap();
    assert!(live.starts_with(r#"<div class="card" id="cash-system""#));
    assert!(
        live.contains(r#"Cash difference: <b class="neg">+₹5</b>"#),
        "{live}"
    );
    let options = trial.item_options("soda", "item_0", Some("fill")).unwrap();
    assert!(options.contains(r#"data-fill="item_0=Synthetic%20Soda" data-submit="fill""#));
    crate::godown::save(
        &mut trial,
        &crate::godown::Row {
            item: "Soda".into(),
            cases: "3".into(),
            note: String::new(),
        },
    )
    .unwrap();
    assert_eq!(
        trial.godown_copy_text().unwrap(),
        "*Godown Stock* (30-Apr-2025)\n\nSoda — 3 cases\n\nTotal: 1 items"
    );
    assert!(
        trial
            .rate_copy_text()
            .unwrap()
            .contains("Synthetic Lime — ₹120.5")
    );
    assert!(
        trial
            .reorder_copy_text()
            .unwrap()
            .starts_with("*ALM Reorder List* (30-Apr-2025)")
    );
    // DEC-034: a Manager copies the Godown, Rate and Reorder lists and picks Godown items; GST
    // item lines stay the Owner's.
    trial.set_owner(false).unwrap();
    assert!(trial.godown_copy_text().is_ok());
    assert!(trial.rate_copy_text().is_ok());
    assert!(trial.reorder_copy_text().is_ok());
    assert!(trial.item_options("", "item", None).is_ok());
    assert!(trial.item_options("", "item_0", Some("fill")).is_err());
    // DEC-034: a Manager's day-close card works as the Owner's.
    assert!(trial.cash_live(&entry("", "2025-04-30", "25", "")).is_ok());
}

#[test]
fn bill_image_png_decodes_at_the_core_size_and_is_the_same_for_a_manager() {
    use alm_core::DraftId;
    let root = Root::new("bill-image");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    crate::billing_tests::posted(&mut trial.authority);
    trial.refresh().unwrap();
    let (name, png) = trial.bill_image_png(DraftId::new(1)).unwrap();
    assert_eq!(name, "Estimate-1.png");
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let decoded = tiny_skia::Pixmap::decode_png(&png).unwrap();
    // The shared image is the full invoice (`invoiceHTML(s, true)` through `htmlToPNG`, 760 CSS
    // px wide at ×2): one item row and the customer's address. The trial shop has no mobile, so
    // no "Mob:" line is printed (DEC-038). DEC-039: the line's MRP savings use its stored
    // Pcs/Packet (1 for this product), so 2 × ₹6 is below the bill and no "You saved" box shows.
    assert_eq!((decoded.width(), decoded.height()), (1520, 1044));
    let corner = decoded.pixel(0, 0).unwrap();
    assert_eq!(
        (corner.red(), corner.green(), corner.blue()),
        (255, 255, 255)
    );
    let inked = decoded.pixels().iter().filter(|p| p.red() < 128).count();
    assert!(inked > 5_000, "text and rules are drawn: {inked}");
    assert_eq!(
        trial.bill_image_png(DraftId::new(1)).unwrap().1,
        png,
        "deterministic bytes"
    );
    let path = trial.save_output(&name, &png).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), png);
    // DEC-034: a Manager shares the same image, from its cost-free book.
    trial.set_owner(false).unwrap();
    assert_eq!(trial.bill_image_png(DraftId::new(1)).unwrap().1, png);
}

#[test]
fn rasterizer_measures_the_rupee_glyph_with_the_bundled_font() {
    use alm_core::confirmation::bill_image::FontStyle;
    let rupee = crate::image::measure("₹", 13, FontStyle::Regular);
    let one = crate::image::measure("1", 13, FontStyle::Regular);
    assert!(rupee > 4.0 && one > 4.0, "{rupee} {one}");
    let bold = |text| crate::image::measure(text, 13, FontStyle::Bold);
    let regular = |text| crate::image::measure(text, 13, FontStyle::Regular);
    assert!(bold("₹1") > 8.0);
    assert!(
        bold("Synthetic Customer") > regular("Synthetic Customer") + 1.0,
        "bold text is measured with the bundled bold face"
    );
}

#[test]
fn settings_split_device_local_preferences_from_the_shared_archive_profile() {
    use alm_core::confirmation::BalanceMode;
    use alm_core::preferences::{Preference, Theme};
    let root = Root::new("settings");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    let html = trial.render("settings").unwrap();
    assert!(html.contains("This device only — not saved in backups or the shop archive."));
    assert!(html.contains(
        r#"<input type="checkbox" name="show_fssai" value="on" checked> Show FSSAI on bill"#
    ));
    assert!(
        html.contains(r#"<input type="checkbox" name="show_gstin" value="on"> Show GSTIN on bill"#)
    );
    let form = |reorder: &str| crate::settings::Profile {
        gstin: " 09ABCDE1234F1Z5 ".into(),
        fssai: "12345678901234".into(),
        show_fssai: String::new(),
        show_gstin: "on".into(),
        reorder: reorder.into(),
        ..Default::default()
    };
    assert!(trial.settings_profile(&form("x"), 7).is_err());
    trial.settings_profile(&form("9"), 7).unwrap();
    trial
        .settings_preference(Preference::Theme(Theme::Dark))
        .unwrap();
    trial
        .settings_preference(Preference::Balance(BalanceMode::Latest))
        .unwrap();
    trial
        .settings_preference(Preference::Privacy(true))
        .unwrap();
    let rows = trial.authority.open_reorder_planner(Role::Owner).unwrap();
    assert!(rows.is_empty());
    let profile = trial.shop.business_profile(Role::Owner).unwrap().clone();
    assert_eq!(
        (
            profile.gstin.as_str(),
            profile.version,
            profile.device.as_str()
        ),
        ("09ABCDE1234F1Z5", 1, "this-device")
    );
    assert_eq!(profile.estimate_lines(), ["GSTIN: 09ABCDE1234F1Z5"]);
    let backup = String::from_utf8(trial.shop.backup(Role::Owner).unwrap()).unwrap();
    assert!(backup.contains("09ABCDE1234F1Z5") && backup.contains("\"reorder_default\":9"));
    assert!(!backup.contains("dark") && !backup.contains("latest"));
    drop(trial);

    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    let html = trial.render("settings").unwrap();
    assert!(html.contains(r#"<template id="screen-theme" data-theme="dark" data-privacy="on">"#));
    assert!(html.contains(
        r#"<button class="on" type="button" data-action="settings_balance" data-q="latest""#
    ));
    assert!(html.contains(r#"name="reorder" inputmode="numeric" value="9""#));
    assert_eq!(trial.prefs.balance_mode(), BalanceMode::Latest);
    trial.set_owner(false).unwrap();
    let html = trial.render("settings").unwrap();
    for control in ["settings_theme", "settings_balance", "settings_privacy"] {
        assert!(html.contains(control));
    }
    for owner_control in [
        "settings_profile",
        "settings_rest",
        "backup_create",
        "Activity Log",
    ] {
        assert!(!html.contains(owner_control));
    }
    assert!(!html.contains("09ABCDE1234F1Z5"));
    assert!(trial.settings_profile(&form("9"), 8).is_err());
}

#[test]
fn a_role_switch_discards_the_open_owner_stock_dialog() {
    let root = Root::new("close-stock-on-role-switch");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    trial.stock.lots = Some(alm_core::ProductId::new(1));
    assert!(trial.render("stock").unwrap().contains("stock_lots_close"));
    trial.order.low_only = false;
    trial.godown_query = "previous account filter".into();
    trial.set_owner(false).unwrap();
    assert!(trial.stock.lots.is_none() && trial.order.low_only && trial.godown_query.is_empty());
    let html = trial.render("stock").unwrap();
    assert!(html.contains("Synthetic Lime") && !html.contains("stock_lots_close"));
}

#[test]
fn order_render_refreshes_rates_and_suggestions_and_keeps_cart_quantities() {
    let root = Root::new("refresh-order-planner");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    let lime = alm_core::ProductId::new(1);
    trial
        .order_add_line(&crate::order::Line {
            product: "1".into(),
            qty: "3".into(),
        })
        .unwrap();
    let before = trial
        .order
        .planner
        .as_ref()
        .unwrap()
        .rows(false)
        .find(|row| row.product == lime)
        .unwrap()
        .clone();
    let alm_sync::Outcome::Created(supplier) = trial
        .send(&alm_sync::Intent::AddSupplier {
            name: "<b>x</b> & co".into(),
            mobile: String::new(),
            note: String::new(),
        })
        .unwrap()
    else {
        panic!("expected supplier")
    };
    trial
        .send(&alm_sync::Intent::SetSupplierPrices {
            product: 1,
            rates: vec![(supplier, Some(alm_core::Money::from_minor_units(3456)))],
        })
        .unwrap();
    let stock = trial.posted.open_physical_count(Role::Owner, lime).unwrap();
    let (on_hand, on_hand_pieces, pack) = (stock.on_hand, stock.on_hand_pieces, stock.pack);
    trial
        .send(&alm_sync::Intent::CountStock {
            product: 1,
            counted: 2,
            date: day(),
            fridge: None,
            reason: None,
            note: None,
            on_hand,
            loose: Some(0),
            on_hand_pieces: Some(on_hand_pieces),
            pack: Some(pack),
        })
        .unwrap();
    let html = trial.render("order").unwrap();
    assert_eq!(html.matches("&lt;b&gt;x&lt;/b&gt; &amp; co").count(), 2);
    let plan = trial.order.planner.as_ref().unwrap();
    let row = plan.rows(false).find(|row| row.product == lime).unwrap();
    let fresh = trial.posted.open_order_planner(Role::Owner).unwrap();
    assert_eq!(
        row,
        fresh.rows(false).find(|row| row.product == lime).unwrap()
    );
    assert_ne!(row.suggested_quantity, before.suggested_quantity);
    assert_ne!(row.unit_rate, before.unit_rate);
    assert_eq!(plan.cart()[0].quantity, 3);
    assert_eq!(plan.cart()[0].unit_rate, row.unit_rate);
}

#[test]
fn backups_stay_with_the_account_that_created_them() {
    let root = Root::new("scoped-backup-list");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    let name = trial.backup_create().unwrap();
    let saved = trial.backup_dir().join(&name);
    trial.switch_simulation_account("trial-b").unwrap();
    assert!(trial.backups().is_empty());
    assert!(trial.backup_restore(&name).is_err());
    assert!(saved.is_file());
    trial
        .switch_simulation_account(crate::trial::ACCOUNT)
        .unwrap();
    assert_eq!(trial.backups()[0].0, name);
}

#[test]
fn newly_received_products_are_billable_by_either_role() {
    use alm_sync::{Intent, Outcome, ProductTerms, PurchaseLineTerms, PurchaseOrderTerms};
    let root = Root::new("new-billable-sku");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    let sku = alm_core::ProductId::new(17);
    let item = "Synthetic Sparkling Water";
    let buy = alm_core::Money::from_minor_units(600);
    // Synthetic water uses 5% GST; this rate makes both existing tax halves exact.
    let sell = alm_core::Money::from_minor_units(10_500);
    trial
        .send(&Intent::SaveProduct(ProductTerms {
            id: sku.value(),
            new: true,
            item: item.into(),
            brand: String::new(),
            buy,
            sell,
            reorder: None,
            reviewed: None,
            pack: None,
            label: None,
            tax: None,
            costs: None,
        }))
        .unwrap();
    let Outcome::Created(po) = trial
        .send(&Intent::SavePurchaseOrder(PurchaseOrderTerms {
            supplier: Some((None, "Synthetic supplier".into())),
            date: Some(day()),
            note: String::new(),
            lines: vec![PurchaseLineTerms {
                product: Some(sku.value()),
                item: item.into(),
                ordered: 2,
                rate: buy,
            }],
        }))
        .unwrap()
    else {
        panic!("expected purchase order")
    };
    trial
        .send(&Intent::ReceivePurchaseOrder {
            po,
            date: Some(day()),
            today: day(),
            lines: vec![(2, buy)],
            remaining: vec![2],
        })
        .unwrap();
    let state = std::sync::Mutex::new(trial);
    for owner in [true, false] {
        state.lock().unwrap().set_owner(owner).unwrap();
        crate::bill_entry::commands::bill_fresh(
            crate::ipc::State::for_test(&state, "bill_fresh").unwrap(),
        )
        .unwrap();
        let mut trial = state.lock().unwrap();
        assert!(trial.bill_item_search("sparkling").contains(item));
        trial.bill_add(sku, std::num::NonZeroU32::MIN).unwrap();
        let draft = &trial.current.as_ref().unwrap().0;
        assert_eq!(draft.lines()[0].product_id(), sku);
        assert!(trial.render("bill").unwrap().contains(item));
        trial
            .bill_header(crate::bill_entry::Header::new(
                "batch1-customer",
                "2025-04-30",
                None,
                crate::bill_entry::HeaderIntent::Save,
            ))
            .unwrap();
        assert!(trial.current.as_ref().unwrap().1);
    }
}

#[test]
fn two_gst_forms_from_the_same_book_save_under_distinct_numbers() {
    let root_a = Root::new("gst-independent-a");
    let root_b = Root::new("gst-independent-b");
    let mut a = crate::Trial::open(&root_a.0, Some(day())).unwrap();
    let mut b = crate::Trial::open(&root_b.0, Some(day())).unwrap();
    assert_eq!(
        a.projection.checkpoint().unwrap().map(|c| c.0),
        b.projection.checkpoint().unwrap().map(|c| c.0)
    );
    a.gst_new_form().unwrap();
    b.gst_new_form().unwrap();
    let submit = |customer: &str, rate: &str| {
        [
            ("customer", customer),
            ("date", "2025-04-30"),
            ("intent", "save"),
            ("item_0", "Synthetic Water"),
            ("qty_0", "1"),
            ("rate_0", rate),
            ("gst_0", "5"),
            ("unit_0", "Piece"),
            ("pack_0", "1"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
    };
    let first = a.gst_form.as_ref().unwrap().id;
    let second = b.gst_form.as_ref().unwrap().id;
    assert_ne!(first, second);
    a.gst_submit(submit("Synthetic buyer A", "120"), 123_456)
        .unwrap();
    // Both detached forms now reach the same synthetic authority, in either order.
    a.gst_form = b.gst_form.take();
    a.gst_submit(submit("Synthetic buyer B", "140"), 123_457)
        .unwrap();
    let ledger = a.posted.gst_bill_ledger(Role::Owner).unwrap();
    let first = ledger.bills.iter().find(|bill| bill.id == first).unwrap();
    let second = ledger.bills.iter().find(|bill| bill.id == second).unwrap();
    assert_ne!(first.number, second.number);
    assert_eq!(
        (&*first.customer, first.lines[0].amount.minor_units()),
        ("Synthetic buyer A", 12000)
    );
    assert_eq!(
        (&*second.customer, second.lines[0].amount.minor_units()),
        ("Synthetic buyer B", 14000)
    );
}

#[test]
fn manager_cash_book_expires_in_memory_and_storage_at_the_shop_day_boundary() {
    use alm_core::{Money, confirmation::manual_cashbook::CashBookAmounts, projection::shop_today};
    use std::sync::atomic::{AtomicU64, Ordering};
    let root = Root::new("cash-book-day-boundary");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    static CLOCK: AtomicU64 = AtomicU64::new(1_700_000_000_000);
    trial.authority = alm_sync::LocalAuthority::new(
        alm_core::confirmation::demo_fixture::fixture().unwrap(),
        trial.directory.clone(),
    )
    .with_clock(|| CLOCK.load(Ordering::Relaxed));
    trial.projection.clear().unwrap();
    let days: Vec<_> = (0..3)
        .map(|n| shop_today(1_700_000_000_000 + n * 86_400_000).unwrap())
        .collect();
    let zero = Money::from_minor_units(0);
    for (date, cash) in days.iter().zip([100, 200]) {
        trial
            .send(&alm_sync::Intent::SaveCashDay {
                id: None,
                date: *date,
                amounts: CashBookAmounts {
                    cash: Money::from_minor_units(cash),
                    paytm: zero,
                    phonepe: zero,
                    goods: zero,
                    misc: zero,
                    salary: zero,
                    debt: zero,
                },
                notes: None,
            })
            .unwrap();
    }
    trial.set_owner(false).unwrap();
    let checkpoint = trial.held_projection().unwrap().checkpoint;
    for (index, expected) in [vec![days[0]], vec![days[1]], Vec::new()]
        .into_iter()
        .enumerate()
    {
        CLOCK.store(
            1_700_000_000_000 + u64::try_from(index).unwrap() * 86_400_000,
            Ordering::Relaxed,
        );
        trial.refresh().unwrap();
        let stored = trial.held_projection().unwrap();
        assert_eq!(stored.checkpoint, checkpoint);
        let dates = |book: &alm_core::projection::book::OwnerBook| {
            book.cash_days
                .iter()
                .map(|row| row.date)
                .collect::<Vec<_>>()
        };
        assert_eq!(dates(&stored.snapshot.manager.unwrap().book), expected);
        let rendered_book = trial
            .posted
            .owner_book(Role::Owner, trial.posted.cashbook())
            .unwrap();
        assert_eq!(dates(&rendered_book), expected);
    }
    trial.set_owner(true).unwrap();
    assert_eq!(
        trial
            .held_projection()
            .unwrap()
            .snapshot
            .owner
            .unwrap()
            .book
            .cash_days
            .len(),
        2
    );
}

#[test]
fn backup_lists_restores_to_a_fresh_path_and_rejects_an_invalid_archive() {
    let root = Root::new("backup");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    crate::billing_tests::posted(&mut trial.authority);
    trial.refresh().unwrap();
    let name = trial.backup_create().unwrap();
    assert_eq!(name, "ALM-backup-2025-04-30-1.json");
    assert_eq!(
        trial.backup_create().unwrap(),
        "ALM-backup-2025-04-30-2.json"
    );
    let html = trial.render("settings").unwrap();
    assert!(html.contains("<td>ALM-backup-2025-04-30-2.json</td>"));
    assert!(html.find("-2.json").unwrap() < html.find("-1.json").unwrap());

    trial.backup_restore(&name).unwrap();
    let (_, store) = trial.restored.as_ref().unwrap();
    let records = store.records(Role::Owner).unwrap();
    assert_eq!(
        records,
        &trial
            .authority
            .archive_records(Role::Owner, &directory())
            .unwrap()
    );
    assert_eq!(records.sales[0].total_minor, 12_050);
    assert!(
        root.0
            .join("restored/ALM-backup-2025-04-30-1-restored-1.json")
            .exists()
    );
    let html = trial.render("settings").unwrap();
    assert!(
        html.contains("2 products · 2 customers · 1 sales · 0 receipts · 1 GST bills"),
        "{html}"
    );
    assert!(
        html.contains("<td>restore</td><td>Backup file restored</td>"),
        "the authority logs the HTML's restore entry: {html}"
    );

    let shop_before = std::fs::read(root.0.join("shop.json")).unwrap();
    std::fs::write(trial.backup_dir().join("broken.json"), b"{\"version\":2}").unwrap();
    let err = trial.backup_restore("broken.json").unwrap_err();
    assert_eq!(err, "Not a valid ALM backup — nothing was changed.");
    assert!(!root.0.join("restored/broken-restored-1.json").exists());
    assert_eq!(
        std::fs::read(root.0.join("shop.json")).unwrap(),
        shop_before
    );
    assert_eq!(trial.restored.as_ref().unwrap().0, name);
    assert!(trial.backup_restore("../shop.json").is_err());
    let restores = |trial: &mut crate::Trial| {
        trial
            .projected()
            .unwrap()
            .snapshot
            .owner
            .unwrap()
            .book
            .activity
            .iter()
            .filter(|row| row.kind == "restore")
            .count()
    };
    assert_eq!(restores(&mut trial), 1, "a rejected file logs nothing");

    trial.set_owner(false).unwrap();
    assert!(trial.backup_create().is_err());
    assert!(trial.backup_restore(&name).is_err());
    assert!(!trial.render("settings").unwrap().contains("Full Backup"));
}

#[test]
fn structured_exports_follow_the_read_model_and_deny_the_manager() {
    use crate::outputs::Export;
    let root = Root::new("exports");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    crate::billing_tests::posted(&mut trial.authority);
    trial.refresh().unwrap();
    let (name, csv) = trial.export(Export::SalesCsv).unwrap();
    assert_eq!(name, "ALM_sales_2025-04-30.csv");
    let mut lines = csv.lines();
    assert_eq!(
        lines.next(),
        Some("Date,Bill No,Customer,Mode,Item,Pack,Rate,Pkt,Amount,Bill Total,Paid,Status")
    );
    let row = lines.next().unwrap();
    assert!(
        // DEC-040: the Mode column is the bill's Payment Mode, as the HTML exports it.
        row.starts_with("2025-04-30,1,Synthetic Customer,Cash,Synthetic Lime,600 mlCrate,120.5"),
        "{row}"
    );
    let (name, xls) = trial.export(Export::Workbook).unwrap();
    assert_eq!(name, "ALM_export_2025-04-30.xls");
    assert!(xls.starts_with("<?xml version=\"1.0\"?>") && xls.contains("Synthetic Lime"));
    // Balances are whole rupees, as every screen shows them.
    let (_, customers) = xls.split_once("ss:Name=\"Customers\"").unwrap();
    let (customers, _) = customers.split_once("</Worksheet>").unwrap();
    let balances: Vec<_> = customers
        .split("<Data ss:Type=\"Number\">")
        .skip(1)
        .map(|cell| cell.split_once('<').unwrap().0)
        .collect();
    assert_eq!(balances, ["101", "0"], "{customers}");
    let page = trial.render("settings").unwrap() + &trial.render("reports").unwrap();
    for (kind, said, count) in [
        ("csv", "Sales CSV downloaded ✓", 2),
        ("xls", "Excel exported ✓", 1),
    ] {
        let button = format!(r#"data-command="export_file" data-q="{kind}" data-saved="{said}""#);
        assert_eq!(page.matches(&button).count(), count, "{button}");
    }
    let path = trial.save_output(&name, xls.as_bytes()).unwrap();
    assert_eq!(std::fs::read_to_string(path).unwrap(), xls);
    trial.set_owner(false).unwrap();
    assert!(trial.export(Export::SalesCsv).is_err());
    assert!(trial.export(Export::Workbook).is_err());
}

#[test]
fn dashboard_ports_deltas_rates_packets_top_lists_and_svg_charts() {
    use alm_core::confirmation::{DashboardPeriod, Delta};
    let fixture = books();
    let insights = fixture
        .dashboard_insights(Role::Owner, day(), DashboardPeriod::Month)
        .unwrap();
    assert_eq!(insights.sales_delta, Delta::New);
    assert_eq!(insights.packets, 1);
    assert_eq!(insights.average.minor_units(), 12_100);
    // ₹20 collected of ₹120.50 billed: 16.6% → 17%.
    assert_eq!(insights.collection_rate, 17);
    let (profit, _, margin) = insights.profit.clone().unwrap();
    assert_eq!(profit.minor_units(), 5_050);
    assert_eq!(margin, "41.9");
    assert_eq!(insights.top_products[0].item, "Synthetic Lime");
    assert_eq!(insights.top_products[0].bar_percent, 100);
    assert_eq!(insights.top_customers[0].0, "Synthetic Customer");
    assert_eq!(insights.trend.points.len(), 14);
    assert_eq!(insights.trend.x_labels.last().unwrap().1, "30-Apr");
    let mix = insights.pay_mix.as_ref().unwrap();
    let labels: Vec<_> = mix.slices.iter().map(|s| s.label.as_str()).collect();
    assert_eq!(labels, ["Cash  17%", "Credit  83%"]);
    let html = views::dashboard_screen(
        &fixture,
        &directory(),
        Role::Owner,
        day(),
        DashboardPeriod::Month,
        None,
    )
    .unwrap();
    for part in [
        r#"<span class="delta flat">new</span>"#,
        "41.9% margin",
        "17% of what you billed",
        r#"<div class="sl">Packets Sold</div><div class="sv"><span class="">1 pkt</span>"#,
        "Top products · this month",
        "Top customers · this month",
        r#"<svg class="chart" viewBox="0 0 560 230""#,
        "<polyline points=",
        r#"<path d="M121.0,115.0 L"#,
        "Credit  83%",
    ] {
        assert!(html.contains(part), "{part}");
    }
    assert!(!html.contains("<canvas") && !html.contains("<script"));
    let manager = views::dashboard_screen(
        &fixture,
        &directory(),
        Role::Manager,
        day(),
        DashboardPeriod::Month,
        None,
    )
    .unwrap();
    assert!(!manager.contains("margin") && !manager.contains("<svg"));
    assert!(
        fixture
            .dashboard_insights(Role::Manager, day(), DashboardPeriod::Month)
            .is_err()
    );
}

#[test]
fn gst_sales_pick_customer_fills_the_saved_contact_through_data_search() {
    use std::collections::HashMap;
    let root = Root::new("gst-pick");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    trial.gst_form = Some(
        trial
            .authority
            .new_gst_bill_fields(Role::Owner, day())
            .unwrap(),
    );
    let form = trial.render("gstsales").unwrap();
    assert!(form.contains(r#"name="pick_q" data-search="gst_customer_search""#));
    let options = trial.gst_customer_options("synthetic c").unwrap();
    assert!(options.contains(
        r#"data-fill="pick=batch1-customer&amp;pick_q=Synthetic%20Customer" data-submit="pick""#
    ));
    assert!(options.contains("<small>90000 00001</small>"));
    assert!(!options.contains("Synthetic Market"));
    let terms: HashMap<String, String> = [
        ("customer", "typed"),
        ("gstin", "09ABCDE1234F1Z5"),
        ("cust_state", "Uttar Pradesh"),
        ("date", "2025-04-30"),
        ("pick", "batch1-customer"),
        ("intent", "pick"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    trial.gst_submit(terms.clone(), 1).unwrap();
    let form = trial.gst_form.as_ref().unwrap();
    assert_eq!(
        (
            form.customer.as_str(),
            form.gstin.as_str(),
            form.cust_addr.as_str(),
            form.cust_phone.as_str(),
            form.cust_state.as_str()
        ),
        (
            "Synthetic Customer",
            "",
            "12 Synthetic Lane, Kanpur",
            "90000 00001",
            "Uttar Pradesh"
        )
    );
    let mut unknown = terms;
    unknown.insert("pick".into(), "nobody".into());
    assert!(trial.gst_submit(unknown, 2).is_err());
    trial.set_owner(false).unwrap();
    assert!(trial.gst_customer_options("").is_err());
}

#[test]
fn product_live_preview_keeps_the_typed_name_brand_and_reorder_level() {
    let root = Root::new("product-live");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    let id = trial.posted.next_product_id(Role::Owner).unwrap();
    trial.products.form = Some(trial.posted.begin_product_entry(Role::Owner, id).unwrap());
    let html = trial
        .product_preview(&crate::products::Form {
            item: "Smoke Orange".into(),
            brand: "Smoke Co".into(),
            buy: "0.00".into(),
            margin: "0.00".into(),
            sell: "0.00".into(),
            reorder: "6".into(),
            pack: String::new(),
            changed: "item".into(),
            pack_size: String::new(),
            uom: String::new(),
            mrp: String::new(),
            ..Default::default()
        })
        .unwrap();
    for kept in [
        r#"id="product-item" name="item" value="Smoke Orange""#,
        r#"id="product-brand" name="brand" value="Smoke Co""#,
        r#"name="reorder" inputmode="numeric" value="6""#,
    ] {
        assert!(html.contains(kept), "{kept}\n{html}");
    }
}

#[test]
fn customers_list_mobile_and_address_and_search_by_mobile() {
    let root = Root::new("customer-contacts");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    let html = trial.render("customers").unwrap();
    assert!(html.contains(r#"Synthetic Customer</button></td><td class="muted">90000 00001</td><td class="muted">12 Synthetic Lane, Kanpur</td>"#), "{html}");
    assert!(html.contains(
        r#"Synthetic Market</button></td><td class="muted">—</td><td class="muted"></td>"#
    ));
    trial.customers.query = "00001".into();
    let html = trial.render("customers").unwrap();
    assert!(html.contains("Synthetic Customer") && !html.contains("Synthetic Market</button>"));
    trial.customers.query = "synthetic m".into();
    let html = trial.render("customers").unwrap();
    assert!(
        !html.contains("Synthetic Customer</button>") && html.contains("Synthetic Market</button>")
    );
    trial.customers.query.clear();
    trial.customers.open = Some("batch1-customer".into());
    let html = trial.render("customers").unwrap();
    assert!(
        html.contains(">90000 00001 · 12 Synthetic Lane, Kanpur</div>"),
        "{html}"
    );
}

#[test]
fn stock_adjust_dialog_sets_the_counted_on_hand_and_fridge_as_the_html() {
    use alm_core::ProductId;
    let root = Root::new("stock-adjust");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    let html = trial.render("stock").unwrap();
    assert!(
        html.contains(
            r#"<button class="btn sm" data-action="stock_adjust" data-id="2">Adjust</button>"#
        ),
        "{html}"
    );
    trial.stock.lots = Some(ProductId::new(2));
    assert!(!trial.render("stock").unwrap().contains("name=\"counted\""));
    trial.stock.lots = None;
    trial.stock.adjust = Some(ProductId::new(2));
    let html = trial.render("stock").unwrap();
    assert!(
        html.contains(r#"aria-label="Adjust — Synthetic Soda""#),
        "{html}"
    );
    assert!(html.contains("Current on-hand: <b>40</b> packets."));
    assert!(html.contains(r#"Set actual on-hand (physical count) <input class="inp num" name="counted" inputmode="numeric" value="40""#));
    assert!(!html.contains(r#"name="loose""#));
    assert!(html.contains(r#"name="on_hand_pieces" value="40""#));
    assert!(html.contains(r#"name="pack" value="1""#));
    assert!(html.contains(r#"name="fridge" inputmode="numeric" value="0""#));
    let count = |counted: &str| crate::stock::Count {
        product: "2".into(),
        on_hand: "40".into(),
        on_hand_pieces: "40".into(),
        pack: "1".into(),
        counted: counted.into(),
        loose: String::new(),
        fridge: "3".into(),
        reason: "damage".into(),
        note: "dropped".into(),
    };
    assert_eq!(
        trial.stock_count(&count(" ")).unwrap_err(),
        "Enter the counted quantity"
    );
    trial.stock_count(&count("37")).unwrap();
    assert_eq!(trial.message, "Stock adjusted ✓");
    assert!(trial.stock.adjust.is_none());
    let soda = trial
        .posted
        .open_physical_count(Role::Owner, ProductId::new(2))
        .unwrap();
    assert_eq!(
        (soda.on_hand, soda.fridge, soda.movements.len()),
        (37, 3, 1)
    );
    assert_eq!(soda.on_hand_pieces, 37);
}

#[test]
fn every_search_list_has_a_labelled_opener_and_native_option_buttons() {
    let root = Root::new("a11y");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    let assert_widget = |html: &str, list: &str, subject: &str| {
        assert!(html.contains(&format!(
            r#"role="combobox" aria-autocomplete="list" aria-expanded="false" aria-controls="{list}""#
        )), "combobox: {list}");
        assert!(html.contains(&format!(
            r#"<button class="btn sm" type="button" data-search-open aria-label="Browse {subject} suggestions" aria-controls="{list}" aria-expanded="false" aria-haspopup="listbox">Browse</button>"#
        )), "opener: {list}");
        assert_eq!(html.matches(&format!(
            r#"<div class="autolist" id="{list}" role="listbox" aria-label="{subject} suggestions"></div>"#
        )).count(), 1, "listbox: {list}");
    };
    let bill = trial.render("bill").unwrap();
    assert_widget(&bill, "bill-customer-list", "Customer");
    assert_widget(&bill, "bill-item-list-1", "Item");
    trial.receipt_open("counter", None).unwrap();
    let receipt = trial.render("counter").unwrap();
    assert_widget(&receipt, "receipt-customer-list", "Customer");
    trial.payment_dialog = None;
    let godown = trial.render("godown").unwrap();
    assert_widget(&godown, "godown-item-list", "Item");
    let mut gst_fields = trial
        .posted
        .new_gst_bill_fields(Role::Owner, day())
        .unwrap();
    gst_fields.lines.push(gst_fields.lines[0].clone());
    trial.gst_form = Some(gst_fields);
    let gst = trial.render("gstsales").unwrap();
    assert_widget(&gst, "gst-customer-list", "Customer");
    assert_widget(&gst, "gst-item-list-0", "Item 1");
    assert_widget(&gst, "gst-item-list-1", "Item 2");
    trial.crate_open(None).unwrap();
    let crates = trial.render("crates").unwrap();
    assert_widget(&crates, "crate-build-list-0", "Crate item 1");
    trial.po_new("reorder").unwrap();
    let order = trial.render("reorder").unwrap();
    assert_widget(&order, "po-supplier-list", "Supplier");
    assert_widget(&order, "po-item-list-0", "Item 1");
    let receipt_options = crate::views::receipt_customer_options(
        &trial.posted,
        &trial.directory,
        Role::Owner,
        None,
        "",
    )
    .unwrap();
    let items = trial.bill_item_search("");
    for options in [
        trial.bill_customer_search(""),
        items.clone(),
        receipt_options,
        trial.gst_customer_options("").unwrap(),
        trial.item_options("", "item_1", Some("fill")).unwrap(),
        trial.item_options("", "item", None).unwrap(),
        trial.crate_item_options("", "product_q_0", None).unwrap(),
        trial.po_supplier_options("").unwrap(),
        trial.po_item_options("", "item_0").unwrap(),
    ] {
        assert!(options.contains(r#"<div role="option" aria-selected="false"><button type="button" tabindex="-1" aria-label=""#), "{options}");
        assert!(options.contains("</button></div>"), "{options}");
    }
    // A pick adds the line (the HTML's pick fills it): the option submits the line form.
    assert!(
        items.contains(r#"data-fill="product=1&amp;product_q=Synthetic%20Lime" data-submit="add""#)
    );
}

#[test]
fn an_owner_imports_a_legacy_backup_only_after_a_dry_run_and_a_confirmation() {
    let root = Root::new("legacy-import");
    let mut trial = crate::Trial::open(&root.0, Some(super::billing_tests::day())).unwrap();
    let html = trial.render("settings").unwrap();
    assert!(html.contains("Import legacy backup") && html.contains("No legacy files"));
    std::fs::create_dir_all(root.0.join("legacy-import")).unwrap();
    std::fs::write(
        root.0.join("legacy-import/ALM_backup_2026-01-08.json"),
        include_bytes!("../../alm-core/tests/legacy/rehearsal-a.json"),
    )
    .unwrap();
    std::fs::write(root.0.join("legacy-import/broken.json"), b"{\"meta\": {}}").unwrap();
    let html = trial.render("settings").unwrap();
    assert!(html.contains(r#"data-action="legacy_dry_run" data-q="ALM_backup_2026-01-08.json""#));
    assert_eq!(
        trial.legacy_dry_run("broken.json").unwrap_err(),
        "Not a legacy backup: it has no products (restoreJSON's check)."
    );
    assert!(trial.legacy_dry_run("../shop.json").is_err());
    assert!(
        trial.legacy_import_confirm().is_err(),
        "no confirmation without a dry run"
    );

    // Manager: denied.
    trial.set_owner(false).unwrap();
    assert!(trial.legacy_dry_run("ALM_backup_2026-01-08.json").is_err());
    assert!(
        !trial
            .render("settings")
            .unwrap()
            .contains("Import legacy backup")
    );
    trial.set_owner(true).unwrap();

    let book = |trial: &mut crate::Trial| trial.projected().unwrap().snapshot.owner.unwrap().book;
    trial.legacy_dry_run("ALM_backup_2026-01-08.json").unwrap();
    assert!(
        book(&mut trial).legacy.manifests.is_empty(),
        "a dry run sends nothing"
    );
    let html = trial.render("settings").unwrap();
    assert!(
        html.contains("Dry run: ALM_backup_2026-01-08.json (nothing imported)"),
        "{html}"
    );
    assert!(
        html.contains("4 quarantined") && html.contains("<b>2 unexplained</b>"),
        "{html}"
    );
    assert!(html.contains("unresolved reference customer c_gone"));
    assert!(
        html.contains("UNEXPLAINED: this app's next number was already used in the file"),
        "{html}"
    );
    assert!(html.contains(r#"data-action="legacy_import_confirm""#));

    trial.legacy_import_confirm().unwrap();
    assert!(trial.message.contains("manifest 1"), "{}", trial.message);
    let imported = book(&mut trial).legacy;
    assert_eq!(imported.manifests.len(), 1);
    let html = trial.render("settings").unwrap();
    assert!(
        html.contains("Imported: ALM_backup_2026-01-08.json — manifest 1"),
        "{html}"
    );
    assert!(
        html.contains("<td>sale</td><td>b_2</td><td>sale-5</td><td>imported</td>"),
        "{html}"
    );
    assert!(html.contains(r#"aria-label="Quarantine""#));
    assert!(
        trial.legacy_import_confirm().is_err(),
        "a confirmation sends once"
    );

    // Quarantine decisions (Owner only, never automatic): pay_9 kept excluded, pay_4 imported
    // as corrected from its record in the stored file.
    let entry = |legacy: &str| {
        imported.manifests[0]
            .entries
            .iter()
            .position(|e| e.legacy_id == legacy)
            .unwrap()
            .to_string()
    };
    assert!(html.contains(r#"data-action="legacy_resolve""#), "{html}");
    assert!(
        html.contains("typed with three decimals"),
        "the stored record is shown: {html}"
    );
    let terms = |entry: String, decision: &str, reason: &str, record: &str| {
        crate::legacy_import::ResolveTerms {
            entry,
            decision: decision.into(),
            reason: reason.into(),
            record: record.into(),
        }
    };
    assert!(
        trial
            .legacy_resolve(&terms(entry("pay_9"), "exclude", " ", ""))
            .is_err()
    );
    trial
        .legacy_resolve(&terms(entry("pay_9"), "exclude", "deleted in the shop", ""))
        .unwrap();
    let record = r#"{"id": "pay_4", "customerId": "c_cust", "amount": 10.005, "mode": "Online", "date": "2026-01-07"}"#;
    assert!(
        trial
            .legacy_resolve(&terms(entry("pay_4"), "import", "rounded", record))
            .unwrap_err()
            .contains("paisa"),
        "still below a paisa"
    );
    trial
        .legacy_resolve(&terms(
            entry("pay_4"),
            "import",
            "rounded to paise",
            &record.replace("10.005", "10.01"),
        ))
        .unwrap();
    let html = trial.render("settings").unwrap();
    assert!(
        html.contains(
            "<td>payment</td><td>pay_4</td><td>imported as corrected</td><td>rounded to paise</td>"
        ),
        "{html}"
    );
    assert!(html.contains("<td>payment</td><td>pay_9</td><td>kept excluded</td>"));
    let decided = book(&mut trial).legacy;
    assert_eq!(decided.resolutions.len(), 2);
    trial.set_owner(false).unwrap();
    assert!(
        trial
            .legacy_resolve(&terms(entry("adj_2"), "exclude", "x", ""))
            .is_err()
    );
    trial.set_owner(true).unwrap();
    let imported = decided;

    // The same file again: dry run shows everything already imported; importing changes
    // nothing. After a restart the rows are still there.
    trial.legacy_dry_run("ALM_backup_2026-01-08.json").unwrap();
    trial.legacy_import_confirm().unwrap();
    assert_eq!(book(&mut trial).legacy, imported);
    drop(trial);
    let mut trial = crate::Trial::open(&root.0, Some(super::billing_tests::day())).unwrap();
    assert_eq!(book(&mut trial).legacy, imported);
    trial.legacy_close();
}

#[test]
fn a_chosen_file_is_copied_into_the_app_folder_before_the_validated_paths_read_it() {
    let root = Root::new("file-pick");
    let elsewhere = Root::new("file-pick-elsewhere");
    let mut trial = crate::Trial::open(&root.0, Some(super::billing_tests::day())).unwrap();
    let html = trial.render("settings").unwrap();
    assert!(html.contains(r#"data-action="file_pick" data-q="backup""#));
    assert!(html.contains(r#"data-action="file_pick" data-q="legacy""#));

    // A legacy file chosen outside the app folder: copied under its own name, then dry run.
    let chosen = elsewhere.0.join("ALM_backup_2026-01-08.json");
    std::fs::write(
        &chosen,
        include_bytes!("../../alm-core/tests/legacy/rehearsal-a.json"),
    )
    .unwrap();
    let name = trial.file_copy_in("legacy", &chosen).unwrap();
    assert_eq!(name, "ALM_backup_2026-01-08.json");
    assert!(root.0.join("legacy-import").join(&name).is_file());
    assert!(chosen.is_file(), "the chosen file is left where it was");
    assert!(
        trial
            .render("settings")
            .unwrap()
            .contains("Dry run: ALM_backup_2026-01-08.json (nothing imported)")
    );
    // The same name again gets a fresh one; an unsafe name is replaced.
    assert_eq!(
        trial.file_copy_in("legacy", &chosen).unwrap(),
        "picked-legacy-1.json"
    );
    let odd = elsewhere.0.join("my backup (1).json");
    std::fs::write(&odd, b"{\"meta\": {}}").unwrap();
    assert_eq!(
        trial.file_copy_in("legacy", &odd).unwrap_err(),
        "Not a legacy backup: it has no products (restoreJSON's check)."
    );

    // A backup: copied, listed, and restored only through the existing Restore.
    let backup = trial.backup_create().unwrap();
    let outside = elsewhere.0.join("from-another-phone.json");
    std::fs::copy(trial.backup_dir().join(&backup), &outside).unwrap();
    let copied = trial.file_copy_in("backup", &outside).unwrap();
    assert_eq!(copied, "from-another-phone.json");
    assert!(
        trial.message.contains("press ⬆ Restore"),
        "{}",
        trial.message
    );
    assert!(trial.backups().iter().any(|(n, _)| *n == copied));
    trial.backup_restore(&copied).unwrap();

    // Only files in the app folder continue; a Manager cannot pick.
    assert!(trial.file_picked("legacy/../shop.json").is_err());
    assert!(trial.file_picked("legacy/absent.json").is_err());
    assert!(trial.file_picked("other/x.json").is_err());
    trial.set_owner(false).unwrap();
    assert!(trial.file_copy_in("legacy", &chosen).is_err());
}

/// The sidebar shows the account, role and authority from the session (not a fixed "Manager ·
/// local only"): the built-in simulation for the Owner and the Manager on every screen, and a
/// REST authority's host (the REST end to end checks a real sign-in for both roles).
#[test]
fn the_header_shows_the_signed_in_account_role_and_authority() {
    use crate::device::SyncStatus;
    let root = Root::new("session-header");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    for (owner, who) in [(true, "trial · Owner"), (false, "trial · Manager")] {
        trial.set_owner(owner).unwrap();
        let expected_prefix = format!(
            r#"<template id="screen-session" data-account="{who}" data-authority="Built-in simulation · Synced "#
        );
        for tab in ["counter", "bill", "sales", "settings"] {
            let html = trial.render(tab).unwrap();
            assert!(html.contains(&expected_prefix), "{tab}: {html}");
            assert!(
                html.contains(r#"data-dot="syncdot ok" data-sync="sync_pull"></template>"#),
                "{tab}: {html}"
            );
            assert!(!html.contains("local only"));
        }
    }
    let rest = |who: Option<(&str, alm_core::Role)>, url: &str, status: SyncStatus, sync: bool| {
        crate::views::session_header(who, Some(url), status, 0, sync)
    };
    assert_eq!(
        rest(
            Some(("owner@alm.test", alm_core::Role::Owner)),
            "http://127.0.0.1:3000",
            SyncStatus::Idle,
            true,
        ),
        r#"<template id="screen-session" data-account="owner@alm.test · Owner" data-authority="REST · 127.0.0.1:3000" data-dot="syncdot off" data-sync="sync_pull"></template>"#
    );
    assert_eq!(
        rest(
            Some(("manager@alm.test", alm_core::Role::Manager)),
            "https://user@abc.supabase.co/rest/v1?x=1",
            SyncStatus::Synced { at_ms: 0 },
            true,
        ),
        r#"<template id="screen-session" data-account="manager@alm.test · Manager" data-authority="REST · abc.supabase.co · Synced 01 Jan, 12:00 am" data-dot="syncdot ok" data-sync="sync_pull"></template>"#
    );
    assert!(
        rest(None, "http://127.0.0.1:3000", SyncStatus::Idle, false)
            .contains(r#"data-account="Not signed in""#)
    );
    assert!(
        crate::views::session_header(
            Some(("<b>", alm_core::Role::Owner)),
            None,
            SyncStatus::Idle,
            0,
            false,
        )
        .contains("&lt;b&gt; · Owner")
    );
}

#[test]
fn crate_component_and_order_supplier_autocompletes_follow_html_and_matrix() {
    use std::collections::HashMap;
    let root = Root::new("autocompletes");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();

    // Crate component autocomplete matches item or brand and fills hidden ID + typed name.
    let lime = [(1, "2", "Case")];
    let saved = super::total_invariant_tests::save_template(&mut trial, "Lime", "240", &lime);
    trial.crate_open(Some(saved)).unwrap();
    let html = trial.render("crates").unwrap();
    assert!(
        html.contains(r#"name="product_q_0" data-search="bill_crate_item_search""#)
            && html.contains(r#"value="Synthetic Lime""#)
            && html.contains(r#"<input type="hidden" name="product_0" value="1">"#),
        "{html}"
    );
    let soda_opts = trial
        .crate_item_options("soda", "product_q_0", None)
        .unwrap();
    assert!(
        soda_opts.contains(r#"data-fill="product_0=2&amp;product_q_0=Synthetic%20Soda""#)
            && soda_opts.contains("<span>Synthetic Soda</span>"),
        "{soda_opts}"
    );
    // Rejects stale hidden product ID when typed name no longer matches it, keeping the form open.
    let stale: HashMap<String, String> = [
        ("name", "Crate"),
        ("price", "100"),
        ("product_0", "1"),
        ("product_q_0", "Edited text"),
        ("qty_0", "1"),
        ("unit_0", "Case"),
        ("intent", "save"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    assert!(trial.crate_submit(stale).is_err());
    assert!(trial.crate_builder.is_some());

    // Valid picked product_q_0 + product_0 saves cleanly.
    let valid: HashMap<String, String> = [
        ("name", "Soda Crate"),
        ("price", "120"),
        ("product_0", "2"),
        ("product_q_0", "Synthetic Soda"),
        ("qty_0", "2"),
        ("unit_0", "Case"),
        ("intent", "save"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    trial.crate_submit(valid).unwrap();

    // Manager retains Crates component autocomplete without buy rates.
    trial.set_owner(false).unwrap();
    let mgr_opts = trial
        .crate_item_options("lime", "product_q_0", None)
        .unwrap();
    // DEC-039: the suggestion's sub-text is the MRP (`"MRP ₹" + fmtN(p.mrp)`), not a cost.
    assert!(mgr_opts.contains("Synthetic Lime") && mgr_opts.contains("MRP ₹6"));
    assert!(!mgr_opts.contains("₹70"), "no buy rate");
    assert!(trial.po_supplier_options("").is_err());
    assert!(trial.po_item_options("", "item_0").is_err());

    // The PO form's supplier autocomplete filters suppliers case-insensitively for the Owner.
    trial.set_owner(true).unwrap();
    let sup_opts = trial.po_supplier_options("depot").unwrap();
    assert!(
        sup_opts.contains(r#"data-fill="supplier=Synthetic%20Depot""#)
            && !sup_opts.contains("Synthetic Wholesale"),
        "{sup_opts}"
    );
}
