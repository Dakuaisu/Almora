//! DEC-044: part packets and part crates. A quantity is kept as typed and taken only when it
//! comes to whole pieces; stock, lots and costs stay in pieces, and an amount is rounded once, on
//! its line.
use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::confirmation::owner_billing::{
    BillingDirectory, DirectoryCustomer, OwnerBillingError, SaleTerms, post_saved_sale,
};
use alm_core::confirmation::{
    BalanceMode, BillEdit, ConfirmationError, ConfirmationFixture, CrateTemplate,
    CrateTemplateError, DashboardPeriod, EditedCrate, EditedLine, EstimateDisplay,
    EstimateLineDisplay, EstimateRequest, MovementRange, PaymentMode, ProductPriceInput,
    PurchaseBusiness, PurchaseDraft, PurchaseError, PurchaseLine, PurchaseOrderId,
    PurchaseOrderSelection, PurchaseOutputRequest, PurchaseSupplier, ReceiveLine, ReceiveRequest,
    ReceiveResult, SupplierPriceEdit,
};
use alm_core::projection::book;
use alm_core::{
    BillDate, CrateComponent, CrateRow, DraftCustomer, DraftCustomerId, DraftId, DraftLine, Money,
    ProductId, ProvisionalDraft, Quantity, Role, SaleUnit,
};
use std::num::NonZeroU32;

const OWNER: Role = Role::Owner;
const SEED: ProductId = ProductId::new(1);
/// 24 pieces to a packet: one packet bought at ₹48 (₹2 a piece), then two at ₹72 (₹3 a piece).
const BOX: ProductId = ProductId::new(2);
/// 5 pieces to a packet.
const FIVE: ProductId = ProductId::new(3);
const SPLIT_FIVE: &str = "Synthetic Five has 5 pieces in a packet: this quantity would split a \
                          piece. Enter one that comes to whole pieces.";

const fn rs(paise: i64) -> Money {
    Money::from_minor_units(paise)
}

fn q(text: &str) -> Quantity {
    Quantity::parse(text).unwrap()
}

fn day() -> BillDate {
    BillDate::new(2025, 4, 30).unwrap()
}

fn buyer() -> DraftCustomer {
    DraftCustomer::Selected {
        id: DraftCustomerId::new("buyer".into()),
        name: "Buyer".into(),
    }
}

fn product(shop: &mut ConfirmationFixture, id: ProductId, item: &str, pack: &str, sell: i64) {
    let mut entry = shop.begin_product_entry(OWNER, id).unwrap();
    entry.item = item.into();
    entry
        .apply_price(ProductPriceInput::Sell(rs(sell)))
        .unwrap();
    entry.apply_packet_quantity(pack).unwrap();
    entry.apply_mrp("5").unwrap();
    shop.save_product_entry(OWNER, &entry).unwrap();
}

fn receive(shop: &mut ConfirmationFixture, id: ProductId, item: &str, packets: u32, rate: i64) {
    let draft = PurchaseDraft {
        supplier: Some(PurchaseSupplier {
            id: None,
            name: "Synthetic Depot".into(),
        }),
        date: Some(day()),
        note: String::new(),
        items: vec![PurchaseLine {
            item: item.into(),
            product_id: Some(id),
            ordered: packets.into(),
            rate: rs(rate),
        }],
    };
    let order = shop.save_purchase_order(OWNER, &draft).unwrap();
    shop.receive_purchase_order(ReceiveRequest {
        role: OWNER,
        id: order,
        date: Some(day()),
        today: day(),
        lines: &[ReceiveLine {
            quantity: packets.into(),
            rate: rs(rate),
        }],
    })
    .unwrap();
}

fn shop() -> ConfirmationFixture {
    let mut shop = ConfirmationFixture::with_ordered_lots(SEED, &[(1, rs(100))], rs(100)).unwrap();
    product(&mut shop, BOX, "Synthetic Box", "24", 10_001);
    receive(&mut shop, BOX, "Synthetic Box", 1, 4_800);
    receive(&mut shop, BOX, "Synthetic Box", 2, 7_200);
    product(&mut shop, FIVE, "Synthetic Five", "5", 5_500);
    receive(&mut shop, FIVE, "Synthetic Five", 4, 2_500);
    shop.register_customer(OWNER, &DraftCustomerId::new("buyer".into()))
        .unwrap();
    shop
}

