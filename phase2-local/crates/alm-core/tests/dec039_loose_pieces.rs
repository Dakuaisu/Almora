//! DEC-039: Pack Size, Unit and MRP on Products; New Bill lines sold by Packet or Piece at the
//! default rate (sell rate, or MRP per piece) or a typed rate.
use std::num::NonZeroU32;

use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::confirmation::owner_billing::{
    BillingDirectory, DirectoryCustomer, OwnerBillingError, OwnerPosting, SaleTerms,
    post_saved_sale,
};
use alm_core::confirmation::{
    ConfirmationError, ConfirmationFixture, LineEdit, PacketRatio, PhysicalCountInput,
    ProductEntryError, ProductLabel, ProductPriceInput, PurchaseDraft, PurchaseLine,
    PurchaseSupplier, ReceiveLine, ReceiveRequest, StockCounts, StockLotOrigin, StockLotsError,
    StockQuantity,
};
use alm_core::projection::book;
use alm_core::{
    BillDate, DraftCustomer, DraftCustomerId, DraftId, DraftLine, Money, ProductId,
    ProvisionalDraft, Role, SaleUnit,
};

const OWNER: Role = Role::Owner;
const SEED: ProductId = ProductId::new(1);
const SIX: ProductId = ProductId::new(2);

const fn money(minor: i64) -> Money {
    Money::from_minor_units(minor)
}

fn day() -> BillDate {
    BillDate::new(2025, 4, 30).unwrap()
}

fn n(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).unwrap()
}

fn directory() -> BillingDirectory {
    BillingDirectory {
        customers: vec![DirectoryCustomer {
            id: "buyer".into(),
            name: "Buyer".into(),
            mobile: String::new(),
            addr1: String::new(),
            addr2: String::new(),
            gstin: String::new(),
        }],
        products: vec![],
    }
}

/// A pack of six at ₹60 a packet with an MRP of ₹12.50 a piece; 5 packets received at ₹30.
fn shop() -> ConfirmationFixture {
    let mut shop =
        ConfirmationFixture::with_ordered_lots(SEED, &[(5, money(8_000))], money(20_000)).unwrap();
    let mut seed = shop.open_product_entry(OWNER, SEED).unwrap();
    seed.item = "Synthetic Seed".into();
    shop.save_product_entry(OWNER, &seed).unwrap();
    let mut entry = shop.begin_product_entry(OWNER, SIX).unwrap();
    entry.item = "Synthetic Six Pack".into();
    entry
        .apply_price(ProductPriceInput::Buy(money(3_000)))
        .unwrap();
    entry
        .apply_price(ProductPriceInput::Sell(money(6_000)))
        .unwrap();
    entry.apply_packet_quantity("6").unwrap();
    let label = entry.label.as_mut().unwrap();
    label.pack_size = " 500 ml ".into();
    label.uom = "Bottle".into();
    entry.apply_mrp("12.50").unwrap();
    shop.save_product_entry(OWNER, &entry).unwrap();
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
                    product_id: Some(SIX),
                    ordered: 5.into(),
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
            quantity: 5.into(),
            rate: money(3_000),
        }],
    })
    .unwrap();
    shop.register_customer(OWNER, &DraftCustomerId::new("buyer".into()))
        .unwrap();
    shop
}

fn bill(id: u64, lines: Vec<DraftLine>) -> ProvisionalDraft {
    ProvisionalDraft::new(DraftId::new(id), lines)
        .with_customer(DraftCustomer::Selected {
            id: DraftCustomerId::new("buyer".into()),
            name: "Buyer".into(),
        })
        .with_bill_date(Some(day()))
        .with_loading_rate(money(149))
}

fn post(shop: &mut ConfirmationFixture, draft: &ProvisionalDraft) -> Result<Money, String> {
    post_saved_sale(
        shop,
        &directory(),
        OWNER,
        draft,
        SaleTerms {
            date: "2025-04-30",
            paid: "0.10",
            mode: alm_core::confirmation::PaymentMode::Cash,
        },
    )
    .map(|receipt| receipt.total)
    .map_err(|error| format!("{error:?}"))
}

