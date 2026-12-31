use alm_core::confirmation::{BalanceMode, ConfirmationFixture, EstimateLineDisplay};
use alm_core::synthetic_read_model::{Error, SaleId};
use alm_core::{BillDate, Role};
use alm_store::synthetic_read_model::Store;

use super::fixture::{A, B, ITEM_A, ITEM_B, SALE, feb, money};

#[path = "../milestone_d_replay/outputs/layout.rs"]
mod layout;

pub(super) fn source(fixture: &ConfirmationFixture) -> String {
    // DEC-034: a Manager reads the posted bill it may print or share.
    assert_eq!(
        fixture.bill_preview(Role::Manager, SALE, BalanceMode::Latest),
        fixture.bill_preview(Role::Owner, SALE, BalanceMode::Latest)
    );
    let preview = fixture
        .bill_preview(Role::Owner, SALE, BalanceMode::Latest)
        .unwrap();
    assert_eq!(
        (preview.invoice, preview.date, preview.cancelled),
        (1, feb(21), true)
    );
    assert_eq!(
        (preview.items_quantity, preview.loading),
        (3.into(), money(0))
    );
    assert_eq!(
        (preview.total, preview.paid, preview.balance),
        (money(41_000), money(10_000), money(-5_000))
    );
    let labels = [
        EstimateLineDisplay {
            product: A,
            label: ITEM_A,
        },
        EstimateLineDisplay {
            product: B,
            label: ITEM_B,
        },
    ];
    layout::render(&preview, &labels, today())
}

pub(super) fn document(store: &Store) -> String {
    let id = SaleId::new("sale-cancelled-id".into());
    for denied in [&id, &SaleId::new("unknown-sale".into())] {
        assert!(matches!(
            store.estimate_document(Role::Manager, denied, today()),
            Err(Error::AccessDenied)
        ));
    }
    let bill = store.estimate_document(Role::Owner, &id, today()).unwrap();
    assert_eq!(bill.customer, "Synthetic Buyer");
    assert_eq!(
        (
            bill.items_total,
            bill.loading,
            bill.total,
            bill.paid,
            bill.balance
        ),
        (
            money(41_000),
            money(0),
            money(41_000),
            money(10_000),
            money(-5_000)
        )
    );
    assert!(
        bill.lines
            .iter()
            .map(|line| (line.label.as_ref(), line.quantity, line.price, line.amount))
            .eq([
                (ITEM_A, 2.into(), money(17_700), money(35_400)),
                (ITEM_B, 1.into(), money(5_600), money(5_600)),
            ])
    );
    layout::render_document(&bill)
}

fn today() -> BillDate {
    BillDate::new(2025, 3, 1).unwrap()
}