fn bill(id: u64, lines: Vec<DraftLine>, crates: Vec<CrateRow>) -> ProvisionalDraft {
    let mut draft = ProvisionalDraft::new(DraftId::new(id), lines)
        .with_customer(buyer())
        .with_bill_date(Some(day()))
        .with_loading_rate(rs(149));
    for row in crates {
        draft.add_crate_row(row);
    }
    draft
}

/// The bill's total, or the words a person reads.
fn post(shop: &mut ConfirmationFixture, draft: &ProvisionalDraft) -> Result<i64, String> {
    let directory = BillingDirectory {
        customers: vec![DirectoryCustomer {
            id: "buyer".into(),
            name: "Buyer".into(),
            mobile: String::new(),
            addr1: String::new(),
            addr2: String::new(),
            gstin: String::new(),
        }],
        products: vec![],
    };
    let terms = SaleTerms {
        date: "2025-04-30",
        paid: "0",
        mode: PaymentMode::Credit,
    };
    match post_saved_sale(shop, &directory, OWNER, draft, terms) {
        Ok(receipt) => Ok(receipt.total.minor_units()),
        Err(OwnerBillingError::Confirmation(error)) => {
            Err(shop.quantity_refusal(error).unwrap_or(format!("{error:?}")))
        }
        Err(error) => Err(format!("{error:?}")),
    }
}

fn sold(shop: &ConfirmationFixture, id: u64) -> book::BookSale {
    let book = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    let sale = book.sales.iter().find(|s| s.draft == DraftId::new(id));
    sale.unwrap().clone()
}

/// Pieces left of the box, and in each lot received (the product's opening lot is empty).
fn left(shop: &ConfirmationFixture) -> (i64, Vec<u32>) {
    let book = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    let row = book.products.iter().find(|p| p.id == BOX.value()).unwrap();
    (
        row.piece_qty,
        row.lots.iter().skip(1).map(|lot| lot.piece_qty).collect(),
    )
}

/// `(line, lot pieces)` in the order they were taken.
fn taken(sale: &book::BookSale) -> Vec<(u64, u32)> {
    let taken = sale.allocations.iter();
    taken.map(|a| (a.line, a.piece_qty)).collect()
}

#[test]
fn half_a_packet_is_its_pieces_and_its_amount_is_rounded_once() {
    let mut shop = shop();
    // 0.5 × ₹100.01 = ₹50.005 → ₹50.01; half a packet's loading at ₹1.49 → ₹0.75.
    let draft = bill(1, vec![DraftLine::new(BOX, q("0.5"))], vec![]);
    assert_eq!(post(&mut shop, &draft), Ok(5_001 + 75));
    assert_eq!(left(&shop), (60, vec![12, 48]));
    let sale = sold(&shop, 1);
    assert_eq!(sale.lines[0].quantity, q("0.5"));
    assert_eq!((sale.cost, taken(&sale)), (Some(rs(2_400)), vec![(0, 12)]));
    let packets = shop.sale_packet_quantity(OWNER, DraftId::new(1)).unwrap();
    let packets = packets.unwrap();
    assert_eq!((packets.numerator(), packets.denominator()), (1, 2));

    // Every reader of the bill has the same half packet.
    let preview = shop
        .bill_preview(OWNER, DraftId::new(1), BalanceMode::Latest)
        .unwrap();
    assert_eq!(preview.lines[0].quantity, q("0.5"));
    assert_eq!(preview.items_quantity, q("0.5"));
    let mut html = String::new();
    shop.print_estimate(
        EstimateRequest {
            role: OWNER,
            draft_id: DraftId::new(1),
            balance_mode: BalanceMode::Latest,
            display: EstimateDisplay {
                today: day(),
                lines: &[EstimateLineDisplay {
                    product: BOX,
                    label: "Synthetic Box",
                }],
            },
        },
        &mut |page| html = page.html,
    )
    .unwrap();
    assert!(html.contains(">0.5<"), "{html}");
    let counts = shop.stock_counts(OWNER).unwrap()[&BOX.value()];
    assert_eq!(counts.sold, packets);
    let range = MovementRange::new(day(), day()).unwrap();
    let rows = shop.open_piece_movement_range(OWNER, range).unwrap();
    let row = rows.iter().find(|row| row.product == BOX).unwrap();
    assert_eq!((row.received, row.dispatched, row.closing), (72, 12, 60));
    let rows = shop.profit_breakdown(OWNER, day(), DashboardPeriod::Today);
    let row = rows.unwrap().unwrap().rows.remove(0);
    assert_eq!((row.quantity, row.revenue), (q("0.5"), rs(5_001)));
    assert_eq!(row.profit, rs(5_001 - 2_400));
}

