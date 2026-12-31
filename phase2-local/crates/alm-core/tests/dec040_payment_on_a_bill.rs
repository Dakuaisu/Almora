//! DEC-040: every bill carries its Payment Mode (Cash, Online or Credit) as the HTML does; a
//! listed customer may pay above the bill; a walk-in pays in full, in cash or online.
#![cfg(feature = "demo-fixture")]
use std::num::NonZeroU32;

use alm_core::confirmation::demo_fixture::{CUSTOMER, customer_id, directory, fixture};
use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::confirmation::owner_billing::{
    BalanceSide, CrateSaleTerms, CustomerFilter, OwnerBillingError, SaleTerms, post_saved_sale,
    sell_crate,
};
use alm_core::confirmation::{
    BalanceMode, ConfirmationFixture, CounterTag, CrateTemplate, DashboardPeriod, LineEdit,
    PaymentMode, ProposedPayment, ReceiptMode, SalesPeriod, WALK_IN,
};
use alm_core::projection::book;
use alm_core::{
    BillDate, CrateComponent, DraftCustomer, DraftId, DraftLine, Money, ProductId,
    ProvisionalDraft, Role, SaleUnit,
};

const OWNER: Role = Role::Owner;
const LIME: ProductId = ProductId::new(1);

const fn rs(paise: i64) -> Money {
    Money::from_minor_units(paise)
}

fn day() -> BillDate {
    BillDate::new(2025, 4, 30).unwrap()
}

fn draft(id: u64, packets: u32, customer: DraftCustomer) -> ProvisionalDraft {
    ProvisionalDraft::new(
        DraftId::new(id),
        vec![DraftLine::new(LIME, NonZeroU32::new(packets).unwrap())],
    )
    .with_customer(customer)
    .with_bill_date(Some(day()))
}

fn listed() -> DraftCustomer {
    DraftCustomer::Selected {
        id: customer_id(),
        name: CUSTOMER.into(),
    }
}

fn post(
    shop: &mut ConfirmationFixture,
    id: u64,
    packets: u32,
    customer: DraftCustomer,
    paid: &str,
    mode: PaymentMode,
) -> Result<alm_core::confirmation::Receipt, OwnerBillingError> {
    post_saved_sale(
        shop,
        &directory(),
        OWNER,
        &draft(id, packets, customer),
        SaleTerms {
            date: "2025-04-30",
            paid,
            mode,
        },
    )
}

fn drawers(shop: &ConfirmationFixture) -> (i64, i64) {
    let day = shop.cashbook_day_close(OWNER, day()).unwrap();
    (day.cash.minor_units(), day.online.minor_units())
}

fn balance(shop: &ConfirmationFixture) -> i64 {
    shop.customer_due(customer_id().value()).minor_units()
}

#[test]
fn an_online_bill_counts_online_in_every_reader() {
    let mut shop = fixture().unwrap();
    let receipt = post(&mut shop, 1, 1, listed(), "120.50", PaymentMode::Online).unwrap();
    assert_eq!(receipt.total, rs(12_050));
    assert_eq!(drawers(&shop), (0, 12_050));

    let board = shop
        .dashboard(OWNER, day(), DashboardPeriod::Today)
        .unwrap();
    assert_eq!(
        (
            board.current.cash,
            board.current.online,
            board.current.collected
        ),
        (rs(0), rs(12_050), rs(12_050))
    );
    let history = shop
        .sales_history(OWNER, day(), SalesPeriod::All, "")
        .unwrap();
    assert_eq!(
        (history.collected.cash, history.collected.online),
        (rs(0), rs(12_050))
    );
    assert_eq!(history.collected.details[0].mode, ReceiptMode::Online);

    let counter = shop.counter(OWNER, day()).unwrap();
    let recents = shop.counter_recents(OWNER, &counter).unwrap();
    assert_eq!(recents[0].tag, CounterTag::Online);

    let (review, _) = shop.current_sale(OWNER, DraftId::new(1)).unwrap();
    assert_eq!(
        (review.mode(), review.payment_mode()),
        (PaymentMode::Online, ReceiptMode::Online)
    );

    let projected = shop
        .projection(OWNER, &directory(), &ManualCashBook::default())
        .unwrap();
    assert_eq!(projected.sales[0].mode, PaymentMode::Online);
    assert!(!projected.sales[0].is_credit());

    let records = shop.archive_records(OWNER, &directory()).unwrap();
    assert_eq!(records.sales[0].mode, "Online");

    // The book and the device's copy of it keep the mode, for the Owner and a Manager.
    let owner_book = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    assert_eq!(owner_book.sales[0].mode, PaymentMode::Online);
    let json = book::to_json(&owner_book);
    assert_eq!(json["sales"][0]["online"], true);
    assert!(json["sales"][0]["payment"].get("credit").is_none());
    assert_eq!(book::from_json(&json).unwrap(), owner_book);
    let (rebuilt, _) = ConfirmationFixture::from_owner_book(&owner_book).unwrap();
    assert_eq!(drawers(&rebuilt), (0, 12_050));
    let manager = shop
        .projection_on(
            Role::Manager,
            &directory(),
            &ManualCashBook::default(),
            day(),
        )
        .unwrap();
    let manager_book = &manager.manager.as_ref().unwrap().book;
    assert_eq!(manager_book.sales[0].mode, PaymentMode::Online);
    assert_eq!(manager_book.sales[0].cost, None, "a Manager sees no cost");
    assert!(manager.owner.is_none());
}