fn four_pieces() -> DraftLine {
    DraftLine::new(SIX, n(4)).with_unit(SaleUnit::Piece)
}

#[test]
fn products_store_pack_size_unit_and_mrp_and_the_piece_price_is_the_mrp() {
    let mut shop = shop();
    let form = shop.open_product_entry(OWNER, SIX).unwrap();
    assert_eq!(
        form.label,
        Some(ProductLabel {
            pack_size: "500 ml".into(),
            uom: "Bottle".into(),
            mrp: Some(money(1_250)),
        })
    );
    let row = shop
        .product_list(OWNER, "", None)
        .unwrap()
        .rows
        .into_iter()
        .find(|row| row.product == SIX)
        .unwrap();
    assert_eq!(row.label.pack(), "500 ml Bottle");
    let terms = shop
        .owner_book(OWNER, &ManualCashBook::default())
        .unwrap()
        .checkout_terms;
    assert_eq!(
        terms.iter().find(|t| t.0 == SIX.value()),
        Some(&(SIX.value(), 6, money(1_250), money(6_000)))
    );

    // Blank means not set; MRP is exact rupees and never negative.
    let mut form = shop.open_product_entry(OWNER, SIX).unwrap();
    for bad in ["-1", "12.505", "abc", "1e3"] {
        assert_eq!(
            form.apply_mrp(bad),
            Err(ProductEntryError::InvalidMrp),
            "{bad}"
        );
    }
    form.apply_mrp("").unwrap();
    shop.save_product_entry(OWNER, &form).unwrap();
    assert_eq!(shop.product_label(SIX).unwrap().mrp, None);
    let terms = shop
        .owner_book(OWNER, &ManualCashBook::default())
        .unwrap()
        .checkout_terms;
    assert_eq!(
        terms.iter().find(|t| t.0 == SIX.value()).map(|t| t.2),
        Some(money(0))
    );

    // A save from before DEC-039 (no label) leaves the stored label alone.
    let mut form = shop.open_product_entry(OWNER, SIX).unwrap();
    form.apply_mrp("12.50").unwrap();
    shop.save_product_entry(OWNER, &form).unwrap();
    let mut older = shop.open_product_entry(OWNER, SIX).unwrap();
    older.label = None;
    older.brand = "Synthetic Co".into();
    shop.save_product_entry(OWNER, &older).unwrap();
    assert_eq!(shop.product_label(SIX).unwrap().mrp, Some(money(1_250)));
    assert_eq!(shop.product_label(SIX).unwrap().uom, "Bottle");
}

#[test]
fn four_loose_pieces_of_a_six_pack_are_exact_in_stock_cost_profit_loading_and_cancel() {
    let mut shop = shop();
    assert_eq!(shop.product_stock_pieces(SIX), Some(30));

    let total = post(&mut shop, &bill(1, vec![four_pieces()])).unwrap();

    // 4 × ₹12.50 = ₹50 at the MRP; loading 4/6 of a packet at ₹1.49 rounds to ₹0.99.
    assert_eq!(total, money(5_099));
    assert_eq!(shop.product_stock_pieces(SIX), Some(26));
    let packets = shop
        .sale_packet_quantity(OWNER, DraftId::new(1))
        .unwrap()
        .unwrap();
    assert_eq!((packets.numerator(), packets.denominator()), (2, 3));
    let book = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    let sale = &book.sales[0];
    assert_eq!(sale.cost, Some(money(2_000)), "4 pieces of a ₹30 packet");
    assert!(sale.lines[0].piece);
    assert_eq!(sale.lines[0].quantity, 4);
    assert_eq!(sale.line_packs, Some(vec![6]));
    assert_eq!(sale.prices, vec![money(1_250)]);
    assert_eq!(sale.allocations[0].piece_qty, 4);
    let costs = shop
        .projection(OWNER, &directory(), &ManualCashBook::default())
        .unwrap()
        .owner
        .unwrap()
        .sale_costs;
    // Revenue ₹50 against a cost of ₹20: a profit of ₹30.
    assert_eq!(
        costs,
        vec![(DraftId::new(1), money(5_000), Some(money(2_000)))]
    );

    shop.cancel_sale(OWNER, DraftId::new(1)).unwrap();
    assert_eq!(shop.product_stock_pieces(SIX), Some(30));
    shop.undo_cancel_sale(OWNER, DraftId::new(1)).unwrap();
    assert_eq!(shop.product_stock_pieces(SIX), Some(26));
    let book = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    assert_eq!(book.sales[0].cost, Some(money(2_000)));
    assert_eq!(book.sales[0].total, money(5_099));
}