#[test]
fn a_part_packet_over_two_lots_takes_the_older_ones_pieces_first() {
    let mut shop = shop();
    let draft = bill(1, vec![DraftLine::new(BOX, q("1.25"))], vec![]);
    // 1.25 × ₹100.01 = ₹125.0125; 1.25 × ₹1.49 = ₹1.8625.
    assert_eq!(post(&mut shop, &draft), Ok(12_501 + 186));
    let sale = sold(&shop, 1);
    assert_eq!(taken(&sale), [(0, 24), (0, 6)]);
    assert_eq!(sale.cost, Some(rs(24 * 200 + 6 * 300)));
    assert_eq!(left(&shop), (42, vec![0, 42]));

    // Two lines of the same product share the lots too, and stock never blocks them (DEC-041).
    let two = vec![
        DraftLine::new(BOX, q("0.5")),
        DraftLine::new(BOX, q("1.75")),
    ];
    post(&mut shop, &bill(2, two, vec![])).unwrap();
    let sale = sold(&shop, 2);
    assert_eq!(taken(&sale), [(0, 12), (1, 30)]);
    assert_eq!((sale.shorts[0].line, sale.shorts[0].piece_qty), (1, 12));
    assert_eq!(left(&shop).0, -12);
}

fn party(quantity: &str, components: Vec<CrateComponent>) -> CrateRow {
    CrateRow::new(q(quantity), components).with_price("Synthetic Party".into(), rs(20_101))
}

fn component(product: ProductId, quantity: &str, unit: SaleUnit) -> CrateComponent {
    CrateComponent::new(product, q(quantity), unit)
}

#[test]
fn half_a_crate_with_a_repeated_product_takes_half_of_each() {
    let mut shop = shop();
    let contents = vec![
        component(BOX, "1", SaleUnit::Case),
        component(FIVE, "2", SaleUnit::Case),
        component(BOX, "0.5", SaleUnit::Case),
        component(BOX, "6", SaleUnit::Piece),
    ];
    let draft = bill(1, vec![], vec![party("0.5", contents)]);
    // Half of ₹201.01 → ₹100.51; ½ + 1 + ¼ + ⅛ packets at ₹1.49 = ₹2.79375.
    assert_eq!(post(&mut shop, &draft), Ok(10_051 + 279));
    let sale = sold(&shop, 1);
    assert_eq!(sale.crate_rows[0].quantity, q("0.5"));
    assert_eq!(taken(&sale), [(0, 12), (1, 5), (2, 6), (3, 3)]);
    assert_eq!(sale.cost, Some(rs(21 * 200 + 2_500)));
    assert_eq!(left(&shop), (51, vec![3, 48]));
}

