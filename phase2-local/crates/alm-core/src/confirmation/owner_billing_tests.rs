use std::num::NonZeroU32;

const DAY: &str = "2025-04-30";

use super::{
    OwnerBillingError, OwnerPosting, ReceiptTerms, SaleTerms, preview_unit_prices, priced_draft,
    save_receipt,
};
use crate::confirmation::demo_fixture::{CUSTOMER, customer_id, directory, fixture};
use crate::confirmation::{ConfirmationError, ProposedPayment, ReceiptMode};
use crate::{
    DraftCustomer, DraftCustomerId, DraftId, DraftLine, Money, ProductId, ProvisionalDraft, Role,
};

fn draft(customer: DraftCustomer) -> ProvisionalDraft {
    ProvisionalDraft::new(
        DraftId::new(1),
        vec![DraftLine::new(ProductId::new(1), NonZeroU32::MIN)],
    )
    .with_customer(customer)
}

fn terms(paid: &str) -> SaleTerms<'_> {
    SaleTerms {
        date: DAY,
        paid,
        mode: crate::confirmation::PaymentMode::Cash,
    }
}

fn selected_customer() -> DraftCustomer {
    DraftCustomer::Selected {
        id: customer_id(),
        name: CUSTOMER.into(),
    }
}

fn receipt_terms(amount: &str) -> ReceiptTerms<'_> {
    ReceiptTerms {
        date: DAY,
        amount,
        mode: ReceiptMode::Cash,
        note: "",
    }
}

#[test]
fn posting_review_accepts_zero_and_half_rupee_without_posting() {
    let mut authority = fixture().unwrap();
    let mut posting = OwnerPosting::default();
    let draft = draft(selected_customer());
    for (paid, paise) in [("0", 0), (".5", 50), ("120.50", 12_050)] {
        posting
            .prepare(
                &mut authority,
                &directory(),
                Role::Owner,
                Some(&draft),
                terms(paid),
            )
            .unwrap();
        let pending = posting.pending(Role::Owner).unwrap();
        assert_eq!(
            pending.review().payment(),
            ProposedPayment::Named(Money::from_minor_units(paise))
        );
    }
    assert_eq!(authority.posted_count(), 0);
    assert_eq!(authority.ledger().minor_units(), 0);
}

#[test]
fn refused_crate_sales_leave_the_registered_review_usable() {
    use super::{CrateSaleTerms, sell_crate};
    use crate::confirmation::{CrateTemplate, RequestId};
    use crate::{CrateComponent, SaleUnit};
    let mut shop = fixture().unwrap();
    let role = Role::Owner;
    let date = DAY.parse().unwrap();
    let customer = selected_customer();
    let id = DraftId::new(1);
    shop.register_draft(draft(customer.clone()).with_bill_date(Some(date)))
        .unwrap();
    let template = shop
        .save_crate_template(
            role,
            CrateTemplate {
                name: "Synthetic crate".into(),
                price: Money::from_minor_units(20000),
                components: vec![CrateComponent::new(
                    ProductId::new(1),
                    NonZeroU32::MIN,
                    SaleUnit::Case,
                )],
            },
        )
        .unwrap();
    let reviewed = shop
        .review_named(role, id, Money::from_minor_units(0))
        .unwrap();
    let before = shop.clone();
    let terms = |count: u32, paid: i64| CrateSaleTerms {
        draft: id,
        template,
        quantity: NonZeroU32::new(count).unwrap(),
        customer: &customer,
        date,
        paid: Money::from_minor_units(paid),
        mode: crate::confirmation::PaymentMode::Cash,
        note: "",
    };
    // DEC-040: 200.01 on this 200.00 crate is now an advance, so a negative amount is refused.
    assert!(sell_crate(&mut shop, &directory(), role, &terms(1, -1)).is_err());
    assert_eq!(shop, before);
    // DEC-041: 500 crates beyond the stock post, taking stock below zero.
    let mut beyond = shop.clone();
    let stock = beyond.product_stock(ProductId::new(1)).unwrap();
    assert!(sell_crate(&mut beyond, &directory(), role, &terms(500, 0)).is_ok());
    assert_eq!(beyond.product_stock(ProductId::new(1)), Some(stock - 500));
    assert!(stock - 500 < 0);
    assert!(shop.confirm(role, RequestId::new(1), &reviewed).is_ok());
}