#[test]
fn a_typed_rate_posts_as_typed_and_an_untouched_rate_follows_the_current_price() {
    let mut shop = shop();
    // Typed: ₹10 a piece, whatever the MRP is when it posts.
    let typed = bill(1, vec![four_pieces().with_rate(Some(money(1_000)))]);
    let mut posting = OwnerPosting::default();
    let terms = || SaleTerms {
        date: "2025-04-30",
        paid: "0",
        mode: alm_core::confirmation::PaymentMode::Cash,
    };
    posting
        .prepare(&mut shop, &directory(), OWNER, Some(&typed), terms())
        .unwrap();
    let mut form = shop.open_product_entry(OWNER, SIX).unwrap();
    form.apply_mrp("15").unwrap();
    shop.save_product_entry(OWNER, &form).unwrap();
    // A product save changes the terms, so every review is renewed; the typed rate still holds.
    posting
        .prepare(&mut shop, &directory(), OWNER, Some(&typed), terms())
        .unwrap();
    let receipt = posting.confirm(&mut shop, OWNER, 2).unwrap();
    assert_eq!(receipt.total, money(4_000 + 99));

    // Untouched Piece: reviewed at the MRP (₹15), then the MRP changes: stale.
    let untouched = bill(2, vec![four_pieces()]);
    posting
        .prepare(&mut shop, &directory(), OWNER, Some(&untouched), terms())
        .unwrap();
    let reviewed = posting.pending(OWNER).unwrap().review().amounts().unwrap();
    assert_eq!(reviewed.subtotal, money(6_000), "4 pieces at the ₹15 MRP");
    let mut form = shop.open_product_entry(OWNER, SIX).unwrap();
    form.apply_mrp("16").unwrap();
    shop.save_product_entry(OWNER, &form).unwrap();
    assert!(matches!(
        posting.confirm(&mut shop, OWNER, 3),
        Err(OwnerBillingError::Confirmation(
            ConfirmationError::StaleReview
        ))
    ));

    // Untouched Packet: the sell rate changes after review: stale, as before DEC-039.
    let packet = bill(3, vec![DraftLine::new(SIX, n(1))]);
    posting
        .prepare(&mut shop, &directory(), OWNER, Some(&packet), terms())
        .unwrap();
    shop.set_product_price(SIX, money(6_500)).unwrap();
    assert!(matches!(
        posting.confirm(&mut shop, OWNER, 4),
        Err(OwnerBillingError::Confirmation(
            ConfirmationError::StaleReview
        ))
    ));
    assert_eq!(shop.product_stock_pieces(SIX), Some(26));
}

#[test]
fn a_piece_without_an_mrp_needs_a_typed_rate_and_a_typed_zero_or_negative_is_checked() {
    let mut shop = shop();
    let piece_of_seed = DraftLine::new(SEED, n(1)).with_unit(SaleUnit::Piece);
    assert_eq!(
        post(&mut shop, &bill(1, vec![piece_of_seed])),
        Err("Confirmation(PieceRateRequired)".into())
    );
    assert_eq!(
        post(
            &mut shop,
            &bill(1, vec![piece_of_seed.with_rate(Some(money(-1)))])
        ),
        Err("Confirmation(InvalidAmount)".into())
    );
    assert_eq!(shop.product_stock_pieces(SEED), Some(5));
    // The HTML posts a typed 0 (`+li.rate || 0`): a free line.
    let total = post(
        &mut shop,
        &bill(1, vec![piece_of_seed.with_rate(Some(money(0)))]),
    )
    .unwrap();
    assert_eq!(total, money(149), "only the loading of one packet");
    assert_eq!(shop.product_stock_pieces(SEED), Some(4));
}

