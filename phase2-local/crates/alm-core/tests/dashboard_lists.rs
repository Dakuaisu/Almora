//! The lists behind the Dashboard's cards add up to the cards, and equal rows keep the order the
//! HTML's own lists are in: bills newest first, customers as they were added.
#![cfg(feature = "demo-fixture")]
use std::num::NonZeroU32;

use alm_core::confirmation::demo_fixture::{CUSTOMER, customer_id, directory, fixture};
use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::confirmation::owner_billing::{
    BillingDirectory, CustomerFilter, DirectoryCustomer, ReceiptTerms, SaleTerms,
    post_saved_sale_at, save_receipt_at,
};
use alm_core::confirmation::{
    AgeingReport, BillEdit, CollectedNote, ConfirmationFixture, CustomerReceiptInput,
    DashboardError, DashboardPeriod, EditedCrate, EditedLine, OpeningBalance, PaymentMode,
    ProductPriceInput, PurchaseDraft, PurchaseLine, PurchaseSupplier, ReceiptMode, ReceiveLine,
    ReceiveRequest, SalesPeriod,
};
use alm_core::{
    BillDate, CrateComponent, CrateRow, DraftCustomer, DraftCustomerId, DraftId, DraftLine, Money,
    ProductId, ProvisionalDraft, Role, SaleUnit,
};

const OWNER: Role = Role::Owner;
const LIME: ProductId = ProductId::new(1);
const SODA: ProductId = ProductId::new(2);
const SIX: ProductId = ProductId::new(3);
const TODAY: DashboardPeriod = DashboardPeriod::Today;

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

fn market() -> DraftCustomer {
    DraftCustomer::Selected {
        id: DraftCustomerId::new("batch1-market".into()),
        name: "Synthetic Market".into(),
    }
}

/// Posts at `ms`; the bill is dated `date` and paid `(rupees, mode)`.
fn post(
    shop: &mut ConfirmationFixture,
    draft: ProvisionalDraft,
    ms: u64,
    date: &str,
    (paid, mode): (&str, PaymentMode),
) {
    post_saved_sale_at(
        shop,
        &directory(),
        OWNER,
        &draft.with_bill_date(date.parse().ok()),
        SaleTerms { date, paid, mode },
        Some(ms),
    )
    .unwrap();
}

fn bill(id: u64, lines: Vec<DraftLine>) -> ProvisionalDraft {
    ProvisionalDraft::new(DraftId::new(id), lines).with_customer(listed())
}

/// A pack of six at an MRP of ₹12.50 a piece; five packets bought at ₹31, so that a piece's
/// cost is no whole paise.
fn with_six(shop: &mut ConfirmationFixture) {
    let mut entry = shop.begin_product_entry(OWNER, SIX).unwrap();
    entry.item = "Synthetic Six Pack".into();
    entry
        .apply_price(ProductPriceInput::Buy(rs(3_100)))
        .unwrap();
    entry
        .apply_price(ProductPriceInput::Sell(rs(6_000)))
        .unwrap();
    entry.apply_packet_quantity("6").unwrap();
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
                    rate: rs(3_100),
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
            rate: rs(3_100),
        }],
    })
    .unwrap();
}

/// The Profit list by name, with its rows checked against its total and the card.
fn profit_rows(shop: &ConfirmationFixture) -> Vec<(String, bool, u64, i64, i64, i64)> {
    let list = shop.profit_breakdown(OWNER, day(), TODAY).unwrap().unwrap();
    let sum = |of: fn(&alm_core::confirmation::ProfitRow) -> Money| {
        rs(list.rows.iter().map(|row| of(row).minor_units()).sum())
    };
    assert_eq!(sum(|row| row.revenue), list.total.revenue);
    assert_eq!(sum(|row| row.cost), list.total.cost);
    assert_eq!(sum(|row| row.profit), list.total.profit);
    let card = shop.dashboard_insights(OWNER, day(), TODAY).unwrap().profit;
    assert_eq!(card.unwrap().0, list.total.profit);
    list.rows
        .iter()
        .map(|row| {
            (
                row.name.clone(),
                row.is_crate,
                u64::from(row.quantity.whole().unwrap()),
                row.revenue.minor_units(),
                row.cost.minor_units(),
                row.profit.minor_units(),
            )
        })
        .collect()
}