#[test]
fn a_quantity_that_splits_a_piece_is_refused_in_words_and_nothing_changes() {
    let mut shop = shop();
    let before = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    let line = |quantity| vec![DraftLine::new(FIVE, q(quantity))];
    for (lines, crates) in [
        (line("0.5"), vec![]),
        (line("1.333"), vec![]),
        // One of five products is enough: half a crate holds 2.5 pieces of it.
        (
            vec![],
            vec![party(
                "0.5",
                vec![
                    component(BOX, "1", SaleUnit::Case),
                    component(FIVE, "1", SaleUnit::Case),
                ],
            )],
        ),
        (
            vec![DraftLine::new(BOX, q("0.5"))],
            vec![party("0.5", vec![component(FIVE, "3", SaleUnit::Piece)])],
        ),
    ] {
        // The form asks the same before it is sent.
        let checked = lines
            .iter()
            .map(|line| shop.check_pieces(line.product_id(), line.quantity(), line.unit()))
            .chain(crates.iter().map(|row| shop.check_crate_row(row)))
            .find_map(Result::err);
        let words = checked.and_then(|error| shop.quantity_refusal(error));
        assert_eq!(words.as_deref(), Some(SPLIT_FIVE));
        let refused = post(&mut shop, &bill(1, lines, crates));
        assert_eq!(refused, Err(SPLIT_FIVE.into()));
    }
    let pieces = "Pieces of Synthetic Box must be a whole number.";
    let half_piece = DraftLine::new(BOX, q("1.5")).with_unit(SaleUnit::Piece);
    assert_eq!(
        post(&mut shop, &bill(1, vec![half_piece], vec![])),
        Err(pieces.into())
    );
    let two_halves = party("2", vec![component(BOX, "0.5", SaleUnit::Piece)]);
    assert_eq!(
        post(&mut shop, &bill(1, vec![], vec![two_halves])),
        Err(pieces.into())
    );
    let after = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    assert_eq!(after, before);
    // 0.2 of a five-piece packet is one piece, and is taken.
    assert_eq!(
        post(&mut shop, &bill(1, line("0.2"), vec![])),
        Ok(1_100 + 30)
    );
}

#[test]
fn a_saved_crate_holds_part_packets_that_come_to_whole_pieces() {
    let mut shop = shop();
    let template = |components| CrateTemplate {
        name: "Synthetic Party".into(),
        price: rs(20_000),
        components,
    };
    let half = vec![
        component(BOX, "0.5", SaleUnit::Case),
        component(BOX, "3", SaleUnit::Piece),
    ];
    // 0.5 × ₹100.01 → ₹50.01, and three pieces at the ₹5 MRP.
    assert_eq!(
        shop.suggest_crate_price(OWNER, &half),
        Ok(rs(5_001 + 1_500))
    );
    let id = shop
        .save_crate_template(OWNER, template(half.clone()))
        .unwrap();
    let list = shop.crate_template_list(OWNER).unwrap();
    assert_eq!(list[0].contents, "0.5cs Synthetic Box + 3pc Synthetic Box");
    let split = template(vec![component(FIVE, "0.5", SaleUnit::Case)]);
    let Err(CrateTemplateError::Quantity(error)) =
        shop.edit_crate_template(OWNER, id, split.clone())
    else {
        panic!("a split piece was saved");
    };
    assert_eq!(shop.quantity_refusal(error).as_deref(), Some(SPLIT_FIVE));
    assert!(shop.save_crate_template(OWNER, split).is_err());
    assert_eq!(shop.crate_template(OWNER, id).unwrap().components, half);

    let mut draft = bill(1, vec![], vec![]);
    shop.load_crate_template(OWNER, id, q("1.5"), &mut draft)
        .unwrap_or_else(|error| panic!("{error:?}"));
    // 1.5 crates hold 0.75 packet and 4.5 pieces.
    assert_eq!(
        post(&mut shop, &draft),
        Err(alm_core::confirmation::splits_piece(
            "Synthetic Box",
            NonZeroU32::new(24).unwrap()
        ))
    );
}

/// The bill as Edit Bill opens it: every line and crate row kept.
fn edit_of(shop: &ConfirmationFixture, id: u64) -> BillEdit {
    let (review, receipt) = shop.current_sale(OWNER, DraftId::new(id)).unwrap();
    let draft = review.draft();
    let prices = review.unit_prices();
    BillEdit {
        revision: shop.sale_revision(OWNER, DraftId::new(id)).unwrap(),
        customer: draft.customer().clone(),
        date: day(),
        mode: review.mode(),
        paid: receipt.received.unwrap(),
        loading_rate: review.loading_rate(),
        lines: (draft.lines().iter().zip(prices).enumerate())
            .map(|(index, (line, price))| EditedLine {
                keep: Some(index),
                line: *line,
                price: *price,
            })
            .collect(),
        crates: (draft.crate_rows().iter().enumerate())
            .map(|(index, row)| EditedCrate {
                keep: Some(index),
                row: row.clone(),
            })
            .collect(),
        note: None,
    }
}