#[test]
fn a_posted_line_keeps_the_pack_unit_mrp_and_pack_size_it_was_sold_with() {
    let mut shop = shop();
    post(&mut shop, &bill(1, vec![four_pieces()])).unwrap();
    post(&mut shop, &bill(2, vec![DraftLine::new(SIX, n(1))])).unwrap();
    let mut form = shop.open_product_entry(OWNER, SIX).unwrap();
    form.label = Some(ProductLabel {
        pack_size: "1 L".into(),
        uom: "Jar".into(),
        mrp: Some(money(2_000)),
    });
    shop.save_product_entry(OWNER, &form).unwrap();

    let piece = shop
        .posted_bill_image_lines(OWNER, DraftId::new(1))
        .unwrap();
    assert_eq!(
        (
            piece[0].pack.as_str(),
            piece[0].mrp,
            piece[0].packet_quantity
        ),
        ("500 ml Bottle", Some(money(1_250)), 6)
    );
    let packet = shop
        .posted_bill_image_lines(OWNER, DraftId::new(2))
        .unwrap();
    assert_eq!(packet[0].pack, "500 ml Bottle");

    // A bill posted before labels were recorded gains none from the current product.
    let mut book = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    book.sales[1].item_labels = vec![None];
    let (old, _) = ConfirmationFixture::from_owner_book(&book).unwrap();
    let lines = old.posted_bill_image_lines(OWNER, DraftId::new(2)).unwrap();
    assert_eq!((lines[0].pack.as_str(), lines[0].mrp), ("", None));
}

#[test]
fn editing_keeps_the_unit_and_the_book_rebuilds_piece_lines_for_both_roles() {
    let mut shop = shop();
    post(&mut shop, &bill(1, vec![four_pieces()])).unwrap();
    let receipt = shop
        .edit_posted_lines(
            OWNER,
            DraftId::new(1),
            &[LineEdit {
                quantity: n(5),
                price: money(1_100),
            }],
        )
        .unwrap();
    // 5 pieces at ₹11, loading 5/6 × ₹1.49 = ₹1.24.
    assert_eq!(receipt.total, money(5_500 + 124));
    assert_eq!(shop.product_stock_pieces(SIX), Some(25));

    let owner = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    let wire = book::to_json(&owner);
    let read = book::from_json(&wire).unwrap();
    assert_eq!(read, owner);
    let (rebuilt, _) = ConfirmationFixture::from_owner_book(&read).unwrap();
    let preview = rebuilt
        .bill_preview(
            OWNER,
            DraftId::new(1),
            alm_core::confirmation::BalanceMode::AsOnBillDate,
        )
        .unwrap();
    assert_eq!(preview.lines[0].quantity, n(5));
    assert!(preview.lines[0].piece);
    assert_eq!(preview.total, money(5_624));
    assert_eq!(rebuilt.product_stock_pieces(SIX), Some(25));

    // A Manager's book: the piece line and its snapshot, no cost.
    let manager = book::manager_json(&wire);
    let text = manager.to_string();
    for cost in ["\"cost\"", "allocations", "\"buy\"", "lots"] {
        assert!(!text.contains(cost), "{cost}");
    }
    let read = book::from_json(&manager).unwrap();
    assert!(read.sales[0].lines[0].piece);
    assert_eq!(read.sales[0].line_packs, Some(vec![6]));
    assert_eq!(
        read.products
            .iter()
            .find(|p| p.id == SIX.value())
            .unwrap()
            .details
            .as_ref()
            .unwrap()
            .label
            .mrp,
        Some(money(1_250))
    );
}

/// The built-in simulation journals drafts with serde (`demo-fixture`).
#[cfg(feature = "demo-fixture")]
#[test]
fn journaled_drafts_from_before_dec039_read_as_packet_lines() {
    let old = serde_json::json!({"product_id": 7, "quantity": 3});
    let line: DraftLine = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(line, DraftLine::new(ProductId::new(7), n(3)));
    assert_eq!(serde_json::to_value(line).unwrap(), old);
    let piece = DraftLine::new(ProductId::new(7), n(3))
        .with_unit(SaleUnit::Piece)
        .with_rate(Some(money(500)));
    let text = serde_json::to_value(piece).unwrap();
    assert_eq!(serde_json::from_value::<DraftLine>(text).unwrap(), piece);
}

