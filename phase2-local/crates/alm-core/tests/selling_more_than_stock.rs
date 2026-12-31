//! DEC-041: a sale, an edit and a restored bill are never refused for lack of stock. Pieces
//! beyond the lots are short, costed as the HTML's `fifoCostOf` costs a shortfall (the last buy
//! price, else the newest lot's rate, else 0) and frozen with the bill; stock goes below zero;
//! receipts and counts that raise stock cover the shortage first; a cancel gives back exactly
//! what the bill took. Mirrors pgTAP `selling_more_than_stock` and the HTML oracle (`saveBill`
//! L4022-4132, `fifoCostOf` L1252-1306, `stockLabel` L1151-1157).
#![cfg(feature = "demo-fixture")]
use std::num::NonZeroU32;

use alm_core::confirmation::demo_fixture::{CUSTOMER, customer_id, directory, fixture};
use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::confirmation::owner_billing::{SaleTerms, post_saved_sale};
use alm_core::confirmation::{
    BillEdit, ConfirmationFixture, CrateTemplate, EditedCrate, EditedLine, LineEdit, MovementRange,
    PaymentMode, PhysicalCountError, PhysicalCountInput, ProductPriceInput, PurchaseDraft,
    PurchaseLine, PurchaseOrderId, PurchaseProduct, PurchaseSupplier, ReceiveLine, ReceiveRequest,
    ReorderStatus, StockCountReason, StockStatus,
};
use alm_core::projection::book;
use alm_core::{
    BillDate, CrateComponent, DraftCustomer, DraftId, DraftLine, Money, ProductId,
    ProvisionalDraft, Role, SaleUnit,
};

const OWNER: Role = Role::Owner;
const LIME: ProductId = ProductId::new(1);
const SODA: ProductId = ProductId::new(2);
const SIX: ProductId = ProductId::new(3);
const NONE_LEFT: ProductId = ProductId::new(4);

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

fn post(shop: &mut ConfirmationFixture, id: u64, lines: Vec<DraftLine>) {
    post_saved_sale(
        shop,
        &directory(),
        OWNER,
        &ProvisionalDraft::new(DraftId::new(id), lines)
            .with_customer(listed())
            .with_bill_date(Some(day())),
        SaleTerms {
            date: "2025-04-30",
            paid: "0",
            mode: PaymentMode::Credit,
        },
    )
    .unwrap();
}

fn pieces(shop: &ConfirmationFixture, id: ProductId) -> i64 {
    shop.product_stock_pieces(id).unwrap()
}

fn cost(shop: &ConfirmationFixture, id: u64) -> Option<i64> {
    shop.catalog().allocated_cost(DraftId::new(id)).unwrap()
}

fn shorts(shop: &ConfirmationFixture, id: u64) -> Vec<(usize, u32, i64)> {
    shop.catalog()
        .short_snapshot()
        .into_iter()
        .filter(|short| short.0 == id)
        .map(|(_, line, _, pieces, unit, _)| (line, pieces, unit))
        .collect()
}

/// The bill as Edit Bill opens it: every line and crate row kept.
fn edit_of(shop: &ConfirmationFixture, id: u64) -> BillEdit {
    let (review, receipt) = shop.current_sale(OWNER, DraftId::new(id)).unwrap();
    let draft = review.draft();
    BillEdit {
        revision: shop.sale_revision(OWNER, DraftId::new(id)).unwrap(),
        customer: draft.customer().clone(),
        date: draft.bill_date().unwrap(),
        mode: review.mode(),
        paid: receipt.received.unwrap(),
        loading_rate: review.loading_rate(),
        lines: draft
            .lines()
            .iter()
            .zip(review.unit_prices())
            .enumerate()
            .map(|(index, (line, price))| EditedLine {
                keep: Some(index),
                line: *line,
                price: *price,
            })
            .collect(),
        crates: draft
            .crate_rows()
            .iter()
            .enumerate()
            .map(|(index, row)| EditedCrate {
                keep: Some(index),
                row: row.clone(),
            })
            .collect(),
        note: None,
    }
}

