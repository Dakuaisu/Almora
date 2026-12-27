//! E5 (L6342-6356): deleting a purchase order takes the goods it received out of stock, below
//! zero if need be (DEC-041), and every bill keeps its cost and profit. Lime is 50 pieces of
//! opening stock at ₹70; the order is 10 at ₹65, a later one 20 at ₹68.
#![cfg(feature = "demo-fixture")]
use std::num::NonZeroU32;

use alm_core::confirmation::demo_fixture::{
    CUSTOMER, customer_id, directory, fixture, seed_purchasing,
};
use alm_core::confirmation::owner_billing::{SaleTerms, post_saved_sale};
use alm_core::confirmation::{
    ConfirmationFixture, PaymentMode, PhysicalCountInput, PurchaseDraft, PurchaseError,
    PurchaseLine, PurchaseOrderId, PurchaseProduct, PurchaseSupplier, ReceiveLine, ReceiveRequest,
};
use alm_core::{
    BillDate, DraftCustomer, DraftId, DraftLine, Money, ProductId, ProvisionalDraft, Role,
};

const OWNER: Role = Role::Owner;
const LIME: ProductId = ProductId::new(1);

fn shop() -> ConfirmationFixture {
    let mut shop = fixture().unwrap();
    seed_purchasing(&mut shop).unwrap();
    shop
}

fn day() -> BillDate {
    BillDate::new(2025, 4, 30).unwrap()
}

fn order(shop: &mut ConfirmationFixture, rate: i64) -> PurchaseOrderId {
    let line = PurchaseLine {
        item: "Synthetic Lime".into(),
        product_id: Some(LIME),
        ordered: NonZeroU32::new(30).unwrap(),
        rate: Money::from_minor_units(rate),
    };
    let draft = PurchaseDraft {
        supplier: Some(PurchaseSupplier {
            id: None,
            name: "Synthetic Depot".into(),
        }),
        date: Some(day()),
        note: String::new(),
        items: vec![line],
    };
    shop.save_purchase_order(OWNER, &draft).unwrap()
}

fn receive(shop: &mut ConfirmationFixture, id: PurchaseOrderId, quantity: u32, rate: i64) {
    let lines = [ReceiveLine {
        quantity,
        rate: Money::from_minor_units(rate),
    }];
    let request = ReceiveRequest {
        role: OWNER,
        id,
        date: Some(day()),
        today: day(),
        lines: &lines,
    };
    shop.receive_purchase_order(request).unwrap();
}

fn post(shop: &mut ConfirmationFixture, id: u64, pieces: u32) {
    let draft = ProvisionalDraft::new(
        DraftId::new(id),
        vec![DraftLine::new(LIME, NonZeroU32::new(pieces).unwrap())],
    )
    .with_customer(DraftCustomer::Selected {
        id: customer_id(),
        name: CUSTOMER.into(),
    })
    .with_bill_date(Some(day()));
    let terms = SaleTerms {
        date: "2025-04-30",
        paid: "0",
        mode: PaymentMode::Credit,
    };
    post_saved_sale(shop, &directory(), OWNER, &draft, terms).unwrap();
}

fn delete(shop: &mut ConfirmationFixture, id: PurchaseOrderId) {
    let edits = shop.purchase_orders(OWNER).unwrap()[id.index()].edits();
    shop.delete_purchase_order(OWNER, id, edits).unwrap();
}

fn pieces(shop: &ConfirmationFixture) -> i64 {
    shop.product_stock_pieces(LIME).unwrap()
}

fn cost(shop: &ConfirmationFixture, bill: u64) -> Option<i64> {
    shop.catalog().allocated_cost(DraftId::new(bill)).unwrap()
}

/// The bill's short entries: `(line, pieces, cost a packet)`.
fn shorts(shop: &ConfirmationFixture, bill: u64) -> Vec<(usize, u32, i64)> {
    (shop.catalog().short_snapshot().into_iter())
        .filter(|short| short.0 == bill)
        .map(|(_, line, _, pieces, unit, _)| (line, pieces, unit))
        .collect()
}

/// The bill's total and frozen cost, and so its profit, as it was posted.
fn bill(shop: &ConfirmationFixture, id: u64) -> (Money, Option<i64>) {
    let (_, receipt) = shop.current_sale(OWNER, DraftId::new(id)).unwrap();
    (receipt.total, cost(shop, id))
}

