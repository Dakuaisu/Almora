use std::num::NonZeroU32;

use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::confirmation::{
    ConfirmationFixture, LineEdit, PhysicalCountInput, ProductTerms, RequestId,
};
use alm_core::{
    BillDate, CrateComponent, CrateRow, DraftCustomer, DraftCustomerId, DraftId, Money, ProductId,
    ProvisionalDraft, Role, SaleUnit,
};

#[test]
fn loose_crate_post_and_cancel_preserve_piece_stock() {
    let product = ProductId::new(1);
    let mut fixture = ConfirmationFixture::with_ordered_lots(
        product,
        &[(10, Money::from_minor_units(100))],
        Money::from_minor_units(300),
    )
    .unwrap();
    fixture
        .set_checkout_product(
            product,
            ProductTerms {
                pack: NonZeroU32::new(3).unwrap(),
                piece_price: Money::from_minor_units(100),
                case_price: Money::from_minor_units(300),
            },
        )
        .unwrap();
    let id = DraftId::new(1);
    let mut draft = ProvisionalDraft::new(id, vec![])
        .with_customer(DraftCustomer::Selected {
            id: DraftCustomerId::new("buyer".into()),
            name: "Buyer".into(),
        })
        .with_bill_date(Some(BillDate::new(2025, 4, 30).unwrap()));
    draft.add_crate_row(
        CrateRow::new(
            NonZeroU32::new(1).unwrap(),
            vec![CrateComponent::new(
                product,
                NonZeroU32::new(1).unwrap(),
                SaleUnit::Piece,
            )],
        )
        .with_price("Single".into(), Money::from_minor_units(100)),
    );
    fixture.register_draft(draft).unwrap();
    let review = fixture
        .review_named(Role::Owner, id, Money::from_minor_units(1))
        .unwrap();
    fixture
        .confirm(Role::Owner, RequestId::new(1), &review)
        .unwrap();
    assert_eq!(fixture.product_stock_pieces(product), Some(29));
    fixture.cancel_sale(Role::Owner, id).unwrap();
    assert_eq!(fixture.product_stock_pieces(product), Some(30));
    fixture.undo_cancel_sale(Role::Owner, id).unwrap();
    assert_eq!(fixture.product_stock_pieces(product), Some(29));

    fixture
        .edit_posted_lines(
            Role::Owner,
            id,
            &[LineEdit {
                quantity: NonZeroU32::new(2).unwrap(),
                price: Money::from_minor_units(100),
            }],
        )
        .unwrap();
    assert_eq!(fixture.product_stock_pieces(product), Some(28));

    fixture
        .set_checkout_product(
            product,
            ProductTerms {
                pack: NonZeroU32::new(6).unwrap(),
                piece_price: Money::from_minor_units(100),
                case_price: Money::from_minor_units(600),
            },
        )
        .unwrap();
    assert_eq!(fixture.product_stock_pieces(product), Some(28));

    let book = fixture
        .owner_book(Role::Owner, &ManualCashBook::default())
        .unwrap();
    assert_eq!(book.sales[0].cost, Some(Money::from_minor_units(67)));
    assert_eq!(
        book.sales[0].allocations[0].cost,
        Some(Money::from_minor_units(67))
    );
    let encoded = alm_core::projection::book::to_json(&book);
    let manager = alm_core::projection::book::manager_json(&encoded);
    assert!(manager["products"][0]["lots"].is_null());
    assert!(manager["sales"][0]["allocations"].is_null());
    assert!(manager["sales"][0]["cost"].is_null());
    let decoded = alm_core::projection::book::from_json(&encoded).unwrap();
    let (mut restored, _) = ConfirmationFixture::from_owner_book(&decoded).unwrap();
    assert_eq!(restored.product_stock_pieces(product), Some(28));
    restored
        .edit_posted_lines(
            Role::Owner,
            id,
            &[LineEdit {
                quantity: NonZeroU32::new(3).unwrap(),
                price: Money::from_minor_units(100),
            }],
        )
        .unwrap();
    assert_eq!(restored.product_stock_pieces(product), Some(27));
    let edited = restored
        .owner_book(Role::Owner, &ManualCashBook::default())
        .unwrap();
    assert_eq!(edited.sales[0].cost, Some(Money::from_minor_units(100)));
    restored.cancel_sale(Role::Owner, id).unwrap();
    assert_eq!(restored.product_stock_pieces(product), Some(30));
    restored.undo_cancel_sale(Role::Owner, id).unwrap();
    assert_eq!(restored.product_stock_pieces(product), Some(27));
    let before = restored
        .owner_book(Role::Owner, &ManualCashBook::default())
        .unwrap();
    restored
        .submit_physical_count(
            Role::Owner,
            PhysicalCountInput {
                product,
                counted: "4",
                loose: None,
                on_hand_pieces: None,
                pack: None,
                fridge: Some("2"),
                date: BillDate::new(2025, 5, 1).unwrap(),
                reason: None,
                note: None,
            },
        )
        .unwrap();
    assert_eq!(restored.product_stock_pieces(product), Some(27));
    let book = restored
        .owner_book(Role::Owner, &ManualCashBook::default())
        .unwrap();
    assert_eq!(book.products[0].lots, before.products[0].lots);
    assert_eq!(book.settings.movement, before.settings.movement);
    let count = restored.open_physical_count(Role::Owner, product).unwrap();
    assert!(count.movements.is_empty());
    assert_eq!(count.fridge, 2);
}