fn value(shop: &ConfirmationFixture) -> Option<i64> {
    shop.stock_list(OWNER, "", false)
        .unwrap()
        .value
        .map(Money::minor_units)
}

/// A product created on Products with no stock at all, sold at ₹100 a packet.
fn with_none_left(shop: &mut ConfirmationFixture) {
    let mut entry = shop.begin_product_entry(OWNER, NONE_LEFT).unwrap();
    entry.item = "Synthetic None Left".into();
    entry
        .apply_price(ProductPriceInput::Sell(rs(10_000)))
        .unwrap();
    shop.save_product_entry(OWNER, &entry).unwrap();
}

/// A pack of six at ₹90 a packet to buy and an MRP of ₹20 a piece; 3 loose pieces received
/// at ₹60 a packet (a half packet).
fn with_six(shop: &mut ConfirmationFixture) -> PurchaseOrderId {
    let mut entry = shop.begin_product_entry(OWNER, SIX).unwrap();
    entry.item = "Synthetic Short Six".into();
    entry
        .apply_price(ProductPriceInput::Sell(rs(12_000)))
        .unwrap();
    entry.apply_packet_quantity("6").unwrap();
    entry.apply_mrp("20").unwrap();
    shop.save_product_entry(OWNER, &entry).unwrap();
    let order = order(shop, SIX, "Synthetic Short Six", 10, 6_000);
    receive(shop, order, 1, 6_000);
    let mut count = |counted: &str, loose: Option<&str>| {
        shop.submit_physical_count(
            OWNER,
            PhysicalCountInput {
                product: SIX,
                counted,
                loose,
                on_hand_pieces: None,
                pack: None,
                fridge: None,
                date: day(),
                reason: Some(StockCountReason::DamageOrLeakage),
                note: None,
            },
        )
        .unwrap();
    };
    count("0", Some("3"));
    let mut entry = shop.open_product_entry(OWNER, SIX).unwrap();
    entry
        .apply_price(ProductPriceInput::Buy(rs(9_000)))
        .unwrap();
    shop.save_product_entry(OWNER, &entry).unwrap();
    order
}

fn order(
    shop: &mut ConfirmationFixture,
    product: ProductId,
    item: &str,
    ordered: u32,
    rate: i64,
) -> PurchaseOrderId {
    shop.save_purchase_order(
        OWNER,
        &PurchaseDraft {
            supplier: Some(PurchaseSupplier {
                id: None,
                name: "Synthetic Short Depot".into(),
            }),
            date: Some(day()),
            note: String::new(),
            items: vec![PurchaseLine {
                item: item.into(),
                product_id: Some(product),
                ordered: ordered.into(),
                rate: rs(rate),
            }],
        },
    )
    .unwrap()
}

fn receive(shop: &mut ConfirmationFixture, order: PurchaseOrderId, quantity: u32, rate: i64) {
    shop.receive_purchase_order(ReceiveRequest {
        role: OWNER,
        id: order,
        date: Some(day()),
        today: day(),
        lines: &[ReceiveLine {
            quantity: quantity.into(),
            rate: rs(rate),
        }],
    })
    .unwrap();
}

fn count(
    shop: &mut ConfirmationFixture,
    role: Role,
    product: ProductId,
    counted: &str,
    loose: Option<&str>,
) -> Result<(), PhysicalCountError> {
    let shown = shop.open_physical_count(role, product).unwrap();
    let (on_hand_pieces, pack) = (shown.on_hand_pieces, shown.pack);
    shop.submit_physical_count(
        role,
        PhysicalCountInput {
            product,
            counted,
            loose,
            on_hand_pieces: Some(on_hand_pieces),
            pack: Some(pack),
            fridge: None,
            date: day(),
            reason: Some(StockCountReason::CountCorrection),
            note: None,
        },
    )
}

