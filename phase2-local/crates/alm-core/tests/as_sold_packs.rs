//! DEC-035: a sale keeps the pack it was made with. Lines sold before a product's first Pcs/Packet
//! declaration were sold at a pack of 1: after it the bill still opens at its amount, with the
//! same image details; its stock, cost and profit stay; an edit of only the date moves nothing,
//! and a kept line's pieces are what the bill holds now, scaled to its new quantity. Mirrors the
//! differential `first_pack_after_sales`.
#![cfg(feature = "demo-fixture")]
use std::num::NonZeroU32;

use alm_core::confirmation::demo_fixture::{CUSTOMER, customer_id, directory, fixture};
use alm_core::confirmation::owner_billing::{SaleTerms, post_saved_sale};
use alm_core::confirmation::{
    BalanceMode, BillEdit, ConfirmationFixture, EditedCrate, EditedLine, PaymentMode, SalesPeriod,
};
use alm_core::{
    BillDate, CrateComponent, CrateRow, DraftCustomer, DraftId, DraftLine, Money, ProductId,
    ProvisionalDraft, Role, SaleUnit,
};

const OWNER: Role = Role::Owner;
const LIME: ProductId = ProductId::new(1);

const fn rs(paise: i64) -> Money {
    Money::from_minor_units(paise)
}

fn n(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).unwrap()
}

fn day() -> BillDate {
    BillDate::new(2025, 4, 30).unwrap()
}

/// A bill to the listed customer at ₹2 loading a packet, unpaid.
fn post(shop: &mut ConfirmationFixture, id: u64, lines: Vec<DraftLine>, crates: Vec<CrateRow>) {
    let mut draft = ProvisionalDraft::new(DraftId::new(id), lines)
        .with_customer(DraftCustomer::Selected {
            id: customer_id(),
            name: CUSTOMER.into(),
        })
        .with_bill_date(Some(day()))
        .with_loading_rate(rs(200));
    for row in crates {
        draft.add_crate_row(row);
    }
    post_saved_sale(
        shop,
        &directory(),
        OWNER,
        &draft,
        SaleTerms {
            date: "2025-04-30",
            paid: "0",
            mode: PaymentMode::Credit,
        },
    )
    .unwrap();
}

