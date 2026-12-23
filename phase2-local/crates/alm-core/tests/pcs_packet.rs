//! Pcs/Packet from the Products form (the HTML's `editProduct` `packetQty`) under DEC-035.
use std::num::NonZeroU32;

use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::confirmation::{
    ConfirmationFixture, PhysicalCountInput, ProductEntryError, ProductPriceInput, PurchaseDraft,
    PurchaseLine, PurchaseSupplier, ReceiveLine, ReceiveRequest, RequestId,
};
use alm_core::{
    BillDate, CrateComponent, CrateRow, DraftCustomer, DraftCustomerId, DraftId, Money, ProductId,
    ProvisionalDraft, Role, SaleUnit,
};

const OWNER: Role = Role::Owner;
const SEED: ProductId = ProductId::new(1);
const SIX: ProductId = ProductId::new(2);

fn day() -> BillDate {
    BillDate::new(2025, 4, 30).unwrap()
}

const fn money(minor: i64) -> Money {
    Money::from_minor_units(minor)
}

fn shop() -> ConfirmationFixture {
    ConfirmationFixture::with_ordered_lots(SEED, &[(5, money(80))], money(200)).unwrap()
}

fn create(shop: &mut ConfirmationFixture, pack: &str) -> Result<(), ProductEntryError> {
    let mut entry = shop.begin_product_entry(OWNER, SIX)?;
    entry.item = "Synthetic Six Pack".into();
    entry
        .apply_price(ProductPriceInput::Buy(money(3_000)))
        .unwrap();
    entry
        .apply_price(ProductPriceInput::Sell(money(6_000)))
        .unwrap();
    entry.apply_packet_quantity(pack)?;
    shop.save_product_entry(OWNER, &entry)
}

fn edit(
    shop: &mut ConfirmationFixture,
    id: ProductId,
    pack: &str,
) -> Result<(), ProductEntryError> {
    let mut entry = shop.open_product_entry(OWNER, id)?;
    if entry.item.is_empty() {
        entry.item = "Synthetic Seed".into();
    }
    entry.apply_packet_quantity(pack)?;
    shop.save_product_entry(OWNER, &entry)
}

fn receive(shop: &mut ConfirmationFixture, id: ProductId, packets: u32) {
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
                    product_id: Some(id),
                    ordered: NonZeroU32::new(packets).unwrap(),
                    rate: money(3_000),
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
            rate: money(3_000),
        }],
    })
    .unwrap();
}

fn sell_pieces(shop: &mut ConfirmationFixture, draft: u64, id: ProductId, pieces: u32) {
    let draft_id = DraftId::new(draft);
    let mut bill = ProvisionalDraft::new(draft_id, vec![])
        .with_customer(DraftCustomer::Selected {
            id: DraftCustomerId::new("buyer".into()),
            name: "Buyer".into(),
        })
        .with_bill_date(Some(day()));
    bill.add_crate_row(
        CrateRow::new(
            NonZeroU32::MIN,
            vec![CrateComponent::new(
                id,
                NonZeroU32::new(pieces).unwrap(),
                SaleUnit::Piece,
            )],
        )
        .with_price("Loose".into(), money(4_000)),
    );
    shop.register_draft(bill).unwrap();
    let review = shop.review_named(OWNER, draft_id, money(0)).unwrap();
    shop.confirm(OWNER, RequestId::new(draft), &review).unwrap();
}

fn count_to_zero(shop: &mut ConfirmationFixture, id: ProductId) {
    shop.submit_physical_count(
        OWNER,
        PhysicalCountInput {
            product: id,
            counted: "0",
            loose: Some("0"),
            on_hand_pieces: None,
            pack: None,
            fridge: None,
            date: day(),
            reason: None,
            note: None,
        },
    )
    .unwrap();
}

/// `(pack, piece price, case price)` of the product's checkout terms. DEC-039: the piece price is
/// the MRP (zero while none is set), no longer the sell rate divided by the pack.
fn terms(shop: &ConfirmationFixture, id: ProductId) -> Option<(u32, i64, i64)> {
    shop.owner_book(OWNER, &ManualCashBook::default())
        .unwrap()
        .checkout_terms
        .iter()
        .find(|t| t.0 == id.value())
        .map(|t| (t.1, t.2.minor_units(), t.3.minor_units()))
}

fn lot_packs(shop: &ConfirmationFixture, id: ProductId) -> Vec<(u32, u32)> {
    let book = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    let product = book.products.iter().find(|p| p.id == id.value()).unwrap();
    product
        .lots
        .iter()
        .filter(|lot| lot.piece_qty > 0)
        .map(|lot| (lot.piece_qty, lot.pack_size))
        .collect()
}

