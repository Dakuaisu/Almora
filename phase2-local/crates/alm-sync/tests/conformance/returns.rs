//! Amounts below zero (DEC-044): goods that come back on a bill and money given back.
use alm_core::confirmation::{ConfirmationFixture, EditedCrate, EditedLine, PaymentMode, WALK_IN};

use super::*;

fn bill(w: &World, draft: u64, quantities: &[&str]) -> Intent {
    let lines = quantities.iter();
    let lines = lines.map(|text| (part_line(BOX, text), 10_001)).collect();
    part_sale(w, draft, lines, vec![])
}

fn cancel(draft: u64) -> Intent {
    Intent::CancelSale {
        draft: DraftId::new(draft),
        reason: None,
    }
}

fn restore(draft: u64) -> Intent {
    Intent::RestoreSale {
        draft: DraftId::new(draft),
    }
}

fn cost(s: &ProjectionSnapshot, draft: u64) -> i64 {
    book_sale(s, draft).cost.unwrap().minor_units()
}

/// `(pieces, paise a packet)` a bill took beyond the lots.
fn shorts(s: &ProjectionSnapshot, draft: u64) -> Vec<(u32, i64)> {
    let sale = book_sale(s, draft);
    let shorts = sale.shorts.iter();
    shorts
        .map(|x| (x.piece_qty, x.unit_cost.minor_units()))
        .collect()
}

/// The amount and words of the newest `kind` in the activity log.
fn logged(s: &ProjectionSnapshot, kind: &str) -> (Option<i64>, String) {
    let log = &s.owner.as_ref().unwrap().book.activity;
    let row = log.iter().rfind(|row| row.kind == kind).unwrap();
    (row.amount.map(Money::minor_units), row.detail.clone())
}

fn total(outcome: Outcome) -> (i64, i64) {
    match outcome {
        Outcome::Sale(receipt) => (receipt.quantity, receipt.total.minor_units()),
        other => panic!("a sale, got {other:?}"),
    }
}

/// Refused with nothing changed, whatever the words.
fn not_taken<A: SalesAuthority>(a: &mut A, tag: &str, intent: &Intent) {
    let before = state(a);
    let error = a
        .submit(Role::Owner, &req("back-refused", tag), intent)
        .expect_err(tag);
    assert!(error.is_definite(), "{tag}: {error:?}");
    assert_eq!(state(a), before, "{tag}: a refusal left an effect");
}