#[test]
fn standalone_receipt_requires_positive_rupees() {
    let mut authority = fixture().unwrap();
    let before = authority.clone();
    for (amount, error) in [
        ("0.00", ConfirmationError::InvalidAmount),
        (".001", ConfirmationError::InvalidAmount),
        ("92233720368547758.08", ConfirmationError::Overflow),
    ] {
        assert_eq!(
            save_receipt(
                &mut authority,
                &directory(),
                Role::Owner,
                "batch1-customer",
                receipt_terms(amount)
            ),
            Err(OwnerBillingError::Confirmation(error))
        );
        assert_eq!(authority, before);
    }
    save_receipt(
        &mut authority,
        &directory(),
        Role::Owner,
        "batch1-customer",
        receipt_terms(".5"),
    )
    .unwrap();
    assert_eq!(
        authority.customer_due(customer_id().value()).minor_units(),
        -50
    );
    assert_eq!(authority.catalog, before.catalog);
    assert_eq!(authority.ledger(), before.ledger());
    assert_eq!(authority.next_invoice, before.next_invoice);
    assert_eq!(authority.current_sales, before.current_sales);
}

#[test]
fn selected_identity_is_not_rebound_by_its_label() {
    let mut authority = fixture().unwrap();
    let before = authority.clone();
    let mut posting = OwnerPosting::default();
    // The customer's own ID under another name was renamed since the draft named it: a stale
    // review, so the device pulls and draws the current name before anything is posted.
    let stale = OwnerBillingError::Confirmation(ConfirmationError::StaleReview);
    for (customer, refused) in [
        (
            DraftCustomer::Selected {
                id: DraftCustomerId::new("other".into()),
                name: CUSTOMER.into(),
            },
            OwnerBillingError::Customer,
        ),
        (
            DraftCustomer::Selected {
                id: customer_id(),
                name: "Other".into(),
            },
            stale,
        ),
        (
            DraftCustomer::Typed(CUSTOMER.into()),
            OwnerBillingError::Customer,
        ),
        (
            DraftCustomer::Typed("Other".into()),
            OwnerBillingError::Customer,
        ),
        (DraftCustomer::Unassigned, OwnerBillingError::Customer),
    ] {
        let draft = draft(customer);
        assert_eq!(
            posting.prepare(
                &mut authority,
                &directory(),
                Role::Owner,
                Some(&draft),
                terms("0")
            ),
            Err(refused)
        );
        assert_eq!(authority, before);
    }
    let selected = DraftCustomer::Selected {
        id: customer_id(),
        name: CUSTOMER.into(),
    };
    let draft = draft(selected.clone());
    posting
        .prepare(
            &mut authority,
            &directory(),
            Role::Owner,
            Some(&draft),
            terms("0"),
        )
        .unwrap();
    let pending = posting.pending(Role::Owner).unwrap();
    assert_eq!(pending.review().draft().customer(), &selected);
}

