use std::num::NonZeroU32;

use alm_core::confirmation::{PhysicalCountInput, ProductTerms};
use alm_core::{Money, ProductId, Role};

use crate::Trial;
use crate::billing_tests::day;
use crate::screen_tests::Root;
use crate::stock::Count;

pub(super) const SODA: ProductId = ProductId::new(2);

pub(super) fn multi_pack_trial(root: &Root) -> Trial {
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial
        .authority
        .set_checkout_product(
            SODA,
            ProductTerms {
                pack: NonZeroU32::new(12).unwrap(),
                piece_price: Money::from_minor_units(500),
                case_price: Money::from_minor_units(6_250),
            },
        )
        .unwrap();
    trial
        .send(&alm_sync::Intent::AddSupplier {
            name: "Synthetic count supplier".into(),
            mobile: String::new(),
            note: String::new(),
        })
        .unwrap();
    trial
}

pub(super) fn count(trial: &Trial, role: Role) -> Count {
    let reviewed = trial.posted.open_physical_count(role, SODA).unwrap();
    Count {
        product: SODA.value().to_string(),
        on_hand: reviewed.on_hand.to_string(),
        on_hand_pieces: reviewed.on_hand_pieces.to_string(),
        pack: reviewed.pack.to_string(),
        counted: reviewed.on_hand.to_string(),
        loose: String::new(),
        fridge: String::new(),
        reason: "count".into(),
        note: String::new(),
    }
}

