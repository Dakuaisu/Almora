use std::num::NonZeroU32;

use alm_core::confirmation::{
    ConfirmationFixture, MovementRange, PacketRatio, PhysicalCountInput, PieceMovementError,
    ProductTerms, PurchaseDraft, PurchaseLine, PurchaseProduct, PurchaseSupplier, ReceiveLine,
    ReceiveRequest, RequestId,
};
use alm_core::{
    BillDate, DraftCustomer, DraftCustomerId, DraftId, DraftLine, Money, ProductId,
    ProvisionalDraft, Role, SaleUnit,
};

fn day(month: u8, day: u8) -> BillDate {
    BillDate::new(2025, month, day).unwrap()
}

fn fixture() -> ConfirmationFixture {
    let product = ProductId::new(1);
    let mut fixture = ConfirmationFixture::with_ordered_lots(
        product,
        &[(10, Money::from_minor_units(300))],
        Money::from_minor_units(300),
    )
    .unwrap();
    let terms = |pack| ProductTerms {
        pack: NonZeroU32::new(pack).unwrap(),
        piece_price: Money::from_minor_units(100),
        case_price: Money::from_minor_units(100 * i64::from(pack)),
    };
    fixture.set_checkout_product(product, terms(3)).unwrap();
    let id = DraftId::new(1);
    fixture
        .register_draft(
            ProvisionalDraft::new(id, vec![DraftLine::new(product, NonZeroU32::MIN)])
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
    fixture.set_checkout_product(product, terms(6)).unwrap();
    fixture
        .submit_physical_count(
            Role::Owner,
            PhysicalCountInput {
                product,
                counted: "3", // a changed count, not a fridge-only save of displayed stock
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
    fixture
}

#[test]
fn movement_range_uses_frozen_piece_events_and_denies_manager() {
    let fixture = fixture();
    let range = MovementRange::new(day(4, 1), day(5, 2)).unwrap();

    let rows = fixture
        .open_piece_movement_range(Role::Owner, range)
        .unwrap();

    assert_eq!(
        (
            rows[0].opening,
            rows[0].dispatched,
            rows[0].adjustment,
            rows[0].closing,
            rows[0].pack.get()
        ),
        (30, 1, -11, 18, 6)
    );
    assert_eq!(
        fixture.open_piece_movement_range(Role::Manager, range),
        Err(PieceMovementError::AccessDenied)
    );
}

#[test]
fn range_boundaries_are_inclusive_and_match_the_daily_register() {
    let fixture = fixture();
    let may = MovementRange::new(day(5, 1), day(5, 2)).unwrap();
    let rows = fixture.open_piece_movement_range(Role::Owner, may).unwrap();
    assert_eq!(
        (
            rows[0].opening,
            rows[0].dispatched,
            rows[0].adjustment,
            rows[0].closing
        ),
        (29, 0, -11, 18)
    );
    let single = MovementRange::new(day(4, 30), day(4, 30)).unwrap();
    assert_eq!(
        fixture.open_piece_movement_range(Role::Owner, single),
        fixture.open_daily_piece_movement_register(Role::Owner, day(4, 30))
    );
    assert_eq!(
        MovementRange::new(day(5, 2), day(5, 1)),
        Err(PieceMovementError::InvalidRange)
    );
}

#[test]
fn packet_totals_add_and_subtract_fractions_before_rounding() {
    let third = PacketRatio::from_pieces(1, NonZeroU32::new(3).unwrap());
    let sixth = PacketRatio::from_pieces(1, NonZeroU32::new(6).unwrap());
    let half = third.checked_add(sixth).unwrap();
    assert_eq!((half.numerator(), half.denominator()), (1, 2));
    assert_eq!(half.checked_sub(third).unwrap(), sixth);
    // DEC-044: what came back may be more than what went out.
    let back = sixth.checked_sub(third).unwrap();
    assert_eq!((back.numerator(), back.denominator()), (-1, 6));
}

#[test]
fn configured_opening_pack_survives_depletion_and_later_pack_changes() {
    let product = ProductId::new(2);
    let mut fixture = ConfirmationFixture::with_ordered_lots(
        product,
        &[(10, Money::from_minor_units(300))],
        Money::from_minor_units(300),
    )
    .unwrap();
    let terms = |pack| ProductTerms {
        pack: NonZeroU32::new(pack).unwrap(),
        piece_price: Money::from_minor_units(100),
        case_price: Money::from_minor_units(100 * i64::from(pack)),
    };
    fixture.set_checkout_product(product, terms(1)).unwrap();
    fixture.set_checkout_product(product, terms(6)).unwrap();
    let id = DraftId::new(10);
    fixture
        .register_draft(
            ProvisionalDraft::new(
                id,
                vec![DraftLine::new(product, NonZeroU32::new(10).unwrap())],
            )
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
        .confirm(Role::Owner, RequestId::new(10), &review)
        .unwrap();
    fixture.set_checkout_product(product, terms(4)).unwrap();

    let rows = fixture
        .open_daily_piece_movement_register(Role::Owner, day(4, 30))
        .unwrap();

    assert_eq!(
        (
            rows[0].opening,
            rows[0].dispatched,
            rows[0].closing,
            rows[0].pack.get()
        ),
        (10, 10, 0, 4)
    );
}

#[test]
fn period_receipts_keep_the_pack_recorded_when_stock_was_received() {
    let mut fixture = fixture();
    let product = ProductId::new(1);
    let mut entry = fixture.open_product_entry(Role::Owner, product).unwrap();
    entry.item = "Synthetic item".into();
    fixture.save_product_entry(Role::Owner, &entry).unwrap();
    fixture
        .register_purchase_product(PurchaseProduct {
            id: product,
            item: entry.item,
            buy_rate: Money::from_minor_units(600),
        })
        .unwrap();
    let order = fixture
        .save_purchase_order(
            Role::Owner,
            &PurchaseDraft {
                supplier: Some(PurchaseSupplier {
                    id: None,
                    name: "Synthetic supplier".into(),
                }),
                date: Some(day(5, 3)),
                note: String::new(),
                items: vec![PurchaseLine {
                    item: "Synthetic item".into(),
                    product_id: Some(product),
                    ordered: 1.into(),
                    rate: Money::from_minor_units(600),
                }],
            },
        )
        .unwrap();
    fixture
        .receive_purchase_order(ReceiveRequest {
            role: Role::Owner,
            id: order,
            date: Some(day(5, 3)),
            today: day(5, 3),
            lines: &[ReceiveLine {
                quantity: 1.into(),
                rate: Money::from_minor_units(600),
            }],
        })
        .unwrap();
    fixture
        .set_checkout_product(
            product,
            ProductTerms {
                pack: NonZeroU32::new(4).unwrap(),
                piece_price: Money::from_minor_units(100),
                case_price: Money::from_minor_units(400),
            },
        )
        .unwrap();

    let range = MovementRange::new(day(5, 2), day(5, 3)).unwrap();
    let rows = fixture
        .open_piece_movement_range(Role::Owner, range)
        .unwrap();

    assert_eq!(
        (
            rows[0].opening,
            rows[0].received,
            rows[0].adjustment,
            rows[0].closing,
            rows[0].pack.get()
        ),
        (29, 6, -11, 24, 4)
    );
}
