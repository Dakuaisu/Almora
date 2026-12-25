use std::num::NonZeroU32;

use super::{OwnerBillingError, OwnerPosting, SaleTerms, post_saved_sale};
use crate::confirmation::demo_fixture::{customer_id, directory, fixture};
use crate::confirmation::{
    ConfirmationError, ConfirmationFixture, ProposedPayment, WALK_IN, is_walk_in,
};
use crate::{
    CrateRow, DraftCustomer, DraftCustomerId, DraftId, DraftLine, Money, ProductId,
    ProvisionalDraft, Role,
};

const DAY: &str = "2025-04-30";

fn walk_in() -> DraftCustomer {
    DraftCustomer::Typed(WALK_IN.into())
}

fn draft(id: u64, customer: DraftCustomer) -> ProvisionalDraft {
    ProvisionalDraft::new(
        DraftId::new(id),
        vec![DraftLine::new(
            ProductId::new(1),
            NonZeroU32::new(2).unwrap(),
        )],
    )
    .with_customer(customer)
}

fn total(shop: &ConfirmationFixture, draft: &ProvisionalDraft) -> Money {
    super::priced_draft(shop, Role::Owner, draft).unwrap().total
}

fn post(
    shop: &mut ConfirmationFixture,
    draft: &ProvisionalDraft,
    paid: &str,
) -> Result<super::Receipt, OwnerBillingError> {
    post_saved_sale(
        shop,
        &directory(),
        Role::Owner,
        draft,
        SaleTerms {
            date: DAY,
            paid,
            mode: crate::confirmation::PaymentMode::Cash,
        },
    )
}

fn snapshot(shop: &ConfirmationFixture) -> (usize, Money, Money, Money) {
    (
        shop.posted_count(),
        shop.ledger(),
        shop.received_ledger(),
        shop.customer_due(customer_id().value()),
    )
}

#[test]
fn the_walk_in_label_is_exact_and_typed() {
    assert!(is_walk_in(&walk_in()));
    for other in [
        DraftCustomer::Typed("local - neighbor".into()),
        DraftCustomer::Typed("Local - Neighbor ".into()),
        DraftCustomer::Typed("Synthetic Passer-by".into()),
        DraftCustomer::Selected {
            id: DraftCustomerId::new("namesake".into()),
            name: WALK_IN.into(),
        },
        DraftCustomer::Unassigned,
    ] {
        assert!(!is_walk_in(&other), "{other:?}");
    }
}

#[test]
fn a_walk_in_bill_posts_paid_in_full_as_cash_with_no_ledger_or_balance() {
    let mut shop = fixture().unwrap();
    let bill = draft(1, walk_in());
    let total = total(&shop, &bill);
    let (_, _, _, balances) = snapshot(&shop);
    let receipt = post(&mut shop, &bill, &total.to_rupee_text()).unwrap();
    assert_eq!(receipt.total, total);
    assert_eq!(receipt.received, Some(total));
    assert_eq!(receipt.due, Some(Money::from_minor_units(0)));
    assert_eq!(snapshot(&shop).3, balances, "no customer balance moved");
    assert_eq!(shop.ledger(), total);
    assert_eq!(shop.received_ledger(), total);
    let (review, _) = shop.current_sale(Role::Owner, bill.id()).unwrap();
    assert_eq!(review.payment(), ProposedPayment::WalkIn(total));
    let day = shop
        .cashbook_day_close(Role::Owner, DAY.parse().unwrap())
        .unwrap();
    assert_eq!(day.cash, total, "the Cash Book counts the walk-in sale");
    assert_eq!(day.count, 1);
}

#[test]
fn a_walk_in_bill_is_refused_unless_paid_in_full_and_nothing_changes() {
    let mut shop = fixture().unwrap();
    let bill = draft(1, walk_in());
    let total = total(&shop, &bill).minor_units();
    let before = snapshot(&shop);
    for paid in [
        "0".to_owned(),
        Money::from_minor_units(total - 1).to_rupee_text(),
        Money::from_minor_units(total + 1).to_rupee_text(),
    ] {
        assert_eq!(
            post(&mut shop, &bill, &paid).unwrap_err(),
            OwnerBillingError::WalkInNotPaidInFull,
            "paid {paid}"
        );
        assert_eq!(snapshot(&shop), before);
        assert!(shop.current_sale(Role::Owner, bill.id()).is_err());
    }
}