#[test]
fn a_sale_with_no_stock_at_all_posts_below_zero_at_no_cost() {
    let mut shop = fixture().unwrap();
    with_none_left(&mut shop);
    post(&mut shop, 1, vec![DraftLine::new(NONE_LEFT, n(2))]);
    assert_eq!(pieces(&shop, NONE_LEFT), -2);
    assert_eq!(shop.product_stock(NONE_LEFT), Some(-2));
    // `fifoCostOf`: no buy price and no lot, so the shortfall costs 0, a known cost.
    assert_eq!(shorts(&shop, 1), [(0, 2, 0)]);
    assert_eq!(cost(&shop, 1), Some(0));

    // Every stock reader follows the HTML: out at or below zero, low and reordered.
    let list = shop.stock_list(OWNER, "", false).unwrap();
    let row = list
        .rows
        .iter()
        .find(|row| row.product == NONE_LEFT)
        .unwrap();
    assert_eq!((row.on_hand, row.status), (-2, StockStatus::Out));
    assert_eq!(list.rows[0].product, NONE_LEFT, "the lowest stock first");
    assert_eq!((list.skus, list.in_stock, list.out), (3, 2, 1));
    let reorder = shop.open_reorder_planner(OWNER).unwrap();
    let row = reorder.iter().find(|row| row.product == NONE_LEFT).unwrap();
    // `suggestQty`: ceil(reorder × 3 − onHand) = 5 × 3 + 2.
    assert_eq!(
        (row.on_hand, row.status, row.suggested_quantity.get()),
        (-2, ReorderStatus::Out, 17)
    );
    let products = shop.product_list(OWNER, "", None).unwrap();
    let row = products
        .rows
        .iter()
        .find(|row| row.product == NONE_LEFT)
        .unwrap();
    assert_eq!((row.on_hand, row.status), (-2, StockStatus::Out));
    assert!(
        shop.dead_stock_report(OWNER, BillDate::new(2026, 1, 1).unwrap())
            .unwrap()
            .iter()
            .all(|row| row.product != NONE_LEFT),
        "stock below zero is not dead stock"
    );
    assert_eq!(
        shop.counter(Role::Manager, day())
            .unwrap()
            .attention
            .low_stock,
        1,
        "the Counter counts it for reordering"
    );
    // The stock value counts only pieces left in lots.
    assert_eq!(value(&shop), Some(50 * 7_000 + 40 * 3_800));
}

#[test]
fn a_sale_takes_the_lots_then_the_rest_short_at_the_newest_lots_rate() {
    let mut shop = fixture().unwrap();
    post(&mut shop, 1, vec![DraftLine::new(LIME, n(52))]);
    assert_eq!(pieces(&shop, LIME), -2);
    assert_eq!(shop.catalog().lot_snapshot(LIME), [0]);
    // Fifty at the lot's ₹70 and two short at the same lot's rate: Lime has no buy price.
    assert_eq!(shorts(&shop, 1), [(0, 2, 7_000)]);
    assert_eq!(cost(&shop, 1), Some(52 * 7_000));
    assert_eq!(value(&shop), Some(40 * 3_800));
    // The frozen cost stays when the buy price changes later.
    let mut entry = shop.open_product_entry(OWNER, LIME).unwrap();
    entry
        .apply_price(ProductPriceInput::Buy(rs(9_999)))
        .unwrap();
    shop.save_product_entry(OWNER, &entry).unwrap();
    assert_eq!(cost(&shop, 1), Some(52 * 7_000));
    post(&mut shop, 2, vec![DraftLine::new(LIME, n(1))]);
    assert_eq!(
        shorts(&shop, 2),
        [(0, 1, 9_999)],
        "the last buy price comes first"
    );
    assert_eq!(pieces(&shop, LIME), -3);
}