/// A sale and a return on one bill, then a return alone: posted, its goods sold again, cancelled,
/// restored, edited into a sale and back; the purchase order it filled again deleted; at last more
/// than was ever sold. No other bill's cost moves.
pub fn goods_that_come_back<A: SalesAuthority>(a: &mut A) {
    // Lots of 6 pieces at ₹2 and 48 at ₹3.
    let w = part_stock(a);
    let rate_below = part_line(BOX, "-1").with_rate(Some(money(-1)));
    let rate_below = part_sale(&w, 322, vec![(rate_below, -1)], vec![]);
    let stale = part_sale(&w, 322, vec![(part_line(BOX, "-1"), 10_002)], vec![]);
    let outcome = exercise(
        a,
        "back-both",
        &bill(&w, 321, &["2", "-1"]),
        &bill(&w, 321, &["2", "-2"]),
        Some(&stale),
        Some(&rate_below),
        |s| sale_of(s, 321).is_some() && pieces(s, BOX) == (30, vec![0, 30]),
    );
    assert_eq!(total(outcome), (1, 10_001 + 149));
    let (_, s) = state(a);
    assert_eq!(taken(&book_sale(&s, 321)), [(0, 6), (0, 42), (1, -24)]);
    assert_eq!(cost(&s, 321), 6 * 200 + 42 * 300 - 24 * 300);
    let words = (Some(10_150), "returned ₹-100".to_owned());
    assert_eq!(logged(&s, "bill-save"), words);

    let outcome = exercise(
        a,
        "back",
        &bill(&w, 322, &["-1"]),
        &bill(&w, 322, &["1"]),
        None,
        Some(&bill(&w, 322, &["-1", "0"])),
        |s| sale_of(s, 322).is_some() && pieces(s, BOX) == (54, vec![6, 48]),
    );
    assert_eq!(total(outcome), (-1, -10_150));
    let (_, s) = state(a);
    assert_eq!(taken(&book_sale(&s, 322)), [(0, -6), (0, -18)]);
    assert_eq!(cost(&s, 322), -(6 * 200 + 18 * 300));
    let manager = a.pull(Role::Manager, None).unwrap().snapshot.unwrap();
    assert!(manager.owner.is_none(), "a Manager pulls no Owner values");
    let seen = manager.manager.unwrap().book.sales;
    let seen = seen.iter().find(|x| x.draft == DraftId::new(322)).unwrap();
    assert_eq!((seen.lines[0].quantity, seen.cost), (q("-1"), None));

    // What came back is sold again, and then the return is cancelled.
    setup(a, "back", "again", &bill(&w, 323, &["2"]));
    let sold_again = 6 * 200 + 42 * 300;
    setup(a, "back", "cancel", &cancel(322));
    let (_, s) = state(a);
    assert_eq!(pieces(&s, BOX), (-18, vec![0, 0]));
    // Six pieces of the first lot and twelve of the second: a line has one shortage, at the rate
    // it began with.
    assert_eq!(shorts(&s, 323), [(18, 4_800)]);
    assert_eq!((cost(&s, 322), cost(&s, 323)), (-6_600, sold_again));
    setup(a, "back", "restore", &restore(322));
    let (_, s) = state(a);
    assert_eq!(pieces(&s, BOX), (6, vec![0, 6]));
    assert!(shorts(&s, 323).is_empty());
    assert_eq!((cost(&s, 322), cost(&s, 323)), (-6_600, sold_again));

    // Half as much, then a sale of half a packet, then two packets back: at ₹66 a packet still.
    for (tag, quantity, amount, stock, frozen) in [
        ("less", "-0.5", -5_000 - 74, -6, -3_300),
        ("sale", "0.5", 5_001 + 75, -30, 3_300),
        ("more", "-2", -20_002 - 298, 30, -13_200),
    ] {
        let revision = book_sale(&state(a).1, 322).edits;
        let line = EditedLine {
            keep: Some(0),
            line: part_line(BOX, quantity),
            price: money(10_001),
        };
        let edit = part_edit(&w, 322, revision, vec![line], vec![]);
        let outcome = a.submit(Role::Manager, &req("back-edit", tag), &edit);
        assert_eq!(total(outcome.unwrap()).1, amount, "{tag}");
        let (_, s) = state(a);
        assert_eq!(pieces(&s, BOX).0, stock, "{tag}");
        assert_eq!((cost(&s, 322), cost(&s, 323)), (frozen, sold_again));
    }
    let words = (Some(-20_300), "returned ₹-200".to_owned());
    assert_eq!(logged(&state(a).1, "bill-edit"), words);
    assert!(shorts(&state(a).1, 323).is_empty());

    // An earlier app's edit names whole packets sold: it cannot say which came back.
    let earlier = |draft: u64, lines: usize| Intent::EditSale {
        draft: DraftId::new(draft),
        lines: vec![(1, 10_001); lines],
    };
    not_taken(a, "earlier-both", &earlier(321, 2));
    not_taken(a, "earlier", &earlier(322, 1));

    let (_, s) = state(a);
    let orders = &s.owner.as_ref().unwrap().book.purchasing.orders;
    let order = orders.last().unwrap();
    let delete = Intent::DeletePurchaseOrder {
        po: order.id,
        edits: order.edits,
    };
    let costs = [321, 322, 323].map(|draft| cost(&s, draft));
    setup(a, "back", "delete-order", &delete);
    let (_, s) = state(a);
    assert_eq!(pieces(&s, BOX).0, 30 - 54);
    assert_eq!([321, 322, 323].map(|draft| cost(&s, draft)), costs);
    setup(a, "back", "cancel-late", &cancel(322));
    assert_eq!(pieces(&state(a).1, BOX).0, 30 - 54 - 48);

    let five = part_sale(&w, 324, vec![(part_line(FIVE, "-2"), 5_500)], vec![]);
    setup(a, "back", "never-sold", &five);
    let (_, s) = state(a);
    assert_eq!(pieces(&s, FIVE), (10, vec![10]), "a lot of its own");
    assert_eq!(cost(&s, 324), -2 * 3_000, "at the last buy price");
    setup(a, "back", "never-sold-cancel", &cancel(324));
    assert_eq!(pieces(&state(a).1, FIVE), (0, vec![0]));
}

