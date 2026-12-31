//! Amounts below zero (DEC-044), step by step through both authorities.
use alm_core::confirmation::{
    BillEdit, EditedCrate, EditedLine, GstBill, GstUnit, PaymentMode, WALK_IN,
};
use alm_core::{DraftId, DraftLine, ProductId, Quantity, Role};
use alm_sync::{Intent, Outcome};

use super::Pair;
use super::script::{
    Bill, CUSTOMER, Component, For, LIME, cash_day, count, day, on_hand, paid_in, part_purchase,
    part_receive, part_sale, product_pack, receipt, rs,
};
use crate::conformance;

/// 24 pieces to a packet, and 5.
const BOX: u64 = 9;
const FIVE: u64 = 10;
const BOXED: &str = "Synthetic Box";
const DATE: &str = "2025-07-04";

fn q(text: &str) -> Quantity {
    Quantity::parse_signed(text).unwrap()
}

fn created(outcome: Option<Outcome>) -> u64 {
    match outcome {
        Some(Outcome::Created(id)) => id,
        other => panic!("expected a created ID, got {other:?}"),
    }
}

/// `run`, taken by both.
fn taken(p: &mut Pair, role: Role, step: &str, intent: &Intent) {
    assert!(p.run(role, step, intent).is_some(), "{step}");
}

fn refused(p: &mut Pair, step: &str, intent: &Intent) {
    assert!(p.owner(step, intent).is_none(), "{step}");
}

fn pieces(p: &Pair) -> [i64; 2] {
    let book = p.core().owner.unwrap().book;
    [BOX, FIVE].map(|id| {
        let row = book.products.iter().find(|x| x.id == id).unwrap();
        row.piece_qty
    })
}

fn bill(draft: u64) -> Bill<'static> {
    Bill {
        draft,
        to: For::Customer(CUSTOMER),
        lines: &[],
        date: DATE,
        paid: 0,
        loading: 149,
    }
}