#[test]
fn legacy_book_uses_checkout_pack_to_migrate_packet_stock() {
    let product = ProductId::new(1);
    let mut fixture = ConfirmationFixture::new(product, 10, Money::from_minor_units(300)).unwrap();
    fixture
        .set_checkout_product(
            product,
            ProductTerms {
                pack: NonZeroU32::new(3).unwrap(),
                piece_price: Money::from_minor_units(100),
                case_price: Money::from_minor_units(300),
            },
        )
        .unwrap();
    let book = fixture
        .owner_book(Role::Owner, &ManualCashBook::default())
        .unwrap();
    let mut json = alm_core::projection::book::to_json(&book);
    let row = json["products"][0].as_object_mut().unwrap();
    row.remove("piece_qty");
    row.remove("pack_size");
    row.get_mut("lots").unwrap().as_array_mut().unwrap()[0]
        .as_array_mut()
        .unwrap()
        .truncate(3);
    let decoded = alm_core::projection::book::from_json(&json).unwrap();
    let (restored, _) = ConfirmationFixture::from_owner_book(&decoded).unwrap();
    assert_eq!(restored.product_stock_pieces(product), Some(30));
    assert_eq!(restored.product_stock(product), Some(10));
}

#[test]
fn first_pack_scales_counts_and_cost_basis_once() {
    use alm_core::DraftLine;
    let product = ProductId::new(1);
    let day = "2025-04-30".parse().unwrap();
    let cost = Money::from_minor_units(60);
    let price = Money::from_minor_units(120);
    let mut fixture =
        ConfirmationFixture::with_ordered_lots(product, &[(10, cost)], price).unwrap();
    fixture
        .submit_physical_count(
            Role::Owner,
            PhysicalCountInput {
                product,
                counted: "8",
                loose: None,
                on_hand_pieces: None,
                pack: None,
                date: day,
                fridge: None,
                reason: None,
                note: None,
            },
        )
        .unwrap();
    let id = DraftId::new(1);
    fixture
        .register_draft(
            ProvisionalDraft::new(id, vec![DraftLine::new(product, NonZeroU32::MIN)])
                .with_customer(DraftCustomer::Selected {
                    id: DraftCustomerId::new("buyer".into()),
                    name: "Synthetic buyer".into(),
                })
                .with_bill_date(Some(day)),
        )
        .unwrap();
    let review = fixture
        .review_named(Role::Owner, id, Money::from_minor_units(0))
        .unwrap();
    fixture
        .confirm(Role::Owner, RequestId::new(1), &review)
        .unwrap();
    for pack in [6, 4] {
        fixture
            .set_checkout_product(
                product,
                ProductTerms {
                    pack: NonZeroU32::new(pack).unwrap(),
                    piece_price: Money::from_minor_units(20),
                    case_price: price,
                },
            )
            .unwrap();
        let rows = fixture
            .open_daily_piece_movement_register(Role::Owner, day)
            .unwrap();
        assert_eq!(
            (
                rows[0].opening,
                rows[0].adjustment,
                rows[0].dispatched,
                rows[0].closing
            ),
            (60, -12, 6, 42)
        );
        let book = fixture
            .owner_book(Role::Owner, &ManualCashBook::default())
            .unwrap();
        (fixture, _) = ConfirmationFixture::from_owner_book(&book).unwrap();
        fixture
            .edit_posted_lines(
                Role::Owner,
                id,
                &[LineEdit {
                    quantity: NonZeroU32::MIN,
                    price,
                }],
            )
            .unwrap();
        let book = fixture
            .owner_book(Role::Owner, &ManualCashBook::default())
            .unwrap();
        assert_eq!(book.sales[0].cost, Some(cost));
    }
}

