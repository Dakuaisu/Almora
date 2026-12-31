//! An authority that holds nothing takes the shop of a full backup, sends the same rows, and goes
//! on from there as the original does.
use alm_core::confirmation::filled::{NOTHING_CHANGED, REVISION_STEP, difference};
use alm_core::confirmation::owner_billing::BillingDirectory;
use alm_core::confirmation::{ConfirmationFixture, EditedLine};
use alm_core::projection::PulledRows;
use alm_sync::{LocalAuthority, Lookup, PullSince, ShopFill, delta::device_rows};
use serde_json::{Value, json};

use super::*;

/// The Owner's rows as a device holds them, which a full backup keeps.
pub fn owner_rows<A: SalesAuthority>(a: &A) -> Value {
    let batch = a.pull(Role::Owner, None).expect("owner pull");
    let rows = device_rows(None, &batch).expect("full rows");
    rows.expect("a full copy").rows().expect("rows")
}

/// A simulated authority before its first record.
pub fn empty_shop() -> LocalAuthority {
    let shop = ConfirmationFixture::new(ProductId::new(0), 0, money(0)).unwrap();
    LocalAuthority::new(shop, BillingDirectory::default())
}

pub fn fill_with(rows: &Value, checkpoint: u64) -> Intent {
    Intent::FillFromBackup(Box::new(ShopFill {
        checkpoint,
        rows: rows.to_string(),
    }))
}

/// Fills `a` with `rows`, which it then sends as they are.
pub fn checked_fill<A: SalesAuthority>(a: &mut A, tag: &str, rows: &Value) {
    let outcome = a.submit(Role::Owner, &req("fill", tag), &fill_with(rows, 40));
    assert_eq!(outcome, Ok(Outcome::Done), "{tag}");
    assert_eq!(difference(rows, &owner_rows(a)), None, "{tag}");
}

/// Bills, payments and log lines in the order they were made, without the clock they were made
/// by, and counts without the gaps an identity can have.
fn unstamped(mut rows: Value) -> Value {
    fn ranked(mut at: Vec<&mut Value>) {
        at.sort_by_key(|stamp| stamp.as_u64());
        for (place, stamp) in at.into_iter().enumerate() {
            *stamp = json!(place);
        }
    }
    let book = &mut rows["owner"]["book"];
    let list = |book: &mut Value, key: &str| book[key].as_array().cloned().unwrap_or_default();
    let mut products = list(book, "products");
    let counts = products
        .iter_mut()
        .filter_map(|p| p["counts"].as_array_mut());
    ranked(
        counts
            .flatten()
            .filter_map(|count| count.get_mut("seq"))
            .collect(),
    );
    for (key, stamp) in [("sales", "creation_key"), ("receipts", "creation_key")] {
        let mut made = list(book, key);
        ranked(
            made.iter_mut()
                .filter_map(|row| row.get_mut(stamp))
                .collect(),
        );
        book[key] = made.into();
    }
    let mut activity = list(book, "activity");
    for row in &mut activity {
        row["at_ms"] = json!(0);
    }
    book["products"] = products.into();
    book["activity"] = activity.into();
    rows
}

/// Every kind of record an Owner's rows hold: the suite's own commands on one shop, then the few
/// it leaves out.
pub fn every_kind<A: SalesAuthority>(a: &mut A) {
    save_shop_details(a);
    resolve_legacy_quarantine(a);
    supplier_contacts(a);
    set_supplier_prices(a);
    product_tax_and_costs(a);
    receipt_note(a);
    bill_note(a);
    cash_day_notes(a);
    mixed_sale_lifecycle(a);
    edit_crate_sale(a);
    cancel_crate_sale(a);
    delete_purchase_order(a);
    close_purchase_order(a);
    count_stock(a);
    save_gst_bill(a);
    setup(a, "fill", "gst-gone", &Intent::DeleteGstBill { id: 50 });
    saved_gst(a, "fill-gst", 53);
    setup(a, "fill", "gst-cancel", &Intent::CancelGstBill { id: 53 });
    save_godown(a);
    returns::goods_that_come_back(a);
    leaves_with_a_bill(a);
}

/// A customer with a settled bill and no balance, who is deleted: only the bill keeps the name.
fn leaves_with_a_bill<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let new = Intent::SaveCustomer(contact(None, "Conformance Settled"));
    let id = format!("cust-{}", created(setup(a, "fill", "customer", &new)));
    let settled = World {
        customer: (id.clone(), "Conformance Settled".into()),
        ..w
    };
    let Intent::PostSale(mut bill) = sale(&settled, 841, 1, settled.sell) else {
        unreachable!("a sale")
    };
    bill.paid = settled.sell;
    setup(a, "fill", "settled", &Intent::PostSale(bill));
    setup(a, "fill", "leaves", &Intent::DeleteCustomer { id });
}