#[test]
fn a_part_payment_online_counts_only_what_was_paid() {
    let mut shop = fixture().unwrap();
    let receipt = post(&mut shop, 1, 2, listed(), "100", PaymentMode::Online).unwrap();
    assert_eq!((receipt.total, receipt.due), (rs(24_100), Some(rs(14_100))));
    assert_eq!(drawers(&shop), (0, 10_000));
    assert_eq!(balance(&shop), 14_100);
    let mix = shop
        .dashboard_insights(OWNER, day(), DashboardPeriod::Today)
        .unwrap()
        .pay_mix
        .unwrap();
    let labels: Vec<_> = mix.slices.iter().map(|s| s.label.as_str()).collect();
    assert_eq!(labels, ["Online  41%", "Credit  59%"]);
}

#[test]
fn full_plus_old_clears_the_old_balance() {
    let mut shop = fixture().unwrap();
    post(&mut shop, 1, 1, listed(), "20", PaymentMode::Cash).unwrap();
    assert_eq!(balance(&shop), 10_050);
    // "Full + Old": this bill's 120.50 and the old 100.50.
    let receipt = post(&mut shop, 2, 1, listed(), "221", PaymentMode::Cash).unwrap();
    assert_eq!(receipt.due, Some(rs(-10_050)));
    assert_eq!(receipt.customer_balance, Some(rs(0)));
    assert_eq!(balance(&shop), 0);
    assert_eq!(drawers(&shop), (24_100, 0));
    let ledger = shop.customer_ledger(OWNER, &customer_id()).unwrap();
    assert_eq!(ledger.closing, rs(0));
    assert_eq!(
        ledger
            .entries
            .iter()
            .map(|e| (e.debit.minor_units(), e.credit.minor_units()))
            .collect::<Vec<_>>(),
        [(12_050, 2_000), (12_050, 22_100)]
    );
    let preview = shop
        .bill_preview(OWNER, DraftId::new(2), BalanceMode::AsOnBillDate)
        .unwrap();
    assert_eq!(
        (preview.paid, preview.balance),
        (rs(22_100), rs(10_100 + 12_050 - 22_100))
    );
    assert!(shop.customer_ageing(OWNER, day()).unwrap().rows.is_empty());
    let counter = shop.counter(OWNER, day()).unwrap();
    assert_eq!(counter.attention.debtors, 0);
}

#[test]
fn paying_above_the_bill_and_the_old_balance_leaves_an_advance() {
    let mut shop = fixture().unwrap();
    let receipt = post(&mut shop, 1, 1, listed(), "300", PaymentMode::Online).unwrap();
    assert_eq!(receipt.due, Some(rs(-17_950)));
    assert_eq!(balance(&shop), -17_950);
    assert_eq!(drawers(&shop), (0, 30_000));
    let book = directory()
        .customer_book(&shop, OWNER, &CustomerFilter::All)
        .unwrap();
    // Whole rupees, as `custBalanceMap` (L1125): `Math.round(-179.5)` is -179.
    assert_eq!(book.advances, rs(17_900));
    let row = book
        .rows
        .iter()
        .find(|r| r.customer.name == CUSTOMER)
        .unwrap();
    assert_eq!(row.balance, rs(-17_950));
    assert_eq!(row.side, BalanceSide::Advance(rs(17_900)));
    let preview = shop
        .bill_preview(OWNER, DraftId::new(1), BalanceMode::AsOnBillDate)
        .unwrap();
    assert_eq!(preview.balance, rs(-17_950));
    let history = shop
        .sales_history(OWNER, day(), SalesPeriod::All, "")
        .unwrap();
    assert_eq!(history.rows[0].balance, rs(-17_950));
    assert_eq!(history.bill_paid, rs(30_000));
    let mix = shop
        .dashboard_insights(OWNER, day(), DashboardPeriod::Today)
        .unwrap()
        .pay_mix
        .unwrap();
    assert_eq!(mix.slices.len(), 1, "no Credit slice on an overpaid bill");
}