#[test]
fn a_pack_of_six_from_products_receives_and_sells_in_pieces() {
    let mut shop = shop();

    create(&mut shop, "6").unwrap();
    receive(&mut shop, SIX, 5);
    sell_pieces(&mut shop, 1, SIX, 4);

    assert_eq!(terms(&shop, SIX), Some((6, 0, 6_000)));
    assert_eq!(shop.product_stock_pieces(SIX), Some(26));
    let count = shop.open_physical_count(OWNER, SIX).unwrap();
    assert_eq!((count.on_hand, count.pack), (4, 6));
    assert_eq!(
        shop.open_product_entry(OWNER, SIX).unwrap().packet_quantity,
        NonZeroU32::new(6)
    );
}

#[test]
fn a_declared_pack_is_refused_while_pieces_are_on_hand() {
    let mut shop = shop();
    create(&mut shop, "6").unwrap();
    receive(&mut shop, SIX, 5);
    sell_pieces(&mut shop, 1, SIX, 4);
    let state = |shop: &ConfirmationFixture| {
        let entry = shop.open_product_entry(OWNER, SIX).unwrap();
        (
            terms(shop, SIX),
            shop.product_stock_pieces(SIX),
            lot_packs(shop, SIX),
            entry.packet_quantity,
            entry.brand,
        )
    };
    let before = state(&shop);

    let mut entry = shop.open_product_entry(OWNER, SIX).unwrap();
    entry.brand = "Changed".into();
    entry.apply_packet_quantity("12").unwrap();
    let refused = shop.save_product_entry(OWNER, &entry).unwrap_err();

    assert_eq!(refused, ProductEntryError::PackChangeWithStock);
    assert_eq!(
        refused.warning_text().as_deref(),
        Some(alm_core::confirmation::PACKET_QUANTITY_WITH_STOCK)
    );
    assert_eq!(state(&shop), before);
}

#[test]
fn a_declared_pack_changes_at_zero_stock_and_old_lots_keep_theirs() {
    let mut shop = shop();
    create(&mut shop, "6").unwrap();
    receive(&mut shop, SIX, 5);
    sell_pieces(&mut shop, 1, SIX, 4);
    count_to_zero(&mut shop, SIX);

    edit(&mut shop, SIX, "12").unwrap();
    receive(&mut shop, SIX, 2);

    assert_eq!(terms(&shop, SIX), Some((12, 0, 6_000)));
    assert_eq!(shop.product_stock_pieces(SIX), Some(24));
    assert_eq!(lot_packs(&shop, SIX), [(24, 12)]);
    let book = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    let six = book.products.iter().find(|p| p.id == SIX.value()).unwrap();
    assert!(six.lots.iter().any(|lot| lot.pack_size == 6));
    assert_eq!(book.sales[0].allocations[0].pack_size, 6);
}

#[test]
fn the_first_declaration_converts_the_packets_on_hand() {
    let mut shop = shop();
    assert_eq!(terms(&shop, SEED), None);

    edit(&mut shop, SEED, "6").unwrap();

    assert_eq!(shop.product_stock_pieces(SEED), Some(30));
    assert_eq!(shop.open_physical_count(OWNER, SEED).unwrap().on_hand, 5);
    assert_eq!(terms(&shop, SEED), Some((6, 0, 200)));
    assert_eq!(lot_packs(&shop, SEED), [(30, 6)]);
}

#[test]
fn an_unchanged_or_absent_pack_writes_no_checkout_terms() {
    let mut shop = shop();
    create(&mut shop, "").unwrap();
    edit(&mut shop, SEED, "1").unwrap();
    assert_eq!((terms(&shop, SIX), terms(&shop, SEED)), (None, None));

    create_six_with_stock(&mut shop);
    let mut older = shop.open_product_entry(OWNER, SIX).unwrap();
    older.packet_quantity = None;
    older.brand = "Synthetic Co".into();
    shop.save_product_entry(OWNER, &older).unwrap();

    assert_eq!(terms(&shop, SIX), Some((6, 0, 6_000)));
    assert_eq!(shop.product_stock_pieces(SIX), Some(30));
}

fn create_six_with_stock(shop: &mut ConfirmationFixture) {
    edit(shop, SIX, "6").unwrap();
    receive(shop, SIX, 5);
}

#[test]
fn pcs_packet_text_follows_the_html_and_refuses_what_breaks_pieces() {
    let shop = shop();
    let mut entry = shop.begin_product_entry(OWNER, SIX).unwrap();
    for (text, pieces) in [("", 1), ("0", 1), ("00", 1), (" 6 ", 6), ("007", 7)] {
        entry.apply_packet_quantity(text).unwrap();
        assert_eq!(entry.packet_quantity, NonZeroU32::new(pieces), "{text:?}");
    }
    let before = entry.clone();
    for text in ["2.5", "-3", "abc", "6e1", "2147483648", "１２"] {
        assert_eq!(
            entry.apply_packet_quantity(text),
            Err(ProductEntryError::InvalidPacketQuantity),
            "{text:?}"
        );
        assert_eq!(entry, before, "{text:?}");
    }
    assert_eq!(
        ProductEntryError::InvalidPacketQuantity
            .warning_text()
            .as_deref(),
        Some(alm_core::confirmation::PACKET_QUANTITY_INVALID)
    );
}
