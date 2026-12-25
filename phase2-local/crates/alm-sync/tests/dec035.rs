#![forbid(unsafe_code)]

mod conformance;
mod differential;
mod pg_authority;

use std::num::NonZeroU32;

use alm_core::confirmation::ProductTerms;
use alm_core::confirmation::demo_fixture::{directory, fixture, seed_purchasing};
use alm_core::{DraftId, Money, ProductId, Role};
use alm_sync::{Intent, LocalAuthority, Outcome, RequestId, SalesAuthority};
use differential::script::{Bill, CUSTOMER, For, LIME, count, mixed_sale, on_hand};

fn local() -> LocalAuthority {
    let mut shop = fixture().unwrap();
    seed_purchasing(&mut shop).unwrap();
    shop.set_checkout_product(
        ProductId::new(LIME),
        ProductTerms {
            pack: NonZeroU32::new(3).unwrap(),
            piece_price: Money::from_minor_units(5_000),
            case_price: Money::from_minor_units(12_050),
        },
    )
    .unwrap();
    let mut authority = LocalAuthority::new(shop, directory()).with_clock(|| 1_700_000_000_000);
    authority.set_role_caller(Role::Owner, "dec035-device", "dec035-owner");
    authority.set_role_caller(Role::Manager, "dec035-device", "dec035-manager");
    authority
}

fn per_bill_rounding<A: SalesAuthority>(authority: &mut A) {
    let before = authority.pull(Role::Owner, None).unwrap().snapshot.unwrap();
    let balance = before
        .customers
        .iter()
        .find(|c| c.id == CUSTOMER.0)
        .unwrap()
        .balance;
    for id in 1..=3 {
        let bill = Bill {
            draft: id,
            to: For::Customer(CUSTOMER),
            lines: &[],
            date: "2025-04-30",
            paid: 0,
            loading: 149,
        };
        let intent = mixed_sale(
            &before,
            &bill,
            &[(Some("One piece"), 5_000, 1, &[(LIME, 1, true)])],
        );
        let request = RequestId::new(&format!("dec035-{id}")).unwrap();
        let result = authority.submit(Role::Manager, &request, &intent).unwrap();
        assert!(matches!(result, Outcome::Sale(receipt) if receipt.total.minor_units() == 5_050));
        assert_eq!(
            authority.submit(Role::Manager, &request, &intent),
            Ok(result)
        );
    }
    let owner = authority.pull(Role::Owner, None).unwrap().snapshot.unwrap();
    let after = owner
        .customers
        .iter()
        .find(|c| c.id == CUSTOMER.0)
        .unwrap()
        .balance;
    assert_eq!(after.minor_units() - balance.minor_units(), 15_150);
    assert_eq!(
        owner
            .sales
            .iter()
            .filter(|sale| (1..=3).contains(&sale.draft_id.value())
                && sale.total.minor_units() == 5_050)
            .count(),
        3
    );
    let manager = authority
        .pull(Role::Manager, None)
        .unwrap()
        .snapshot
        .unwrap();
    assert_eq!(manager.customers, owner.customers);
    assert!(manager.owner.is_none());
    assert_eq!(
        manager
            .manager
            .unwrap()
            .book
            .sales
            .iter()
            .filter(|sale| (1..=3).contains(&sale.draft.value()))
            .count(),
        3
    );
}

#[test]
fn local_rounds_each_loose_piece_bill_before_adding_balances() {
    per_bill_rounding(&mut local());
}

#[test]
#[ignore = "requires local ALM_PG_URL"]
fn postgres_rounds_each_loose_piece_bill_before_adding_balances() {
    let mut authority =
        pg_authority::PgAuthority::connect(&local()).expect("local PostgreSQL fixture");
    per_bill_rounding(&mut authority);
}