#[test]
fn a_sale_edited_cancelled_and_restored_holds_the_same_pieces() {
    let mut shop = shop();
    let crates = vec![party("0.5", vec![component(BOX, "1", SaleUnit::Case)])];
    let lines = vec![DraftLine::new(BOX, q("0.5"))];
    post(&mut shop, &bill(1, lines, crates)).unwrap();
    assert_eq!(left(&shop), (48, vec![0, 48]));

    let id = DraftId::new(1);
    let mut edit = edit_of(&shop, 1);
    edit.lines[0].line = DraftLine::new(BOX, q("0.75")).with_rate(edit.lines[0].line.rate());
    edit.crates[0].row = edit.crates[0].row.with_quantity(q("1.25"));
    let amounts = shop.bill_edit_amounts(OWNER, id, &edit).unwrap();
    // 0.75 × ₹100.01 = ₹75.0075; 1.25 × ₹201.01 = ₹251.2625; two packets of loading.
    assert_eq!(amounts.lines, [rs(7_501)]);
    assert_eq!(amounts.crates, [rs(25_126)]);
    assert_eq!(amounts.loading, rs(298));
    let receipt = shop.edit_bill(OWNER, id, &edit).unwrap();
    assert_eq!(receipt.total, rs(7_501 + 25_126 + 298));
    assert_eq!(left(&shop), (24, vec![0, 24]));
    let edited = sold(&shop, 1);
    assert_eq!(edited.lines[0].quantity, q("0.75"));
    assert_eq!(edited.crate_rows[0].quantity, q("1.25"));

    let mut split = edit_of(&shop, 1);
    split.lines.push(EditedLine {
        keep: None,
        line: DraftLine::new(FIVE, q("0.5")),
        price: rs(5_500),
    });
    let error = shop.edit_bill(OWNER, id, &split).unwrap_err();
    assert_eq!(shop.quantity_refusal(error).as_deref(), Some(SPLIT_FIVE));
    // The form is told which row it is: the second line, else the crate row after the lines.
    assert_eq!(
        shop.bill_edit_split(OWNER, id, &split),
        Ok(Some((1, error)))
    );
    split.lines[1].line = DraftLine::new(FIVE, q("0.2"));
    assert_eq!(shop.bill_edit_split(OWNER, id, &split), Ok(None));
    split.crates[0].row = split.crates[0].row.with_quantity(q("0.01"));
    assert!(matches!(
        shop.bill_edit_split(OWNER, id, &split),
        Ok(Some((
            2,
            ConfirmationError::SplitsPiece { product: BOX, .. }
        )))
    ));
    assert!(matches!(error, ConfirmationError::SplitsPiece { .. }));
    assert_eq!(sold(&shop, 1), edited);

    shop.cancel_sale(OWNER, id).unwrap();
    assert_eq!(left(&shop), (72, vec![24, 48]));
    shop.undo_cancel_sale(OWNER, id).unwrap();
    assert_eq!(left(&shop).0, 24);
    let restored = sold(&shop, 1);
    assert_eq!((restored.total, restored.cost), (edited.total, edited.cost));
    assert_eq!(restored.lines, edited.lines);
}

/// An order of `(item, product, cases)`, each at ₹48.01.
fn order(
    shop: &mut ConfirmationFixture,
    lines: &[(&str, Option<ProductId>, &str)],
) -> Result<PurchaseOrderId, String> {
    let items = lines.iter().map(|&(item, product_id, cases)| PurchaseLine {
        item: item.into(),
        product_id,
        ordered: q(cases),
        rate: rs(4_801),
    });
    let draft = PurchaseDraft {
        supplier: Some(PurchaseSupplier {
            id: None,
            name: "Synthetic Depot".into(),
        }),
        date: Some(day()),
        note: String::new(),
        items: items.collect(),
    };
    let saved = shop.save_purchase_order(OWNER, &draft);
    saved.map_err(|error| purchase_words(shop, error))
}

fn purchase_words(shop: &ConfirmationFixture, error: PurchaseError) -> String {
    match error {
        PurchaseError::Quantity(error) => shop.quantity_refusal(error).unwrap(),
        error => error.to_string(),
    }
}

