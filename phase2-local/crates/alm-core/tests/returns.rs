//! DEC-044: amounts below zero. A line below zero is goods that come back: its pieces go back into
//! the lots at what they left them for, so the value of the stock and the cost of the bills add up
//! after a post, an edit, a cancel and a restore, also when the pieces were sold again. Money given
//! back lowers what was collected.
use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::confirmation::owner_billing::{
    BillingDirectory, DirectoryCustomer, OwnerBillingError, ReceiptTerms, SaleTerms,
    post_saved_sale, save_receipt,
};
use alm_core::confirmation::{
    BillEdit, ConfirmationError, ConfirmationFixture, DashboardPeriod, EditedCrate, EditedLine,
    LineEdit, LotSource, PaymentMode, ProductPriceInput, PurchaseDraft, PurchaseLine,
    PurchaseOrderId, PurchaseSupplier, ReceiptMode, ReceiveLine, ReceiveRequest, WALK_IN,
};
use alm_core::projection::book;
use alm_core::{
    BillDate, CrateComponent, CrateRow, DraftCustomer, DraftCustomerId, DraftId, DraftLine, Money,
    ProductId, ProvisionalDraft, Quantity, Role, SaleUnit,
};

const OWNER: Role = Role::Owner;
const SEED: ProductId = ProductId::new(1);
/// 24 pieces to a packet: one packet bought at ₹48 (₹2 a piece), then two at ₹72 (₹3 a piece).
const BOX: ProductId = ProductId::new(2);
const VALUE: i64 = 4_800 + 14_400;

const fn rs(paise: i64) -> Money {
    Money::from_minor_units(paise)
}

fn q(text: &str) -> Quantity {
    Quantity::parse_signed(text).unwrap()
}

fn day() -> BillDate {
    BillDate::new(2025, 4, 30).unwrap()
}

fn buyer() -> DraftCustomer {
    DraftCustomer::Selected {
        id: DraftCustomerId::new("buyer".into()),
        name: "Buyer".into(),
    }
}

fn directory() -> BillingDirectory {
    BillingDirectory {
        customers: vec![DirectoryCustomer {
            id: "buyer".into(),
            name: "Buyer".into(),
            mobile: String::new(),
            addr1: String::new(),
            addr2: String::new(),
            gstin: String::new(),
        }],
        products: vec![],
    }
}

fn receive(shop: &mut ConfirmationFixture, packets: u32, rate: i64) -> PurchaseOrderId {
    let draft = PurchaseDraft {
        supplier: Some(PurchaseSupplier {
            id: None,
            name: "Synthetic Depot".into(),
        }),
        date: Some(day()),
        note: String::new(),
        items: vec![PurchaseLine {
            item: "Synthetic Box".into(),
            product_id: Some(BOX),
            ordered: packets.into(),
            rate: rs(rate),
        }],
    };
    let order = shop.save_purchase_order(OWNER, &draft).unwrap();
    shop.receive_purchase_order(ReceiveRequest {
        role: OWNER,
        id: order,
        date: Some(day()),
        today: day(),
        lines: &[ReceiveLine {
            quantity: packets.into(),
            rate: rs(rate),
        }],
    })
    .unwrap();
    order
}

fn shop() -> (ConfirmationFixture, [PurchaseOrderId; 2]) {
    let mut shop = ConfirmationFixture::with_ordered_lots(SEED, &[(1, rs(0))], rs(100)).unwrap();
    let mut entry = shop.begin_product_entry(OWNER, BOX).unwrap();
    entry.item = "Synthetic Box".into();
    entry
        .apply_price(ProductPriceInput::Sell(rs(10_001)))
        .unwrap();
    entry.apply_packet_quantity("24").unwrap();
    entry.apply_mrp("5").unwrap();
    shop.save_product_entry(OWNER, &entry).unwrap();
    let orders = [receive(&mut shop, 1, 4_800), receive(&mut shop, 2, 7_200)];
    shop.register_customer(OWNER, &DraftCustomerId::new("buyer".into()))
        .unwrap();
    (shop, orders)
}

fn packets(quantity: &str) -> DraftLine {
    DraftLine::new(BOX, q(quantity))
}

fn bill(id: u64, lines: Vec<DraftLine>) -> ProvisionalDraft {
    ProvisionalDraft::new(DraftId::new(id), lines)
        .with_customer(buyer())
        .with_bill_date(Some(day()))
}