#[test]
fn the_profit_list_adds_up_to_the_card_with_pieces_crates_and_an_edited_bill() {
    let mut shop = fixture().unwrap();
    with_six(&mut shop);
    let pieces = |count| DraftLine::new(SIX, n(count)).with_unit(SaleUnit::Piece);
    let on = "2025-04-30";
    let unpaid = ("0", PaymentMode::Credit);
    let first = bill(1, vec![DraftLine::new(LIME, n(2)), pieces(4)]);
    post(&mut shop, first, 1_000, on, unpaid);
    let mut mixed = bill(2, vec![DraftLine::new(SODA, n(3))]);
    // A crate named as a product is its own row.
    mixed.add_crate_row(
        CrateRow::new(
            n(2),
            vec![
                CrateComponent::new(LIME, n(2), SaleUnit::Case),
                CrateComponent::new(SIX, n(1), SaleUnit::Piece),
            ],
        )
        .with_price("Synthetic Soda".into(), rs(27_000)),
    );
    post(&mut shop, mixed, 2_000, on, unpaid);
    // Neither a cancelled bill nor another day's is in the list.
    post(
        &mut shop,
        bill(3, vec![DraftLine::new(LIME, n(9))]),
        3_000,
        on,
        unpaid,
    );
    shop.cancel_sale(OWNER, DraftId::new(3)).unwrap();
    post(
        &mut shop,
        bill(4, vec![DraftLine::new(LIME, n(9))]),
        4_000,
        "2025-04-29",
        unpaid,
    );
    let row = |name: &str, is_crate, quantity, revenue: i64, cost: i64| {
        (
            name.to_owned(),
            is_crate,
            quantity,
            revenue,
            cost,
            revenue - cost,
        )
    };
    // Four pieces of a ₹31 packet cost ₹20.67; the crates' two cost ₹10.33.
    assert_eq!(
        profit_rows(&shop),
        [
            row("Synthetic Soda", true, 2, 54_000, 4 * 7_000 + 1_033),
            row("Synthetic Lime", false, 2, 24_100, 14_000),
            row("Synthetic Soda", false, 3, 18_750, 3 * 3_800),
            row("Synthetic Six Pack", false, 4, 5_000, 2_067),
        ]
    );
    // Editing keeps each line's cost at what it was first sold for.
    let edit = BillEdit {
        revision: shop.sale_revision(OWNER, DraftId::new(1)).unwrap(),
        customer: listed(),
        date: day(),
        mode: PaymentMode::Credit,
        paid: rs(0),
        loading_rate: rs(0),
        lines: vec![
            EditedLine {
                keep: Some(0),
                line: DraftLine::new(LIME, n(1)),
                price: rs(5_000),
            },
            EditedLine {
                keep: Some(1),
                line: pieces(5),
                price: rs(1_250),
            },
            EditedLine {
                keep: None,
                line: DraftLine::new(SODA, n(1)),
                price: rs(6_250),
            },
        ],
        crates: Vec::<EditedCrate>::new(),
        note: None,
    };
    shop.edit_bill(OWNER, DraftId::new(1), &edit).unwrap();
    let rows = profit_rows(&shop);
    assert_eq!(rows[0].0, "Synthetic Soda");
    assert_eq!(rows[1], row("Synthetic Soda", false, 4, 25_000, 4 * 3_800));
    // Sold under cost: the last row, a loss.
    assert_eq!(rows[3], row("Synthetic Lime", false, 1, 5_000, 7_000));
    assert_eq!(rows[2].2, 5);

    assert_eq!(
        shop.profit_breakdown(Role::Manager, day(), TODAY),
        Err(DashboardError::AccessDenied)
    );
    let quiet = BillDate::new(2025, 6, 1).unwrap();
    let none = shop.profit_breakdown(OWNER, quiet, TODAY).unwrap().unwrap();
    assert!(none.rows.is_empty());
}