fn edit_of(shop: &ConfirmationFixture, id: u64) -> BillEdit {
    let id = DraftId::new(id);
    let (review, receipt) = shop.current_sale(OWNER, id).unwrap();
    let draft = review.draft();
    BillEdit {
        revision: shop.sale_revision(OWNER, id).unwrap(),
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

fn total(shop: &ConfirmationFixture, id: u64) -> Money {
    shop.bill_preview(OWNER, DraftId::new(id), BalanceMode::AsOnBillDate)
        .unwrap()
        .total
}

fn pieces(shop: &ConfirmationFixture) -> i64 {
    shop.product_stock_pieces(LIME).unwrap()
}

fn cost_and_profit(shop: &ConfirmationFixture) -> (i64, i64) {
    let profit = shop
        .sales_history(OWNER, day(), SalesPeriod::All, "")
        .unwrap()
        .profit
        .unwrap();
    (profit.cost.minor_units(), profit.profit.minor_units())
}

fn declare_six(shop: &mut ConfirmationFixture) {
    let mut entry = shop.open_product_entry(OWNER, LIME).unwrap();
    entry.apply_packet_quantity("6").unwrap();
    shop.save_product_entry(OWNER, &entry).unwrap();
}

#[test]
fn bills_sold_before_the_first_pcs_per_packet_keep_their_pack() {
    let mut shop = fixture().unwrap();
    // 2 pieces at ₹10 with ₹2 loading a packet: ₹24.00 (a piece was a packet).
    post(
        &mut shop,
        1,
        vec![
            DraftLine::new(LIME, n(2))
                .with_unit(SaleUnit::Piece)
                .with_rate(Some(rs(1_000))),
        ],
        vec![],
    );
    // A Packet line alone, and a crate of two loose pieces at ₹25.
    post(&mut shop, 2, vec![DraftLine::new(LIME, n(3))], vec![]);
    post(
        &mut shop,
        3,
        vec![],
        vec![
            CrateRow::new(n(1), vec![CrateComponent::new(LIME, n(2), SaleUnit::Piece)])
                .with_price("Loose Two".into(), rs(2_500)),
        ],
    );
    assert_eq!(total(&shop, 1), rs(2_400));
    assert_eq!(total(&shop, 3), rs(2_900));
    let before = |shop: &ConfirmationFixture| {
        (1..=3)
            .map(|id| {
                (
                    shop.bill_preview(OWNER, DraftId::new(id), BalanceMode::AsOnBillDate)
                        .unwrap(),
                    shop.posted_bill_image_lines(OWNER, DraftId::new(id))
                        .unwrap(),
                )
            })
            .collect::<Vec<_>>()
    };
    let shown = before(&shop);
    let stock = pieces(&shop);
    let books = cost_and_profit(&shop);

    declare_six(&mut shop);
    assert_eq!(before(&shop), shown, "each bill opens as it was sold");
    assert_eq!(pieces(&shop), stock * 6, "the same stock in pieces of six");
    assert_eq!(cost_and_profit(&shop), books);

    // Only the date changes: nothing moves and the bill is as it was.
    for id in 1..=3 {
        let mut edit = edit_of(&shop, id);
        edit.date = BillDate::new(2025, 5, 1).unwrap();
        shop.edit_bill(OWNER, DraftId::new(id), &edit).unwrap();
    }
    assert_eq!(pieces(&shop), stock * 6, "a date edit moves no stock");
    assert_eq!(cost_and_profit(&shop), books);
    assert_eq!(
        (total(&shop, 1), total(&shop, 2), total(&shop, 3)),
        (shown[0].0.total, shown[1].0.total, shown[2].0.total)
    );

    // 2 pieces to 3 takes one more piece of the old pack, 6 of the new; loading stays by the
    // pack it was sold with: ₹30 + 3 × ₹2.
    let mut edit = edit_of(&shop, 1);
    edit.lines[0].line = DraftLine::new(LIME, n(3))
        .with_unit(SaleUnit::Piece)
        .with_rate(Some(rs(1_000)));
    shop.edit_bill(OWNER, DraftId::new(1), &edit).unwrap();
    assert_eq!(pieces(&shop), stock * 6 - 6);
    assert_eq!(total(&shop, 1), rs(3_600));
    // The crate twice over takes its two old pieces again: 12 of the new.
    let mut edit = edit_of(&shop, 3);
    edit.crates[0].row =
        CrateRow::new(n(2), vec![CrateComponent::new(LIME, n(2), SaleUnit::Piece)])
            .with_price("Loose Two".into(), rs(2_500));
    shop.edit_bill(OWNER, DraftId::new(3), &edit).unwrap();
    assert_eq!(pieces(&shop), stock * 6 - 6 - 12);
    assert_eq!(total(&shop, 3), rs(5_000 + 4 * 200));

    // A cancel gives back what the bill holds, and Undo takes it again.
    shop.cancel_sale(OWNER, DraftId::new(1)).unwrap();
    assert_eq!(pieces(&shop), stock * 6 - 6 - 12 + 18);
    shop.undo_cancel_sale(OWNER, DraftId::new(1)).unwrap();
    assert_eq!(pieces(&shop), stock * 6 - 6 - 12);
    assert_eq!(total(&shop, 1), rs(3_600));
}

/// The line-only edit (the HTML's in-place quantity edit) counts a kept line's pieces the same
/// way: what it holds, scaled to the new quantity.
#[test]
fn the_line_only_edit_scales_what_a_converted_line_holds() {
    use alm_core::confirmation::LineEdit;
    let mut shop = fixture().unwrap();
    post(
        &mut shop,
        1,
        vec![
            DraftLine::new(LIME, n(2))
                .with_unit(SaleUnit::Piece)
                .with_rate(Some(rs(1_000))),
        ],
        vec![],
    );
    let stock = pieces(&shop);
    declare_six(&mut shop);
    shop.edit_posted_lines(
        OWNER,
        DraftId::new(1),
        &[LineEdit {
            quantity: n(3),
            price: rs(1_000),
        }],
    )
    .unwrap();
    assert_eq!(pieces(&shop), stock * 6 - 6);
    assert_eq!(total(&shop, 1), rs(3_600));
}