#[test]
fn pieces_of_a_pack_take_the_loose_lot_then_the_rest_short_at_the_buy_price() {
    let mut shop = fixture().unwrap();
    with_six(&mut shop);
    assert_eq!(pieces(&shop, SIX), 3);
    post(
        &mut shop,
        1,
        vec![DraftLine::new(SIX, n(5)).with_unit(SaleUnit::Piece)],
    );
    assert_eq!(pieces(&shop, SIX), -2);
    // Three pieces at ₹60 a pack and two at the ₹90 buy price: ₹30 + ₹30.
    assert_eq!(shorts(&shop, 1), [(0, 2, 9_000)]);
    assert_eq!(cost(&shop, 1), Some(6_000));
    let quantity = shop.product_stock_quantity(OWNER, SIX).unwrap();
    // `stockLabel`: −2 pieces of a 6-pack are −1 packet and 4 pieces.
    assert_eq!((quantity.packets(), quantity.loose()), (-1, 4));
    assert!(quantity.is_out() && quantity.is_low(0));
}

#[test]
fn a_crate_beyond_the_stock_posts_its_components_short() {
    let mut shop = fixture().unwrap();
    let template = shop
        .save_crate_template(
            OWNER,
            CrateTemplate {
                name: "Synthetic Soda Crate".into(),
                price: rs(7_000),
                components: vec![CrateComponent::new(SODA, n(1), SaleUnit::Case)],
            },
        )
        .unwrap();
    let mut draft = ProvisionalDraft::new(DraftId::new(1), vec![])
        .with_customer(listed())
        .with_bill_date(Some(day()));
    shop.load_crate_template(OWNER, template, n(45), &mut draft)
        .unwrap();
    shop.register_draft(draft).unwrap();
    let review = shop
        .review_checkout(OWNER, DraftId::new(1), &[], rs(0))
        .unwrap();
    shop.confirm(OWNER, alm_core::confirmation::RequestId::new(1), &review)
        .unwrap();
    assert_eq!(pieces(&shop, SODA), -5);
    assert_eq!(shorts(&shop, 1), [(0, 5, 3_800)]);
    assert_eq!(cost(&shop, 1), Some(45 * 3_800));
}

/// Receipts cover the oldest bill's short pieces first; a covered piece is that bill's piece of
/// the receipt's lot, so its cancel returns it there; what is left stays in the lot.
#[test]
fn receipts_cover_some_all_and_more_than_the_shortage() {
    let mut shop = fixture().unwrap();
    post(&mut shop, 1, vec![DraftLine::new(LIME, n(52))]);
    post(&mut shop, 2, vec![DraftLine::new(LIME, n(1))]);
    let frozen = (cost(&shop, 1), cost(&shop, 2));
    shop.register_purchase_product(PurchaseProduct {
        id: LIME,
        item: "Synthetic Lime".into(),
        buy_rate: rs(7_000),
    })
    .unwrap();
    let order = order(&mut shop, LIME, "Synthetic Lime", 5, 8_000);

    receive(&mut shop, order, 1, 8_000);
    assert_eq!(pieces(&shop, LIME), -2);
    assert_eq!(shop.catalog().lot_snapshot(LIME), [0, 0]);
    assert_eq!(
        shorts(&shop, 1),
        [(0, 1, 7_000)],
        "the older bill is covered first"
    );
    assert_eq!(
        shorts(&shop, 2),
        [(0, 1, 7_000)],
        "a short entry keeps its cost"
    );

    receive(&mut shop, order, 2, 8_000);
    assert_eq!(pieces(&shop, LIME), 0);
    assert!(shop.catalog().short_snapshot().is_empty());
    assert_eq!(shop.catalog().lot_snapshot(LIME), [0, 0, 0]);

    receive(&mut shop, order, 2, 8_000);
    assert_eq!(pieces(&shop, LIME), 2);
    assert_eq!(shop.catalog().lot_snapshot(LIME), [0, 0, 0, 2]);
    assert_eq!(value(&shop), Some(2 * 8_000 + 40 * 3_800));
    assert_eq!(
        (cost(&shop, 1), cost(&shop, 2)),
        frozen,
        "costs stay as sold"
    );

    // Bill 1's covered pieces return to the receipts' lots, not to the shortage.
    shop.cancel_sale(Role::Manager, DraftId::new(1)).unwrap();
    assert_eq!(pieces(&shop, LIME), 54);
    assert_eq!(shop.catalog().lot_snapshot(LIME), [50, 1, 1, 2]);
    shop.undo_cancel_sale(OWNER, DraftId::new(1)).unwrap();
    assert_eq!(pieces(&shop, LIME), 2);
    assert_eq!(shop.catalog().lot_snapshot(LIME), [0, 0, 0, 2]);
    assert_eq!(cost(&shop, 1), frozen.0);

    // A first edit freezes the line at its cost as sold, not at the rate that covered it.
    shop.edit_posted_lines(
        OWNER,
        DraftId::new(2),
        &[LineEdit {
            quantity: n(2),
            price: rs(12_050),
        }],
    )
    .unwrap();
    let book = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    let edited = book.sales.iter().find(|s| s.draft == DraftId::new(2));
    assert_eq!(
        edited.map(|s| s.line_units.clone()),
        Some(vec![(0, Some(rs(7_000)))])
    );
    assert_eq!(cost(&shop, 2), Some(14_000));
}

