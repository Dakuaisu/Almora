use std::num::NonZeroU32;

use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::confirmation::{
    ConfirmationError, ConfirmationFixture, PhysicalCountInput, PieceMovementError, ProductTerms,
    PurchaseDraft, PurchaseLine, PurchaseProduct, PurchaseSupplier, ReceiveLine, ReceiveRequest,
    ReportsError, RequestId,
};
use alm_core::{
    BillDate, CrateComponent, CrateRow, DraftCustomer, DraftCustomerId, DraftId, DraftLine, Money,
    ProductId, ProvisionalDraft, Role, SaleUnit,
};

const PRODUCT: ProductId = ProductId::new(1);

fn day(month: u8, day: u8) -> BillDate {
    BillDate::new(2025, month, day).unwrap()
}

fn terms(pack: u32) -> ProductTerms {
    ProductTerms {
        pack: NonZeroU32::new(pack).unwrap(),
        piece_price: Money::from_minor_units(100),
        case_price: Money::from_minor_units(100 * i64::from(pack)),
    }
}

fn sold_piece() -> ConfirmationFixture {
    let mut fixture = ConfirmationFixture::with_ordered_lots(
        PRODUCT,
        &[(10, Money::from_minor_units(300))],
        Money::from_minor_units(300),
    )
    .unwrap();
    let mut entry = fixture.open_product_entry(Role::Owner, PRODUCT).unwrap();
    entry.item = "Synthetic item".into();
    fixture.save_product_entry(Role::Owner, &entry).unwrap();
    fixture
        .register_purchase_product(PurchaseProduct {
            id: PRODUCT,
            item: entry.item,
            buy_rate: Money::from_minor_units(300),
        })
        .unwrap();
    fixture.set_checkout_product(PRODUCT, terms(3)).unwrap();
    let id = DraftId::new(1);
    fixture
        .register_draft(
            ProvisionalDraft::new(id, vec![DraftLine::new(PRODUCT, NonZeroU32::MIN)])
                .with_customer(DraftCustomer::Selected {
                    id: DraftCustomerId::new("buyer".into()),
                    name: "Synthetic buyer".into(),
                })
                .with_bill_date(Some(day(4, 30))),
        )
        .unwrap();
    let review = fixture
        .review_checkout(
            Role::Owner,
            id,
            &[SaleUnit::Piece],
            Money::from_minor_units(0),
        )
        .unwrap();
    fixture
        .confirm(Role::Owner, RequestId::new(1), &review)
        .unwrap();
    fixture
}

fn received_and_counted() -> ConfirmationFixture {
    let mut fixture = sold_piece();
    fixture.set_checkout_product(PRODUCT, terms(6)).unwrap();
    let order = fixture
        .save_purchase_order(
            Role::Owner,
            &PurchaseDraft {
                supplier: Some(PurchaseSupplier {
                    id: None,
                    name: "Synthetic supplier".into(),
                }),
                date: Some(day(5, 1)),
                note: String::new(),
                items: vec![PurchaseLine {
                    item: "Synthetic item".into(),
                    product_id: Some(ProductId::new(99)),
                    ordered: 2.into(),
                    rate: Money::from_minor_units(600),
                }],
            },
        )
        .unwrap();
    fixture
        .receive_purchase_order(ReceiveRequest {
            role: Role::Owner,
            id: order,
            date: Some(day(5, 1)),
            today: day(5, 1),
            lines: &[ReceiveLine {
                quantity: 2.into(),
                rate: Money::from_minor_units(600),
            }],
        })
        .unwrap();
    fixture
        .submit_physical_count(
            Role::Owner,
            PhysicalCountInput {
                product: PRODUCT,
                counted: "5", // actually changes the displayed count
                loose: Some("0"),
                on_hand_pieces: None,
                pack: None,
                fridge: None,
                date: day(5, 2),
                reason: None,
                note: None,
            },
        )
        .unwrap();
    fixture.set_checkout_product(PRODUCT, terms(4)).unwrap();
    fixture
}

#[test]
fn dated_piece_register_uses_frozen_events_without_changing_legacy_packets() {
    let fixture = received_and_counted();
    let first = fixture
        .open_daily_piece_movement_register(Role::Owner, day(4, 30))
        .unwrap();
    assert_eq!(
        (
            first[0].opening,
            first[0].dispatched,
            first[0].closing,
            first[0].pack.get()
        ),
        (30, 1, 29, 4)
    );
    let receipt = fixture
        .open_daily_piece_movement_register(Role::Owner, day(5, 1))
        .unwrap();
    assert_eq!(
        (receipt[0].opening, receipt[0].received, receipt[0].closing),
        (29, 12, 41)
    );
    let count = fixture
        .open_daily_piece_movement_register(Role::Owner, day(5, 2))
        .unwrap();
    assert_eq!(
        (
            count[0].opening,
            count[0].adjustment,
            count[0].display_dispatched,
            count[0].closing
        ),
        (41, -11, 11, 30)
    );
    let legacy = fixture
        .open_daily_movement_register(Role::Owner, day(4, 30))
        .unwrap();
    assert_eq!(
        (legacy[0].opening, legacy[0].dispatched, legacy[0].closing),
        (10, 0, 10)
    );
    assert_eq!(
        fixture.open_daily_piece_movement_register(Role::Manager, day(5, 2)),
        Err(PieceMovementError::AccessDenied)
    );
}