#[test]
fn the_collected_list_adds_up_to_the_card_newest_first() {
    let mut shop = fixture().unwrap();
    let on = "2025-04-30";
    let lime = |id| bill(id, vec![DraftLine::new(LIME, n(1))]);
    post(&mut shop, lime(1), 5_000, on, ("20", PaymentMode::Credit));
    // Half a rupee short is paid in full.
    post(&mut shop, lime(2), 7_000, on, ("120", PaymentMode::Online));
    post(&mut shop, lime(3), 8_000, on, ("0", PaymentMode::Credit));
    post(
        &mut shop,
        lime(4),
        9_000,
        "2025-04-29",
        ("50", PaymentMode::Cash),
    );
    for (amount, mode, note, ms) in [
        ("30", ReceiptMode::Cash, "by hand", 6_000),
        ("10.40", ReceiptMode::Online, "", 7_000),
    ] {
        save_receipt_at(
            &mut shop,
            &directory(),
            OWNER,
            "batch1-market",
            ReceiptTerms {
                date: on,
                amount,
                mode,
                note,
            },
            ms,
        )
        .unwrap();
    }
    let card = shop.dashboard(OWNER, day(), TODAY).unwrap().current;
    let rows = shop.collected_breakdown(OWNER, day(), TODAY).unwrap();
    let shown: Vec<_> = rows
        .iter()
        .map(|row| {
            (
                row.created_ms,
                row.customer.as_str(),
                row.mode,
                row.amount.minor_units(),
                row.note.clone(),
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            // Saved at the same moment, the bill comes first.
            (
                Some(7_000),
                CUSTOMER,
                PaymentMode::Online,
                12_000,
                CollectedNote::FullBill
            ),
            (
                Some(7_000),
                "Synthetic Market",
                PaymentMode::Online,
                1_040,
                CollectedNote::Payment(String::new())
            ),
            (
                Some(6_000),
                "Synthetic Market",
                PaymentMode::Cash,
                3_000,
                CollectedNote::Payment("by hand".into())
            ),
            (
                Some(5_000),
                CUSTOMER,
                PaymentMode::Credit,
                2_000,
                CollectedNote::PartOf(rs(12_050))
            ),
        ]
    );
    let sum = |online: bool| {
        rs(rows
            .iter()
            .filter(|row| (row.mode == PaymentMode::Online) == online)
            .map(|row| row.amount.minor_units())
            .sum())
    };
    assert_eq!((sum(false), sum(true)), (card.cash, card.online));
    assert_eq!(card.collected, rs(18_040));
    // Yesterday's bill joins them last over the week, though it was saved after them.
    let week = shop
        .collected_breakdown(OWNER, day(), DashboardPeriod::Week)
        .unwrap();
    assert_eq!(week.len(), 5);
    assert_eq!(week[4].amount, rs(5_000));
    assert_eq!(
        shop.collected_breakdown(Role::Manager, day(), TODAY),
        Err(DashboardError::AccessDenied)
    );
}

#[test]
fn the_sales_lists_add_up_to_the_sales_cards_with_the_dates_and_the_search() {
    let mut shop = fixture().unwrap();
    with_six(&mut shop);
    let (today, before) = ("2025-04-30", "2025-04-29");
    let lime = bill(1, vec![DraftLine::new(LIME, n(2))]);
    post(&mut shop, lime, 1_000, before, ("100", PaymentMode::Credit));
    let soda = bill(
        2,
        vec![DraftLine::new(SODA, n(3)), DraftLine::new(SIX, n(1))],
    );
    post(&mut shop, soda, 2_000, today, ("0", PaymentMode::Credit));
    let other = bill(3, vec![DraftLine::new(LIME, n(1))]).with_customer(market());
    post(&mut shop, other, 3_000, today, ("120", PaymentMode::Online));
    let gone = bill(4, vec![DraftLine::new(LIME, n(5))]);
    post(&mut shop, gone, 4_000, today, ("70", PaymentMode::Credit));
    shop.cancel_sale(OWNER, DraftId::new(4)).unwrap();
    for (amount, date, ms) in [("30", today, 5_000), ("7", before, 6_000)] {
        let terms = ReceiptTerms {
            date,
            amount,
            mode: ReceiptMode::Online,
            note: "",
        };
        let to = "batch1-market";
        save_receipt_at(&mut shop, &directory(), OWNER, to, terms, ms).unwrap();
    }
    let cashbook = ManualCashBook::default();
    let screen = shop.projection(OWNER, &directory(), &cashbook).unwrap();
    let from = |date: &str| SalesPeriod::Custom((date.parse().ok(), None));
    for (period, search, collected, items) in [
        (SalesPeriod::All, "", 25_700, 3),
        (SalesPeriod::Today, "", 15_000, 3),
        (from(before), "market", 15_700, 1),
        // An item's name finds its bills, never a payment.
        (SalesPeriod::All, "LIME", 22_000, 1),
        // As typed: no customer or item has this space at its end.
        (SalesPeriod::All, "lime ", 0, 0),
    ] {
        let card = screen.sales_view(OWNER, day(), period, search).unwrap();
        let list = shop
            .sales_collected_breakdown(OWNER, day(), period, search)
            .unwrap();
        let sum: i64 = list.rows.iter().map(|row| row.amount.minor_units()).sum();
        assert_eq!((sum, list.total), (collected, rs(collected)), "{search}");
        assert_eq!(card.total_collected, list.total, "{search}");
        assert_eq!(
            list.cash.minor_units() + list.online.minor_units(),
            collected
        );
        // DEC-034: cash and online totals of earlier days are the Owner's.
        assert_eq!(
            shop.sales_collected_breakdown(Role::Manager, day(), period, search),
            Err(DashboardError::AccessDenied)
        );
        let list = shop
            .sales_profit_breakdown(OWNER, day(), period, search)
            .unwrap()
            .unwrap();
        let sum: i64 = list.rows.iter().map(|row| row.profit.minor_units()).sum();
        assert_eq!(rs(sum), list.total.profit, "{search}");
        assert_eq!(card.profit, Some(list.total.profit), "{search}");
        assert_eq!(list.rows.len(), items, "{search}");
        assert_eq!(
            shop.sales_profit_breakdown(Role::Manager, day(), period, search),
            Err(DashboardError::AccessDenied)
        );
    }
}

#[test]
fn money_paid_back_makes_the_collection_rate_negative() {
    let mut shop = fixture().unwrap();
    post(
        &mut shop,
        bill(1, vec![DraftLine::new(LIME, n(1))]),
        1_000,
        "2025-04-30",
        ("0", PaymentMode::Credit),
    );
    shop.record_customer_receipt(
        OWNER,
        CustomerReceiptInput {
            customer_id: customer_id(),
            date: day(),
            amount: rs(-3_000),
            mode: ReceiptMode::Cash,
        },
    )
    .unwrap();
    let insights = shop.dashboard_insights(OWNER, day(), TODAY).unwrap();
    assert_eq!(insights.collection_rate, -25);
}

#[test]
fn equal_products_and_customers_are_listed_newest_bill_first() {
    let mut shop = fixture().unwrap();
    // Priced alike, so that the customers tie as the products do.
    let line = |product| DraftLine::new(product, n(2)).with_rate(Some(rs(10_000)));
    let on = "2025-04-30";
    let unpaid = ("0", PaymentMode::Credit);
    post(&mut shop, bill(1, vec![line(LIME)]), 1_000, on, unpaid);
    let second = bill(2, vec![line(SODA)]).with_customer(market());
    post(&mut shop, second, 2_000, on, unpaid);
    let insights = shop.dashboard_insights(OWNER, day(), TODAY).unwrap();
    let products: Vec<_> = insights.top_products.iter().map(|row| &row.item).collect();
    assert_eq!(products, ["Synthetic Soda", "Synthetic Lime"]);
    let customers: Vec<_> = insights.top_customers.iter().map(|row| &row.0).collect();
    assert_eq!(customers, ["Synthetic Market", CUSTOMER]);
}

/// The demo shop with customers added as 9 and 10, whose names sort the other way round.
fn with_added() -> (ConfirmationFixture, BillingDirectory) {
    let (mut shop, mut directory) = (fixture().unwrap(), directory());
    for (id, name) in [("cust-10", "Synthetic Ann"), ("cust-9", "Synthetic Zed")] {
        shop.register_customer(OWNER, &DraftCustomerId::new(id.into()))
            .unwrap();
        directory.customers.push(DirectoryCustomer {
            id: id.into(),
            name: name.into(),
            mobile: String::new(),
            addr1: String::new(),
            addr2: String::new(),
            gstin: String::new(),
        });
    }
    (shop, directory)
}

fn open(shop: &mut ConfirmationFixture, id: &str, paise: i64) {
    let balance = OpeningBalance {
        amount: Some(rs(paise)),
        date: None,
    };
    shop.save_customer_opening(OWNER, &DraftCustomerId::new(id.into()), balance)
        .unwrap();
}

#[test]
fn equal_balances_are_listed_as_the_customers_were_added() {
    let (mut shop, directory) = with_added();
    // The same in whole rupees, which is what the list shows.
    open(&mut shop, "cust-10", 25_120);
    open(&mut shop, "cust-9", 25_100);
    open(&mut shop, "batch1-market", -4_000);
    open(&mut shop, "batch1-customer", 30);
    let book = directory
        .customer_book(&shop, OWNER, &CustomerFilter::All)
        .unwrap();
    let ids = |rows: Vec<&alm_core::confirmation::owner_billing::CustomerBookRow>| {
        rows.iter()
            .map(|row| row.customer.id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(book.running()), ["cust-9", "cust-10", "batch1-market"]);
    assert_eq!(ids(book.top_debtors(6)), ["cust-9", "cust-10"]);
    let ageing = shop.customer_ageing(OWNER, day()).unwrap();
    let owing: Vec<_> = ageing
        .rows
        .iter()
        .map(|row| row.customer_id.value())
        .collect();
    assert_eq!(owing, ["cust-9", "cust-10"]);
}

#[test]
fn an_age_bands_share_is_of_everything_outstanding() {
    let ageing = |[d15, d30, d60, old]: [i64; 4]| AgeingReport {
        rows: Vec::new(),
        d15: rs(d15),
        d30: rs(d30),
        d60: rs(d60),
        old: rs(old),
    };
    let report = ageing([100, 200, 0, 0]);
    assert_eq!(report.share(report.d15), 3_333);
    assert_eq!(report.share(report.d30), 6_667);
    assert_eq!(report.share(report.old), 0);
    let nothing = ageing([0; 4]);
    assert_eq!(nothing.share(nothing.d15), 0);
}