/// Receives `cases` of the order's one line; a Manager sends no rate.
fn receive_part(
    shop: &mut ConfirmationFixture,
    role: Role,
    id: PurchaseOrderId,
    cases: &str,
    rate: i64,
) -> Result<ReceiveResult, String> {
    let lines = [ReceiveLine::from_text(cases, "").unwrap()].map(|line| ReceiveLine {
        rate: rs(rate),
        ..line
    });
    let request = ReceiveRequest {
        role,
        id,
        date: Some(day()),
        today: day(),
        lines: &lines,
    };
    let received = shop.receive_purchase_order(request);
    received.map_err(|error| purchase_words(shop, error))
}

fn progress(shop: &ConfirmationFixture, id: PurchaseOrderId) -> [String; 4] {
    let view = shop
        .view_purchase_order(
            PurchaseOrderSelection {
                role: Role::Manager,
                id,
                number: 1,
            },
            &[],
        )
        .unwrap();
    let line = &view.lines[0];
    [line.ordered, line.received, line.cancelled, line.remaining].map(|cases| cases.to_string())
}

#[test]
fn a_part_order_is_received_in_parts_and_its_stock_is_in_pieces() {
    let mut shop = shop();
    let id = order(&mut shop, &[("Synthetic Box", Some(BOX), "2.5")]).unwrap();
    let list = shop.purchase_order_list(OWNER).unwrap();
    // 2.5 × ₹48.01 = ₹120.025.
    assert_eq!(list.rows[0].value, rs(12_003));
    assert_eq!(list.rows[0].ordered, q("2.5"));
    let split = "Synthetic Box has 24 pieces in a packet: this quantity would split a piece. \
                 Enter one that comes to whole pieces.";
    for role in [OWNER, Role::Manager] {
        assert_eq!(
            receive_part(&mut shop, role, id, "0.01", 0),
            Err(split.into())
        );
    }
    assert_eq!(progress(&shop, id), ["2.5", "0", "0", "2.5"]);

    receive_part(&mut shop, OWNER, id, "0.25", 9_600).unwrap();
    receive_part(&mut shop, Role::Manager, id, "1.125", 0).unwrap();
    assert_eq!(progress(&shop, id), ["2.5", "1.375", "0", "1.125"]);
    assert_eq!(left(&shop), (72 + 6 + 27, vec![24, 48, 6, 27]));
    // A lot's cost is of its pieces: six at ₹4, then 27 at the rate the first receipt left.
    let lots = shop.open_stock_lots(OWNER, BOX).unwrap();
    let values: Vec<_> = lots
        .rows
        .iter()
        .rev()
        .take(2)
        .map(|row| row.value)
        .collect();
    assert_eq!(values, [Some(rs(10_800)), Some(rs(2_400))]);
    assert_eq!(shop.purchase_received_on(OWNER, id, day()), Ok(q("1.375")));
    let packets = shop.stock_counts(OWNER).unwrap()[&BOX.value()].purchased;
    // One, two and 1.375 packets.
    assert_eq!((packets.numerator(), packets.denominator()), (35, 8));

    // The book, and so the change format, keeps every part as it was typed.
    let owner = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    let rows = book::to_json(&owner);
    assert_eq!(book::from_json(&rows).unwrap(), owner);
    let (device, _) = ConfirmationFixture::from_owner_book(&owner).unwrap();
    assert_eq!(progress(&device, id), progress(&shop, id));

    // More than is left is only what is left, as in the HTML; closing drops the rest.
    let mut capped = shop.clone();
    receive_part(&mut capped, OWNER, id, "9.5", 0).unwrap();
    assert_eq!(progress(&capped, id), ["2.5", "2.5", "0", "0"]);
    shop.close_remaining(OWNER, id, true).unwrap();
    assert_eq!(progress(&shop, id), ["2.5", "1.375", "1.125", "0"]);
}