/// Half a packet, half a crate and half a saved crate come back in whole pieces, each amount and
/// the loading rounded once, a half up; one that splits a piece is refused as a sale of it is.
pub fn parts_that_come_back<A: SalesAuthority>(a: &mut A) {
    use alm_core::SaleUnit::{Case, Piece};
    let w = part_stock(a);
    setup(a, "back-part", "sold", &bill(&w, 331, &["2.25"]));
    let half = |quantity: &str| bill(&w, 332, &[quantity]);
    let outcome = exercise(
        a,
        "back-part",
        &half("-0.5"),
        &half("0.5"),
        None,
        Some(&half("-0.01")),
        |s| sale_of(s, 332).is_some() && pieces(s, BOX) == (12, vec![0, 12]),
    );
    // −₹50.005 → −₹50 and −₹0.745 → −₹0.74.
    assert_eq!(total(outcome), (0, -5_000 - 74));
    assert_eq!(cost(&state(a).1, 332), -12 * 300);
    refused(a, "back", &bill(&w, 333, &["-0.01"]), SPLIT_BOX);
    let five = part_sale(&w, 333, vec![(part_line(FIVE, "-0.5"), 5_500)], vec![]);
    refused(a, "back-five", &five, SPLIT_FIVE);
    let piece = part_line(BOX, "-1.5").with_unit(Piece);
    let piece = piece.with_rate(Some(money(500)));
    let piece = part_sale(&w, 333, vec![(piece, 500)], vec![]);
    refused(a, "back-piece", &piece, PART_PIECE);

    let contents = [(BOX, "1", Case), (BOX, "6", Piece)];
    let row = |quantity: &str| part_row(quantity, &contents);
    let crates = |draft: u64, quantity: &str| part_sale(&w, draft, vec![], vec![row(quantity)]);
    let outcome = exercise(
        a,
        "back-crate",
        &crates(333, "-0.5"),
        &crates(333, "0.5"),
        None,
        Some(&crates(333, "0")),
        |s| sale_of(s, 333).is_some() && pieces(s, BOX) == (27, vec![0, 27]),
    );
    // −₹100.505 → −₹100.50, and −0.625 packets at ₹1.49 → −₹0.93.
    assert_eq!(total(outcome).1, -10_050 - 93);
    let (_, s) = state(a);
    let back = book_sale(&s, 333);
    assert_eq!(back.crate_rows[0].quantity, q("-0.5"));
    assert_eq!(taken(&back), [(0, -12), (1, -3)]);
    assert_eq!(cost(&s, 333), -15 * 300);
    let words = (Some(-10_143), "returned ₹-100".to_owned());
    assert_eq!(logged(&s, "bill-save"), words);
    refused(a, "back-crate", &crates(334, "-0.01"), SPLIT_BOX);
    let rate_below = row("-1").with_price("Conformance Party".into(), money(-1));
    let rate_below = part_sale(&w, 334, vec![], vec![rate_below]);
    not_taken(a, "crate-rate", &rate_below);

    let whole = EditedCrate {
        keep: Some(0),
        row: row("-1"),
    };
    let whole = part_edit(&w, 333, 0, vec![], vec![whole]);
    let outcome = setup(a, "back-crate", "edit", &whole);
    assert_eq!(total(outcome).1, -20_101 - 186);
    assert_eq!(pieces(&state(a).1, BOX), (42, vec![0, 42]));
    setup(a, "back-crate", "cancel", &cancel(333));
    assert_eq!(pieces(&state(a).1, BOX), (12, vec![0, 12]));
    setup(a, "back-crate", "restore", &restore(333));
    let (_, s) = state(a);
    assert_eq!(pieces(&s, BOX), (42, vec![0, 42]));
    assert_eq!(cost(&s, 333), -30 * 300);

    let components = vec![(BOX, q("0.5"), false), (BOX, q("6"), true)];
    let template = Intent::SaveCrate(CrateTerms {
        id: None,
        name: "Conformance Returned".into(),
        price: money(12_001),
        components: components.clone(),
    });
    let template = created(setup(a, "back-crate", "save", &template));
    let sell = |quantity: &str, paid: i64| {
        Intent::SellCrate(alm_sync::CrateSale {
            draft: DraftId::new(334),
            template,
            quantity: q(quantity),
            customer: w.customer.clone(),
            date: day(),
            paid: money(paid),
            rate: money(12_001),
            components: components.clone(),
            mode: PaymentMode::Online,
            note: String::new(),
        })
    };
    not_taken(a, "saved-none", &sell("0", 0));
    let half = sell("-0.5", -6_000);
    let outcome = a.submit(Role::Manager, &req("back-crate", "sell"), &half);
    assert_eq!(total(outcome.unwrap()).1, -6_000, "−₹60.005 → −₹60");
    let (_, s) = state(a);
    // Six fill the second lot; the other three go back into the first.
    assert_eq!(pieces(&s, BOX), (51, vec![3, 48]));
    let words = (Some(-6_000), "returned ₹-60, paid ₹-60".to_owned());
    assert_eq!(logged(&s, "bill-save"), words);
}

