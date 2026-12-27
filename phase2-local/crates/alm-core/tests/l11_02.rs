use std::num::NonZeroU32;

use alm_core::confirmation::{
    ConfirmationFixture, PhysicalCount, PhysicalCountError, PhysicalCountInput, RequestId, Review,
    StockCountMovement, StockCountReason, StockLots,
};
use alm_core::{
    BillDate, DraftCustomer, DraftCustomerId, DraftId, DraftLine, Money, ProductId,
    ProvisionalDraft, Role,
};

const OWNER: Role = Role::Owner;
const PRODUCT: ProductId = ProductId::new(1);
const MISSING: ProductId = ProductId::new(2);
const DRAFT: DraftId = DraftId::new(1);
const REQUEST: RequestId = RequestId::new(1);
const SELL: Money = Money::from_minor_units(500);
const OLDER: Money = Money::from_minor_units(80);
const NEWER: Money = Money::from_minor_units(120);

fn date(day: u8) -> BillDate {
    BillDate::new(2025, 2, day).expect("synthetic date")
}

fn input<'a>(counted: &'a str, fridge: Option<&'a str>) -> PhysicalCountInput<'a> {
    PhysicalCountInput {
        product: PRODUCT,
        counted,
        loose: None,
        on_hand_pieces: None,
        pack: None,
        fridge,
        date: date(12),
        reason: None,
        note: None,
    }
}

fn fixture() -> ConfirmationFixture {
    let mut fixture =
        ConfirmationFixture::with_ordered_lots(PRODUCT, &[(3, OLDER), (4, NEWER)], SELL)
            .expect("synthetic catalog");
    fixture
        .submit_physical_count(OWNER, input("7", Some("11")))
        .expect("seed display-only fridge count");
    assert_eq!(counts(&fixture), (7, 11, 0));
    fixture
}

fn count(fixture: &ConfirmationFixture) -> PhysicalCount<'_> {
    fixture
        .open_physical_count(OWNER, PRODUCT)
        .expect("Owner count view")
}

fn counts(fixture: &ConfirmationFixture) -> (i64, u32, usize) {
    let actual = count(fixture);
    (actual.on_hand, actual.fridge, actual.movements.len())
}

fn lots(fixture: &ConfirmationFixture) -> StockLots {
    fixture.open_stock_lots(OWNER, PRODUCT).unwrap()
}

fn review(fixture: &mut ConfirmationFixture, packets: u32) -> Review {
    let line = DraftLine::new(PRODUCT, NonZeroU32::new(packets).unwrap());
    let draft = ProvisionalDraft::new(DRAFT, vec![line])
        .with_customer(DraftCustomer::Selected {
            id: DraftCustomerId::new("l11-02-buyer".into()),
            name: "Synthetic Buyer".into(),
        })
        .with_bill_date(Some(date(11)));
    fixture.register_draft(draft).expect("register sale");
    fixture.review_named(OWNER, DRAFT, SELL).unwrap()
}

#[test]
fn l11_02_above_count_appends_a_layer_at_the_shortage_cost() {
    // Given computed stock 7 and display fridge 11.
    let mut fixture = fixture();
    let original = lots(&fixture);
    let request = PhysicalCountInput {
        reason: Some(StockCountReason::CountCorrection),
        note: Some("  recount at close \t"),
        ..input(" 10 ", None)
    };

    // When the Owner counts 10.
    fixture.submit_physical_count(OWNER, request).unwrap();

    // Then the movement is positive, the note is trimmed, and the new layer costs what a shortage
    // would that day (DEC-042): the newest lot's ₹1.20, as there is no buy price.
    let actual = count(&fixture);
    assert_eq!((actual.on_hand, actual.fridge), (10, 11));
    let movement = StockCountMovement {
        date: request.date,
        from: 7,
        to: 10,
        delta: 3,
        reason: request.reason,
        note: Some("recount at close".into()),
        seq: Some(1),
    };
    assert_eq!(actual.movements, std::slice::from_ref(&movement));
    let lots = lots(&fixture);
    assert_eq!(lots.on_hand, 10);
    let (adjustment, known) = lots.rows.split_last().unwrap();
    assert_eq!(known, original.rows);
    assert_eq!(adjustment.date, Some(request.date));
    assert_eq!(adjustment.remaining.get(), 3);
    assert_eq!(
        (adjustment.unit_cost, adjustment.value),
        (Some(NEWER), Some(Money::from_minor_units(360)))
    );
    assert_eq!(
        lots.total_value,
        Some(Money::from_minor_units(240 + 480 + 360))
    );
    println!("l11_02 above: {movement:?}; fridge=11 at the newest lot's cost");
}