#[test]
fn other_typed_names_and_walk_in_crate_rows_are_refused() {
    let mut shop = fixture().unwrap();
    let before = snapshot(&shop);
    for name in [
        "local - neighbor",
        "Local - Neighbor ",
        "Synthetic Passer-by",
    ] {
        let bill = draft(1, DraftCustomer::Typed(name.into()));
        let paid = total(&shop, &bill).to_rupee_text();
        assert_eq!(
            post(&mut shop, &bill, &paid).unwrap_err(),
            OwnerBillingError::Customer,
            "{name}"
        );
    }
    let mut bill = draft(1, walk_in());
    bill.add_crate_row(
        CrateRow::new(
            NonZeroU32::MIN,
            vec![crate::CrateComponent::new(
                ProductId::new(1),
                NonZeroU32::MIN,
                crate::SaleUnit::Case,
            )],
        )
        .with_price("Synthetic Case".into(), Money::from_minor_units(500)),
    );
    assert_eq!(
        post(&mut shop, &bill, "1000").unwrap_err(),
        OwnerBillingError::WalkInWithCrates
    );
    assert_eq!(snapshot(&shop), before);
}

#[test]
fn a_listed_customer_named_like_the_walk_in_stays_a_named_credit_bill() {
    let mut shop = fixture().unwrap();
    let mut book = directory();
    book.customers[0].name = WALK_IN.into();
    let namesake = DraftCustomer::Selected {
        id: customer_id(),
        name: WALK_IN.into(),
    };
    let bill = draft(1, namesake);
    let mut posting = OwnerPosting::default();
    posting
        .prepare(
            &mut shop,
            &book,
            Role::Owner,
            Some(&bill),
            SaleTerms {
                date: DAY,
                paid: "0",
                mode: crate::confirmation::PaymentMode::Cash,
            },
        )
        .unwrap();
    assert_eq!(
        posting.pending(Role::Owner).unwrap().review().payment(),
        ProposedPayment::Named(Money::from_minor_units(0)),
        "a part-paid bill on its ledger, not the walk-in rule"
    );
}

#[test]
fn a_manager_cannot_take_the_owner_review_of_a_walk_in() {
    let mut shop = fixture().unwrap();
    let bill = draft(1, walk_in());
    let paid = total(&shop, &bill).to_rupee_text();
    let mut posting = OwnerPosting::default();
    assert!(matches!(
        posting.prepare(
            &mut shop,
            &directory(),
            Role::Manager,
            Some(&bill),
            SaleTerms {
                date: DAY,
                paid: &paid,
                mode: crate::confirmation::PaymentMode::Cash,
            },
        ),
        Err(OwnerBillingError::Confirmation(
            ConfirmationError::AccessDenied
        ))
    ));
}

#[test]
fn cancelling_and_restoring_a_walk_in_moves_the_cash_but_no_balance() {
    let mut shop = fixture().unwrap();
    let bill = draft(1, walk_in());
    let total = total(&shop, &bill);
    post(&mut shop, &bill, &total.to_rupee_text()).unwrap();
    let balances = snapshot(&shop).3;
    shop.cancel_sale(Role::Manager, bill.id()).unwrap();
    assert_eq!(shop.ledger(), Money::from_minor_units(0));
    assert_eq!(shop.received_ledger(), Money::from_minor_units(0));
    assert_eq!(snapshot(&shop).3, balances);
    let day = shop
        .cashbook_day_close(Role::Owner, DAY.parse().unwrap())
        .unwrap();
    assert_eq!(day.cash, Money::from_minor_units(0));
    shop.undo_cancel_sale(Role::Owner, bill.id()).unwrap();
    assert_eq!(shop.ledger(), total);
    assert_eq!(shop.received_ledger(), total);
    assert_eq!(snapshot(&shop).3, balances);
}