/// The lists of `rows` and what has to be in them for the shop to be one with everything.
fn holds_every_kind(rows: &Value) {
    let book = &rows["owner"]["book"];
    let any = |list: &Value, test: &dyn Fn(&Value) -> bool| {
        list.as_array().is_some_and(|rows| rows.iter().any(test))
    };
    let filled = |value: &Value| value.as_array().is_some_and(|rows| !rows.is_empty());
    let sales = &book["sales"];
    for (what, held) in [
        ("a cancelled bill", any(sales, &|s| s["cancelled"] == true)),
        (
            "a bill with crates",
            any(sales, &|s| filled(&s["crate_rows"])),
        ),
        (
            "a saved crate's bill",
            any(sales, &|s| !s["checkout"].is_null()),
        ),
        (
            "a bill short of stock",
            any(sales, &|s| filled(&s["shorts"])),
        ),
        (
            "goods that came back",
            any(sales, &|s| s["total"].as_i64() < Some(0)),
        ),
        (
            "an edited bill",
            any(sales, &|s| s["edits"].as_u64() > Some(0)),
        ),
        ("a bill's note", any(sales, &|s| s["note"].is_string())),
        ("payments", filled(&book["receipts"])),
        (
            "a deleted customer",
            any(&book["customers"], &|c| c["registered"] == false),
        ),
        (
            "a stock count",
            any(&book["products"], &|p| filled(&p["counts"])),
        ),
        ("supplier rates", filled(&book["purchasing"]["quotes"])),
        (
            "a deleted order",
            any(&book["purchasing"]["orders"], &|o| o["deleted"] == true),
        ),
        ("Cash Book days", filled(&book["cash_days"])),
        ("GST invoices", filled(&book["gst_bills"])),
        ("a deleted GST invoice", filled(&book["gst_deleted"])),
        ("godown items", filled(&book["godown"])),
        ("crates", filled(&book["crates"]["templates"])),
        ("the activity log", filled(&book["activity"])),
        ("old-app imports", filled(&book["legacy"]["records"])),
        (
            "decisions on an import",
            filled(&book["legacy"]["resolutions"]),
        ),
        ("shop details", rows["shop"]["saved"] == true),
    ] {
        assert!(held, "the shop has no {what}");
    }
}

/// What the shop does next, on the records it had and with new ones: a sale, an edit of an old
/// bill, a cancel, a restore, a payment, a count, and a number of each kind.
pub fn goes_on<A: SalesAuthority>(a: &mut A) -> Vec<(String, String, Value)> {
    let mut seen = Vec::new();
    let mut run = |a: &mut A, tag: &str, intent: &Intent| {
        let outcome = a.submit(Role::Owner, &req("filled", tag), intent);
        let line = format!("{outcome:?}");
        assert!(outcome.is_ok(), "{tag}: {line}");
        seen.push((tag.to_owned(), line, unstamped(owner_rows(a))));
    };
    let w = world(a);
    let (_, s) = state(a);
    let book = s.owner.as_ref().unwrap().book.clone();
    let old = |cancelled: bool| {
        let mut bills = book.sales.iter().rev();
        bills
            .find(|bill| {
                bill.cancelled == cancelled
                    && bill.checkout.is_none()
                    && bill.crate_rows.is_empty()
                    && bill.lines.len() == 1
                    && matches!(&bill.customer, alm_core::projection::book::BookCustomerRef::Selected { id, .. } if *id == w.customer.0)
            })
            .unwrap()
            .clone()
    };
    let open = old(false);
    run(a, "sale", &sale(&w, 901, 2, w.sell));
    let line = &open.lines[0];
    let edited = EditedLine {
        keep: Some(0),
        line: DraftLine::new(ProductId::new(line.product), 3),
        price: open.prices[0],
    };
    let edit = part_edit(&w, open.draft.value(), open.edits, vec![edited], vec![]);
    run(a, "edit", &edit);
    let cancel = |draft| Intent::CancelSale {
        draft,
        reason: None,
    };
    run(a, "cancel", &cancel(open.draft));
    run(a, "restore", &Intent::RestoreSale { draft: open.draft });
    let was_cancelled = old(true).draft;
    run(
        a,
        "restore-old",
        &Intent::RestoreSale {
            draft: was_cancelled,
        },
    );
    let receipt = Intent::RecordReceipt {
        customer: w.customer.0.clone(),
        date: day(),
        amount: money(1_234),
        online: true,
        note: "after the fill".into(),
    };
    run(a, "receipt", &receipt);
    let (_, s) = state(a);
    let product = |s: &ProjectionSnapshot| {
        let book = &s.owner.as_ref().unwrap().book;
        book.products
            .iter()
            .find(|p| p.id == w.product)
            .cloned()
            .unwrap()
    };
    let counted = product(&s);
    let count = Intent::CountStock {
        product: w.product,
        counted: counted.stock + 4,
        fridge: Some(2),
        date: day(),
        reason: Some("count".into()),
        note: None,
        on_hand: counted.stock,
        loose: Some(0),
        on_hand_pieces: Some(counted.piece_qty),
        pack: Some(counted.pack_size),
    };
    run(a, "count", &count);
    run(
        a,
        "customer",
        &Intent::SaveCustomer(contact(None, "Conformance After")),
    );
    run(
        a,
        "order",
        &purchase(&w, Some("Conformance After Depot"), 5),
    );
    run(a, "crate", &crate_terms(&w, None, 44_000, true));
    let day = Intent::SaveCashDay {
        id: None,
        date: BillDate::new(2025, 5, 3).unwrap(),
        amounts: cash(700),
        notes: None,
    };
    run(a, "cash-day", &day);
    let number = saved_gst(a, "filled", 71);
    seen.push((
        "GST number".into(),
        number.to_string(),
        unstamped(owner_rows(a)),
    ));
    seen
}