#[test]
#[ignore = "requires local ALM_PG_URL"]
fn differential_loose_piece_edit_cancel_and_restore() {
    let Some(mut pair) = differential::Pair::new_with("dec035", |shop| {
        shop.set_checkout_product(
            ProductId::new(LIME),
            ProductTerms {
                pack: NonZeroU32::new(3).unwrap(),
                piece_price: Money::from_minor_units(5_000),
                case_price: Money::from_minor_units(12_050),
            },
        )
        .unwrap();
    }) else {
        return;
    };
    let before = pair.core();
    let bill = Bill {
        draft: 71,
        to: For::Customer(CUSTOMER),
        lines: &[],
        date: "2025-04-30",
        paid: 1,
        loading: 149,
    };
    let intent = mixed_sale(
        &before,
        &bill,
        &[(Some("One piece"), 5_000, 1, &[(LIME, 1, true)])],
    );
    assert!(
        matches!(pair.run(Role::Manager, "post", &intent), Some(Outcome::Sale(r)) if r.total.minor_units() == 5_050)
    );
    fridge_only_count(&mut pair);
    let draft = DraftId::new(71);
    assert!(
        matches!(pair.run(Role::Manager, "edit", &Intent::EditSale { draft, lines: vec![(2, 5_000)] }), Some(Outcome::Sale(r)) if r.total.minor_units() == 10_099)
    );
    assert!(
        pair.run(
            Role::Manager,
            "cancel",
            &Intent::CancelSale {
                draft,
                reason: None
            }
        )
        .is_some()
    );
    assert!(
        pair.owner("restore", &Intent::RestoreSale { draft })
            .is_some()
    );
    pair.finish();
    differential_exact_stock_count_and_stale_piece_sale();
}

fn fridge_only_count(pair: &mut differential::Pair) {
    let snapshot = pair.core();
    let before = snapshot.owner.as_ref().unwrap();
    let whole = on_hand(&snapshot, LIME);
    assert!(
        pair.owner(
            "fridge only",
            &count(&snapshot, LIME, whole, Some(2), "2025-04-30")
        )
        .is_some()
    );
    let after = pair.core().owner.unwrap();
    let lime = |book: &alm_core::projection::book::OwnerBook| {
        book.products.iter().find(|p| p.id == LIME).unwrap().clone()
    };
    let (old, new) = (lime(&before.book), lime(&after.book));
    assert_eq!(old.piece_qty, new.piece_qty);
    assert_eq!(old.lots, new.lots);
    assert_eq!(old.count_pieces, new.count_pieces);
    assert_eq!(before.book.settings.movement, after.book.settings.movement);
    assert_eq!(before.book.activity, after.book.activity);
}

fn differential_exact_stock_count_and_stale_piece_sale() {
    let Some(mut pair) = differential::Pair::new_with("dec036", |shop| {
        shop.set_checkout_product(
            ProductId::new(LIME),
            ProductTerms {
                pack: NonZeroU32::new(3).unwrap(),
                piece_price: Money::from_minor_units(5_000),
                case_price: Money::from_minor_units(12_050),
            },
        )
        .unwrap();
    }) else {
        return;
    };
    let seed = pair.core();
    let bill = Bill {
        draft: 72,
        to: For::Customer(CUSTOMER),
        lines: &[],
        date: "2025-04-30",
        paid: 1,
        loading: 0,
    };
    let sale = mixed_sale(
        &seed,
        &bill,
        &[(Some("One piece"), 5_000, 1, &[(LIME, 1, true)])],
    );
    assert!(pair.run(Role::Manager, "make loose stock", &sale).is_some());
    let before = pair.core();
    let mut stale = count(&before, LIME, on_hand(&before, LIME), Some(4), "2025-04-30");
    let bill = Bill {
        draft: 73,
        to: For::Customer(CUSTOMER),
        lines: &[],
        date: "2025-04-30",
        paid: 1,
        loading: 0,
    };
    let sale = mixed_sale(
        &before,
        &bill,
        &[(Some("One piece"), 5_000, 1, &[(LIME, 1, true)])],
    );
    assert!(pair.run(Role::Manager, "piece sale", &sale).is_some());
    assert_eq!(on_hand(&before, LIME), on_hand(&pair.core(), LIME));
    assert!(pair.run(Role::Owner, "stale count owner", &stale).is_none());
    assert!(
        pair.run(Role::Manager, "stale count manager", &stale)
            .is_none()
    );
    let current = pair.core();
    stale = count(
        &current,
        LIME,
        on_hand(&current, LIME),
        Some(4),
        "2025-04-30",
    );
    if let Intent::CountStock { loose, .. } = &mut stale {
        *loose = Some(5);
    }
    assert!(
        pair.run(Role::Manager, "count loose pieces", &stale)
            .is_some()
    );
    pair.finish();
}