#[test]
fn cancel_restore_and_edit_before_the_shortage_is_covered() {
    let mut shop = fixture().unwrap();
    post(&mut shop, 1, vec![DraftLine::new(LIME, n(48))]);
    post(&mut shop, 2, vec![DraftLine::new(LIME, n(5))]);
    assert_eq!(pieces(&shop, LIME), -3);
    let frozen = cost(&shop, 2);

    // A cancel gives the lot pieces to their lot and the short pieces to the shortage.
    shop.cancel_sale(Role::Manager, DraftId::new(2)).unwrap();
    assert_eq!(pieces(&shop, LIME), 2);
    assert_eq!(shop.catalog().lot_snapshot(LIME), [2]);
    shop.undo_cancel_sale(OWNER, DraftId::new(2)).unwrap();
    assert_eq!(pieces(&shop, LIME), -3);
    assert_eq!(shorts(&shop, 2), [(0, 3, 7_000)]);
    assert_eq!(cost(&shop, 2), frozen);

    // A cancel of the bill that holds lot pieces covers the other bill's shortage from them.
    shop.cancel_sale(Role::Manager, DraftId::new(1)).unwrap();
    assert_eq!(pieces(&shop, LIME), 45);
    assert!(
        shop.catalog()
            .short_snapshot()
            .iter()
            .all(|s| !s.5 || s.0 != 2)
    );
    assert_eq!(shop.catalog().lot_snapshot(LIME), [45]);
    shop.undo_cancel_sale(OWNER, DraftId::new(1)).unwrap();
    assert_eq!(pieces(&shop, LIME), -3);

    // A whole-bill edit beyond the stock, then back: short pieces go back first.
    let edit = |shop: &ConfirmationFixture, quantity: u32| {
        let mut edit = edit_of(shop, 2);
        edit.lines[0].line = DraftLine::new(LIME, n(quantity));
        edit
    };
    let up = edit(&shop, 9);
    shop.edit_bill(Role::Manager, DraftId::new(2), &up).unwrap();
    assert_eq!(pieces(&shop, LIME), -7);
    let down = edit(&shop, 1);
    shop.edit_bill(Role::Manager, DraftId::new(2), &down)
        .unwrap();
    assert_eq!(pieces(&shop, LIME), 1);
    assert_eq!(shop.catalog().lot_snapshot(LIME), [1]);
    assert!(shop.catalog().short_snapshot().iter().all(|s| s.0 != 2));
}

