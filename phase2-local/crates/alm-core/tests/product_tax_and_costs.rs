//! Products' GST %, Cess % and HSN (blank = auto), Avg Cost and Opening Stock Cost (HTML
//! `editProduct` L7657-7684, L7805-7814), the receipt average they feed (`applyReceiptCost`
//! L1004-1021) and the opening FIFO layer (`lotsFor` L1225-1238), through the Owner book.
#![cfg(feature = "demo-fixture")]
use std::num::NonZeroU32;

use alm_core::confirmation::demo_fixture::{fixture, seed_purchasing};
use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::confirmation::{
    ConfirmationFixture, ProductCosts, ProductEntryError, ProductTaxOverrides, PurchaseDraft,
    PurchaseLine, PurchaseSupplier, ReceiveLine, ReceiveRequest,
};
use alm_core::projection::book;
use alm_core::{BillDate, Money, ProductId, Role};

const OWNER: Role = Role::Owner;
const LIME: ProductId = ProductId::new(1);

const fn rs(paise: i64) -> Money {
    Money::from_minor_units(paise)
}

fn day() -> BillDate {
    BillDate::new(2025, 4, 30).unwrap()
}

fn shop() -> ConfirmationFixture {
    let mut shop = fixture().unwrap();
    seed_purchasing(&mut shop).unwrap();
    shop
}

fn receive(shop: &mut ConfirmationFixture, packets: u32, rate: i64) {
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
                    item: "Synthetic Lime".into(),
                    product_id: Some(LIME),
                    ordered: NonZeroU32::new(packets).unwrap(),
                    rate: rs(rate),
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
            quantity: packets,
            rate: rs(rate),
        }],
    })
    .unwrap();
}

fn book_round_trip(shop: &ConfirmationFixture) -> ConfirmationFixture {
    let rows = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    let read = book::from_json(&book::to_json(&rows)).unwrap();
    assert_eq!(read, rows);
    let (rebuilt, _) = ConfirmationFixture::from_owner_book(&read).unwrap();
    assert_eq!(
        rebuilt
            .owner_book(OWNER, &ManualCashBook::default())
            .unwrap(),
        rows
    );
    rebuilt
}

#[test]
fn tax_overrides_feed_gst_bills_and_blank_is_automatic() {
    let mut shop = shop();
    let auto = shop
        .fill_gst_item(OWNER, "Synthetic Lime", Some(LIME))
        .unwrap();
    let mut entry = shop.open_product_entry(OWNER, LIME).unwrap();
    entry.tax = ProductTaxOverrides {
        gst_rate: Some(1_250),
        cess: Some(100),
        hsn: Some("2202 99".into()),
    };
    shop.save_product_entry(OWNER, &entry).unwrap();
    let fill = shop
        .fill_gst_item(OWNER, "Synthetic Lime", Some(LIME))
        .unwrap();
    // `gstInfo`: the override's rate plus its cess, and the HSN as typed (OPEN-012).
    assert_eq!(
        (fill.gst_basis_points, fill.hsn.as_str()),
        (1_350, "2202 99")
    );
    let rebuilt = book_round_trip(&shop);
    assert_eq!(
        rebuilt.open_product_entry(OWNER, LIME).unwrap().tax,
        entry.tax
    );
    entry.tax = ProductTaxOverrides::default();
    shop.save_product_entry(OWNER, &entry).unwrap();
    let fill = shop
        .fill_gst_item(OWNER, "Synthetic Lime", Some(LIME))
        .unwrap();
    assert_eq!(
        (fill.gst_basis_points, fill.hsn),
        (auto.gst_basis_points, auto.hsn)
    );
}