fn post_paying(
    shop: &mut ConfirmationFixture,
    draft: &ProvisionalDraft,
    paid: &str,
    mode: PaymentMode,
) -> Result<i64, OwnerBillingError> {
    let terms = SaleTerms {
        date: "2025-04-30",
        paid,
        mode,
    };
    post_saved_sale(shop, &directory(), OWNER, draft, terms).map(|r| r.total.minor_units())
}

fn post(shop: &mut ConfirmationFixture, id: u64, quantities: &[&str]) -> i64 {
    let lines = quantities.iter().map(|text| packets(text)).collect();
    post_paying(shop, &bill(id, lines), "0", PaymentMode::Credit).unwrap()
}

fn cancel(shop: &mut ConfirmationFixture, id: u64) {
    shop.cancel_sale_with_reason(OWNER, DraftId::new(id), None)
        .unwrap();
}

fn restore(shop: &mut ConfirmationFixture, id: u64) {
    shop.undo_cancel_sale(OWNER, DraftId::new(id)).unwrap();
}

/// The bill as Edit Bill opens it, with these packets on its lines: a kept line per posted one, a
/// missing one dropped, an extra one new.
fn edit(shop: &mut ConfirmationFixture, id: u64, lines: &[(Option<usize>, &str)]) {
    let (review, receipt) = shop.current_sale(OWNER, DraftId::new(id)).unwrap();
    let edit = BillEdit {
        revision: shop.sale_revision(OWNER, DraftId::new(id)).unwrap(),
        customer: buyer(),
        date: day(),
        mode: review.mode(),
        paid: receipt.received.unwrap(),
        loading_rate: review.loading_rate(),
        lines: lines
            .iter()
            .map(|&(keep, text)| EditedLine {
                keep,
                line: packets(text),
                price: rs(10_001),
            })
            .collect(),
        crates: Vec::<EditedCrate>::new(),
        note: None,
    };
    shop.edit_bill(OWNER, DraftId::new(id), &edit).unwrap();
}

fn full_book(shop: &ConfirmationFixture) -> book::OwnerBook {
    shop.owner_book(OWNER, &ManualCashBook::default()).unwrap()
}

fn sold(shop: &ConfirmationFixture, id: u64) -> book::BookSale {
    let book = full_book(shop);
    let sale = book.sales.iter().find(|s| s.draft == DraftId::new(id));
    sale.unwrap().clone()
}

fn cost(shop: &ConfirmationFixture, id: u64) -> i64 {
    sold(shop, id).cost.unwrap().minor_units()
}

/// `(line, lot, pieces)`: below zero, what the line put into the lot. The box's lots count from its
/// first receipt.
fn moved(shop: &ConfirmationFixture, id: u64) -> Vec<(u64, u64, i64)> {
    let sale = sold(shop, id);
    let records = sale.allocations.iter();
    records.map(|a| (a.line, a.lot - 1, a.piece_qty)).collect()
}

/// `(line, pieces, paise a packet)` a bill took beyond the lots.
fn shorts(shop: &ConfirmationFixture, id: u64) -> Vec<(u64, u32, i64)> {
    let sale = sold(shop, id);
    let shorts = sale.shorts.iter();
    shorts
        .map(|s| (s.line, s.piece_qty, s.unit_cost.minor_units()))
        .collect()
}

/// The box's pieces, what each received or returned lot holds, and the value of the whole stock.
fn stock(shop: &ConfirmationFixture) -> (i64, Vec<u32>, i64) {
    let book = full_book(shop);
    let row = book.products.iter().find(|p| p.id == BOX.value()).unwrap();
    let list = shop.stock_list(OWNER, "", false).unwrap();
    (
        row.piece_qty,
        row.lots.iter().skip(1).map(|lot| lot.piece_qty).collect(),
        list.value.unwrap().minor_units(),
    )
}

/// Every state is one that a device reads back from the book it pulls.
fn reopened(shop: &ConfirmationFixture) {
    let (again, _) = ConfirmationFixture::from_owner_book(&full_book(shop)).unwrap();
    assert_eq!(full_book(&again), full_book(shop));
}