/// A count sets the counted stock from below zero too (DEC-036's rules stay): down below zero
/// is the count's own shortage, up covers it first, then the bills'; the stale check is exact.
#[test]
fn counts_up_and_down_from_below_zero() {
    let mut shop = fixture().unwrap();
    with_six(&mut shop);
    post(
        &mut shop,
        1,
        vec![DraftLine::new(SIX, n(5)).with_unit(SaleUnit::Piece)],
    );
    let shown = shop.open_physical_count(Role::Manager, SIX).unwrap();
    assert_eq!((shown.on_hand, shown.on_hand_pieces), (-1, -2));

    // Full packets unchanged and loose blank: not counted, nothing moves.
    count(&mut shop, Role::Manager, SIX, "-1", None).unwrap();
    assert_eq!(pieces(&shop, SIX), -2);
    // A changed packet count still needs its loose pieces.
    assert_eq!(
        count(&mut shop, Role::Manager, SIX, "-2", None),
        Err(PhysicalCountError::MissingLoosePieces)
    );
    // Down: −2 packets and 4 loose are −8 pieces; the lots lack 6.
    count(&mut shop, Role::Manager, SIX, "-2", Some("4")).unwrap();
    assert_eq!(pieces(&shop, SIX), -8);
    assert_eq!(shop.catalog().held_and_count_short(SIX), (0, 6));
    let shown = shop.open_physical_count(OWNER, SIX).unwrap();
    let movement = shown.movements.last().unwrap();
    assert_eq!((movement.from, movement.to, movement.delta), (-1, -2, -1));

    // A review of the figure before the count is stale.
    let stale = shop.submit_physical_count(
        OWNER,
        PhysicalCountInput {
            product: SIX,
            counted: "1",
            loose: Some("0"),
            on_hand_pieces: Some(-2),
            pack: Some(6),
            fridge: None,
            date: day(),
            reason: None,
            note: None,
        },
    );
    assert_eq!(stale, Err(PhysicalCountError::StaleReview));

    // Up to one packet: 14 pieces, the count's 6 first, the bill's 2 next, 6 left.
    count(&mut shop, OWNER, SIX, "1", Some("0")).unwrap();
    assert_eq!(pieces(&shop, SIX), 6);
    assert_eq!(shop.catalog().held_and_count_short(SIX), (6, 0));
    assert!(shorts(&shop, 1).is_empty());
    assert_eq!(cost(&shop, 1), Some(6_000), "the bill keeps its cost");
    // Its covered pieces return to the count's lot.
    shop.cancel_sale(Role::Manager, DraftId::new(1)).unwrap();
    assert_eq!(pieces(&shop, SIX), 11);
    assert_eq!(shop.catalog().held_and_count_short(SIX), (11, 0));

    // The movement register adds up through the figures below zero.
    let range = MovementRange::new(day(), day()).unwrap();
    let rows = shop.open_piece_movement_range(OWNER, range).unwrap();
    let row = rows.iter().find(|row| row.product == SIX).unwrap();
    assert_eq!(
        row.opening + row.display_received - row.display_dispatched,
        row.closing
    );
    assert_eq!(row.closing, 11);
}

#[test]
fn the_book_carries_shortages_and_the_managers_book_hides_their_cost() {
    let mut shop = fixture().unwrap();
    with_six(&mut shop);
    post(&mut shop, 1, vec![DraftLine::new(LIME, n(52))]);
    count(&mut shop, OWNER, SIX, "-2", Some("4")).unwrap();
    let owner = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    let json = book::to_json(&owner);
    let lime = json["products"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == 1)
        .unwrap();
    assert_eq!(
        (lime["piece_qty"].as_i64(), lime["stock"].as_i64()),
        (Some(-2), Some(-2))
    );
    let six = json["products"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == 3)
        .unwrap();
    assert_eq!(six["count_short"], 8, "three from the lot, eight beyond it");
    assert!(lime.get("count_short").is_none(), "named only when open");
    let sale = &json["sales"][0];
    assert_eq!(sale["shorts"][0][2], 2);
    assert_eq!(sale["shorts"][0][4], 7_000);
    assert_eq!(json["settings"]["next_short"], 1);
    assert_eq!(book::from_json(&json).unwrap(), owner);

    // A Manager's book has stock below zero but no short entry, which carries a cost.
    let manager = book::manager_json(&json);
    assert!(manager["sales"][0].get("shorts").is_none());
    assert_eq!(manager["products"][0]["piece_qty"], -2);

    // A fixture rebuilt from the book cancels and restores exactly.
    let (mut rebuilt, _) = ConfirmationFixture::from_owner_book(&owner).unwrap();
    let again = rebuilt
        .owner_book(OWNER, &ManualCashBook::default())
        .unwrap();
    assert_eq!(
        (&again.settings, &again.products, &again.sales),
        (&owner.settings, &owner.products, &owner.sales)
    );
    rebuilt.cancel_sale(Role::Manager, DraftId::new(1)).unwrap();
    assert_eq!(pieces(&rebuilt, LIME), 50);
    rebuilt.undo_cancel_sale(OWNER, DraftId::new(1)).unwrap();
    assert_eq!(pieces(&rebuilt, LIME), -2);

    // A book from before has no shortage keys and loads as before.
    let mut old = json.clone();
    old["settings"]
        .as_object_mut()
        .unwrap()
        .remove("next_short");
    for sale in old["sales"].as_array_mut().unwrap() {
        sale.as_object_mut().unwrap().remove("shorts");
    }
    for product in old["products"].as_array_mut().unwrap() {
        product.as_object_mut().unwrap().remove("count_short");
    }
    let read = book::from_json(&old).unwrap();
    assert!(read.sales.iter().all(|sale| sale.shorts.is_empty()));
    assert_eq!(read.settings.next_short, 0);
}