#[test]
fn dated_snapshots_round_trip_and_manager_book_contains_no_costs() {
    let fixture = received_and_counted();
    let book = fixture
        .owner_book(Role::Owner, &ManualCashBook::default())
        .unwrap();
    let encoded = alm_core::projection::book::to_json(&book);
    let manager = alm_core::projection::book::manager_json(&encoded);
    assert!(manager["products"][0]["buy"].is_null());
    assert!(manager["products"][0]["lots"].is_null());
    assert!(manager["sales"][0]["cost"].is_null());
    assert!(manager["sales"][0]["allocations"].is_null());
    assert!(manager["purchasing"]["orders"][0]["lines"][0]["receipts"][0][2].is_null());
    let decoded = alm_core::projection::book::from_json(&encoded).unwrap();
    let (restored, _) = ConfirmationFixture::from_owner_book(&decoded).unwrap();
    let receipt = restored
        .open_daily_piece_movement_register(Role::Owner, day(5, 1))
        .unwrap();
    assert_eq!(
        (receipt[0].opening, receipt[0].received, receipt[0].closing),
        (29, 12, 41)
    );
    let count = restored
        .open_daily_piece_movement_register(Role::Owner, day(5, 2))
        .unwrap();
    assert_eq!(
        (count[0].opening, count[0].adjustment, count[0].closing),
        (41, -11, 30)
    );
}

#[test]
fn dated_register_rejects_missing_legacy_snapshots_only_when_needed() {
    let fixture = received_and_counted();
    let book = fixture
        .owner_book(Role::Owner, &ManualCashBook::default())
        .unwrap();
    let mut receipt_json = alm_core::projection::book::to_json(&book);
    receipt_json["purchasing"]["orders"][0]["lines"][0]["receipts"][0]
        .as_array_mut()
        .unwrap()
        .truncate(3);
    let decoded = alm_core::projection::book::from_json(&receipt_json).unwrap();
    let (legacy_receipt, _) = ConfirmationFixture::from_owner_book(&decoded).unwrap();
    assert!(
        legacy_receipt
            .open_daily_piece_movement_register(Role::Owner, day(4, 30))
            .is_ok()
    );
    assert_eq!(
        legacy_receipt.open_daily_piece_movement_register(Role::Owner, day(5, 1)),
        Err(PieceMovementError::MissingReceiptSnapshot)
    );

    let mut count_json = alm_core::projection::book::to_json(&book);
    count_json["products"][0]["counts"][0]
        .as_object_mut()
        .unwrap()
        .remove("pieces");
    let decoded = alm_core::projection::book::from_json(&count_json).unwrap();
    let (legacy_count, _) = ConfirmationFixture::from_owner_book(&decoded).unwrap();
    assert!(
        legacy_count
            .open_daily_piece_movement_register(Role::Owner, day(5, 1))
            .is_ok()
    );
    assert_eq!(
        legacy_count.open_daily_piece_movement_register(Role::Owner, day(5, 2)),
        Err(PieceMovementError::MissingCountSnapshot)
    );
    assert_eq!(
        legacy_count
            .owner_book(Role::Owner, &ManualCashBook::default())
            .unwrap()
            .products[0]
            .count_pieces,
        vec![None]
    );
}

#[test]
fn monthly_profit_uses_frozen_piece_cost_and_denies_manager() {
    let fixture = received_and_counted();
    let book = ManualCashBook::default();
    let rows = fixture
        .monthly_profit_report(Role::Owner, &book, day(5, 2))
        .unwrap();
    let april = rows
        .iter()
        .find(|row| (row.year, row.month) == (2025, 4))
        .unwrap();
    assert_eq!(
        (
            april.revenue.minor_units(),
            april.cost.minor_units(),
            april.gross.minor_units()
        ),
        (100, 100, 0)
    );
    assert_eq!(
        fixture.monthly_profit_report(Role::Manager, &book, day(5, 2)),
        Err(ReportsError::Confirmation(ConfirmationError::AccessDenied))
    );
}

#[test]
fn dated_piece_dispatch_follows_cancel_and_restore() {
    let mut fixture = ConfirmationFixture::with_ordered_lots(
        PRODUCT,
        &[(10, Money::from_minor_units(300))],
        Money::from_minor_units(300),
    )
    .unwrap();
    fixture.set_checkout_product(PRODUCT, terms(3)).unwrap();
    let mut draft = ProvisionalDraft::new(DraftId::new(1), vec![])
        .with_customer(DraftCustomer::Selected {
            id: DraftCustomerId::new("buyer".into()),
            name: "Synthetic buyer".into(),
        })
        .with_bill_date(Some(day(4, 30)));
    draft.add_crate_row(
        CrateRow::new(
            NonZeroU32::MIN,
            vec![CrateComponent::new(
                PRODUCT,
                NonZeroU32::MIN,
                SaleUnit::Piece,
            )],
        )
        .with_price("Synthetic crate".into(), Money::from_minor_units(100)),
    );
    fixture.register_draft(draft).unwrap();
    let review = fixture
        .review_named(Role::Owner, DraftId::new(1), Money::from_minor_units(1))
        .unwrap();
    fixture
        .confirm(Role::Owner, RequestId::new(1), &review)
        .unwrap();
    fixture.cancel_sale(Role::Owner, DraftId::new(1)).unwrap();
    let cancelled = fixture
        .open_daily_piece_movement_register(Role::Owner, day(4, 30))
        .unwrap();
    assert_eq!(
        (
            cancelled[0].opening,
            cancelled[0].dispatched,
            cancelled[0].closing
        ),
        (30, 0, 30)
    );
    fixture
        .undo_cancel_sale(Role::Owner, DraftId::new(1))
        .unwrap();
    let restored = fixture
        .open_daily_piece_movement_register(Role::Owner, day(4, 30))
        .unwrap();
    assert_eq!(
        (
            restored[0].opening,
            restored[0].dispatched,
            restored[0].closing
        ),
        (30, 1, 29)
    );
}