/// A shop with every kind of record goes out as a file and into an authority that holds nothing;
/// both send the same rows, then and after each thing the shop does next.
pub fn goes_on_as_the_original<A: SalesAuthority>(
    original: impl FnOnce() -> Option<A>,
    empty: impl FnOnce() -> Option<A>,
) {
    let Some(mut a) = original() else { return };
    every_kind(&mut a);
    let rows = owner_rows(&a);
    holds_every_kind(&rows);
    let next = goes_on(&mut a);
    // Two servers' transactions would wait for each other.
    drop(a);
    let mut filled = empty().expect("an empty authority");
    checked_fill(&mut filled, "whole", &rows);
    for ((tag, was, rows), (_, is, held)) in next.iter().zip(goes_on(&mut filled)) {
        assert_eq!((was, tag), (&is, tag));
        assert_eq!(difference(rows, &held), None, "after {tag}");
    }
}

/// The command's own contract on an authority that holds nothing: for the Owner only, once, all or
/// nothing, and with every device taking a full copy after it.
pub fn fills_only_an_empty_authority<A: SalesAuthority>(a: &mut A, rows: &Value) {
    let fill = fill_with(rows, 7_000);
    let before = state(a);
    let device = PullSince::new(before.0, 0);
    let ahead = PullSince::new(7_500, 0);
    assert_eq!(
        a.submit(Role::Manager, &req("fillonce", "manager"), &fill),
        Err(AuthorityError::Denied)
    );
    let request = req("fillonce", "owner");
    assert_eq!(
        a.lookup(Role::Owner, &request, &fill),
        Ok(Lookup::NotCommitted)
    );
    for (tag, spoilt) in [
        ("null", json!(null)),
        ("no-book", json!({"owner": {}})),
        ("list", json!([1])),
    ] {
        let words = "The file does not hold the rows of a whole shop.";
        not_filled(a, tag, &fill_with(&spoilt, 1), words);
    }
    assert_eq!(state(a), before, "a refusal left an effect");

    assert_eq!(a.submit(Role::Owner, &request, &fill), Ok(Outcome::Done));
    let after = state(a);
    assert!(
        after.0 >= 7_000 + REVISION_STEP,
        "above the file's: {}",
        after.0
    );
    assert_eq!(difference(rows, &owner_rows(a)), None);
    for since in [device, ahead] {
        let batch = a.pull(Role::Owner, Some(since)).unwrap();
        assert!(
            matches!(batch.rows, Some(PulledRows::Full { .. })),
            "a device at {since:?} takes a full copy"
        );
    }
    // The same request again, and what a device asks after a lost answer.
    assert_eq!(a.submit(Role::Owner, &request, &fill), Ok(Outcome::Done));
    assert_eq!(
        a.lookup(Role::Owner, &request, &fill),
        Ok(Lookup::Committed(Outcome::Done))
    );
    let other = fill_with(rows, 7_001);
    assert_eq!(
        a.submit(Role::Owner, &request, &other),
        Err(AuthorityError::Conflict)
    );
    assert_eq!(state(a), after, "one effect");
    // A request from before the loss is not known here, and is told from one never sent.
    let w = world(a);
    assert_eq!(
        a.lookup(
            Role::Owner,
            &req("fillonce", "waiting"),
            &sale(&w, 7, 1, w.sell)
        ),
        Ok(Lookup::Filled)
    );
    let words = "This server already holds";
    not_filled(a, "again", &fill, words);
    assert_eq!(state(a), after, "a shop that is there stays");
}

/// The shop's details are no record, so they may be there first; a file from before they were kept
/// does not take them away.
pub fn keeps_its_own_details<A: SalesAuthority>(a: &mut A, rows: &Value) {
    save_shop_details(a);
    let own = state(a).1.shop;
    let mut older = rows.clone();
    older.as_object_mut().unwrap().remove("shop");
    checked_fill(a, "older", &older);
    assert_eq!(state(a).1.shop, own);
}

