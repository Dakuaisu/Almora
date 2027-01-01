use std::num::NonZeroU32;

use alm_core::confirmation::demo_fixture::{CUSTOMER, customer_id, directory, fixture};
use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::confirmation::{ConfirmationFixture, DashboardPeriod, ProductTerms, RequestId};
use alm_core::{
    BillDate, DraftCustomer, DraftId, DraftLine, Money, ProductId, ProvisionalDraft, Role, SaleUnit,
};

use super::sales_screen_with_inventory;
use crate::views::dashboard_screen;

fn day(day: u8) -> BillDate {
    BillDate::new(2025, 4, day).unwrap()
}

fn terms(pack: u32) -> ProductTerms {
    ProductTerms {
        pack: NonZeroU32::new(pack).unwrap(),
        piece_price: Money::from_minor_units(5_000),
        case_price: Money::from_minor_units(5_000 * i64::from(pack)),
    }
}

fn two_frozen_pack_sales() -> ConfirmationFixture {
    let mut fixture = fixture().unwrap();
    let product = ProductId::new(1);
    for (id, date, pack) in [(41, day(29), 6), (42, day(30), 3)] {
        fixture.set_checkout_product(product, terms(pack)).unwrap();
        let draft = DraftId::new(id);
        fixture
            .register_draft(
                ProvisionalDraft::new(draft, vec![DraftLine::new(product, NonZeroU32::MIN)])
                    .with_customer(DraftCustomer::Selected {
                        id: customer_id(),
                        name: CUSTOMER.into(),
                    })
                    .with_bill_date(Some(date)),
            )
            .unwrap();
        let review = fixture
            .review_checkout(
                Role::Owner,
                draft,
                &[SaleUnit::Piece],
                Money::from_minor_units(0),
            )
            .unwrap();
        fixture
            .confirm(Role::Owner, RequestId::new(id), &review)
            .unwrap();
    }
    fixture.set_checkout_product(product, terms(12)).unwrap();
    fixture
}

fn filter(period: &str) -> super::Filter {
    super::SalesFilter::checked(super::SalesFilter {
        q: String::new(),
        from: String::new(),
        to: String::new(),
        period: period.into(),
    })
    .unwrap()
}

#[test]
fn live_sales_renders_frozen_piece_totals_for_owner_and_manager() {
    let fixture = two_frozen_pack_sales();
    let cashbook = ManualCashBook::default();
    let owner = fixture
        .projection(Role::Owner, &directory(), &cashbook)
        .unwrap();
    let today =
        sales_screen_with_inventory(&owner, &fixture, Role::Owner, &filter("Today"), day(30))
            .unwrap();
    assert_eq!(today.matches("0.33 pkt").count(), 2, "{today}");
    let month = sales_screen_with_inventory(
        &owner,
        &fixture,
        Role::Owner,
        &filter("This Month"),
        day(30),
    )
    .unwrap();
    assert!(
        month.contains("0.5 pkt") && month.contains("0.17 pkt") && month.contains("0.33 pkt"),
        "{month}"
    );

    let manager = fixture
        .projection(Role::Manager, &directory(), &cashbook)
        .unwrap();
    let book = manager.manager.unwrap().book;
    let (manager_fixture, manager_cashbook) = ConfirmationFixture::from_owner_book(&book).unwrap();
    let rows = manager_fixture
        .manager_lists(&directory(), &manager_cashbook)
        .unwrap();
    let month = sales_screen_with_inventory(
        &rows,
        &manager_fixture,
        Role::Manager,
        &filter("This Month"),
        day(30),
    )
    .unwrap();
    assert!(
        month.contains("0.5 pkt") && month.contains("0.17 pkt") && month.contains("0.33 pkt"),
        "{month}"
    );
    assert!(!month.contains("Est. Profit"), "{month}");
}

#[test]
fn dashboard_renders_daily_and_monthly_frozen_piece_totals() {
    let fixture = two_frozen_pack_sales();
    let today = dashboard_screen(
        &fixture,
        &directory(),
        Role::Owner,
        day(30),
        DashboardPeriod::Today,
        None,
    )
    .unwrap();
    assert!(today.matches("0.33 pkt").count() >= 2, "{today}");
    let month = dashboard_screen(
        &fixture,
        &directory(),
        Role::Owner,
        day(30),
        DashboardPeriod::Month,
        None,
    )
    .unwrap();
    assert!(month.matches("0.5 pkt").count() >= 2, "{month}");
    assert!(
        !month.contains("Profit</div><div class=\"sv\"><span class=\"\">Unavailable"),
        "{month}"
    );
    let denied = dashboard_screen(
        &fixture,
        &directory(),
        Role::Manager,
        day(30),
        DashboardPeriod::Month,
        None,
    )
    .unwrap();
    assert!(!denied.contains("Packets Sold"), "{denied}");
}

#[test]
fn monthly_report_renders_frozen_piece_profit_without_exposing_it_to_manager() {
    let fixture = two_frozen_pack_sales();
    let cashbook = ManualCashBook::default();
    let reports = |role| {
        crate::views::reports_screen(&fixture, &directory(), &cashbook, role, day(30)).unwrap()
    };
    let report = reports(Role::Owner);
    assert!(report.contains("<td>Apr 25</td><td class=\"num\">2</td><td class=\"num priv\">₹100</td><td class=\"num pos priv\">₹77</td>"), "{report}");
    let denied = reports(Role::Manager);
    assert!(
        !denied.contains("Gross Profit") && !denied.contains('₹'),
        "{denied}"
    );
}

#[test]
fn local_device_renders_fractional_reports_after_projection_for_both_roles() {
    assert!(std::env::var_os("ALM_HOSTED_REST").is_none());
    let root = crate::screen_tests::Root::new("dec035-report-output");
    let mut trial = crate::Trial::open(&root.0, Some(day(30))).unwrap();
    *trial.authority.fixture_mut() = two_frozen_pack_sales();

    let sales = trial.render("sales").unwrap();
    assert!(
        sales.contains("0.5 pkt") && sales.contains("0.17 pkt") && sales.contains("0.33 pkt"),
        "{sales}"
    );
    let dashboard = trial.render("dashboard").unwrap();
    assert!(dashboard.matches("0.5 pkt").count() >= 2, "{dashboard}");
    let reports = trial.render("reports").unwrap();
    assert!(
        reports.contains("<td>Apr 25</td><td class=\"num\">2</td><td class=\"num priv\">₹100</td>"),
        "{reports}"
    );

    trial.set_owner(false).unwrap();
    let sales = trial.render("sales").unwrap();
    assert!(
        sales.contains("0.5 pkt") && sales.contains("0.17 pkt") && sales.contains("0.33 pkt"),
        "{sales}"
    );
    assert!(!sales.contains("Est. Profit"), "{sales}");
}