#[test]
fn l11_02_below_count_consumes_oldest_remaining_packets() {
    // Given computed stock 7 and display fridge 11.
    let mut fixture = fixture();
    let request = PhysicalCountInput {
        note: Some(" \t "),
        ..input("3", None)
    };

    // When the Owner counts 3.
    fixture.submit_physical_count(OWNER, request).unwrap();

    // Then the correction exhausts the first lot and consumes one from the second.
    let actual = count(&fixture);
    assert_eq!((actual.on_hand, actual.fridge), (3, 11));
    let movement = StockCountMovement {
        date: request.date,
        from: 7,
        to: 3,
        delta: -4,
        reason: None,
        note: None,
        seq: Some(1),
    };
    assert_eq!(actual.movements, std::slice::from_ref(&movement));
    let lots = lots(&fixture);
    assert_eq!((lots.on_hand, lots.rows.len()), (3, 1));
    let remaining = &lots.rows[0];
    assert_eq!(remaining.remaining.get(), 3);
    assert_eq!(remaining.unit_cost, Some(NEWER));
    assert_eq!(lots.total_value, Some(Money::from_minor_units(360)));
    println!("l11_02 below: {movement:?}; fridge=11 oldest lot exhausted");
}

#[test]
fn l11_02_equal_count_can_leave_everything_unchanged_or_update_only_fridge() {
    for (fridge, expected) in [(None, 11), (Some(" 13 "), 13)] {
        // Given an independent copy of the same starting stock and fridge.
        let mut fixture = fixture();
        let before = lots(&fixture);

        // When a valid equal count is submitted, with or without a fridge change.
        let request = input("7", fridge);
        fixture.submit_physical_count(OWNER, request).unwrap();

        // Then there is no stock movement or lot change.
        assert_eq!(counts(&fixture), (7, expected, 0));
        assert_eq!(lots(&fixture), before);
        println!("l11_02 equal: on_hand=7 fridge=11->{expected} movements=0");
    }
}

#[test]
fn l11_02_rejects_invalid_quantity_without_partial_save() {
    // DEC-041: a count may be below zero, as the HTML's; the fridge figure may not.
    let invalid = [
        " \t ",
        "NaN",
        "Infinity",
        "1.5",
        "4294967296",
        "-4294967296",
        "nope",
    ];
    for value in invalid.into_iter().chain(["-1"]) {
        // Given the same stock and a proposed change to both fields.
        let mut fixture = fixture();
        let before = lots(&fixture);

        // When either field receives invalid text.
        let actual = fixture.submit_physical_count(OWNER, input(value, Some("12")));
        let fridge = fixture.submit_physical_count(OWNER, input("8", Some(value)));

        // Then neither field, the movement log, nor the lots changes.
        if value != "-1" {
            assert_eq!(actual, Err(PhysicalCountError::InvalidCount));
        }
        assert_eq!(fridge, Err(PhysicalCountError::InvalidFridgeCount));
        if value == "-1" {
            assert_eq!(counts(&fixture), (-1, 12, 1));
        } else {
            assert_eq!(counts(&fixture), (7, 11, 0));
            assert_eq!(lots(&fixture), before);
        }
    }
    println!("l11_02 invalid: {invalid:?} rejected in either field without changes");
}

#[test]
fn l11_02_accepts_both_packet_range_endpoints() {
    // Given the same starting stock for each endpoint, when an Owner submits it.
    for (text, expected) in [
        ("0", 0),
        ("4294967295", i64::from(u32::MAX)),
        ("-4294967295", -i64::from(u32::MAX)),
    ] {
        let mut fixture = fixture();
        let request = input(text, None);
        fixture.submit_physical_count(OWNER, request).unwrap();

        // Then the full stock range and its signed delta are represented exactly; below zero,
        // the lots are empty (DEC-041).
        let actual = count(&fixture);
        assert_eq!(actual.on_hand, expected);
        let delta = actual.movements[0].delta;
        assert_eq!(delta, expected - 7);
        let lots = lots(&fixture);
        let remaining = lots.rows.iter().map(|row| row.remaining.get()).sum::<u32>();
        assert_eq!(i64::from(remaining), expected.max(0));
        println!("l11_02 range: target={expected} delta={delta}");
    }
}

/// DEC-034: a Manager opens and submits counts as the Owner does: the same refusals for invalid
/// or unknown inputs, the same effect for a valid one.
#[test]
fn l11_02_a_manager_counts_stock_as_the_owner_does() {
    let mut fixture = fixture();
    let before = lots(&fixture);
    let missing = PhysicalCountInput {
        product: MISSING,
        ..input("8", None)
    };
    for product in [PRODUCT, MISSING] {
        assert_eq!(
            fixture.open_physical_count(Role::Manager, product),
            fixture.open_physical_count(OWNER, product)
        );
    }
    for request in [input("", None), missing] {
        let manager = fixture.submit_physical_count(Role::Manager, request);
        assert!(manager.is_err());
        assert_eq!(manager, fixture.submit_physical_count(OWNER, request));
    }
    assert_eq!(counts(&fixture), (7, 11, 0));
    assert_eq!(lots(&fixture), before);
    fixture
        .submit_physical_count(Role::Manager, input("8", None))
        .unwrap();
    assert_eq!(counts(&fixture).0, 8);
}

