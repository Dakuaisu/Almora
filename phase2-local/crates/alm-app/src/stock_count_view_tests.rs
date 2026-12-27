use alm_core::confirmation::ConfirmationFixture;
use alm_core::projection::{ProjectedStock, ProjectionSnapshot};
use alm_core::{Money, ProductId, Role};

use super::stock_count_tests::{SODA, count, multi_pack_trial};
use crate::screen_tests::Root;
use crate::stock::Count;
use crate::views;

#[test]
fn pack_one_form_keeps_one_count_input_and_exact_snapshot() {
    let product = ProductId::new(1);
    let fixture = ConfirmationFixture::new(product, 9, Money::from_minor_units(100)).unwrap();
    let projected = ProjectionSnapshot {
        stock: vec![ProjectedStock {
            product: product.value(),
            item: "Synthetic item".into(),
            brand: String::new(),
            on_hand: 9,
            reorder_level: 4,
        }],
        ..ProjectionSnapshot::default()
    };
    let state = views::StockState {
        adjust: Some(product),
        ..views::StockState::default()
    };

    let counts = fixture.stock_counts(Role::Manager).unwrap();
    let html = views::stock_screen(&projected, &fixture, Role::Manager, &state, &counts).unwrap();

    assert!(
        html.contains("Current on-hand: <b>9</b> packets."),
        "{html}"
    );
    assert!(
        html.contains(r#"Set actual on-hand (physical count) <input class="inp num" name="counted" inputmode="numeric" value="9""#),
        "{html}"
    );
    assert!(!html.contains("name=\"loose\""), "{html}");
    assert!(!html.contains("Leave Loose pieces blank"), "{html}");
    assert!(
        html.contains(r#"name="on_hand_pieces" value="9""#),
        "{html}"
    );
    assert!(html.contains(r#"name="pack" value="1""#), "{html}");
    assert!(
        !html.contains("Stock Value") && !html.contains("stock_lots"),
        "{html}"
    );
}

#[test]
fn pack_one_payload_without_loose_deserializes_as_blank() {
    let terms: Count = serde_json::from_str(
        r#"{"product":"1","on_hand":"9","on_hand_pieces":"9","pack":"1","counted":"8"}"#,
    )
    .unwrap();

    assert!(terms.loose.is_empty());
}

#[test]
fn multi_piece_form_shows_reviewed_snapshot_and_saves_both_counts() {
    let root = Root::new("count-form-pieces");
    let mut trial = multi_pack_trial(&root);
    trial.stock.adjust = Some(SODA);
    let html = trial.render("stock").unwrap();
    assert!(html.contains("Current on-hand: <b>40</b>."), "{html}");
    assert!(
        html.contains(
            r#"Full packets <input class="inp num" name="counted" inputmode="numeric" value="40""#
        ),
        "{html}"
    );
    assert!(
        html.contains(concat!(
            r#"Loose pieces <input class="inp num" name="loose" inputmode="numeric" value=""></label></div></div>"#,
            r#"<div class="help">Leave Loose pieces blank to keep the current loose count. "#,
            r#"If you change Full packets, enter Loose pieces (0 if none).</div>"#,
            r#"<div><label>In Fridge (display)"#,
        )),
        "{html}"
    );
    assert!(html.contains(r#"name="on_hand" value="40""#), "{html}");
    assert!(
        html.contains(r#"name="on_hand_pieces" value="480""#),
        "{html}"
    );
    assert!(html.contains(r#"name="pack" value="12""#), "{html}");
    let mut terms = count(&trial, Role::Owner);
    terms.counted = "37".into();
    terms.loose = "5".into();
    terms.fridge = "3".into();

    trial.stock_count(&terms).unwrap();

    let saved = trial.posted.open_physical_count(Role::Owner, SODA).unwrap();
    assert_eq!(
        (
            saved.on_hand,
            saved.on_hand_pieces,
            saved.fridge,
            saved.movements.len()
        ),
        (37, 449, 3, 1)
    );
    assert_eq!(trial.message, "Stock adjusted ✓");
    assert!(trial.stock.adjust.is_none());
}

#[test]
fn multi_piece_form_shows_partial_stock_without_packets_suffix() {
    let root = Root::new("count-form-partial-stock");
    let mut trial = multi_pack_trial(&root);
    let mut terms = count(&trial, Role::Owner);
    terms.counted = "4".into();
    terms.loose = "3".into();
    trial.stock_count(&terms).unwrap();
    trial.stock.adjust = Some(SODA);

    let html = trial.render("stock").unwrap();

    assert!(html.contains("Current on-hand: <b>4 + 3pc</b>."), "{html}");
}

#[test]
fn manager_count_form_and_save_hide_owner_values() {
    let root = Root::new("manager-count-pieces");
    let mut trial = multi_pack_trial(&root);
    trial.set_owner(false).unwrap();
    trial.stock.adjust = Some(SODA);
    let html = trial.render("stock").unwrap();
    assert!(
        html.contains("Full packets <input") && html.contains("Loose pieces <input"),
        "{html}"
    );
    assert!(
        !html.contains("Stock Value") && !html.contains("stock_lots") && !html.contains('₹'),
        "{html}"
    );
    let mut terms = count(&trial, Role::Manager);
    terms.counted = "39".into();
    terms.loose = "2".into();

    trial.stock_count(&terms).unwrap();

    assert_eq!(trial.posted.product_stock_pieces(SODA), Some(470));
    let html = trial.render("stock").unwrap();
    assert!(html.contains("39 + 2pc"), "{html}");
    assert!(
        !html.contains("Stock Value") && !html.contains("stock_lots") && !html.contains('₹'),
        "{html}"
    );
}