#[test]
fn cancel_and_restore_move_the_right_drawer_and_balance() {
    // (old bill paid, this bill's packets, paid and mode, drawers and balance once posted).
    for (old, packets, paid, mode, posted) in [
        (None, 1, "120.50", PaymentMode::Online, ((0, 12_050), 0)),
        (None, 2, "100", PaymentMode::Online, ((0, 10_000), 14_100)),
        (Some("20"), 1, "221", PaymentMode::Cash, ((24_100, 0), 0)),
        (None, 1, "300", PaymentMode::Online, ((0, 30_000), -17_950)),
        (None, 1, "50", PaymentMode::Credit, ((5_000, 0), 7_050)),
    ] {
        let mut shop = fixture().unwrap();
        if let Some(old) = old {
            post(&mut shop, 1, 1, listed(), old, PaymentMode::Cash).unwrap();
        }
        let before = (drawers(&shop), balance(&shop));
        post(&mut shop, 2, packets, listed(), paid, mode).unwrap();
        assert_eq!((drawers(&shop), balance(&shop)), posted, "{paid} {mode:?}");
        // Cancel moves this bill's payment out of the drawer it went to, and its due.
        shop.cancel_sale(OWNER, DraftId::new(2)).unwrap();
        assert_eq!((drawers(&shop), balance(&shop)), before, "{paid} {mode:?}");
        shop.undo_cancel_sale(OWNER, DraftId::new(2)).unwrap();
        assert_eq!((drawers(&shop), balance(&shop)), posted, "{paid} {mode:?}");
    }
}

#[test]
fn credit_is_a_label_and_its_payment_counts_as_cash() {
    let mut shop = fixture().unwrap();
    post(&mut shop, 1, 1, listed(), "50", PaymentMode::Credit).unwrap();
    post(&mut shop, 2, 1, listed(), "120.50", PaymentMode::Credit).unwrap();
    assert_eq!(drawers(&shop), (17_050, 0));
    let counter = shop.counter(OWNER, day()).unwrap();
    let tags: Vec<_> = shop
        .counter_recents(OWNER, &counter)
        .unwrap()
        .iter()
        .map(|r| r.tag)
        .collect();
    assert_eq!(tags, [CounterTag::Credit, CounterTag::Credit]);
    let projected = shop
        .projection(OWNER, &directory(), &ManualCashBook::default())
        .unwrap();
    assert!(projected.sales.iter().all(|s| s.is_credit()));
    let records = shop.archive_records(OWNER, &directory()).unwrap();
    assert!(records.sales.iter().all(|s| s.mode == "Credit"));
    let owner_book = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    let json = book::to_json(&owner_book);
    assert_eq!(json["sales"][0]["payment"]["credit"], true);
    assert_eq!(json["sales"][0]["online"], false);
    assert_eq!(book::from_json(&json).unwrap(), owner_book);
    // A part-paid Cash bill stays Cash: the tag is the chosen mode, not what is due.
    post(&mut shop, 3, 1, listed(), "1", PaymentMode::Cash).unwrap();
    let counter = shop.counter(OWNER, day()).unwrap();
    assert_eq!(
        shop.counter_recents(OWNER, &counter).unwrap()[0].tag,
        CounterTag::Cash
    );
}

