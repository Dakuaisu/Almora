use std::num::NonZeroU32;

use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::confirmation::{
    ConfirmationFixture, PhysicalCountError, PhysicalCountInput, ProductTerms,
};
use alm_core::{BillDate, Money, ProductId, Role};

const PRODUCT: ProductId = ProductId::new(1);

fn terms(pack: u32) -> ProductTerms {
    ProductTerms {
        pack: NonZeroU32::new(pack).unwrap(),
        piece_price: Money::from_minor_units(10),
        case_price: Money::from_minor_units(60),
    }
}

fn fixture() -> ConfirmationFixture {
    let mut shop = ConfirmationFixture::with_ordered_lots(
        PRODUCT,
        &[(5, Money::from_minor_units(60))],
        Money::from_minor_units(60),
    )
    .unwrap();
    shop.set_checkout_product(PRODUCT, terms(6)).unwrap();
    shop.submit_physical_count(Role::Owner, input("4", Some("3"), Some(30), Some(6)))
        .unwrap();
    shop
}

fn input<'a>(
    counted: &'a str,
    loose: Option<&'a str>,
    stock: Option<i64>,
    pack: Option<u32>,
) -> PhysicalCountInput<'a> {
    PhysicalCountInput {
        product: PRODUCT,
        counted,
        loose,
        on_hand_pieces: stock,
        pack,
        fridge: None,
        date: BillDate::new(2025, 5, 1).unwrap(),
        reason: None,
        note: None,
    }
}

#[test]
fn blank_loose_preserves_stock_lots_and_epoch_for_both_roles() {
    for role in [Role::Owner, Role::Manager] {
        for loose in [None, Some("  ")] {
            let mut shop = fixture();
            let before = shop
                .owner_book(Role::Owner, &ManualCashBook::default())
                .unwrap();
            let view = shop.open_physical_count(role, PRODUCT).unwrap();
            assert_eq!((view.on_hand, view.on_hand_pieces, view.pack), (4, 27, 6));
            let request = PhysicalCountInput {
                fridge: Some("2"),
                ..input("4", loose, Some(27), Some(6))
            };
            shop.submit_physical_count(role, request).unwrap();
            let after = shop
                .owner_book(Role::Owner, &ManualCashBook::default())
                .unwrap();
            assert_eq!(after.products[0].lots, before.products[0].lots);
            assert_eq!(after.settings.movement, before.settings.movement);
            let view = shop.open_physical_count(role, PRODUCT).unwrap();
            assert_eq!(
                (view.on_hand_pieces, view.fridge, view.movements.len()),
                (27, 2, 1)
            );
        }
    }
}

#[test]
fn exact_count_and_loose_only_changes_use_piece_equality() {
    for role in [Role::Owner, Role::Manager] {
        let mut shop = fixture();
        shop.submit_physical_count(role, input("4", Some("3"), Some(27), Some(6)))
            .unwrap();
        shop.submit_physical_count(role, input("3", Some("8"), Some(27), Some(6)))
            .unwrap();
        let exact = shop.open_physical_count(role, PRODUCT).unwrap();
        assert_eq!(
            (exact.on_hand, exact.on_hand_pieces % i64::from(exact.pack)),
            (4, 2)
        );
        let mut shop = fixture();
        let before = shop
            .owner_book(Role::Owner, &ManualCashBook::default())
            .unwrap();
        shop.submit_physical_count(role, input("3", Some("9"), Some(27), Some(6)))
            .unwrap();
        let after = shop
            .owner_book(Role::Owner, &ManualCashBook::default())
            .unwrap();
        assert_eq!(after.products[0].lots, before.products[0].lots);
        assert_eq!(after.settings.movement, before.settings.movement);
        shop.submit_physical_count(role, input("4", Some("4"), Some(27), Some(6)))
            .unwrap();
        let changed = shop
            .owner_book(Role::Owner, &ManualCashBook::default())
            .unwrap();
        assert_eq!(changed.settings.movement, before.settings.movement + 1);
        let view = shop.open_physical_count(role, PRODUCT).unwrap();
        assert_eq!(
            (view.on_hand, view.on_hand_pieces, view.movements.len()),
            (4, 28, 2)
        );
        let movement = &view.movements[1];
        assert_eq!((movement.from, movement.to, movement.delta), (4, 4, 0));
        let rows = shop
            .open_daily_piece_movement_register(Role::Owner, BillDate::new(2025, 5, 1).unwrap())
            .unwrap();
        assert_eq!((rows[0].adjustment, rows[0].closing), (-2, 28));
    }
}