#[test]
fn avg_cost_is_where_the_next_receipt_blends_from_and_blank_falls_back_to_the_buy_price() {
    let mut shop = shop();
    let on_hand = shop.product_stock_quantity(OWNER, LIME).unwrap().pieces;
    let buy = shop
        .open_product_entry(OWNER, LIME)
        .unwrap()
        .pricing()
        .buy();
    assert_eq!(
        shop.product_costs(OWNER, LIME).unwrap().0,
        buy,
        "no average: the buy price"
    );
    shop.set_product_costs(
        OWNER,
        LIME,
        ProductCosts {
            average: Some(rs(5_000)),
            opening: None,
        },
    )
    .unwrap();
    assert_eq!(shop.product_costs(OWNER, LIME).unwrap().0, rs(5_000));
    receive(&mut shop, 10, 8_000);
    // (on hand × 50 + 10 × 80) / (on hand + 10), half up, in paise.
    let blended = (i128::from(on_hand) * 5_000 + 10 * 8_000) * 2 / (i128::from(on_hand) + 10);
    let expected = i64::try_from((blended + 1) / 2).unwrap();
    assert_eq!(shop.product_costs(OWNER, LIME).unwrap().0, rs(expected));
    assert_eq!(
        book_round_trip(&shop).product_costs(OWNER, LIME).unwrap().0,
        rs(expected)
    );

    // 0 clears it; the next receipt starts again from the buy price, which is now 80.
    shop.set_product_costs(
        OWNER,
        LIME,
        ProductCosts {
            average: Some(rs(0)),
            opening: None,
        },
    )
    .unwrap();
    assert_eq!(shop.product_costs(OWNER, LIME).unwrap().0, rs(8_000));
    assert_eq!(
        shop.set_product_costs(Role::Manager, LIME, ProductCosts::default()),
        Err(ProductEntryError::AccessDenied)
    );
    assert_eq!(
        shop.product_costs(Role::Manager, LIME),
        Err(ProductEntryError::AccessDenied)
    );
}

#[test]
fn opening_stock_cost_values_the_opening_stock_on_hand_and_blank_leaves_it() {
    let mut shop = shop();
    let (_, opening) = shop.product_costs(OWNER, LIME).unwrap();
    let before = shop.stock_list(OWNER, "", false).unwrap().value.unwrap();
    let pieces = shop.product_stock_quantity(OWNER, LIME).unwrap().pieces;
    assert!(opening.is_some(), "the seeded stock is an opening lot");
    shop.set_product_costs(
        OWNER,
        LIME,
        ProductCosts {
            average: None,
            opening: Some(rs(4_000)),
        },
    )
    .unwrap();
    assert_eq!(shop.product_costs(OWNER, LIME).unwrap().1, Some(rs(4_000)));
    let after = shop.stock_list(OWNER, "", false).unwrap().value.unwrap();
    assert_eq!(
        after.minor_units() - before.minor_units(),
        pieces * (4_000 - opening.unwrap().minor_units()),
        "the Lime is a one-piece pack: each piece on hand is revalued"
    );
    // Blank leaves it; received stock keeps its own cost.
    receive(&mut shop, 2, 9_000);
    shop.set_product_costs(OWNER, LIME, ProductCosts::default())
        .unwrap();
    let rebuilt = book_round_trip(&shop);
    assert_eq!(
        rebuilt.product_costs(OWNER, LIME).unwrap().1,
        Some(rs(4_000))
    );
    assert_eq!(
        rebuilt.stock_list(OWNER, "", false).unwrap().value,
        Some(rs(after.minor_units() + 2 * 9_000))
    );
}

fn purchasing_buy(shop: &ConfirmationFixture) -> Money {
    let book = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    book.purchasing
        .products
        .iter()
        .find(|(id, ..)| *id == LIME.value())
        .map(|(_, _, buy)| *buy)
        .unwrap()
}

/// The HTML has one buy price: a save that leaves it alone leaves the purchasing buy price
/// alone too, as the authority does (`purchase_buy_minor` changes only with the Buy price).
#[test]
fn a_save_that_keeps_the_buy_price_leaves_the_purchasing_buy_price_alone() {
    use alm_core::confirmation::ProductText;
    let mut shop = shop();
    let purchasing = purchasing_buy(&shop);
    let mut entry = shop.open_product_entry(OWNER, LIME).unwrap();
    let buy = entry.pricing().buy();
    assert_ne!(buy, purchasing, "the seed's two buy prices differ");
    let sell = entry.pricing().sell().to_rupee_text();
    entry
        .apply_text(&ProductText {
            item: "Synthetic Lime",
            brand: "Synthetic",
            buy: &buy.to_rupee_text(),
            sell: &sell,
            reorder_level: "5",
        })
        .unwrap();
    shop.save_product_entry(OWNER, &entry).unwrap();
    assert_eq!(purchasing_buy(&shop), purchasing, "the Buy price was kept");

    let mut entry = shop.open_product_entry(OWNER, LIME).unwrap();
    entry
        .apply_text(&ProductText {
            item: "Synthetic Lime",
            brand: "Synthetic",
            buy: "71",
            sell: &sell,
            reorder_level: "5",
        })
        .unwrap();
    shop.save_product_entry(OWNER, &entry).unwrap();
    assert_eq!(
        purchasing_buy(&shop),
        rs(7_100),
        "a changed Buy price follows"
    );
}