#[test]
fn a_return_puts_its_pieces_back_into_the_lots_sold_last() {
    let (mut shop, _) = shop();
    // 1.25 × ₹100.01 = ₹125.0125; −0.5 × ₹100.01 = −₹50.005, a half rounded up.
    assert_eq!(post(&mut shop, 1, &["1.25", "-0.5"]), 12_501 - 5_000);
    assert_eq!(
        moved(&shop, 1),
        [(0, 0, 24), (0, 1, 6), (1, 0, -6), (1, 1, -6)]
    );
    // As if eighteen pieces of the first lot had been sold.
    assert_eq!(cost(&shop, 1), 18 * 200);
    assert_eq!(stock(&shop), (54, vec![6, 48], VALUE - 18 * 200));
    let day = shop.profit_breakdown(OWNER, day(), DashboardPeriod::Today);
    let row = day.unwrap().unwrap().rows.remove(0);
    assert_eq!((row.quantity, row.revenue), (q("0.75"), rs(7_501)));
    assert_eq!(row.profit, rs(7_501 - 18 * 200));
    let packets = shop.sale_packet_quantity(OWNER, DraftId::new(1)).unwrap();
    let packets = packets.unwrap();
    assert_eq!((packets.numerator(), packets.denominator()), (3, 4));
    reopened(&shop);

    // Another day's return finds the rest of what was sold.
    post(&mut shop, 2, &["-0.25"]);
    assert_eq!(moved(&shop, 2), [(0, 0, -6)]);
    assert_eq!(cost(&shop, 2), -6 * 200);
    assert_eq!(stock(&shop), (60, vec![12, 48], VALUE - 12 * 200));
}

#[test]
fn a_return_of_more_than_was_ever_sold_is_a_lot_of_its_own_through_its_whole_life() {
    let (mut shop, _) = shop();
    assert_eq!(post(&mut shop, 1, &["-1"]), -10_001);
    // Nothing was sold: 24 pieces at the last buy price, a lot of the bill's date.
    assert_eq!(moved(&shop, 1), [(0, 2, -24)]);
    assert_eq!(cost(&shop, 1), -7_200);
    assert_eq!(stock(&shop), (96, vec![24, 48, 24], VALUE + 7_200));
    let book = full_book(&shop);
    let row = book.products.iter().find(|p| p.id == BOX.value()).unwrap();
    let lot = row.lots.last().unwrap();
    assert_eq!(
        (lot.date, lot.source),
        (Some(day()), Some(LotSource::Return))
    );
    reopened(&shop);

    // Half as much comes back after all.
    edit(&mut shop, 1, &[(Some(0), "-0.5")]);
    assert_eq!(cost(&shop, 1), -3_600);
    assert_eq!(stock(&shop), (84, vec![24, 48, 12], VALUE + 3_600));
    cancel(&mut shop, 1);
    assert_eq!(stock(&shop), (72, vec![24, 48, 0], VALUE));
    restore(&mut shop, 1);
    assert_eq!(stock(&shop), (84, vec![24, 48, 12], VALUE + 3_600));
    assert_eq!(cost(&shop, 1), -3_600);

    // Everything is sold again, the returned pieces too, and then the return is cancelled.
    post(&mut shop, 2, &["3.5"]);
    assert_eq!(moved(&shop, 2), [(0, 0, 24), (0, 1, 48), (0, 2, 12)]);
    let cost_of_two = cost(&shop, 2);
    assert_eq!(cost_of_two, VALUE + 3_600);
    cancel(&mut shop, 1);
    assert_eq!(stock(&shop), (-12, vec![0, 0, 0], 0));
    assert_eq!(moved(&shop, 2), [(0, 0, 24), (0, 1, 48)]);
    assert_eq!(shorts(&shop, 2), [(0, 12, 7_200)]);
    assert_eq!(cost(&shop, 2), cost_of_two, "a bill keeps its cost");
    reopened(&shop);
    restore(&mut shop, 1);
    assert_eq!(stock(&shop), (0, vec![0, 0, 0], 0));
    assert_eq!(moved(&shop, 2), [(0, 0, 24), (0, 1, 48), (0, 2, 12)]);
    assert!(shorts(&shop, 2).is_empty());
    assert_eq!(cost(&shop, 2), cost_of_two);
    reopened(&shop);
}