#[test]
fn counter_and_stock_agree_at_the_exact_packet_threshold() {
    let product = ProductId::new(1);
    let day = "2025-04-30".parse().unwrap();
    let price = Money::from_minor_units(120);
    let mut shop = ConfirmationFixture::with_ordered_lots(product, &[(5, price)], price).unwrap();
    shop.save_product_reorder_default(Role::Owner, 4).unwrap();
    shop.set_checkout_product(
        product,
        ProductTerms {
            pack: NonZeroU32::new(6).unwrap(),
            piece_price: Money::from_minor_units(20),
            case_price: price,
        },
    )
    .unwrap();
    for (n, sold, remaining) in [(1, 5, 25), (2, 1, 24), (3, 1, 23)] {
        let id = DraftId::new(n);
        let mut draft = ProvisionalDraft::new(id, Vec::new())
            .with_customer(DraftCustomer::Selected {
                id: DraftCustomerId::new("buyer".into()),
                name: "Synthetic buyer".into(),
            })
            .with_bill_date(Some(day));
        draft.add_crate_row(
            CrateRow::new(
                NonZeroU32::MIN,
                vec![CrateComponent::new(
                    product,
                    NonZeroU32::new(sold).unwrap(),
                    SaleUnit::Piece,
                )],
            )
            .with_price("Synthetic crate".into(), price),
        );
        shop.register_draft(draft).unwrap();
        let review = shop
            .review_named(Role::Owner, id, Money::from_minor_units(0))
            .unwrap();
        shop.confirm(Role::Owner, RequestId::new(n), &review)
            .unwrap();
        for role in [Role::Owner, Role::Manager] {
            let stock = shop.product_stock_quantity(role, product).unwrap();
            assert_eq!(stock.pieces, remaining);
            assert_eq!(
                shop.counter(role, day).unwrap().attention.low_stock,
                usize::from(stock.is_low(4))
            );
        }
    }
}