#[test]
fn blank_loose_preserves_partial_stock_and_lots_while_updating_fridge() {
    let root = Root::new("count-blank-loose");
    let mut trial = multi_pack_trial(&root);
    let mut first = count(&trial, Role::Owner);
    first.loose = "5".into();
    trial.stock_count(&first).unwrap();
    let lots = trial
        .posted
        .stock_lot_quantities(Role::Owner, SODA)
        .unwrap();
    let movements = trial
        .posted
        .open_physical_count(Role::Owner, SODA)
        .unwrap()
        .movements
        .to_vec();
    trial.stock.adjust = Some(SODA);
    let html = trial.render("stock").unwrap();
    assert!(html.contains("Current on-hand: <b>40 + 5pc</b>."), "{html}");
    assert!(
        html.contains(r#"name="on_hand_pieces" value="485""#),
        "{html}"
    );
    assert!(html.contains(r#"name="pack" value="12""#), "{html}");
    let mut unchanged = count(&trial, Role::Owner);
    unchanged.fridge = "7".into();

    trial.stock_count(&unchanged).unwrap();

    let saved = trial.posted.open_physical_count(Role::Owner, SODA).unwrap();
    assert_eq!((saved.on_hand_pieces, saved.fridge), (485, 7));
    assert_eq!(saved.movements, movements.as_slice());
    assert_eq!(
        trial
            .posted
            .stock_lot_quantities(Role::Owner, SODA)
            .unwrap(),
        lots
    );
}

/// ALM_Business_Manager.html L8251: `+fridge.value || 0`.
#[test]
fn a_cleared_fridge_box_is_an_empty_fridge() {
    let root = Root::new("count-blank-fridge");
    let mut trial = multi_pack_trial(&root);
    let fridge = |trial: &Trial| {
        let held = trial.authority.open_physical_count(Role::Owner, SODA);
        held.unwrap().fridge
    };
    for (typed, saved) in [("7", 7), ("", 0)] {
        let mut terms = count(&trial, Role::Owner);
        terms.fridge = typed.into();
        trial.stock_count(&terms).unwrap();
        assert_eq!(fridge(&trial), saved, "{typed:?}");
    }
    let mut terms = count(&trial, Role::Owner);
    terms.fridge = "1.5".into();
    assert_eq!(
        trial.stock_count(&terms).unwrap_err(),
        "Fridge count must be whole packets."
    );
}

#[test]
fn changed_packets_with_blank_loose_are_refused_without_changing_stock() {
    let root = Root::new("count-missing-loose");
    let mut trial = multi_pack_trial(&root);
    let mut terms = count(&trial, Role::Owner);
    terms.counted = "39".into();
    terms.fridge = "2".into();

    let error = trial.stock_count(&terms).unwrap_err();

    assert_eq!(error, "Enter loose pieces (0 if none).");
    let saved = trial.posted.open_physical_count(Role::Owner, SODA).unwrap();
    assert_eq!(
        (saved.on_hand_pieces, saved.fridge, saved.movements.len()),
        (480, 0, 0)
    );
    let authority = trial
        .authority
        .open_physical_count(Role::Owner, SODA)
        .unwrap();
    assert_eq!(
        (
            authority.on_hand_pieces,
            authority.fridge,
            authority.movements.len()
        ),
        (480, 0, 0)
    );
}

#[test]
fn changed_packets_accept_explicit_zero_loose_pieces() {
    let root = Root::new("count-zero-loose");
    let mut trial = multi_pack_trial(&root);
    let mut terms = count(&trial, Role::Owner);
    terms.counted = "39".into();
    terms.loose = " 0 ".into();

    trial.stock_count(&terms).unwrap();

    assert_eq!(trial.posted.product_stock_pieces(SODA), Some(468));
}

#[test]
fn loose_pieces_reject_signs_fractions_non_ascii_and_overflow() {
    let root = Root::new("count-invalid-loose");
    let mut trial = multi_pack_trial(&root);
    let mut terms = count(&trial, Role::Owner);

    for invalid in ["-1", "+1", "1.5", "1e2", "１２", "4294967296"] {
        terms.loose = invalid.into();
        let error = trial.stock_count(&terms).unwrap_err();
        assert_eq!(error, "Loose pieces must be a whole number.", "{invalid}");
    }
    assert_eq!(trial.posted.product_stock_pieces(SODA), Some(480));
}

#[test]
fn loose_pieces_at_least_one_pack_are_added_without_refusal() {
    let root = Root::new("count-full-pack-of-loose");
    let mut trial = multi_pack_trial(&root);
    let mut terms = count(&trial, Role::Owner);
    terms.counted = "1".into();
    terms.loose = "12".into();

    trial.stock_count(&terms).unwrap();

    assert_eq!(trial.posted.product_stock_pieces(SODA), Some(24));
}

#[test]
fn stale_piece_snapshot_wins_over_missing_or_invalid_loose() {
    let root = Root::new("count-stale-pieces");
    let mut trial = multi_pack_trial(&root);
    let mut stale = count(&trial, Role::Owner);
    let mut another_count = count(&trial, Role::Owner);
    another_count.loose = "1".into();
    trial.stock_count(&another_count).unwrap();
    stale.counted = "39".into();

    for loose in ["", "bad"] {
        stale.loose = loose.into();
        let error = trial.stock_count(&stale).unwrap_err();
        assert!(error.contains("review"), "{error}");
    }
    assert_eq!(trial.posted.product_stock_pieces(SODA), Some(481));
}

#[test]
fn stale_pack_snapshot_wins_over_invalid_loose() {
    let root = Root::new("count-stale-pack");
    let mut trial = multi_pack_trial(&root);
    let mut stale = count(&trial, Role::Owner);
    stale.pack = "11".into();
    stale.loose = "bad".into();

    let error = trial.stock_count(&stale).unwrap_err();

    assert!(error.contains("review"), "{error}");
    assert_eq!(trial.posted.product_stock_pieces(SODA), Some(480));
}

#[test]
fn authority_rejects_stale_pieces_even_when_whole_packets_have_not_changed() {
    let root = Root::new("count-authority-stale-pieces");
    let mut trial = multi_pack_trial(&root);
    let mut stale = count(&trial, Role::Owner);
    trial
        .authority
        .submit_physical_count(
            Role::Owner,
            PhysicalCountInput {
                product: SODA,
                counted: "40",
                loose: Some("1"),
                on_hand_pieces: Some(480),
                pack: Some(12),
                fridge: None,
                date: day(),
                reason: None,
                note: None,
            },
        )
        .unwrap();
    stale.loose = "0".into();

    let error = trial.stock_count(&stale).unwrap_err();

    assert!(error.contains("review"), "{error}");
    assert_eq!(trial.authority.product_stock_pieces(SODA), Some(481));
}