#[test]
fn a_return_covers_what_earlier_bills_are_short_at_what_those_pieces_cost() {
    let (mut shop, _) = shop();
    post(&mut shop, 1, &["4"]);
    assert_eq!(shorts(&shop, 1), [(0, 24, 7_200)]);
    let cost_of_one = cost(&shop, 1);
    let mut entry = shop.open_product_entry(OWNER, BOX).unwrap();
    entry
        .apply_price(ProductPriceInput::Buy(rs(9_600)))
        .unwrap();
    shop.save_product_entry(OWNER, &entry).unwrap();

    // Thirty pieces back: twenty-four cover the shortage at its ₹72, six un-sell the newest lot.
    post(&mut shop, 2, &["-1.25"]);
    assert!(shorts(&shop, 1).is_empty());
    assert_eq!(moved(&shop, 2), [(0, 1, -6), (0, 2, -24)]);
    assert_eq!(cost(&shop, 2), -(7_200 + 6 * 300));
    assert_eq!(cost(&shop, 1), cost_of_one);
    assert_eq!(stock(&shop), (6, vec![0, 6, 0], 6 * 300));
    // Bought for ₹192, 90 pieces kept by nobody but the shop's six: the books add up.
    assert_eq!(VALUE - stock(&shop).2, cost_of_one + cost(&shop, 2));
    reopened(&shop);

    cancel(&mut shop, 2);
    assert_eq!(stock(&shop), (-24, vec![0, 0, 0], 0));
    assert_eq!(shorts(&shop, 1), [(0, 24, 7_200)]);
    assert_eq!(cost(&shop, 1), cost_of_one);
}

#[test]
fn an_edit_turns_a_sale_into_a_return_and_back_at_the_cost_it_was_sold_at() {
    let (mut shop, _) = shop();
    post(&mut shop, 1, &["1", "0.5"]);
    assert_eq!(cost(&shop, 1), 4_800 + 12 * 300);
    // The first line comes back instead; the second is dropped and a new return stands below it.
    edit(&mut shop, 1, &[(Some(0), "-0.5"), (None, "-0.25")]);
    assert_eq!(stock(&shop).0, 72 + 18);
    // The kept line keeps its ₹2 a piece; the new one is worth what it put back.
    assert_eq!(cost(&shop, 1), -12 * 200 - 6 * 300);
    reopened(&shop);
    edit(&mut shop, 1, &[(Some(0), "1")]);
    assert_eq!(cost(&shop, 1), 4_800);
    assert_eq!(stock(&shop), (48, vec![0, 48, 0, 0], VALUE - 4_800));
    cancel(&mut shop, 1);
    assert_eq!(stock(&shop), (72, vec![24, 48, 0, 0], VALUE));
    reopened(&shop);
}

#[test]
fn a_returned_half_crate_puts_back_half_of_each_thing_in_it() {
    let (mut shop, _) = shop();
    let party = |quantity: &str| {
        let contents = vec![
            CrateComponent::new(BOX, q("1"), SaleUnit::Case),
            CrateComponent::new(BOX, q("6"), SaleUnit::Piece),
        ];
        CrateRow::new(q(quantity), contents).with_price("Synthetic Party".into(), rs(20_101))
    };
    let crates = |id: u64, quantity: &str| {
        let mut draft = bill(id, vec![]).with_loading_rate(rs(149));
        draft.add_crate_row(party(quantity));
        draft
    };
    // Two crates out: 2 × 1.25 packets at ₹1.49 = ₹3.725.
    let mode = PaymentMode::Credit;
    assert_eq!(
        post_paying(&mut shop, &crates(1, "2"), "0", mode).unwrap(),
        2 * 20_101 + 373
    );
    assert_eq!(stock(&shop).0, 72 - 60);
    // Half a crate back: −₹100.505 → −₹100.50, and −0.625 × ₹1.49 = −₹0.93125.
    assert_eq!(
        post_paying(&mut shop, &crates(2, "-0.5"), "0", mode).unwrap(),
        -10_050 - 93
    );
    let sale = sold(&shop, 2);
    assert_eq!(sale.crate_rows[0].quantity, q("-0.5"));
    let lines: Vec<_> = sale.allocations.iter().map(|a| a.piece_qty).collect();
    assert_eq!(lines, [-12, -3]);
    assert_eq!(stock(&shop).0, 27);
    assert_eq!(VALUE - stock(&shop).2, cost(&shop, 1) + cost(&shop, 2));
    reopened(&shop);

    // A piece is never split, whichever way it goes.
    let split = post_paying(&mut shop, &crates(3, "-0.25"), "0", mode).unwrap_err();
    let OwnerBillingError::Confirmation(split) = split else {
        panic!("{split:?}")
    };
    assert!(shop.quantity_refusal(split).is_some());
    let mut zero = bill(4, vec![]);
    zero.add_crate_row(party("0"));
    assert!(post_paying(&mut shop, &zero, "0", mode).is_err());
    let zero = bill(4, vec![packets("0")]);
    assert!(post_paying(&mut shop, &zero, "0", mode).is_err());
}

