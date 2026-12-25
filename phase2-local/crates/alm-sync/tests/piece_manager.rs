use std::num::NonZeroU32;

use alm_core::confirmation::ProductTerms;
use alm_core::confirmation::demo_fixture::{directory, fixture};
use alm_core::{
    BillDate, CrateComponent, CrateRow, DraftCustomer, DraftCustomerId, DraftId, Money, ProductId,
    ProvisionalDraft, Role, SaleUnit,
};
use alm_sync::{
    AuthorityError, Intent, LocalAuthority, Outcome, RequestId, SaleIntent, SalesAuthority,
};

#[test]
fn manager_loose_sales_round_per_bill() {
    let mut shop = fixture().unwrap();
    let product = ProductId::new(1);
    shop.set_checkout_product(
        product,
        ProductTerms {
            pack: NonZeroU32::new(3).unwrap(),
            piece_price: Money::from_minor_units(5000),
            case_price: Money::from_minor_units(12050),
        },
    )
    .unwrap();
    shop.set_bill_loading(Role::Owner, Money::from_minor_units(149))
        .unwrap();
    let mut authority = LocalAuthority::new(shop, directory()).with_clock(|| 1_700_000_000_000);
    authority.set_role_caller(Role::Owner, "piece-device", "piece-owner");
    authority.set_role_caller(Role::Manager, "piece-device", "piece-manager");
    let balance = authority
        .pull(Role::Owner, None)
        .unwrap()
        .snapshot
        .unwrap()
        .customers
        .into_iter()
        .find(|customer| customer.id == "batch1-customer")
        .unwrap()
        .balance;
    let make_sale = |id, loading| {
        let date = BillDate::new(2025, 4, 30).unwrap();
        let mut draft = ProvisionalDraft::new(DraftId::new(id), vec![])
            .with_customer(DraftCustomer::Selected {
                id: DraftCustomerId::new("batch1-customer".into()),
                name: "Synthetic Customer".into(),
            })
            .with_bill_date(Some(date))
            .with_loading_rate(Money::from_minor_units(loading));
        draft.add_crate_row(
            CrateRow::new(
                NonZeroU32::new(1).unwrap(),
                vec![CrateComponent::new(
                    product,
                    NonZeroU32::new(1).unwrap(),
                    SaleUnit::Piece,
                )],
            )
            .with_price("One piece".into(), Money::from_minor_units(5000)),
        );
        Intent::PostSale(SaleIntent {
            draft,
            date,
            paid: Money::from_minor_units(0),
            prices: vec![],
            mode: alm_core::confirmation::PaymentMode::Cash,
        })
    };
    let saved = make_sale(1, 149);
    let setting = Intent::SetLoadingDefault {
        rate: Money::from_minor_units(200),
    };
    assert_eq!(
        authority.submit(
            Role::Manager,
            &RequestId::new("manager-setting").unwrap(),
            &setting
        ),
        Err(AuthorityError::Denied)
    );
    assert_eq!(
        authority.submit(
            Role::Owner,
            &RequestId::new("owner-setting").unwrap(),
            &setting
        ),
        Ok(Outcome::Done)
    );
    let result = authority
        .submit(Role::Manager, &RequestId::new("piece-1").unwrap(), &saved)
        .unwrap();
    assert!(matches!(result, Outcome::Sale(receipt) if receipt.total.minor_units() == 5050));
    for id in 2..=3 {
        let result = authority
            .submit(
                Role::Manager,
                &RequestId::new(&format!("piece-{id}")).unwrap(),
                &make_sale(id, 149),
            )
            .unwrap();
        assert!(matches!(result, Outcome::Sale(receipt) if receipt.total.minor_units() == 5050));
    }
    let after = authority
        .pull(Role::Owner, None)
        .unwrap()
        .snapshot
        .unwrap()
        .customers
        .into_iter()
        .find(|customer| customer.id == "batch1-customer")
        .unwrap()
        .balance;
    assert_eq!(after.minor_units() - balance.minor_units(), 15_150);
    let register = authority
        .fixture()
        .open_daily_movement_register(Role::Owner, BillDate::new(2025, 4, 30).unwrap())
        .unwrap();
    assert_eq!(
        register
            .iter()
            .find(|row| row.product == product)
            .unwrap()
            .dispatched,
        1
    );
}