#[test]
fn changed_packets_require_loose_and_accept_zero_or_more_than_a_pack() {
    for role in [Role::Owner, Role::Manager] {
        let mut shop = fixture();
        assert_eq!(
            shop.submit_physical_count(role, input("5", None, Some(27), Some(6))),
            Err(PhysicalCountError::MissingLoosePieces)
        );
        assert_eq!(shop.product_stock_pieces(PRODUCT), Some(27));
        shop.submit_physical_count(role, input("5", Some("0"), Some(27), Some(6)))
            .unwrap();
        assert_eq!(shop.product_stock_pieces(PRODUCT), Some(30));
        shop.submit_physical_count(role, input("4", Some(" 8 "), Some(30), Some(6)))
            .unwrap();
        let view = shop.open_physical_count(role, PRODUCT).unwrap();
        assert_eq!((view.on_hand, view.on_hand_pieces), (5, 32));
        assert_eq!((view.movements[2].from, view.movements[2].to), (5, 5));
    }
}

#[test]
fn invalid_loose_and_overflow_are_atomic() {
    for role in [Role::Owner, Role::Manager] {
        for text in ["-1", "+1", "1.5", "abc", "4294967296"] {
            let mut shop = fixture();
            let before = shop
                .owner_book(Role::Owner, &ManualCashBook::default())
                .unwrap();
            let request = PhysicalCountInput {
                fridge: Some("9"),
                ..input("4", Some(text), Some(27), Some(6))
            };
            assert_eq!(
                shop.submit_physical_count(role, request),
                Err(PhysicalCountError::InvalidLoosePieces)
            );
            let after = shop
                .owner_book(Role::Owner, &ManualCashBook::default())
                .unwrap();
            assert_eq!(after.products[0].lots, before.products[0].lots);
            assert_eq!(after.settings.movement, before.settings.movement);
            assert_eq!(shop.open_physical_count(role, PRODUCT).unwrap().fridge, 0);
        }
        for (counted, loose) in [("715827883", "0"), ("715827882", "4")] {
            let mut shop = fixture();
            assert_eq!(
                shop.submit_physical_count(role, input(counted, Some(loose), Some(27), Some(6))),
                Err(PhysicalCountError::Overflow)
            );
            assert_eq!(shop.product_stock_pieces(PRODUCT), Some(27));
        }
    }
}

#[test]
fn stale_stock_or_pack_precedes_all_quantity_validation() {
    for role in [Role::Owner, Role::Manager] {
        for (stock, pack) in [
            (Some(26), Some(6)),
            (Some(27), Some(5)),
            (Some(26), None),
            (None, Some(5)),
        ] {
            let mut shop = fixture();
            let request = PhysicalCountInput {
                fridge: Some("bad"),
                ..input("bad", Some("bad"), stock, pack)
            };
            assert_eq!(
                shop.submit_physical_count(role, request),
                Err(PhysicalCountError::StaleReview)
            );
            let view = shop.open_physical_count(role, PRODUCT).unwrap();
            assert_eq!(
                (view.on_hand_pieces, view.fridge, view.movements.len()),
                (27, 0, 1)
            );
        }
        let mut shop = fixture();
        shop.set_checkout_product(PRODUCT, terms(3)).unwrap();
        assert_eq!(
            shop.submit_physical_count(role, input("4", Some("3"), Some(27), Some(6))),
            Err(PhysicalCountError::StaleReview)
        );
    }
}

#[test]
fn single_piece_pack_keeps_single_field_counting() {
    for role in [Role::Owner, Role::Manager] {
        let mut shop = ConfirmationFixture::new(PRODUCT, 5, Money::from_minor_units(60)).unwrap();
        shop.submit_physical_count(role, input("7", None, Some(5), Some(1)))
            .unwrap();
        let view = shop.open_physical_count(role, PRODUCT).unwrap();
        assert_eq!((view.on_hand, view.on_hand_pieces, view.pack), (7, 7, 1));
    }
}

#[test]
fn zero_loose_removes_existing_remainder_without_changing_full_packets() {
    for role in [Role::Owner, Role::Manager] {
        let mut shop = fixture();
        shop.submit_physical_count(role, input("4", Some("0"), Some(27), Some(6)))
            .unwrap();
        let view = shop.open_physical_count(role, PRODUCT).unwrap();
        assert_eq!(
            (view.on_hand, view.on_hand_pieces, view.movements.len()),
            (4, 24, 2)
        );
    }
}

#[test]
fn stale_exact_stock_rejects_a_review_even_when_full_packets_match() {
    for role in [Role::Owner, Role::Manager] {
        let mut shop = fixture();
        shop.submit_physical_count(role, input("4", Some("4"), Some(27), Some(6)))
            .unwrap();
        let stale = PhysicalCountInput {
            fridge: Some("7"),
            ..input("4", None, Some(27), Some(6))
        };
        assert_eq!(
            shop.submit_physical_count(role, stale),
            Err(PhysicalCountError::StaleReview)
        );
        let view = shop.open_physical_count(role, PRODUCT).unwrap();
        assert_eq!(
            (
                view.on_hand,
                view.on_hand_pieces,
                view.fridge,
                view.movements.len()
            ),
            (4, 28, 0, 2)
        );
    }
}