#[test]
fn stock_workbook_round_trips_receipts_dispatch_and_half_a_packet() {
    use alm_core::confirmation::{
        PurchaseDraft, PurchaseLine, PurchaseProduct, PurchaseSupplier, ReceiveLine, ReceiveRequest,
    };
    use alm_core::synthetic_read_model::ReadModel;
    let role = Role::Owner;
    let product = ProductId::new(1);
    let day = "2025-04-30".parse().unwrap();
    let cost = Money::from_minor_units(60);
    let price = Money::from_minor_units(120);
    let mut shop = ConfirmationFixture::new(product, 0, price).unwrap();
    let mut entry = shop.open_product_entry(role, product).unwrap();
    entry.item = "Synthetic Six Pack".into();
    shop.save_product_entry(role, &entry).unwrap();
    shop.register_purchase_product(PurchaseProduct {
        id: product,
        item: entry.item.clone(),
        buy_rate: cost,
    })
    .unwrap();
    shop.set_checkout_product(
        product,
        ProductTerms {
            pack: NonZeroU32::new(6).unwrap(),
            piece_price: Money::from_minor_units(20),
            case_price: price,
        },
    )
    .unwrap();
    let po = shop
        .save_purchase_order(
            role,
            &PurchaseDraft {
                supplier: Some(PurchaseSupplier {
                    id: None,
                    name: "Synthetic Supplier".into(),
                }),
                date: Some(day),
                note: String::new(),
                items: vec![PurchaseLine {
                    item: entry.item,
                    product_id: Some(product),
                    ordered: 1.into(),
                    rate: cost,
                }],
            },
        )
        .unwrap();
    shop.receive_purchase_order(ReceiveRequest {
        role,
        id: po,
        date: None,
        today: day,
        lines: &[ReceiveLine {
            quantity: 1.into(),
            rate: cost,
        }],
    })
    .unwrap();
    let id = DraftId::new(1);
    let mut draft = ProvisionalDraft::new(id, Vec::new())
        .with_customer(DraftCustomer::Selected {
            id: DraftCustomerId::new("buyer".into()),
            name: "Synthetic buyer".into(),
        })
        .with_bill_date(Some(day));
    draft.add_crate_row(
        CrateRow::new(
            NonZeroU32::MIN,
            vec![CrateComponent::new(
                product,
                NonZeroU32::new(3).unwrap(),
                SaleUnit::Piece,
            )],
        )
        .with_price("Synthetic crate".into(), price),
    );
    shop.register_draft(draft).unwrap();
    let review = shop
        .review_named(role, id, Money::from_minor_units(1))
        .unwrap();
    shop.confirm(role, RequestId::new(1), &review).unwrap();
    let export = |shop: &ConfirmationFixture| {
        let records = shop.archive_records(role, &Default::default()).unwrap();
        let model = ReadModel::create(role, records, |_| Ok(())).unwrap();
        ReadModel::restore(role, &model.backup(role).unwrap(), |_| Ok(())).unwrap()
    };
    let model = export(&shop);
    let exact = model.records(role).unwrap().products[0]
        .inventory
        .as_ref()
        .unwrap();
    assert_eq!(
        (
            exact.purchased_pieces,
            exact.sold_pieces,
            exact.on_hand_pieces
        ),
        (Some(6), Some(3), 3)
    );
    let workbook = model.workbook(role).unwrap();
    let (_, stock) = workbook.split_once("ss:Name=\"Stock\"").unwrap();
    // Bought 1 packet, sold 3 of its 6 pieces, 3 on hand: numbers, as in the HTML's sheet, and
    // the same stock on both sheets.
    let row = |values: &[&str]| {
        values
            .iter()
            .map(|value| format!(r#"<Cell><Data ss:Type="Number">{value}</Data></Cell>"#))
            .collect::<String>()
    };
    assert!(stock.contains(&row(&["1", "0.5", "0.5"])), "{stock}");
    let (_, products) = workbook.split_once("ss:Name=\"Products\"").unwrap();
    let (products, _) = products.split_once("</Worksheet>").unwrap();
    assert!(products.contains(&(row(&["0.5"]) + "</Row>")), "{products}");
    shop.cancel_sale(role, id).unwrap();
    let model = export(&shop);
    let workbook = model.workbook(role).unwrap();
    let (_, stock) = workbook.split_once("ss:Name=\"Stock\"").unwrap();
    assert!(stock.contains(&row(&["1", "0", "1"])), "{stock}");
    let exact = model.records(role).unwrap().products[0]
        .inventory
        .as_ref()
        .unwrap();
    assert_eq!(
        (
            exact.purchased_pieces,
            exact.sold_pieces,
            exact.on_hand_pieces
        ),
        (Some(6), Some(0), 6)
    );
}

#[test]
fn whole_packet_edit_preserves_exact_fifo_basis_across_lots() {
    use alm_core::DraftLine;
    let product = ProductId::new(1);
    let id = DraftId::new(42);
    let mut fixture = ConfirmationFixture::with_ordered_lots(
        product,
        &[
            (5, Money::from_minor_units(7000)),
            (1, Money::from_minor_units(6500)),
        ],
        Money::from_minor_units(10000),
    )
    .unwrap();
    let draft = ProvisionalDraft::new(
        id,
        vec![DraftLine::new(product, NonZeroU32::new(6).unwrap())],
    )
    .with_customer(DraftCustomer::Selected {
        id: DraftCustomerId::new("buyer".into()),
        name: "Buyer".into(),
    })
    .with_bill_date(Some(BillDate::new(2025, 4, 30).unwrap()));
    fixture.register_draft(draft).unwrap();
    let review = fixture
        .review_named(Role::Owner, id, Money::from_minor_units(1))
        .unwrap();
    fixture
        .confirm(Role::Owner, RequestId::new(42), &review)
        .unwrap();
    fixture
        .edit_posted_lines(
            Role::Owner,
            id,
            &[LineEdit {
                quantity: NonZeroU32::new(6).unwrap(),
                price: Money::from_minor_units(10000),
            }],
        )
        .unwrap();
    let book = fixture
        .owner_book(Role::Owner, &ManualCashBook::default())
        .unwrap();
    assert_eq!(book.sales[0].cost, Some(Money::from_minor_units(41500)));
}