#[test]
fn manager_and_stale_serial_cannot_change_authority() {
    let mut authority = fixture().unwrap();
    let mut posting = OwnerPosting::default();
    let draft = draft(selected_customer());
    let before = authority.clone();
    let denied = OwnerBillingError::Confirmation(ConfirmationError::AccessDenied);
    assert_eq!(
        posting.prepare(
            &mut authority,
            &directory(),
            Role::Manager,
            None,
            terms("bad")
        ),
        Err(denied)
    );
    // DEC-034: a Manager's receipt is checked like the Owner's.
    assert_eq!(
        save_receipt(
            &mut authority,
            &directory(),
            Role::Manager,
            "batch1-customer",
            receipt_terms("bad")
        ),
        save_receipt(
            &mut authority.clone(),
            &directory(),
            Role::Owner,
            "batch1-customer",
            receipt_terms("bad")
        )
    );
    assert_eq!(authority, before);

    posting
        .prepare(
            &mut authority,
            &directory(),
            Role::Owner,
            Some(&draft),
            terms("0"),
        )
        .unwrap();
    let stale = posting.pending(Role::Owner).unwrap().serial();
    posting
        .prepare(
            &mut authority,
            &directory(),
            Role::Owner,
            Some(&draft),
            terms(".5"),
        )
        .unwrap();
    let current = posting.pending(Role::Owner).unwrap().serial();
    let before = authority.clone();
    assert!(posting.pending(Role::Manager).is_none());
    assert_eq!(
        posting.confirm(&mut authority, Role::Manager, current),
        Err(denied)
    );
    assert_eq!(
        posting.confirm(&mut authority, Role::Owner, stale),
        Err(OwnerBillingError::Confirmation(
            ConfirmationError::StaleReview
        ))
    );
    assert_eq!(authority, before);

    // DEC-040: a listed customer may pay above the bill; a refused review still clears it.
    let mut above = OwnerPosting::default();
    assert_eq!(
        above.prepare(
            &mut authority.clone(),
            &directory(),
            Role::Owner,
            Some(&draft),
            terms("120.51")
        ),
        Ok(())
    );
    assert_eq!(
        posting.prepare(
            &mut authority,
            &directory(),
            Role::Owner,
            Some(&draft),
            terms("-0.01")
        ),
        Err(OwnerBillingError::Confirmation(
            ConfirmationError::InvalidAmount
        ))
    );
    assert!(posting.pending(Role::Owner).is_none());
    assert_eq!(
        posting.confirm(&mut authority, Role::Owner, current),
        Err(OwnerBillingError::NoReview)
    );
    assert_eq!(authority, before);
}

#[test]
fn preview_preserves_current_review_and_serial_exhaustion_does_not_wrap() {
    let mut authority = fixture().unwrap();
    let mut posting = OwnerPosting {
        last_serial: u64::MAX - 1,
        pending: None,
    };
    let draft = draft(selected_customer());
    posting
        .prepare(
            &mut authority,
            &directory(),
            Role::Owner,
            Some(&draft),
            terms(".5"),
        )
        .unwrap();
    let before = authority.clone();
    assert_eq!(
        preview_unit_prices(&authority, Role::Manager, &draft),
        Err(ConfirmationError::AccessDenied)
    );
    assert_eq!(
        preview_unit_prices(&authority, Role::Owner, &draft),
        Ok(vec![Money::from_minor_units(12_050)])
    );
    assert_eq!(authority, before);

    let serial = posting.pending(Role::Owner).unwrap().serial();
    assert_eq!(serial, u64::MAX);
    let receipt = posting
        .confirm(&mut authority, Role::Owner, serial)
        .unwrap();
    assert_eq!(receipt.received, Some(Money::from_minor_units(50)));
    let before = authority.clone();
    assert_eq!(
        posting.prepare(
            &mut authority,
            &directory(),
            Role::Owner,
            Some(&draft),
            terms("0")
        ),
        Err(OwnerBillingError::ReviewLimit)
    );
    assert!(posting.pending(Role::Owner).is_none());
    assert_eq!(authority, before);
}

#[test]
fn priced_draft_matches_the_owner_review_amounts() {
    let mut authority = fixture().unwrap();
    let draft = ProvisionalDraft::new(
        DraftId::new(1),
        vec![
            DraftLine::new(ProductId::new(1), NonZeroU32::new(3).unwrap()),
            DraftLine::new(ProductId::new(2), NonZeroU32::new(2).unwrap()),
        ],
    )
    .with_customer(selected_customer());
    let priced = priced_draft(&authority, Role::Owner, &draft).unwrap();
    // DEC-034: a Manager posts at the same prices.
    assert_eq!(
        priced_draft(&authority, Role::Manager, &draft).as_ref(),
        Ok(&priced)
    );
    let amounts: Vec<i64> = priced
        .lines
        .iter()
        .map(|l| l.amount.minor_units())
        .collect();
    assert_eq!(amounts, [36_150, 12_500]);
    assert_eq!(priced.total.minor_units(), 48_650);
    let mut posting = OwnerPosting::default();
    posting
        .prepare(
            &mut authority,
            &directory(),
            Role::Owner,
            Some(&draft),
            terms("0"),
        )
        .unwrap();
    let review = posting.pending(Role::Owner).unwrap().review();
    assert_eq!(review.amounts().unwrap().total, priced.total);
}