/// Cash and online of the day's drawer from a role's own pulled book, and what the customer owes.
fn drawer<A: SalesAuthority>(a: &A, role: Role, customer: &str) -> (i64, i64, i64) {
    let snapshot = a.pull(role, None).unwrap().snapshot.unwrap();
    let owed = snapshot.customers.iter().find(|c| c.id == customer);
    let owed = owed.unwrap().balance.minor_units();
    let book = match role {
        Role::Owner => snapshot.owner.unwrap().book,
        Role::Manager => snapshot.manager.unwrap().book,
    };
    let (shop, _) = ConfirmationFixture::from_owner_book(&book).unwrap();
    let close = shop.cashbook_day_close(role, day()).unwrap();
    (close.cash.minor_units(), close.online.minor_units(), owed)
}

/// Money given back lowers the drawer it left and what the customer has paid: on a bill in each
/// mode, as a payment, and to a walk-in, who is paid out in full in cash or online.
pub fn money_given_back<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let sell = w.sell.minor_units();
    let paying = |draft: u64, paid: i64, mode: PaymentMode, walk_in: bool| {
        let line = (part_line(w.product, "-1"), sell);
        let Intent::PostSale(mut sale) = part_sale(&w, draft, vec![line], vec![]) else {
            unreachable!("a sale")
        };
        sale.draft = sale.draft.with_loading_rate(money(0));
        if walk_in {
            sale.draft = sale
                .draft
                .with_customer(DraftCustomer::Typed(WALK_IN.into()));
        }
        (sale.paid, sale.mode) = (money(paid), mode);
        Intent::PostSale(sale)
    };
    let (mut cash, mut online, mut owed) = drawer(a, Role::Owner, &w.customer.0);
    for (draft, mode, paid) in [
        (341, PaymentMode::Cash, -sell),
        (342, PaymentMode::Online, -2_000),
        // A label: what is paid on it is cash. More than the goods were worth is given back.
        (343, PaymentMode::Credit, -sell - 500),
    ] {
        let good = paying(draft, paid, mode, false);
        let other = paying(draft, paid - 1, mode, false);
        let invalid = refused_terms(good.clone());
        let case = format!("money-{draft}");
        let outcome = exercise(a, &case, &good, &other, None, Some(&invalid), |s| {
            sale_of(s, draft).is_some_and(|sale| sale.mode == mode)
        });
        assert_eq!(total(outcome), (-1, -sell));
        if mode == PaymentMode::Online {
            online += paid;
        } else {
            cash += paid;
        }
        owed += -sell - paid;
        for role in [Role::Owner, Role::Manager] {
            assert_eq!(drawer(a, role, &w.customer.0), (cash, online, owed));
        }
    }
    setup(a, "money", "cancel", &cancel(342));
    let now = drawer(a, Role::Owner, &w.customer.0);
    assert_eq!(now, (cash, online + 2_000, owed + sell - 2_000));
    setup(a, "money", "restore", &restore(342));
    let now = drawer(a, Role::Owner, &w.customer.0);
    assert_eq!(now, (cash, online, owed));

    for (tag, paid, mode) in [
        ("walk-in-credit", -sell, PaymentMode::Credit),
        ("walk-in-part", 1 - sell, PaymentMode::Cash),
        ("walk-in-none", 0, PaymentMode::Cash),
        ("walk-in-over", -sell - 1, PaymentMode::Online),
    ] {
        not_taken(a, tag, &paying(344, paid, mode, true));
    }
    let walk_in = |draft, mode| paying(draft, -sell, mode, true);
    let paid_out = walk_in(344, PaymentMode::Cash);
    setup(a, "money", "walk-in-cash", &paid_out);
    let paid_out = walk_in(345, PaymentMode::Online);
    setup(a, "money", "walk-in-online", &paid_out);
    (cash, online) = (cash - sell, online - sell);
    let now = drawer(a, Role::Manager, &w.customer.0);
    assert_eq!(now, (cash, online, owed), "a walk-in moves no balance");

    let receipt = |amount: i64, online: bool| Intent::RecordReceipt {
        customer: w.customer.0.clone(),
        date: day(),
        amount: money(amount),
        online,
        note: String::new(),
    };
    let receipts = state(a).1.receipts.len();
    exercise(
        a,
        "money-payment",
        &receipt(-1_550, false),
        &receipt(1_550, false),
        None,
        Some(&receipt(0, false)),
        |s| s.receipts.len() == receipts + 1,
    );
    let words = (Some(-1_550), "Cash".to_owned());
    assert_eq!(logged(&state(a).1, "payment"), words);
    setup(a, "money", "payment-online", &receipt(-700, true));
    for role in [Role::Owner, Role::Manager] {
        let now = drawer(a, role, &w.customer.0);
        assert_eq!(now, (cash - 1_550, online - 700, owed + 2_250));
    }
}