#[test]
fn a_walk_in_pays_in_full_in_cash_or_online_only() {
    let walk_in = || DraftCustomer::Typed(WALK_IN.into());
    let mut shop = fixture().unwrap();
    for (paid, mode, refusal) in [
        (
            "100",
            PaymentMode::Online,
            OwnerBillingError::WalkInNotPaidInFull,
        ),
        (
            "130",
            PaymentMode::Online,
            OwnerBillingError::WalkInNotPaidInFull,
        ),
        (
            "120.50",
            PaymentMode::Credit,
            OwnerBillingError::WalkInOnCredit,
        ),
    ] {
        assert_eq!(
            post(&mut shop, 1, 1, walk_in(), paid, mode).map(|r| r.total),
            Err(refusal)
        );
        assert_eq!((shop.posted_count(), drawers(&shop)), (0, (0, 0)));
    }
    post(&mut shop, 1, 1, walk_in(), "120.50", PaymentMode::Cash).unwrap();
    post(&mut shop, 2, 1, walk_in(), "120.50", PaymentMode::Online).unwrap();
    assert_eq!(drawers(&shop), (12_050, 12_050));
    let (review, receipt) = shop.current_sale(OWNER, DraftId::new(2)).unwrap();
    assert_eq!(review.payment(), ProposedPayment::WalkIn(rs(12_050)));
    assert_eq!(
        (review.mode(), receipt.due),
        (PaymentMode::Online, Some(rs(0)))
    );
    shop.cancel_sale(OWNER, DraftId::new(2)).unwrap();
    assert_eq!(drawers(&shop), (12_050, 0));
    shop.undo_cancel_sale(OWNER, DraftId::new(2)).unwrap();
    assert_eq!(drawers(&shop), (12_050, 12_050));
    let owner_book = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    let json = book::to_json(&owner_book);
    assert_eq!(json["sales"][1]["payment"]["kind"], "walk_in");
    assert_eq!(json["sales"][1]["online"], true);
    assert_eq!(book::from_json(&json).unwrap(), owner_book);
    // Still no editing.
    assert!(
        shop.edit_posted_lines(
            OWNER,
            DraftId::new(2),
            &[LineEdit {
                quantity: NonZeroU32::MIN,
                price: rs(1),
            }]
        )
        .is_err()
    );
}

#[test]
fn an_edit_keeps_the_mode_and_a_total_below_paid_is_an_advance() {
    let mut shop = fixture().unwrap();
    post(&mut shop, 1, 2, listed(), "200", PaymentMode::Online).unwrap();
    let receipt = shop
        .edit_posted_lines(
            OWNER,
            DraftId::new(1),
            &[LineEdit {
                quantity: NonZeroU32::MIN,
                price: rs(12_050),
            }],
        )
        .unwrap();
    assert_eq!(receipt.due, Some(rs(12_050 - 20_000)));
    assert_eq!(balance(&shop), -7_950);
    let (review, _) = shop.current_sale(OWNER, DraftId::new(1)).unwrap();
    assert_eq!(review.mode(), PaymentMode::Online);
    assert_eq!(
        drawers(&shop),
        (0, 20_000),
        "an edit does not move the Cash Book"
    );
}

#[test]
fn crate_and_mixed_bills_carry_their_mode() {
    let mut shop = fixture().unwrap();
    let template = shop
        .save_crate_template(
            OWNER,
            CrateTemplate {
                name: "Synthetic crate".into(),
                price: rs(20_000),
                components: vec![CrateComponent::new(LIME, NonZeroU32::MIN, SaleUnit::Case)],
            },
        )
        .unwrap();
    let customer = listed();
    sell_crate(
        &mut shop,
        &directory(),
        OWNER,
        &CrateSaleTerms {
            draft: DraftId::new(1),
            template,
            quantity: NonZeroU32::MIN.into(),
            customer: &customer,
            date: day(),
            paid: rs(25_000),
            mode: PaymentMode::Online,
            note: "",
        },
    )
    .unwrap();
    let (review, receipt) = shop.current_sale(OWNER, DraftId::new(1)).unwrap();
    assert_eq!(review.mode(), PaymentMode::Online);
    assert_eq!(
        receipt.due,
        Some(rs(-5_000)),
        "a crate bill paid above its total"
    );
    assert_eq!(drawers(&shop), (0, 25_000));

    let mut mixed = draft(2, 1, listed());
    shop.load_crate_template(OWNER, template, NonZeroU32::MIN, &mut mixed)
        .unwrap();
    post_saved_sale(
        &mut shop,
        &directory(),
        OWNER,
        &mixed,
        SaleTerms {
            date: "2025-04-30",
            paid: "10",
            mode: PaymentMode::Credit,
        },
    )
    .unwrap();
    let (review, _) = shop.current_sale(OWNER, DraftId::new(2)).unwrap();
    assert_eq!(review.mode(), PaymentMode::Credit);
    assert_eq!(drawers(&shop), (1_000, 25_000));
    let owner_book = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    assert_eq!(
        book::from_json(&book::to_json(&owner_book)).unwrap(),
        owner_book
    );
}

#[test]
fn book_rows_from_before_the_mode_load_as_cash() {
    let mut shop = fixture().unwrap();
    post(&mut shop, 1, 1, listed(), "20", PaymentMode::Cash).unwrap();
    let owner_book = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    let mut json = book::to_json(&owner_book);
    let sale = json["sales"][0].as_object_mut().unwrap();
    sale.remove("online");
    assert!(sale["payment"].get("credit").is_none());
    let loaded = book::from_json(&json).unwrap();
    assert_eq!(loaded.sales[0].mode, PaymentMode::Cash);
    assert_eq!(loaded, owner_book);
}