#[test]
fn an_order_deleted_after_a_return_filled_its_lot_leaves_the_returned_pieces() {
    let (mut shop, [_, second]) = shop();
    post(&mut shop, 1, &["2"]);
    post(&mut shop, 2, &["-0.5"]);
    // The return stands in the second order's lot, at its ₹3 a piece.
    assert_eq!(moved(&shop, 2), [(0, 1, -12)]);
    let (cost_of_one, cost_of_two) = (cost(&shop, 1), cost(&shop, 2));
    shop.delete_purchase_order(OWNER, second, 1).unwrap();
    // 72 − 48 received never came; the twelve that came back cover what the first bill is short.
    assert_eq!(stock(&shop).0, 24 - 48 + 12);
    assert_eq!(moved(&shop, 2), [(0, 2, -12)]);
    assert_eq!(shorts(&shop, 1), [(0, 12, 7_200)]);
    assert_eq!(
        (cost(&shop, 1), cost(&shop, 2)),
        (cost_of_one, cost_of_two),
        "bills keep their cost"
    );
    reopened(&shop);
    cancel(&mut shop, 2);
    assert_eq!(shorts(&shop, 1), [(0, 24, 7_200)]);
    restore(&mut shop, 2);
    assert_eq!(shorts(&shop, 1), [(0, 12, 7_200)]);
    reopened(&shop);
}

#[test]
fn a_line_only_edit_leaves_a_bill_with_a_return_alone() {
    let (mut shop, _) = shop();
    post(&mut shop, 1, &["1", "-0.5"]);
    let before = full_book(&shop);
    let line = LineEdit::from_text("1", "100.01").unwrap();
    let edit = shop.edit_posted_lines(OWNER, DraftId::new(1), &[line, line]);
    assert!(edit.is_err(), "{edit:?}");
    assert_eq!(full_book(&shop), before);
}

/// What the customer owes, and the day's cash, online money and number of entries.
fn money(shop: &ConfirmationFixture) -> (i64, i64, i64, usize) {
    let ledger = shop
        .customer_ledger(OWNER, &DraftCustomerId::new("buyer".into()))
        .unwrap();
    let day = shop.cashbook_day_close(OWNER, day()).unwrap();
    (
        ledger.closing.minor_units(),
        day.cash.minor_units(),
        day.online.minor_units(),
        day.count,
    )
}

fn give(
    shop: &mut ConfirmationFixture,
    amount: &str,
    mode: ReceiptMode,
) -> Result<(), OwnerBillingError> {
    let terms = ReceiptTerms {
        date: "2025-04-30",
        amount,
        mode,
        note: "",
    };
    save_receipt(shop, &directory(), OWNER, "buyer", terms)
}

#[test]
fn a_credit_is_owed_to_the_customer_until_the_money_is_given_back() {
    let (mut shop, _) = shop();
    assert_eq!(post(&mut shop, 1, &["-1"]), -10_001);
    assert_eq!(money(&shop), (-10_001, 0, 0, 0));
    give(&mut shop, "-60", ReceiptMode::Cash).unwrap();
    give(&mut shop, "-40.01", ReceiptMode::Online).unwrap();
    assert_eq!(money(&shop), (0, -6_000, -4_001, 2));
    let refused = Err(OwnerBillingError::Confirmation(
        ConfirmationError::InvalidAmount,
    ));
    for bad in ["0", "-0", "", "-", "--5", "-1.234", "abc"] {
        assert_eq!(give(&mut shop, bad, ReceiptMode::Cash), refused, "{bad}");
    }

    // Paid Now below zero: the goods and the money go back on one bill, in each mode.
    for (id, mode) in [
        (2, PaymentMode::Cash),
        (3, PaymentMode::Online),
        (4, PaymentMode::Credit),
    ] {
        post_paying(&mut shop, &bill(id, vec![packets("-1")]), "-100.01", mode).unwrap();
    }
    assert_eq!(money(&shop), (0, -6_000 - 20_002, -4_001 - 10_001, 5));
    cancel(&mut shop, 2);
    assert_eq!(money(&shop), (0, -6_000 - 10_001, -4_001 - 10_001, 4));
    restore(&mut shop, 2);
    assert_eq!(money(&shop), (0, -6_000 - 20_002, -4_001 - 10_001, 5));

    // The dashboard's collected money is the ledger's, and its list adds up to it.
    let dashboard = shop
        .dashboard(OWNER, day(), DashboardPeriod::Today)
        .unwrap();
    let collected = -6_000 - 20_002 - 4_001 - 10_001;
    assert_eq!(dashboard.current.collected, rs(collected));
    assert_eq!(dashboard.current.sales, rs(-4 * 10_001));
    let listed = dashboard.collected_detail.iter();
    let listed: i64 = listed.map(|row| row.amount.minor_units()).sum();
    assert_eq!(listed, collected);
    reopened(&shop);
}

