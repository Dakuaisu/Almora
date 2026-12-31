//! Amounts below zero on the screens (DEC-044; ALM_Business_Manager.html L3724-3739, L3854-3938,
//! L5683-5700, L5935, L8535-8572): goods that come back and money that is given back are typed with
//! their sign, posted, printed, listed and logged with it, by whoever may make the entry.
use std::collections::HashMap;
use std::num::NonZeroU32;
use std::sync::Mutex;

use alm_core::confirmation::PaymentMode;
use alm_core::confirmation::bill_image::DrawOp;
use alm_core::{DraftId, Money, ProductId, Quantity, Role};
use serde_json::{Value, json};

use crate::Trial;
use crate::bill_entry::crate_row::CrateRowTerms;
use crate::bill_entry::{Header, HeaderIntent};
use crate::billing_tests::day;
use crate::dec039_tests::{pieces, row, six_pack};
use crate::ipc::State;
use crate::screen_tests::{Root, entry};

const CUSTOMER: &str = "batch1-customer";
const DATE: &str = "2025-04-30";

fn map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

fn back(text: &str) -> Quantity {
    Quantity::parse_signed(text).unwrap()
}

fn has_all(page: &str, parts: &[&str]) {
    for part in parts {
        assert!(page.contains(part), "{part}: {page}");
    }
}

/// A shop with thirty pieces of a six-pack bought at ₹30 and sold at ₹60, and a crate of a case
/// and six pieces of it at ₹100.
fn shop(root: &Root) -> (Trial, ProductId, u64) {
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = six_pack(&mut trial);
    let six = [(id.value(), "1", "Case"), (id.value(), "6", "Piece")];
    let template =
        crate::total_invariant_tests::save_template(&mut trial, "Twice Crate", "100", &six);
    trial.current = None;
    (trial, id, template)
}

/// `#bill-header` as the page sends it.
fn header(customer: &str, name: &str, paid: &str, mode: &str) -> Value {
    json!({
        "customer": customer, "customer_q": name, "date": DATE, "loading": "1.49",
        "paid": paid, "mode": mode
    })
}

fn press(state: &Mutex<Trial>, mut form: Value, intent: &str) -> Result<String, String> {
    form["intent"] = json!(intent);
    crate::bill_entry::commands::bill_header(
        State::for_test(state, "bill_header").unwrap(),
        serde_json::from_value(form).unwrap(),
    )
}

/// What the server holds for a bill: its total, what was paid and how.
fn held(trial: &Trial, id: DraftId) -> (i64, Option<i64>, PaymentMode) {
    let sale = trial.authority.fixture().current_sale(Role::Owner, id);
    let (review, receipt) = sale.unwrap();
    (
        receipt.total.minor_units(),
        receipt.received.map(Money::minor_units),
        review.mode(),
    )
}

/// The newest lines of the activity log as Settings words them, newest first.
fn log(trial: &mut Trial, count: usize) -> Vec<String> {
    let owner = trial.projected().unwrap().snapshot.owner.unwrap();
    let rows = owner.book.activity.iter().rev();
    rows.take(count).map(|row| row.message()).collect()
}

fn every_screen(trial: &mut Trial) {
    for tab in [
        "counter",
        "dashboard",
        "reports",
        "sales",
        "stock",
        "customers",
        "expenses",
        "bill",
        "settings",
    ] {
        trial.render(tab).unwrap_or_else(|e| panic!("{tab}: {e}"));
    }
}