fn sale(p: &Pair, draft: u64, lines: &[(u64, &str)]) -> Intent {
    let lines: Vec<_> = lines.iter().map(|&(id, text)| (id, q(text))).collect();
    part_sale(&p.core(), &bill(draft), &lines, &[])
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

/// The bill as Edit Bill opens it, its first line or its first crate row in another quantity.
fn edit(p: &Pair, draft: u64, line: Option<&str>, crates: Option<&str>) -> BillEdit {
    let shop = p.local.fixture();
    let id = DraftId::new(draft);
    let (review, receipt) = shop.current_sale(Role::Owner, id).unwrap();
    let posted = review.draft();
    let mut lines: Vec<EditedLine> = (posted.lines().iter().zip(review.unit_prices()))
        .enumerate()
        .map(|(index, (line, price))| EditedLine {
            keep: Some(index),
            line: *line,
            price: *price,
        })
        .collect();
    if let Some(cases) = line {
        lines[0].line = DraftLine::new(lines[0].line.product_id(), q(cases));
    }
    let mut rows: Vec<EditedCrate> = (posted.crate_rows().iter().enumerate())
        .map(|(index, row)| EditedCrate {
            keep: Some(index),
            row: row.clone(),
        })
        .collect();
    if let Some(count) = crates {
        rows[0].row = rows[0].row.with_quantity(q(count));
    }
    BillEdit {
        revision: shop.sale_revision(Role::Owner, id).unwrap(),
        customer: posted.customer().clone(),
        date: posted.bill_date().unwrap(),
        mode: review.mode(),
        paid: receipt.received.unwrap(),
        loading_rate: review.loading_rate(),
        lines,
        crates: rows,
        note: None,
    }
}

fn save(draft: u64, edit: BillEdit) -> Intent {
    Intent::EditBill {
        draft: DraftId::new(draft),
        edit: Box::new(edit),
    }
}

pub fn scenario(mut p: Pair) {
    let po = goods(&mut p);
    bills(&mut p);
    crates(&mut p);
    shortages(&mut p);
    let edits = {
        let book = p.core().owner.unwrap().book;
        let order = book.purchasing.orders.iter().find(|o| o.id == po);
        order.unwrap().edits
    };
    let delete = Intent::DeletePurchaseOrder { po, edits };
    taken(&mut p, Role::Owner, "delete the order", &delete);
    for (step, intent) in [
        ("cancel after it", cancel(2)),
        ("cancel the crates after it", cancel(4)),
        ("restore after it", restore(2)),
        ("restore the crates after it", restore(4)),
    ] {
        taken(&mut p, Role::Owner, step, &intent);
    }
    counted(&mut p);
    money(&mut p);
    gst(&mut p);
    let old = conformance::legacy_plan(conformance::returns::LEGACY_RETURNS);
    taken(&mut p, Role::Owner, "an old backup with returns", &old);
    p.finish();
}

/// 54 pieces of the box in lots of 6 and 48 at two rates, and 5 of the other.
fn goods(p: &mut Pair) -> u64 {
    p.owner("a pack of 24", &product_pack(BOX, true, BOXED, 10_001, 24));
    let five = "Synthetic Five";
    p.owner("a pack of 5", &product_pack(FIVE, true, five, 5_500, 5));
    let order = [
        (BOXED, Some(BOX), q("2.25"), 4_801),
        (five, Some(FIVE), q("1"), 2_601),
    ];
    let order = part_purchase("Synthetic Wholesale", "2025-07-01", &order);
    let po = created(p.owner("po", &order));
    for lines in [[("0.25", 0), ("0", 0)], [("2", 7_200), ("1", 0)]] {
        let lines = lines.map(|(cases, rate)| (q(cases), rate));
        let core = p.core();
        let goods = part_receive(&core, po, Some("2025-07-02"), "2025-07-02", &lines);
        taken(p, Role::Owner, "receive", &goods);
    }
    assert_eq!(pieces(p), [54, 5]);
    po
}

/// A sale and a return of one product; a return alone, sold again, then cancelled, restored and
/// edited both ways; more than was ever sold.
fn bills(p: &mut Pair) {
    let (owner, manager) = (Role::Owner, Role::Manager);
    let both = sale(p, 1, &[(BOX, "2"), (BOX, "-1")]);
    taken(p, manager, "a sale and a return", &both);
    let alone = sale(p, 2, &[(BOX, "-1")]);
    taken(p, owner, "a return alone", &alone);
    assert_eq!(pieces(p), [54, 5]);
    let again = sale(p, 3, &[(BOX, "2.25"), (FIVE, "-1.2")]);
    taken(p, manager, "sold again, and more than was sold", &again);
    for (role, step, intent, after) in [
        (manager, "cancel the return", cancel(2), [-24, 11]),
        (owner, "restore it", restore(2), [0, 11]),
        (manager, "cancel the later bill", cancel(3), [54, 5]),
        (owner, "restore the later bill", restore(3), [0, 11]),
    ] {
        taken(p, role, step, &intent);
        assert_eq!(pieces(p), after, "{step}");
    }
    for (role, step, quantity, after) in [
        (manager, "half a packet back", "-0.5", -12),
        (owner, "a sale instead", "1.5", -60),
        (manager, "and three back", "-3", 48),
    ] {
        let edited = save(2, edit(p, 2, Some(quantity), None));
        taken(p, role, step, &edited);
        assert_eq!(pieces(p), [after, 11], "{step}");
    }
    let mut dropped = edit(p, 1, None, None);
    dropped.lines.remove(1);
    dropped.lines.push(EditedLine {
        keep: None,
        line: DraftLine::new(ProductId::new(FIVE), q("-0.4")),
        price: rs(5_500),
    });
    taken(p, owner, "one return for another", &save(1, dropped));
    assert_eq!(pieces(p), [24, 13]);

    refused(p, "a line of none", &sale(p, 90, &[(BOX, "0")]));
    let split = sale(p, 90, &[(FIVE, "-0.5")]);
    refused(p, "a return that splits a piece", &split);
    let split = save(2, edit(p, 2, Some("-0.01"), None));
    refused(p, "an edit that splits a piece", &split);
    let mut rate = edit(p, 2, None, None);
    rate.lines[0].price = rs(-1);
    refused(p, "a rate below zero", &save(2, rate));
    let mut loading = edit(p, 2, None, None);
    loading.loading_rate = rs(-1);
    refused(p, "a loading rate below zero", &save(2, loading));
    let earlier = Intent::EditSale {
        draft: DraftId::new(2),
        lines: vec![(1, 10_001)],
    };
    refused(p, "an earlier app's edit of a return", &earlier);
}

/// Half a crate and half a saved crate come back.
fn crates(p: &mut Pair) {
    let contents: [Component; 3] = [
        (BOX, q("1"), false),
        (FIVE, q("2"), false),
        (BOX, q("6"), true),
    ];
    let start = pieces(p);
    let party = |p: &Pair, draft: u64, rate: i64, crates: &str| {
        let row = (Some("Synthetic Party"), rate, q(crates), &contents[..]);
        part_sale(&p.core(), &bill(draft), &[], &[row])
    };
    refused(p, "no crate", &party(p, 90, 20_101, "0"));
    let rate_below = party(p, 90, -1, "-1");
    refused(p, "a crate rate below zero", &rate_below);
    let half = party(p, 4, 20_101, "-0.5");
    taken(p, Role::Manager, "half a crate back", &half);
    let moved = |halves: i64| [start[0] + 15 * halves, start[1] + 5 * halves];
    assert_eq!(pieces(p), moved(1));
    for (crates, halves) in [("-1.5", 3), ("0.5", -1), ("-1", 2)] {
        let edited = save(4, edit(p, 4, None, Some(crates)));
        taken(p, Role::Manager, "other crates", &edited);
        assert_eq!(pieces(p), moved(halves), "{crates}");
    }
    taken(p, Role::Manager, "cancel the crates", &cancel(4));
    assert_eq!(pieces(p), start);
    taken(p, Role::Owner, "restore the crates", &restore(4));
    assert_eq!(pieces(p), moved(2));

    let components = vec![(BOX, q("0.5"), false), (BOX, q("6"), true)];
    let saved = Intent::SaveCrate(alm_sync::CrateTerms {
        id: None,
        name: "Synthetic Half".into(),
        price: rs(12_001),
        components: components.clone(),
    });
    let template = created(p.owner("a saved crate", &saved));
    let sell = |draft: u64, crates: &str| {
        Intent::SellCrate(alm_sync::CrateSale {
            draft: DraftId::new(draft),
            template,
            quantity: q(crates),
            customer: (CUSTOMER.0.into(), CUSTOMER.1.into()),
            date: day(DATE),
            paid: rs(-6_000),
            rate: rs(12_001),
            components: components.clone(),
            mode: PaymentMode::Online,
            note: String::new(),
        })
    };
    refused(p, "no saved crate", &sell(90, "0"));
    taken(p, Role::Manager, "half a saved crate", &sell(5, "-0.5"));
    assert_eq!(pieces(p), [moved(2)[0] + 9, moved(2)[1]]);
}

/// A return covers what two bills are short at two buy prices, and leaves again.
fn shortages(p: &mut Pair) {
    let held = pieces(p)[0];
    let short = |packets: i64| Quantity::from_thousandths(packets * 1_000);
    let all = held.div_euclid(24) + 2;
    let core = p.core();
    let first = part_sale(&core, &bill(6), &[(BOX, short(all))], &[]);
    taken(p, Role::Manager, "beyond the stock", &first);
    let after = held - all * 24;
    let order = [(BOXED, Some(BOX), q("0.25"), 9_600)];
    let order = part_purchase("Synthetic Wholesale", "2025-07-05", &order);
    let po = created(p.owner("a dearer order", &order));
    let core = p.core();
    let lines = [(q("0.25"), 9_600)];
    let dearer = part_receive(&core, po, Some("2025-07-05"), "2025-07-05", &lines);
    taken(p, Role::Owner, "a dearer buy price", &dearer);
    let next = sale(p, 7, &[(BOX, "1")]);
    taken(p, Role::Owner, "short at that price", &next);
    let after = after + 6 - 24;
    assert_eq!(pieces(p)[0], after);
    let back = sale(p, 8, &[(BOX, "-4"), (BOX, "0.5"), (BOX, "-0.25")]);
    taken(p, Role::Manager, "both covered, and some left", &back);
    assert_eq!(pieces(p)[0], after + 90);
    taken(p, Role::Manager, "cancel what covered them", &cancel(8));
    assert_eq!(pieces(p)[0], after);
    taken(p, Role::Owner, "and restore it", &restore(8));
    let less = save(8, edit(p, 8, Some("-0.5"), None));
    taken(p, Role::Manager, "or less of it", &less);
    assert_eq!(pieces(p)[0], after + 6);
}

/// A count takes what came back; its return is cancelled all the same.
fn counted(p: &mut Pair) {
    let back = sale(p, 9, &[(LIME, "-3")]);
    taken(p, Role::Owner, "three back", &back);
    let core = p.core();
    let none = count(&core, LIME, 0, None, DATE);
    taken(p, Role::Manager, "count to zero", &none);
    taken(p, Role::Manager, "the return cancelled", &cancel(9));
    assert_eq!(on_hand(&p.core(), LIME), -3);
    taken(p, Role::Owner, "and restored", &restore(9));
    assert_eq!(on_hand(&p.core(), LIME), 0);
}

/// Money given back: on a bill in each mode, to a walk-in, as payments and in the Cash Book.
fn money(p: &mut Pair) {
    let (owner, manager) = (Role::Owner, Role::Manager);
    let paying = |p: &Pair, draft: u64, paid: i64, mode: PaymentMode, walk_in: bool| {
        let customer = For::Customer(CUSTOMER);
        let bill = Bill {
            to: if walk_in {
                For::Typed(WALK_IN)
            } else {
                customer
            },
            paid,
            loading: 0,
            ..bill(draft)
        };
        paid_in(part_sale(&p.core(), &bill, &[(BOX, q("-1"))], &[]), mode)
    };
    let (cash, online) = (PaymentMode::Cash, PaymentMode::Online);
    for (draft, paid, mode) in [
        (10, -10_001, cash),
        (11, -4_000, online),
        (12, -10_050, PaymentMode::Credit),
    ] {
        let given = paying(p, draft, paid, mode, false);
        taken(p, manager, "money given back on a bill", &given);
    }
    let mut less = edit(p, 11, None, None);
    (less.paid, less.mode) = (rs(-2_050), cash);
    taken(p, manager, "less of it, in cash", &save(11, less));
    for (paid, mode) in [
        (0, cash),
        (-10_000, online),
        (-10_002, cash),
        (-10_001, PaymentMode::Credit),
    ] {
        let owing = paying(p, 90, paid, mode, true);
        refused(p, "a walk-in not paid out in full", &owing);
    }
    for (draft, mode) in [(13, cash), (14, online)] {
        let paid_out = paying(p, draft, -10_001, mode, true);
        taken(p, manager, "a walk-in paid out", &paid_out);
    }
    taken(p, manager, "cancel one", &cancel(13));
    taken(p, owner, "restore it", &restore(13));
    for (amount, online) in [(-1_550, false), (-700, true)] {
        let given = receipt(CUSTOMER.0, DATE, amount, online);
        taken(p, manager, "a payment below zero", &given);
    }
    refused(
        p,
        "a payment of nothing",
        &receipt(CUSTOMER.0, DATE, 0, true),
    );
    let day = cash_day(None, DATE, -50_050, -100, -2_000);
    taken(p, owner, "a day below zero", &day);
    let day = cash_day(None, "2025-07-05", 500, 0, 0);
    taken(p, owner, "a day above it", &day);
}

fn gst(p: &mut Pair) {
    let number = p.gst_number("a GST number", 63).unwrap();
    let bill = |unit: GstUnit, quantity: &str, rate: i64, amount: i64, previous| {
        let text = conformance::gst_bill_priced(63, number, "Returning Buyer", 1_001);
        let mut bill = GstBill::from_record_text(&text).unwrap();
        let line = &mut bill.lines[0];
        (line.unit, line.quantity) = (unit, q(quantity));
        (line.inclusive_rate, line.amount) = (rs(rate), rs(amount));
        Intent::SaveReviewedGstBill {
            bill: bill.to_record_text().unwrap(),
            previous,
        }
    };
    let case = GstUnit::Case;
    let rate_below = bill(case, "-1", -1_001, 1_001, None);
    refused(p, "a GST rate below zero", &rate_below);
    let split = bill(GstUnit::Piece, "-1.5", 1_001, -1_501, None);
    refused(p, "half a piece back", &split);
    let back = bill(case, "-2.5", 1_001, -2_502, None);
    taken(p, Role::Owner, "a GST line below zero", &back);
    let edited = bill(GstUnit::Piece, "-2", 1_001, -2_002, Some(1));
    taken(p, Role::Owner, "and edited", &edited);
}
