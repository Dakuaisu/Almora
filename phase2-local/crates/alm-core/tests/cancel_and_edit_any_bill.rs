//! Any posted bill can be cancelled (with an optional Reason), restored and edited as a whole,
//! as the HTML allows: every reader drops a cancelled bill, Piece lines move exact pieces.
#![cfg(feature = "demo-fixture")]
use std::num::NonZeroU32;

use alm_core::confirmation::demo_fixture::{CUSTOMER, customer_id, directory, fixture};
use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::confirmation::owner_billing::{SaleTerms, post_saved_sale};
use alm_core::confirmation::{
    BillEdit, ConfirmationError, ConfirmationFixture, DashboardPeriod, EditedLine, PaymentMode,
    ProductPriceInput, PurchaseDraft, PurchaseLine, PurchaseSupplier, ReceiveLine, ReceiveRequest,
    SalesPeriod,
};
use alm_core::projection::book;
use alm_core::{
    BillDate, DraftCustomer, DraftId, DraftLine, Money, ProductId, ProvisionalDraft, Role, SaleUnit,
};

const OWNER: Role = Role::Owner;
const LIME: ProductId = ProductId::new(1);
const SIX: ProductId = ProductId::new(3);

const fn rs(paise: i64) -> Money {
    Money::from_minor_units(paise)
}

fn n(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).unwrap()
}

fn day() -> BillDate {
    BillDate::new(2025, 4, 30).unwrap()
}

fn listed() -> DraftCustomer {
    DraftCustomer::Selected {
        id: customer_id(),
        name: CUSTOMER.into(),
    }
}

fn post(
    shop: &mut ConfirmationFixture,
    id: u64,
    lines: Vec<DraftLine>,
    paid: &str,
    mode: PaymentMode,
) {
    post_saved_sale(
        shop,
        &directory(),
        OWNER,
        &ProvisionalDraft::new(DraftId::new(id), lines)
            .with_customer(listed())
            .with_bill_date(Some(day())),
        SaleTerms {
            date: "2025-04-30",
            paid,
            mode,
        },
    )
    .unwrap();
}

/// What each reader shows of the shop's bills today: Dashboard sales and bills, the Sales
/// total and its cancelled count, the customer's ledger rows and balance, today's cash, and
/// April's revenue in the monthly profit report.
fn readers(shop: &ConfirmationFixture) -> (i64, usize, i64, usize, usize, i64, i64, i64) {
    let board = shop
        .dashboard(OWNER, day(), DashboardPeriod::Today)
        .unwrap();
    let history = shop
        .sales_history(OWNER, day(), SalesPeriod::All, "")
        .unwrap();
    let ledger = shop.customer_ledger(OWNER, &customer_id()).unwrap();
    let cash = shop.cashbook_day_close(OWNER, day()).unwrap();
    let months = shop
        .monthly_profit_report(OWNER, &ManualCashBook::default(), day())
        .unwrap();
    (
        board.current.sales.minor_units(),
        board.current.bill_count,
        history.sales.minor_units(),
        history.rows.iter().filter(|row| row.cancelled).count(),
        ledger.entries.len(),
        ledger.closing.minor_units(),
        cash.cash.minor_units(),
        months.last().unwrap().revenue.minor_units(),
    )
}

#[test]
fn an_unpaid_bill_leaves_every_reader_when_cancelled_and_comes_back_when_restored() {
    let mut shop = fixture().unwrap();
    post(
        &mut shop,
        1,
        vec![DraftLine::new(LIME, n(2))],
        "0",
        PaymentMode::Credit,
    );
    post(
        &mut shop,
        2,
        vec![DraftLine::new(LIME, n(1))],
        "120.50",
        PaymentMode::Cash,
    );
    let active = readers(&shop);
    assert_eq!(active, (36_150, 2, 36_150, 0, 2, 24_100, 12_050, 36_150));
    shop.cancel_sale_with_reason(Role::Manager, DraftId::new(1), Some("entry mistake"))
        .unwrap();
    assert_eq!(readers(&shop), (12_050, 1, 12_050, 1, 1, 0, 12_050, 12_050));
    assert_eq!(shop.product_stock(LIME), Some(49));

    let records = shop.archive_records(OWNER, &directory()).unwrap();
    assert!(records.sales[0].cancelled);
    assert_eq!(
        records.sales[0].cancel_reason.as_deref(),
        Some("entry mistake")
    );
    assert_eq!(records.sales[1].cancel_reason, None);
    let owner_book = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    let json = book::to_json(&owner_book);
    assert_eq!(json["sales"][0]["cancel_reason"], "entry mistake");
    assert!(json["sales"][1].get("cancel_reason").is_none());
    let manager = shop
        .projection_on(
            Role::Manager,
            &directory(),
            &ManualCashBook::default(),
            day(),
        )
        .unwrap();
    let manager_book = &manager.manager.as_ref().unwrap().book;
    assert_eq!(
        manager_book.sales[0].cancel_reason.as_deref(),
        Some("entry mistake")
    );
    let (rebuilt, cashbook) = ConfirmationFixture::from_owner_book(manager_book).unwrap();
    let shown = rebuilt.manager_lists(&directory(), &cashbook).unwrap();
    let reasons: Vec<_> = shown
        .sales
        .iter()
        .map(|sale| (sale.invoice, sale.cancel_reason.as_deref()))
        .collect();
    assert_eq!(reasons, [(2, None), (1, Some("entry mistake"))]);

    shop.undo_cancel_sale(OWNER, DraftId::new(1)).unwrap();
    assert_eq!(readers(&shop), active);
    assert_eq!(shop.cancel_reason(DraftId::new(1)), None);
    assert_eq!(shop.product_stock(LIME), Some(47));
}