#[test]
fn new_bill_takes_goods_back_and_pays_the_customer_for_both_roles() {
    for owner in [true, false] {
        let root = Root::new(&format!("below-bill-{owner}"));
        let (mut trial, id, template) = shop(&root);
        trial.set_owner(owner).unwrap();
        trial.render("bill").unwrap();
        trial.bill_add(id, NonZeroU32::MIN).unwrap();
        trial
            .bill_line(&row("1", "-2", "Packet", "", "qty"))
            .unwrap();
        trial.bill_crate_add(template, back("-0.5")).unwrap();
        let state = Mutex::new(trial);
        let form = |paid| header(CUSTOMER, "Synthetic Customer", paid, "Cash");
        // Two packets and half a crate of two: −₹120 − ₹50, and −3 × ₹1.49 for loading.
        let page = press(&state, form("0"), "select").unwrap();
        has_all(
            &page,
            &[
                r#"id="bill-qty-1" name="qty" inputmode="decimal" value="-2""#,
                r#"id="bill-crates-0" name="quantity" inputmode="decimal" value="-0.5""#,
                "<b>₹-120.00</b>",
                "<b>₹-50.00</b>",
                r#"<span class="muted">Items total (-3 pkt)</span><b>₹-170.00</b>"#,
                r#"<span class="muted">Loading/Delivery</span><b>₹-4.47</b>"#,
                r#"data-set="paid=-174.47">Paid Full</button>"#,
                r#"data-set="paid=-174.47">Full + Old</button>"#,
                r#"<span class="muted">Bill Amount</span><b>₹-174</b>"#,
                r#"<b>New Balance</b><b class="pos" style="font-size:18px">₹-174</b>"#,
            ],
        );
        for junk in ["-", "--5", "1-", "-1.005", "-₹x"] {
            assert_eq!(
                press(&state, form(junk), "save"),
                Err("FIELD\tpay-paid\tEnter the amount paid in rupees.".into()),
                "{junk}"
            );
        }
        let page = press(&state, form("-100"), "save").unwrap();
        has_all(&page, &["Bill #1 posted ✓"]);
        let mut trial = state.into_inner().unwrap();
        let sale = trial.local_draft(1);
        assert_eq!(
            held(&trial, sale),
            (-17_447, Some(-10_000), PaymentMode::Cash)
        );
        assert_eq!(pieces(&mut trial, id), 30 + 18);
        every_screen(&mut trial);
        has_all(
            &trial.render("sales").unwrap(),
            &[
                "2 items · -3 pkt",
                r#"<td class="num">₹-174</td>"#,
                "₹74 adv",
                "-3 pkt",
            ],
        );
        trial.set_owner(true).unwrap();
        assert_eq!(
            log(&mut trial, 1),
            ["#1 Synthetic Customer ₹-174 — returned ₹-170, paid ₹-100"]
        );
        // ₹170 given back for goods worth ₹90 to the shop.
        has_all(
            &trial.render("sales").unwrap(),
            &["(₹-100 bills · ₹0 received)", "₹-80"],
        );
    }
}