#[test]
fn an_order_that_splits_a_piece_is_refused_and_an_unknown_item_is_kept_as_typed() {
    let mut shop = shop();
    let orders = shop.purchase_orders(OWNER).unwrap().len();
    let two = [
        ("Synthetic Box", Some(BOX), "0.5"),
        ("Synthetic Five", Some(FIVE), "0.5"),
    ];
    assert_eq!(order(&mut shop, &two), Err(SPLIT_FIVE.into()));
    assert_eq!(shop.purchase_orders(OWNER).unwrap().len(), orders);

    let id = order(&mut shop, &[("Not in the list", None, "0.333")]).unwrap();
    receive_part(&mut shop, OWNER, id, "0.111", 0).unwrap();
    assert_eq!(progress(&shop, id), ["0.333", "0.111", "0", "0.222"]);
    let edits = shop.purchase_order_edits(id).unwrap();
    assert_eq!(edits, 1);

    let id = order(&mut shop, &[("Synthetic Box", Some(BOX), "1.5")]).unwrap();
    let mut form = PurchaseDraft {
        supplier: Some(PurchaseSupplier {
            id: None,
            name: "Synthetic Depot".into(),
        }),
        date: Some(day()),
        note: String::new(),
        items: vec![PurchaseLine {
            item: "Synthetic Five".into(),
            product_id: Some(FIVE),
            ordered: q("0.5"),
            rate: rs(100),
        }],
    };
    let refused = shop.edit_purchase_order(OWNER, id, 0, &form).unwrap_err();
    assert_eq!(purchase_words(&shop, refused), SPLIT_FIVE);
    form.items[0].ordered = q("0.4");
    shop.edit_purchase_order(OWNER, id, 0, &form).unwrap();
    assert_eq!(progress(&shop, id)[0], "0.4");
}

#[test]
fn the_suppliers_copy_and_the_planners_cart_say_the_part_as_entered() {
    let mut shop = shop();
    let id = order(&mut shop, &[("Synthetic Box", Some(BOX), "1234.5")]).unwrap();
    let html = shop
        .purchase_order_html(PurchaseOutputRequest {
            selection: PurchaseOrderSelection {
                role: OWNER,
                id,
                number: 5,
            },
            business: PurchaseBusiness {
                name: "Synthetic Shop",
                address: "",
                mobile: "",
            },
            products: &[],
        })
        .unwrap();
    assert!(html.contains("<b>1,234.5</b>"), "{html}");
    assert!(html.contains("1,234.5 cases"), "{html}");

    let supplier = shop.purchase_suppliers(OWNER).unwrap()[0].id;
    shop.edit_comparison_price(
        OWNER,
        SupplierPriceEdit {
            product: BOX,
            supplier,
            rate: Some(rs(4_801)),
        },
    )
    .unwrap();
    let mut plan = shop.open_order_planner(OWNER).unwrap();
    assert!(plan.add_item(BOX, Some(q("2.5"))));
    assert_eq!(plan.cart_total(), Ok(rs(12_003)));
    let mut text = String::new();
    shop.copy_order_plan(
        OWNER,
        &plan,
        day(),
        Some(&mut |copied| {
            text = copied.into();
            Ok(())
        }),
    )
    .unwrap();
    assert!(
        text.ends_with("Synthetic Box — 2.5 pkt (Synthetic Depot ₹48.01)\n\nTotal ₹120"),
        "{text}"
    );
    let checkout = plan.checkout(OWNER, day()).unwrap();
    assert_eq!(checkout.items[0].ordered, q("2.5"));
    let saved = shop.save_order_plan(OWNER, &mut plan, &checkout).unwrap();
    assert_eq!(progress(&shop, saved)[0], "2.5");
}

#[test]
fn the_book_keeps_a_part_quantity_as_its_text_and_a_whole_one_as_its_number() {
    let mut shop = shop();
    let crates = vec![party("0.5", vec![component(BOX, "1", SaleUnit::Case)])];
    let lines = vec![DraftLine::new(BOX, q("2.25")), DraftLine::new(FIVE, q("2"))];
    post(&mut shop, &bill(1, lines, crates)).unwrap();
    let owner = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    let rows = book::to_json(&owner);
    let sale = &rows["sales"][0];
    assert_eq!(sale["lines"].to_string(), r#"[[2,"2.25"],[3,2]]"#);
    assert_eq!(sale["crate_rows"][0]["quantity"], "0.5");
    let read = book::from_json(&rows).unwrap();
    assert_eq!(read, owner);
    let (device, _) = ConfirmationFixture::from_owner_book(&read).unwrap();
    let again = device.owner_book(OWNER, &ManualCashBook::default());
    assert_eq!(again.unwrap(), owner);
    let mut broken = rows;
    broken["sales"][0]["lines"][0][1] = serde_json::json!(2.25);
    assert!(book::from_json(&broken).is_err(), "a float is not read");
}