#[test]
fn books_from_before_dec039_read_as_packet_lines_without_labels() {
    let mut shop = shop();
    post(&mut shop, &bill(1, vec![DraftLine::new(SIX, n(1))])).unwrap();
    let mut wire = book::to_json(&shop.owner_book(OWNER, &ManualCashBook::default()).unwrap());
    // An older book: no unit, no line packs, two-part items and no product label.
    let sale = &mut wire["sales"][0];
    sale.as_object_mut().unwrap().remove("line_packs");
    sale["items"] = serde_json::json!([[2, "Synthetic Six Pack"]]);
    for product in wire["products"].as_array_mut().unwrap() {
        let details = product["details"].as_object_mut().unwrap();
        for key in ["pack_size", "uom", "mrp"] {
            details.remove(key);
        }
    }
    let read = book::from_json(&wire).unwrap();
    assert_eq!(read.sales[0].item_labels, vec![None]);
    assert!(!read.sales[0].lines[0].piece);
    assert_eq!(read.sales[0].line_packs, None);
    let (rebuilt, _) = ConfirmationFixture::from_owner_book(&read).unwrap();
    assert_eq!(rebuilt.product_label(SIX), Some(&ProductLabel::default()));
    assert_eq!(
        rebuilt
            .posted_bill_image_lines(OWNER, DraftId::new(1))
            .unwrap()[0]
            .mrp,
        None
    );
}

#[test]
fn a_gst_line_takes_the_mrp_when_the_product_has_no_sell_rate() {
    let mut shop = shop();
    let fill = |shop: &ConfirmationFixture| {
        shop.fill_gst_item(OWNER, "Synthetic Six Pack", Some(SIX))
            .unwrap()
            .sell_price
    };
    assert_eq!(fill(&shop), Some(money(6_000)), "`p.sellRate` first");
    let mut form = shop.open_product_entry(OWNER, SIX).unwrap();
    form.apply_price(ProductPriceInput::Sell(money(0))).unwrap();
    shop.save_product_entry(OWNER, &form).unwrap();
    assert_eq!(fill(&shop), Some(money(1_250)), "`|| p.mrp`");
}

#[test]
fn a_crate_suggests_the_mrp_for_a_piece_component_and_the_sell_rate_for_a_packet() {
    let shop = shop();
    let suggested = shop
        .suggest_crate_price(
            OWNER,
            &[
                alm_core::CrateComponent::new(SIX, n(4), SaleUnit::Piece),
                alm_core::CrateComponent::new(SIX, n(1), SaleUnit::Case),
            ],
        )
        .unwrap();
    // `comp.unit === "Packet" ? p.sellRate : p.mrp`: 4 × ₹12.50 + ₹60.
    assert_eq!(suggested, money(5_000 + 6_000));
    // L7969: a Piece of a product with no MRP counts as nothing beside the others.
    assert_eq!(
        shop.suggest_crate_price(
            Role::Manager,
            &[
                alm_core::CrateComponent::new(SEED, n(1), SaleUnit::Piece),
                alm_core::CrateComponent::new(SIX, n(1), SaleUnit::Case),
            ],
        ),
        Ok(money(6_000))
    );
}