#[test]
fn nothing_received_deletes_the_order_alone() {
    let mut shop = shop();
    let id = order(&mut shop, 6_500);
    let before = (pieces(&shop), shop.catalog().lot_snapshot(LIME));
    delete(&mut shop, id);
    assert_eq!((pieces(&shop), shop.catalog().lot_snapshot(LIME)), before);
    let saved = &shop.purchase_orders(OWNER).unwrap()[id.index()];
    assert!(saved.deleted() && saved.edits() == 1);
    assert!(shop.purchase_order_list(OWNER).unwrap().rows.is_empty());
    // Refused once deleted, and a stale count is refused before anything changes.
    assert_eq!(
        shop.delete_purchase_order(OWNER, id, 1),
        Err(PurchaseError::OrderNotFound)
    );
    let other = order(&mut shop, 6_500);
    assert_eq!(
        shop.delete_purchase_order(OWNER, other, 3),
        Err(PurchaseError::StaleOrder)
    );
    assert_eq!(
        shop.delete_purchase_order(Role::Manager, other, 0),
        Err(PurchaseError::AccessDenied)
    );
}

#[test]
fn received_and_unsold_stock_goes_back_down_and_purchased_forgets_it() {
    let mut shop = shop();
    let id = order(&mut shop, 6_500);
    receive(&mut shop, id, 10, 6_500);
    assert_eq!(
        (pieces(&shop), shop.catalog().lot_snapshot(LIME)),
        (60, vec![50, 10])
    );
    delete(&mut shop, id);
    assert_eq!(
        (pieces(&shop), shop.catalog().lot_snapshot(LIME)),
        (50, vec![50, 0])
    );
    let value = shop.stock_list(OWNER, "", false).unwrap().value;
    assert_eq!(value.map(Money::minor_units), Some(50 * 7_000 + 40 * 3_800));
    let counts = shop.stock_counts(OWNER).unwrap();
    assert_eq!(
        counts[&LIME.value()].purchased,
        alm_core::confirmation::PacketRatio::ZERO
    );
}

#[test]
fn partly_sold_the_bills_pieces_are_short_at_their_cost_and_a_later_lot_covers_them() {
    let mut shop = shop();
    let id = order(&mut shop, 6_500);
    receive(&mut shop, id, 10, 6_500);
    post(&mut shop, 1, 55);
    let sold = bill(&shop, 1);
    assert_eq!(sold.1, Some(50 * 7_000 + 5 * 6_500));
    let later = order(&mut shop, 6_800);
    receive(&mut shop, later, 20, 6_800);
    delete(&mut shop, id);
    // 50 + 10 + 20 received, 55 sold, the order's 10 gone; the bill's 5 come from the later lot.
    assert_eq!(
        (pieces(&shop), shop.catalog().lot_snapshot(LIME)),
        (15, vec![0, 0, 15])
    );
    assert!(shorts(&shop, 1).is_empty());
    assert_eq!(bill(&shop, 1), sold, "the bill keeps its cost and profit");
}

#[test]
fn sold_out_the_later_lot_covers_every_piece_the_bill_took() {
    let mut shop = shop();
    let id = order(&mut shop, 6_500);
    receive(&mut shop, id, 10, 6_500);
    post(&mut shop, 1, 60);
    let sold = bill(&shop, 1);
    let later = order(&mut shop, 6_800);
    receive(&mut shop, later, 20, 6_800);
    delete(&mut shop, id);
    assert_eq!(
        (pieces(&shop), shop.catalog().lot_snapshot(LIME)),
        (10, vec![0, 0, 10])
    );
    assert_eq!(bill(&shop, 1), sold);
}

#[test]
fn counted_down_since_the_counts_pieces_are_its_shortage() {
    let mut shop = shop();
    post(&mut shop, 1, 50);
    let id = order(&mut shop, 6_500);
    receive(&mut shop, id, 10, 6_500);
    let count = PhysicalCountInput {
        product: LIME,
        counted: "7",
        loose: Some("0"),
        on_hand_pieces: None,
        pack: None,
        fridge: None,
        date: day(),
        reason: None,
        note: None,
    };
    shop.submit_physical_count(OWNER, count).unwrap();
    let sold = bill(&shop, 1);
    delete(&mut shop, id);
    // As if never received: 50 sold of 50, and the 3 the count found missing are missing still.
    assert_eq!(pieces(&shop), -3);
    assert_eq!(shop.catalog().held_and_count_short(LIME).1, 3);
    assert_eq!(bill(&shop, 1), sold);
}