#[test]
fn a_bill_with_a_return_is_printed_shared_and_exported_with_its_sign() {
    let root = Root::new("below-print");
    let (mut trial, id, _) = shop(&root);
    trial.render("bill").unwrap();
    trial.bill_add(id, NonZeroU32::MIN).unwrap();
    trial
        .bill_line(&row("1", "-1.5", "Packet", "", "qty"))
        .unwrap();
    trial
        .bill_header(Header::new(
            CUSTOMER,
            DATE,
            Some("1.49"),
            HeaderIntent::Save,
        ))
        .unwrap();
    let sale = trial.current.as_ref().unwrap().0.id();
    trial
        .sale_prepare(&crate::billing::Terms {
            date: DATE.into(),
            paid: "-20".into(),
            mode: String::new(),
        })
        .unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    trial.sale_confirm(serial).unwrap();
    trial.refresh().unwrap();
    // −₹90 and −1.5 × ₹1.49 = −₹2.235, a half rounded up.
    assert_eq!(held(&trial, sale).0, -9_223);
    let page = trial.estimate_html(sale).unwrap();
    has_all(&page, &[">-1.5</td>", "₹-90", "₹-92.23", "₹-20"]);
    let (_, image) = trial.bill_image(sale).unwrap();
    let texts: Vec<_> = (image.ops.iter())
        .filter_map(|op| match op {
            DrawOp::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    for part in ["-1.5", "₹-90", "₹-92.23"] {
        assert!(
            texts.iter().any(|text| text.contains(part)),
            "{part}: {texts:?}"
        );
    }
    let (_, csv) = trial.export(crate::outputs::Export::SalesCsv).unwrap();
    let line = csv.lines().last().unwrap();
    assert!(
        line.starts_with("2025-04-30,1,Synthetic Customer,Cash,")
            && line.ends_with(",60,-1.5,-90,-92.23,-20,"),
        "{line}"
    );
    let (_, book) = trial.export(crate::outputs::Export::Workbook).unwrap();
    for cell in ["-1.5", "-90", "-92.23", "-20"] {
        let cell = format!(r#"<Data ss:Type="Number">{cell}</Data>"#);
        assert!(book.contains(&cell), "{cell}: {book}");
    }
}

/// DEC-040: the box follows the whole amount below zero too, and nothing less is paid out.
#[test]
fn a_walk_ins_return_pays_out_the_whole_bill_in_cash_or_online() {
    let root = Root::new("below-walk-in");
    let (mut trial, id, _) = shop(&root);
    trial.set_owner(false).unwrap();
    trial.render("bill").unwrap();
    trial.bill_add(id, NonZeroU32::MIN).unwrap();
    trial
        .bill_line(&row("1", "-1", "Packet", "", "qty"))
        .unwrap();
    let state = Mutex::new(trial);
    let form = |paid, mode| header("walk-in", "Local - Neighbor", paid, mode);
    let page = press(&state, form("0", "Cash"), "select").unwrap();
    has_all(
        &page,
        &[
            r#"name="paid" inputmode="decimal" value="-61.49""#,
            "Local - Neighbor is a walk-in bill",
        ],
    );
    press(&state, form("-61.49", "Online"), "save").unwrap();
    let mut trial = state.into_inner().unwrap();
    let sale = trial.local_draft(1);
    assert_eq!(
        held(&trial, sale),
        (-6_149, Some(-6_149), PaymentMode::Online)
    );
    assert_eq!(pieces(&mut trial, id), 36);
}

#[test]
fn one_saved_crate_comes_back_alone_with_its_money() {
    let root = Root::new("below-crate");
    let (mut trial, id, template) = shop(&root);
    trial.render("bill").unwrap();
    trial.bill_crate_add(template, NonZeroU32::MIN).unwrap();
    let live = |quantity: &str| CrateRowTerms {
        line: "0".into(),
        quantity: quantity.into(),
        rate: None,
        changed: "quantity".into(),
    };
    for refused in ["0", "-0", "-", "--1", "-0.0001"] {
        assert_eq!(
            trial.bill_crate_row_live(&live(refused)).unwrap_err(),
            crate::field_error("bill-crates-0", crate::refusals::BAD_QUANTITY),
            "{refused}"
        );
    }
    trial.bill_crate_row_live(&live("-1")).unwrap();
    let state = Mutex::new(trial);
    let mut form = header(CUSTOMER, "Synthetic Customer", "-100", "Online");
    form["loading"] = json!("0");
    let page = press(&state, form, "save").unwrap();
    has_all(&page, &["Crate bill #1 posted: -2 packets ✓"]);
    let mut trial = state.into_inner().unwrap();
    let sale = trial.local_draft(1);
    assert_eq!(
        held(&trial, sale),
        (-10_000, Some(-10_000), PaymentMode::Online)
    );
    assert_eq!(pieces(&mut trial, id), 42);
}

#[test]
fn edit_bill_turns_a_sale_into_a_return_and_the_bill_is_cancelled_and_restored() {
    let root = Root::new("below-edit");
    let (mut trial, id, _) = shop(&root);
    let sale = crate::dec039_tests::bill(
        &mut trial,
        id,
        CUSTOMER,
        &row("1", "1", "Packet", "60", "rate"),
    );
    trial
        .sale_prepare(&crate::billing::Terms {
            date: DATE.into(),
            paid: "0".into(),
            mode: String::new(),
        })
        .unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    trial.sale_confirm(serial).unwrap();
    trial.refresh().unwrap();
    assert_eq!(pieces(&mut trial, id), 24);

    trial.sale_edit_open(sale).unwrap();
    let terms = |qty: &str, paid: &str, intent: &str| {
        map(&[
            ("id", &sale.to_string()),
            ("intent", intent),
            ("qty_0", qty),
            ("paid", paid),
            ("_changed", "qty_0 paid"),
        ])
    };
    for refused in ["0", "-", "--1"] {
        assert_eq!(
            trial
                .sale_edit_save(terms(refused, "0", "save"))
                .unwrap_err(),
            crate::field_error(
                "edit-qty-0",
                "Each line needs a quantity that is not zero, with up to three decimals, and a \
                 rate in rupees. A return is below zero, such as -2."
            ),
            "{refused}"
        );
    }
    trial.sale_edit_save(terms("-0.5", "-10", "save")).unwrap();
    assert_eq!(pieces(&mut trial, id), 33);
    // −₹30 − ₹0.745, a half rounded up.
    assert_eq!(held(&trial, sale).0, -3_074);
    assert_eq!(
        log(&mut trial, 1),
        ["#1 Synthetic Customer ₹-31 — returned ₹-30, paid ₹-10"]
    );
    trial.sale_edit_open(sale).unwrap();
    has_all(
        &trial.render("sales").unwrap(),
        &[
            r#"name="qty_0" inputmode="decimal" value="-0.5""#,
            r#"data-set="paid=-30.74">Paid Full</button>"#,
            r#"data-set="paid=-30.74">Full + Old</button>"#,
            r#"name="paid" inputmode="decimal" value="-10.00""#,
        ],
    );
    trial
        .send(&alm_sync::Intent::CancelSale {
            draft: sale,
            reason: None,
        })
        .unwrap();
    assert_eq!(pieces(&mut trial, id), 30);
    trial
        .send(&alm_sync::Intent::RestoreSale { draft: sale })
        .unwrap();
    assert_eq!(pieces(&mut trial, id), 33);
    every_screen(&mut trial);
}

/// L5935: only a zero, a blank or no number at all is refused.
#[test]
fn receive_payment_gives_money_back_for_both_roles() {
    for owner in [true, false] {
        let root = Root::new(&format!("below-payment-{owner}"));
        let mut trial = Trial::open(&root.0, Some(day())).unwrap();
        trial.set_owner(owner).unwrap();
        trial.receipt_open("customers", Some(CUSTOMER)).unwrap();
        let state = Mutex::new(trial);
        let save = |amount: &str, mode: &str| {
            crate::receipts::receipt_save(
                State::for_test(&state, "receipt_save").unwrap(),
                serde_json::from_value(json!({
                    "customer": CUSTOMER, "customer_q": "Synthetic Customer", "amount": amount,
                    "mode": mode, "date": DATE, "note": "returned"
                }))
                .unwrap(),
            )
        };
        for junk in ["", "0", "-0", "-", "--5", "-1.005", "5-", "abc"] {
            assert!(save(junk, "Cash").is_err(), "{junk}");
        }
        // Whole rupees as `Math.round`: a half goes up, to −60 and to 61.
        let page = save("-60.50", "Cash").unwrap();
        has_all(&page, &["Payment of ₹-60 recorded ✓"]);
        let mut trial = state.into_inner().unwrap();
        assert_eq!(trial.posted.customer_due(CUSTOMER).minor_units(), 6_050);
        every_screen(&mut trial);
        trial.set_owner(true).unwrap();
        assert_eq!(log(&mut trial, 1), ["Synthetic Customer ₹-60 (Cash)"]);
        trial.customers.open = Some(CUSTOMER.into());
        has_all(
            &trial.render("customers").unwrap(),
            &[
                "Payment (Cash) — returned",
                r#"<td class="num pos">₹-60</td><td class="num neg">₹61</td>"#,
            ],
        );
        // The day's system figures and what was collected follow the money.
        let day = trial.posted.cashbook_day_close(Role::Owner, day()).unwrap();
        assert_eq!(
            (day.cash.minor_units(), day.online.minor_units(), day.count),
            (-6_050, 0, 1)
        );
        has_all(&trial.render("dashboard").unwrap(), &["₹-60"]);
        // With no bill open, what was given back is owed from the day it was given.
        trial.customers.open = None;
        trial.dash_detail = crate::views::DashDetail::parse("d15");
        has_all(
            &trial.render("dashboard").unwrap(),
            &[
                r#"<span class="muted">Money given back</span></td><td class="muted">30-Apr-2025</td><td class="num muted">0 days</td><td class="num" style="font-weight:700">₹61</td>"#,
            ],
        );
    }
}

#[test]
fn a_cash_book_day_takes_amounts_below_zero_for_both_roles() {
    for owner in [true, false] {
        let root = Root::new(&format!("below-cash-{owner}"));
        // A Manager closes the day it is (DEC-034).
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let now = u64::try_from(now.unwrap().as_millis()).unwrap();
        let today = alm_core::projection::shop_today(now).unwrap();
        let date = today.to_string();
        let mut trial = Trial::open(&root.0, Some(today)).unwrap();
        trial.set_owner(owner).unwrap();
        trial.cash_new().unwrap();
        for junk in ["-", "--5", "-1.005", "5-", "abc"] {
            assert_eq!(
                trial.cash_entry(entry("", &date, junk, "save")),
                Err("Cash in Hand: enter an amount in rupees, with up to two decimals.".into()),
                "{junk}"
            );
        }
        let mut form = entry("", &date, "-500", "save");
        form.goods = "-20.40".into();
        form.goods_note = "Water Sure back".into();
        trial.cash_entry(form).unwrap();
        has_all(
            &trial.render("expenses").unwrap(),
            &[
                r#"<td class="num pos">₹-500</td>"#,
                r#"<td class="muted">Water Sure back ₹-20</td>"#,
            ],
        );
        every_screen(&mut trial);
        trial.set_owner(true).unwrap();
        // Income −₹500; −₹20.40 + ₹0.50 + ₹150 spent.
        has_all(
            &trial.render("expenses").unwrap(),
            &["₹-500", "₹130", "₹-630"],
        );
        assert_eq!(
            log(&mut trial, 1),
            [format!(
                "Cash Book {} — Cash ₹-500, Goods Purchase ₹-20",
                today.display()
            )]
        );
        let id = trial.posted.cashbook().rows(Role::Owner).unwrap()[0]
            .id
            .value();
        trial.cash_edit_for_test(id);
        has_all(
            &trial.render("expenses").unwrap(),
            &[r#"name="cash" inputmode="decimal" value="-500.00""#],
        );
    }
}

#[test]
fn a_gst_invoice_takes_a_quantity_below_zero_and_prints_it() {
    let root = Root::new("below-gst");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let stock = trial.posted.product_stock(ProductId::new(2));
    trial.gst_new_form().unwrap();
    let terms = |qty: &str, rate: &str| {
        map(&[
            ("customer", "Synthetic GST Buyer"),
            ("date", DATE),
            ("item_0", "Synthetic Soda"),
            ("unit_0", "Case"),
            ("qty_0", qty),
            ("rate_0", rate),
            ("gst_0", "18"),
            ("pack_0", "5"),
            ("intent", "save"),
        ])
    };
    for (qty, rate) in [("0", "118"), ("-", "118"), ("--2", "118"), ("-2", "-118")] {
        assert!(
            trial.gst_submit(terms(qty, rate), 9).is_err(),
            "{qty} {rate}"
        );
    }
    let id = trial.gst_submit(terms("-2.5", "118"), 9).unwrap().unwrap();
    // −2.5 × ₹118 with 18% inside: −₹250 and −₹45.
    let page = trial.render("gst").unwrap();
    has_all(
        &page,
        &[
            r#">-2.5 CASE <span style="font-size:9px;color:#666">(-12.5 PCS)</span>"#,
            "-250.00",
            "-22.50",
            "-295.00",
            "INR Minus Two Hundred Ninety Five Only",
        ],
    );
    let ledger = trial.posted.gst_bill_ledger(Role::Owner).unwrap();
    let bill = ledger.bills.iter().find(|bill| bill.id == id).unwrap();
    assert_eq!(bill.lines[0].quantity, back("-2.5"));
    assert_eq!(bill.lines[0].amount, Money::from_minor_units(-29_500));
    assert_eq!(trial.posted.product_stock(ProductId::new(2)), stock);
    has_all(&trial.render("gstsales").unwrap(), &["₹-295"]);
    let logged = log(&mut trial, 1);
    assert!(logged[0].ends_with("— returned ₹-295"), "{logged:?}");
}