/// D3, `qtyMaps` (L1090): the Stock table's Purchased and Sold in packets, a piece as a part of
/// its line's pack and a crate opened into its items, a cancelled bill not sold; Fridge as last
/// counted. The same for a Manager, and in the fixture a Manager's device rebuilds from its book.
#[test]
fn the_stock_table_counts_packets_bought_and_sold_and_the_fridge_for_both_roles() {
    let mut shop = shop();
    post(
        &mut shop,
        &bill(1, vec![four_pieces(), DraftLine::new(SIX, n(1))]),
    )
    .unwrap();
    let three = DraftLine::new(SIX, n(3)).with_unit(SaleUnit::Piece);
    post(&mut shop, &bill(2, vec![three])).unwrap();
    shop.cancel_sale(OWNER, DraftId::new(2)).unwrap();
    let mut mixed = bill(3, vec![]);
    mixed.add_crate_row(
        alm_core::CrateRow::new(
            n(2),
            vec![
                alm_core::CrateComponent::new(SIX, n(1), SaleUnit::Case),
                alm_core::CrateComponent::new(SIX, n(3), SaleUnit::Piece),
            ],
        )
        .with_price("Synthetic Mix".into(), money(9_000)),
    );
    post(&mut shop, &mixed).unwrap();
    // Full packets unchanged and Loose pieces blank: only the fridge figure changes (DEC-036).
    shop.submit_physical_count(
        OWNER,
        PhysicalCountInput {
            product: SIX,
            counted: "0",
            loose: None,
            on_hand_pieces: None,
            pack: None,
            fridge: Some("4"),
            date: day(),
            reason: None,
            note: None,
        },
    )
    .unwrap();
    assert_eq!(shop.product_stock_pieces(SIX), Some(2));

    let counts = shop.stock_counts(OWNER).unwrap();
    // 4 pieces and a packet; the cancelled 3 pieces; two crates of a packet and 3 pieces.
    let six = StockCounts {
        purchased: PacketRatio::from_pieces(5, n(1)),
        sold: PacketRatio::from_pieces(4 + 6 + 2 * (6 + 3), n(6)),
        fridge: 4,
    };
    assert_eq!(counts[&SIX.value()], six);
    // The seeded stock is opening stock, not bought.
    assert_eq!(counts[&SEED.value()], StockCounts::default());
    assert_eq!(shop.stock_counts(Role::Manager).unwrap(), counts);

    let owner = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    let manager = book::from_json(&book::manager_json(&book::to_json(&owner))).unwrap();
    let (device, _) = ConfirmationFixture::from_owner_book(&manager).unwrap();
    assert_eq!(device.stock_counts(Role::Manager).unwrap(), counts);
}

/// D4, `showLots` (L1339): each unsold lot's From and Bought (opening stock, the order's number
/// and supplier, a count that found more) and nothing for what a lot from before them lacks.
#[test]
fn the_lots_dialog_names_where_each_lot_came_from_and_what_was_first_put_in() {
    let mut shop = shop();
    post(&mut shop, &bill(1, vec![four_pieces()])).unwrap();
    // 26 pieces on hand; the count finds 4 packets and 4 loose, so 2 pieces more.
    shop.submit_physical_count(
        OWNER,
        PhysicalCountInput {
            product: SIX,
            counted: "4",
            loose: Some("4"),
            on_hand_pieces: Some(26),
            pack: Some(6),
            fridge: None,
            date: day(),
            reason: None,
            note: None,
        },
    )
    .unwrap();
    let six = |pieces| StockQuantity { pieces, pack: n(6) };
    assert_eq!(
        shop.stock_lot_origins(OWNER, SIX).unwrap(),
        [
            StockLotOrigin {
                bought: Some(six(30)),
                from: Some("PO-001 · Synthetic Wholesale".into()),
            },
            StockLotOrigin {
                bought: Some(six(2)),
                from: Some("Stock count".into()),
            },
        ]
    );
    assert_eq!(
        shop.stock_lot_origins(OWNER, SEED).unwrap(),
        [StockLotOrigin {
            bought: Some(StockQuantity {
                pieces: 5,
                pack: NonZeroU32::MIN,
            }),
            from: Some("Opening stock".into()),
        }]
    );
    assert_eq!(
        shop.stock_lot_origins(Role::Manager, SIX),
        Err(StockLotsError::AccessDenied)
    );

    let mut old = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    for lot in old.products.iter_mut().flat_map(|p| &mut p.lots) {
        (lot.first, lot.source) = (None, None);
    }
    let (old, _) = ConfirmationFixture::from_owner_book(&old).unwrap();
    let blank = StockLotOrigin {
        bought: None,
        from: None,
    };
    assert_eq!(
        old.stock_lot_origins(OWNER, SIX).unwrap(),
        [blank.clone(), blank]
    );
}