#[test]
fn l11_02_fridge_does_not_cover_a_sale_beyond_on_hand() {
    // Given 7 on hand, 11 in fridge, and a sale requiring 8 packets.
    let mut fixture = fixture();
    let sale = review(&mut fixture, 8);

    // When the Owner posts the sale (DEC-041: never refused for stock).
    let result = fixture.confirm(OWNER, REQUEST, &sale);

    // Then on-hand goes below zero: the fridge figure stays display-only.
    assert!(result.is_ok());
    assert_eq!(fixture.posted_count(), 1);
    assert_eq!(counts(&fixture), (-1, 11, 0));
    assert!(lots(&fixture).rows.is_empty());
    assert_eq!(lots(&fixture).on_hand, -1);
    println!("l11_02 posting: demand=8 on_hand=7 fridge=11 result={result:?}");
}

#[test]
fn l11_02_a_count_no_longer_blocks_undo_of_a_cancelled_sale() {
    for (request, state, remaining) in [
        (
            input("7", Some("12")),
            (6, 12, 0),
            vec![(2, Some(OLDER)), (4, Some(NEWER))],
        ),
        (input("3", None), (2, 11, 1), vec![(2, Some(NEWER))]),
    ] {
        // Given a canceled sale, plus rejected and no-op submissions before undo.
        let mut fixture = fixture();
        let sale = review(&mut fixture, 1);
        fixture.confirm(OWNER, REQUEST, &sale).unwrap();
        fixture.cancel_sale(OWNER, DRAFT).unwrap();
        let rejected = fixture.submit_physical_count(OWNER, input("", None));
        assert_eq!(rejected, Err(PhysicalCountError::InvalidCount));
        let unchanged = input("7", None);
        fixture.submit_physical_count(OWNER, unchanged).unwrap();

        // When the Owner saves the count and undoes the cancellation.
        fixture.submit_physical_count(OWNER, request).unwrap();
        let result = fixture.undo_cancel_sale(OWNER, DRAFT);

        // Then undo takes the sale's packet back: from its own lot while it holds it, else from
        // the oldest lot left after a real correction.
        assert_eq!(result, Ok(()));
        assert_eq!(counts(&fixture), state);
        let held: Vec<_> = lots(&fixture)
            .rows
            .iter()
            .map(|row| (row.remaining.get(), row.unit_cost))
            .collect();
        assert_eq!(held, remaining);
        println!("l11_02 epoch: target={} undo={result:?}", request.counted);
    }
}

#[test]
fn l11_02_stale_snapshot_rejects_a_changed_on_hand_count() {
    // Given a view at seven, followed by a sale reducing stock to six.
    let mut fixture = fixture();
    let shown = count(&fixture).on_hand.to_string();
    let sale = review(&mut fixture, 1);
    fixture.confirm(OWNER, REQUEST, &sale).unwrap();

    // When the Owner submits the originally displayed count.
    let request = PhysicalCountInput {
        on_hand_pieces: Some(7),
        pack: Some(1),
        ..input(&shown, None)
    };
    assert_eq!(
        fixture.submit_physical_count(OWNER, request),
        Err(PhysicalCountError::StaleReview)
    );

    // Then the stale count creates no correction.
    let actual = count(&fixture);
    assert_eq!((actual.on_hand, actual.movements.len()), (6, 0));
}

/// D5 (L8266): a count saved takes one more than the highest number any product's counts hold,
/// so the numbers rise in the order the counts were saved, across products.
#[test]
fn l11_02_counts_are_numbered_in_the_order_saved_across_products() {
    let other = ProductId::new(2);
    let mut fixture = fixture();
    fixture.add_product(other, 5, SELL).unwrap();
    for (product, counted) in [(PRODUCT, "6"), (other, "4"), (PRODUCT, "5")] {
        let input = PhysicalCountInput {
            product,
            ..input(counted, None)
        };
        fixture.submit_physical_count(OWNER, input).unwrap();
    }
    let seqs = |id| -> Vec<_> {
        let count = fixture.open_physical_count(OWNER, id).unwrap();
        count.movements.iter().map(|m| m.seq).collect()
    };
    assert_eq!(seqs(PRODUCT), [Some(1), Some(3)]);
    assert_eq!(seqs(other), [Some(2)]);
}