fn not_filled<A: SalesAuthority>(a: &mut A, tag: &str, fill: &Intent, words: &str) {
    let result = a.submit(Role::Owner, &req("notfilled", tag), fill);
    assert!(
        matches!(&result, Err(AuthorityError::Rejected(why))
            if why.contains(words) && why.ends_with(NOTHING_CHANGED)),
        "{tag}: {result:?}"
    );
    assert_eq!(a.status(Role::Owner, &req("notfilled", tag)), Ok(None));
}

/// `rows` with one figure changed, and where the authority finds the fault.
pub type Spoilt = (&'static str, fn(&mut Value), &'static str);

/// Files that were changed after they were made.
pub const SPOILT: &[Spoilt] = &[
    ("total", |r| add(&mut bill(r)["total"], 100), "Bill #"),
    ("cost", |r| add(&mut bill(r)["cost"], 1), "Bill #"),
    ("line", |r| add(&mut bill(r)["lines"][0][1], 1), "Bill #"),
    (
        "lot-link",
        |r| add(&mut bill(r)["allocations"][0][5], 1),
        "Bill #",
    ),
    ("price", |r| add(&mut bill(r)["prices"][0], 1), "Bill #"),
    ("invoice", |r| bill(r)["invoice"] = json!(1), "Bill #1"),
    (
        "due",
        |r| add(&mut bill(r)["due"], 1),
        "owner › book › sales › row ",
    ),
    (
        "balance",
        |r| add(&mut r["customers"][0]["balance"], 1),
        "customers › row 1 › balance",
    ),
    (
        "stock",
        |r| add(&mut product(r)["piece_qty"], 1),
        "The stock of ",
    ),
    (
        "lot",
        |r| add(&mut product(r)["lots"][0][3], 1),
        "The stock of ",
    ),
    (
        "stock-list",
        |r| add(&mut r["stock"][0]["on_hand"], 1),
        "stock › row 1 › on_hand",
    ),
    (
        "next-bill",
        |r| r["owner"]["book"]["settings"]["next_invoice"] = json!(1),
        "The file's next bill number is already used.",
    ),
    (
        "next-crate",
        |r| r["owner"]["book"]["crates"]["last_id"] = json!(0),
        "The file's next crate number is already used.",
    ),
    (
        "payment",
        |r| r["owner"]["book"]["receipts"][0]["customer"] = json!("nobody"),
        "The file names a customer it does not hold.",
    ),
    (
        "order",
        |r| r["owner"]["book"]["purchasing"]["orders"][0]["supplier"] = json!(9_999),
        "The file names a supplier it does not hold.",
    ),
];

fn add(value: &mut Value, more: i64) {
    let number = value
        .as_i64()
        .unwrap_or_else(|| panic!("a number: {value}"));
    *value = json!(number + more);
}

/// The last bill with item lines only that holds a lot.
fn bill(rows: &mut Value) -> &mut Value {
    let bills = rows["owner"]["book"]["sales"].as_array_mut().unwrap();
    let plain = |bill: &&mut Value| {
        bill["cancelled"] == false
            && bill["crate_rows"].as_array().is_none_or(Vec::is_empty)
            && bill["checkout"].is_null()
            && bill["allocations"]
                .as_array()
                .is_some_and(|a| !a.is_empty())
            && bill["lines"][0][1].is_i64()
    };
    bills.iter_mut().rev().find(plain).unwrap()
}

/// A product with stock in a lot.
fn product(rows: &mut Value) -> &mut Value {
    let products = rows["owner"]["book"]["products"].as_array_mut().unwrap();
    let held = |p: &&mut Value| p["lots"][0][3].as_i64() > Some(0);
    products.iter_mut().find(held).unwrap()
}

/// Each of [`SPOILT`] is refused with the fault named, and leaves the authority empty.
pub fn refuses_a_file_that_was_changed<A: SalesAuthority>(
    original: impl FnOnce() -> Option<A>,
    empty: impl FnOnce() -> Option<A>,
) {
    let Some(mut a) = original() else { return };
    every_kind(&mut a);
    let rows = owner_rows(&a);
    drop(a);
    let mut a = empty().expect("an empty authority");
    let before = owner_rows(&a);
    for (tag, spoil, words) in SPOILT {
        let mut spoilt = rows.clone();
        spoil(&mut spoilt);
        assert_ne!(spoilt, rows, "{tag}");
        not_filled(&mut a, tag, &fill_with(&spoilt, 1), words);
        assert_eq!(owner_rows(&a), before, "{tag}");
    }
    checked_fill(&mut a, "after-refusals", &rows);
}