/// A pack of six at ₹60 a packet with an MRP of ₹12.50 a piece; 5 packets received at ₹30.
fn with_six(shop: &mut ConfirmationFixture) {
    let mut entry = shop.begin_product_entry(OWNER, SIX).unwrap();
    entry.item = "Synthetic Six Pack".into();
    entry
        .apply_price(ProductPriceInput::Buy(rs(3_000)))
        .unwrap();
    entry
        .apply_price(ProductPriceInput::Sell(rs(6_000)))
        .unwrap();
    entry.apply_packet_quantity("6").unwrap();
    entry.apply_mrp("12.50").unwrap();
    shop.save_product_entry(OWNER, &entry).unwrap();
    let order = shop
        .save_purchase_order(
            OWNER,
            &PurchaseDraft {
                supplier: Some(PurchaseSupplier {
                    id: None,
                    name: "Synthetic Wholesale".into(),
                }),
                date: Some(day()),
                note: String::new(),
                items: vec![PurchaseLine {
                    item: "Synthetic Six Pack".into(),
                    product_id: Some(SIX),
                    ordered: 5.into(),
                    rate: rs(3_000),
                }],
            },
        )
        .unwrap();
    shop.receive_purchase_order(ReceiveRequest {
        role: OWNER,
        id: order,
        date: Some(day()),
        today: day(),
        lines: &[ReceiveLine {
            quantity: 5.into(),
            rate: rs(3_000),
        }],
    })
    .unwrap();
}

fn pieces(shop: &ConfirmationFixture) -> i64 {
    shop.product_stock_quantity(OWNER, SIX).unwrap().pieces
}

#[test]
fn piece_lines_are_cancelled_restored_and_edited_by_the_piece() {
    let mut shop = fixture().unwrap();
    with_six(&mut shop);
    let piece = DraftLine::new(SIX, n(4)).with_unit(SaleUnit::Piece);
    post(
        &mut shop,
        1,
        vec![piece, DraftLine::new(LIME, n(1))],
        "0",
        PaymentMode::Cash,
    );
    assert_eq!(pieces(&shop), 26);
    shop.cancel_sale(Role::Manager, DraftId::new(1)).unwrap();
    assert_eq!(pieces(&shop), 30);
    shop.undo_cancel_sale(OWNER, DraftId::new(1)).unwrap();
    assert_eq!(pieces(&shop), 26);

    // Seven pieces on the kept Piece line, a new Packet line of the same item, Lime dropped.
    let edit = BillEdit {
        revision: shop.sale_revision(OWNER, DraftId::new(1)).unwrap(),
        customer: listed(),
        date: day(),
        mode: PaymentMode::Online,
        paid: rs(5_000),
        loading_rate: rs(0),
        lines: vec![
            EditedLine {
                keep: Some(0),
                line: DraftLine::new(SIX, n(7)).with_unit(SaleUnit::Piece),
                price: rs(1_250),
            },
            EditedLine {
                keep: None,
                line: DraftLine::new(SIX, n(1)),
                price: rs(6_000),
            },
        ],
        crates: Vec::new(),
        note: None,
    };
    let amounts = shop
        .bill_edit_amounts(Role::Manager, DraftId::new(1), &edit)
        .unwrap();
    assert_eq!(amounts.total, rs(7 * 1_250 + 6_000));
    let receipt = shop
        .edit_bill(Role::Manager, DraftId::new(1), &edit)
        .unwrap();
    assert_eq!((receipt.invoice, receipt.total), (1, rs(14_750)));
    assert_eq!(pieces(&shop), 30 - 7 - 6);
    assert_eq!(shop.product_stock(LIME), Some(50));
    // The kept line keeps its ₹5 a piece; the new packet costs its lot's ₹30.
    let owner_book = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    assert_eq!(owner_book.sales[0].cost, Some(rs(7 * 500 + 3_000)));
    assert_eq!(owner_book.sales[0].line_packs, Some(vec![6, 6]));
    assert_eq!(
        shop.edit_bill(Role::Manager, DraftId::new(1), &edit),
        Err(ConfirmationError::StaleReview)
    );
}