/// A Cash Book day keeps each amount below zero, and only such a day is in the activity log.
pub fn cash_day_below_zero<A: SalesAuthority>(a: &mut A) {
    let days = state(a).1.cash_days.len();
    let save = |id: Option<u64>, amounts: CashBookAmounts| Intent::SaveCashDay {
        id,
        date: day(),
        amounts,
        notes: None,
    };
    let below = CashBookAmounts {
        goods: money(-150),
        misc: money(300),
        ..cash(-50_000)
    };
    exercise(
        a,
        "day-below",
        &save(None, below),
        &save(None, cash(50_000)),
        None,
        Some(&save(Some(999_999), below)),
        |s| s.cash_days.len() == days + 1,
    );
    let (_, s) = state(a);
    let row = s.cash_days.last().unwrap();
    assert_eq!(row.amounts, below);
    let words = "Cash ₹-500, Goods Purchase ₹-1".to_owned();
    assert_eq!(logged(&s, "cash-day"), (None, words));
    let entries = |s: &ProjectionSnapshot| s.owner.as_ref().unwrap().book.activity.len();
    let before = entries(&s);
    setup(a, "day-below", "corrected", &save(Some(row.id), cash(900)));
    assert_eq!(entries(&state(a).1), before);
}

/// A GST line below zero is kept as typed, its amount to the paisa and a half up; a rate below
/// zero and a part piece are refused.
pub fn gst_goods_that_come_back<A: SalesAuthority>(a: &mut A) {
    let number = a
        .allocate_gst_number(Role::Owner, &gst_bill_key(62))
        .unwrap();
    let bill = |unit: GstUnit, quantity: &str, rate: i64, amount: i64| {
        let text = gst_bill_priced(62, number, "Returning Buyer", 1_001);
        let mut bill = GstBill::from_record_text(&text).unwrap();
        let line = &mut bill.lines[0];
        (line.unit, line.quantity) = (unit, q(quantity));
        (line.inclusive_rate, line.amount) = (money(rate), money(amount));
        Intent::SaveReviewedGstBill {
            bill: bill.to_record_text().unwrap(),
            previous: None,
        }
    };
    for (tag, bad) in [
        ("rate", bill(GstUnit::Case, "-1", -1_001, 1_001)),
        ("none", bill(GstUnit::Case, "0", 1_001, 0)),
    ] {
        refused_gst(a, &format!("back-{tag}"), &bad, "");
    }
    let piece = bill(GstUnit::Piece, "-1.5", 1_001, -1_501);
    let words = "A quantity of pieces must be a whole number";
    refused_gst(a, "back-piece", &piece, words);
    let good = bill(GstUnit::Case, "-2.5", 1_001, -2_502);
    setup(a, "gst-back", "save", &good);
    let (_, s) = state(a);
    let bills = &s.owner.as_ref().unwrap().book.gst_bills;
    let saved = bills.iter().find(|bill| bill.id.0 == 62).unwrap();
    let line = &saved.lines[0];
    assert_eq!((line.quantity, line.amount), (q("-2.5"), money(-2_502)));
    let words = (None, "returned ₹-25".to_owned());
    assert_eq!(logged(&s, "gst-save"), words);
}