/// The ageing panel adds up to what the ledger says is owed, whether the money went back before
/// anything else was open or beside an unpaid bill.
#[test]
fn money_given_back_is_aged_with_what_the_customer_owes() {
    let (mut shop, _) = shop();
    give(&mut shop, "-60", ReceiptMode::Cash).unwrap();
    let today = BillDate::new(2025, 5, 20).unwrap();
    let rows = |shop: &ConfirmationFixture| {
        let report = shop.customer_ageing(OWNER, today).unwrap();
        assert_eq!(report.d30.minor_units(), money(shop).0);
        let rows = report.rows.into_iter();
        rows.map(|row| (row.draft_id, row.date, row.age, row.due.minor_units()))
            .collect::<Vec<_>>()
    };
    assert_eq!(rows(&shop), [(None, Some(day()), 20, 6_000)]);
    post(&mut shop, 1, &["1"]);
    let owed = (Some(DraftId::new(1)), Some(day()), 20, 16_001);
    assert_eq!(rows(&shop), [owed]);
    // Goods that came back since are a credit against the oldest of it.
    post(&mut shop, 2, &["-0.5"]);
    let owed = (Some(DraftId::new(1)), Some(day()), 20, 11_001);
    assert_eq!(rows(&shop), [owed]);
}

#[test]
fn a_rate_or_a_loading_rate_below_zero_is_refused() {
    let (mut shop, _) = shop();
    let before = full_book(&shop);
    for quantity in ["1", "-1"] {
        let rate = bill(1, vec![packets(quantity).with_rate(Some(rs(-1)))]);
        let loading = bill(1, vec![packets(quantity)]).with_loading_rate(rs(-1));
        let contents = vec![CrateComponent::new(BOX, q("1"), SaleUnit::Case)];
        let row = CrateRow::new(q(quantity), contents);
        let mut crate_rate = bill(1, vec![]);
        crate_rate.add_crate_row(row.with_price("Synthetic Party".into(), rs(-1)));
        for draft in [rate, loading, crate_rate] {
            let posted = post_paying(&mut shop, &draft, "0", PaymentMode::Credit);
            assert!(posted.is_err(), "{quantity}: {draft:?}");
        }
    }
    assert_eq!(full_book(&shop), before);
}

#[test]
fn a_walk_ins_return_is_paid_out_in_full() {
    let (mut shop, _) = shop();
    let walk_in = |id: u64| {
        ProvisionalDraft::new(DraftId::new(id), vec![packets("-1")])
            .with_customer(DraftCustomer::Typed(WALK_IN.into()))
            .with_bill_date(Some(day()))
    };
    for (paid, mode) in [
        ("0", PaymentMode::Cash),
        ("-100", PaymentMode::Cash),
        ("100.01", PaymentMode::Cash),
        ("-100.01", PaymentMode::Credit),
    ] {
        let refused = post_paying(&mut shop, &walk_in(1), paid, mode);
        assert!(refused.is_err(), "{paid} {mode:?}");
    }
    post_paying(&mut shop, &walk_in(1), "-100.01", PaymentMode::Cash).unwrap();
    assert_eq!(money(&shop), (0, -10_001, 0, 1));
    cancel(&mut shop, 1);
    assert_eq!(money(&shop), (0, 0, 0, 0));
    assert_eq!(stock(&shop).0, 72);
    restore(&mut shop, 1);
    assert_eq!(money(&shop), (0, -10_001, 0, 1));
    reopened(&shop);
}