/// A bill keeps the cost it was sold at when Pcs/Packet is first declared after the opening
/// stock's cost changed, and through edits that give pieces back to that lot and take more
/// from it (the reviewer's check on the allocations being repriced at the lot's new cost).
#[test]
fn a_first_pcs_per_packet_after_an_opening_cost_change_keeps_the_sold_cost() {
    use alm_core::confirmation::ProductCosts;
    let mut shop = fixture().unwrap();
    let opening = shop
        .product_costs(OWNER, LIME)
        .unwrap()
        .1
        .unwrap()
        .minor_units();
    post(&mut shop, 1, vec![DraftLine::new(LIME, n(4))]);
    let sold = Some(4 * opening);
    assert_eq!(cost(&shop, 1), sold);
    let profit = |shop: &ConfirmationFixture| {
        shop.sales_history(OWNER, day(), alm_core::confirmation::SalesPeriod::All, "")
            .unwrap()
            .profit
            .unwrap()
            .profit
    };
    let sold_profit = profit(&shop);
    shop.set_product_costs(
        OWNER,
        LIME,
        ProductCosts {
            average: None,
            opening: Some(rs(opening + 1_000)),
        },
    )
    .unwrap();
    let mut entry = shop.open_product_entry(OWNER, LIME).unwrap();
    entry.apply_packet_quantity("6").unwrap();
    shop.save_product_entry(OWNER, &entry).unwrap();
    assert_eq!(
        cost(&shop, 1),
        sold,
        "the declaration keeps the bill's cost"
    );
    assert_eq!(profit(&shop), sold_profit);
    let held: Vec<_> = shop
        .catalog()
        .allocation_snapshot()
        .into_iter()
        .filter(|a| a.0 == 1)
        .map(|a| (a.3, a.4))
        .collect();
    assert_eq!(held, [(4, sold)], "the allocation keeps it too");

    // Give one packet back, then take two more. A kept line is costed at its sold cost per
    // packet (`costAtSale`), so the bill stays at the opening stock's old ₹70 a packet; only
    // the allocation's own record follows the lot's cost now.
    let profit_cost = |shop: &ConfirmationFixture| {
        let p = shop
            .sales_history(OWNER, day(), alm_core::confirmation::SalesPeriod::All, "")
            .unwrap()
            .profit
            .unwrap();
        (
            p.cost.minor_units(),
            p.revenue.minor_units() - p.profit.minor_units(),
        )
    };
    for packets in [3, 5] {
        let mut edit = edit_of(&shop, 1);
        edit.lines[0].line = DraftLine::new(LIME, n(packets));
        shop.edit_bill(OWNER, DraftId::new(1), &edit).unwrap();
        let expected = i64::from(packets) * opening;
        assert_eq!(cost(&shop, 1), Some(expected), "{packets} packets");
        assert_eq!(profit_cost(&shop), (expected, expected));
    }
}