pub const LEGACY_RETURNS: &[u8] = include_bytes!("../../../alm-core/tests/legacy/returns.json");

/// A part of a packet that came back is imported as it is; the app before this one sets it aside,
/// and its plan is still taken.
pub fn import_legacy_returns<A: SalesAuthority>(a: &mut A) {
    use alm_core::legacy::import::{PlannedQuarantine, is_canonical, plan_file};
    exercise(
        a,
        "legacyreturns",
        &legacy_plan(LEGACY_RETURNS),
        &legacy_plan(LEGACY_A),
        None,
        None,
        |s| !legacy(s).records.is_empty(),
    );
    let taken = |a: &A, kind: &str, id: &str| {
        let records = legacy(&state(a).1).records.into_iter();
        let mut records = records.filter(|r| r.kind == kind);
        let record = records.find(|r| r.legacy_id == id);
        record.map(|r| r.body["items"][0]["qty"].clone())
    };
    assert_eq!(taken(a, "sale", "s1"), Some("-0.5".into()));
    assert_eq!(taken(a, "sale", "s2"), Some("-0.5".into()));
    assert_eq!(taken(a, "gst_bill", "t1"), Some("-2.5".into()));
    for aside in ["s3", "s4"] {
        assert_eq!(taken(a, "sale", aside), None);
    }

    let file = br#"{"meta":{"schema":3,"name":"Synthetic Return Shop"},"products":[],
        "gstBills":[{"id":"back","no":1,"items":[{"item":"Synthetic Block","unit":"Case","qty":-2.5}]}]}"#;
    let (_, plan) = plan_file(file).unwrap();
    let mut earlier = plan.clone();
    earlier.version = "legacy-map-3".into();
    let back = earlier.records.iter().position(|r| r.legacy_id == "back");
    let back = earlier.records.remove(back.unwrap());
    earlier.quarantine.push(PlannedQuarantine {
        kind: back.kind,
        legacy_id: back.legacy_id,
        reason: "qty -2.5 is not a quantity with up to three decimals".into(),
        source: back.source,
    });
    assert!(is_canonical(&earlier));
    let earlier = Intent::ImportLegacy(Box::new(earlier));
    setup(a, "legacyreturns", "earlier", &earlier);
    assert_eq!(taken(a, "gst_bill", "back"), None);
    let now = Intent::ImportLegacy(Box::new(plan));
    setup(a, "legacyreturns", "now", &now);
    assert_eq!(taken(a, "gst_bill", "back"), Some("-2.5".into()));
}