#[test]
fn a_bill_cancelled_before_and_restored_after_takes_its_pieces_short() {
    let mut shop = shop();
    let id = order(&mut shop, 6_500);
    receive(&mut shop, id, 10, 6_500);
    post(&mut shop, 1, 55);
    let sold = bill(&shop, 1);
    shop.cancel_sale(OWNER, DraftId::new(1)).unwrap();
    delete(&mut shop, id);
    assert_eq!(
        (pieces(&shop), shop.catalog().lot_snapshot(LIME)),
        (50, vec![50, 0])
    );
    shop.undo_cancel_sale(OWNER, DraftId::new(1)).unwrap();
    // No lot holds them now: short at the buy price, which the receipt set and the delete
    // leaves, as in the HTML.
    assert_eq!(pieces(&shop), -5);
    assert_eq!(shorts(&shop, 1), [(0, 5, 6_500)]);
    assert_eq!(bill(&shop, 1), sold);
}

#[test]
fn stock_ends_below_zero_when_no_other_lot_holds_the_bills_pieces() {
    let mut shop = shop();
    let id = order(&mut shop, 6_500);
    receive(&mut shop, id, 10, 6_500);
    post(&mut shop, 1, 58);
    let sold = bill(&shop, 1);
    delete(&mut shop, id);
    assert_eq!(
        (pieces(&shop), shop.catalog().lot_snapshot(LIME)),
        (-8, vec![0, 0])
    );
    assert_eq!(
        shorts(&shop, 1),
        [(0, 8, 6_500)],
        "short at the cost they were sold at"
    );
    assert_eq!(bill(&shop, 1), sold);
}

/// `new` with no stock, no buy price and no lot, ordered and received at no rate: its lot costs
/// the order's ₹65.
fn new_product_received(shop: &mut ConfirmationFixture, new: ProductId) -> PurchaseOrderId {
    let item = "Synthetic New".to_owned();
    shop.add_product(new, 0, Money::from_minor_units(9_000))
        .unwrap();
    shop.register_purchase_product(PurchaseProduct {
        id: new,
        item: item.clone(),
        buy_rate: Money::from_minor_units(0),
    })
    .unwrap();
    let draft = PurchaseDraft {
        supplier: Some(PurchaseSupplier {
            id: None,
            name: "Synthetic Depot".into(),
        }),
        date: Some(day()),
        note: String::new(),
        items: vec![PurchaseLine {
            item,
            product_id: Some(new),
            ordered: NonZeroU32::new(10).unwrap(),
            rate: Money::from_minor_units(6_500),
        }],
    };
    let id = shop.save_purchase_order(OWNER, &draft).unwrap();
    receive(shop, id, 10, 0);
    id
}

/// A shortage without a buy price costs the newest lot's rate; the deleted order's lot has none
/// left to give, as the HTML's lots are read from the orders on file.
#[test]
fn a_deleted_orders_rate_prices_no_later_shortage() {
    let new = ProductId::new(9);
    for (deleted, short_cost) in [(false, 6_500), (true, 0)] {
        let mut shop = shop();
        let id = new_product_received(&mut shop, new);
        if deleted {
            delete(&mut shop, id);
        }
        let draft = ProvisionalDraft::new(
            DraftId::new(1),
            vec![DraftLine::new(new, NonZeroU32::new(12).unwrap())],
        )
        .with_customer(DraftCustomer::Selected {
            id: customer_id(),
            name: CUSTOMER.into(),
        })
        .with_bill_date(Some(day()));
        let terms = SaleTerms {
            date: "2025-04-30",
            paid: "0",
            mode: PaymentMode::Credit,
        };
        post_saved_sale(&mut shop, &directory(), OWNER, &draft, terms).unwrap();
        let short = if deleted { 12 } else { 2 };
        assert_eq!(shorts(&shop, 1), [(0, short, short_cost)], "{deleted}");
    }
}

/// Deleting a product takes its stock with it, so its order has nothing left to give back.
#[test]
fn an_order_whose_product_was_deleted_since_is_deleted_alone() {
    let mut shop = shop();
    let new = ProductId::new(9);
    let id = new_product_received(&mut shop, new);
    shop.delete_product(OWNER, new).unwrap();
    let before = (pieces(&shop), shop.catalog().lot_snapshot(LIME));
    delete(&mut shop, id);
    assert!(shop.purchase_orders(OWNER).unwrap()[id.index()].deleted());
    assert_eq!((pieces(&shop), shop.catalog().lot_snapshot(LIME)), before);
}
