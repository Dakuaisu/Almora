use std::num::NonZeroU32;

use alm_core::confirmation::{ConfirmationFixture, Receipt, RequestId};
use alm_core::{
    BillDate, DraftCustomer, DraftCustomerId, DraftId, DraftLine, Money, ProductId,
    ProvisionalDraft, Role,
};

const OWNER: Role = Role::Owner;
const DRAFT: DraftId = DraftId::new(11);
const REQUEST: RequestId = RequestId::new(21);
const PRODUCT: ProductId = ProductId::new(31);
const CUSTOMER: &str = "l11_01-synthetic-customer";
const STOCK: u32 = 3;
const SELL: Money = Money::from_minor_units(100);
const RECEIVED: Money = Money::from_minor_units(125);

fn draft(second_quantity: u32) -> ProvisionalDraft {
    ProvisionalDraft::new(
        DRAFT,
        vec![
            DraftLine::new(PRODUCT, NonZeroU32::MIN),
            DraftLine::new(
                PRODUCT,
                NonZeroU32::new(second_quantity).expect("positive synthetic quantity"),
            ),
        ],
    )
    .with_customer(DraftCustomer::Selected {
        id: DraftCustomerId::new(CUSTOMER.into()),
        name: "Synthetic Customer".into(),
    })
    .with_bill_date(Some(
        BillDate::new(2025, 1, 1).expect("valid synthetic date"),
    ))
}

#[test]
fn l11_01_local_posting_beyond_stock_posts_and_takes_stock_below_zero() {
    // Given three available units, each line fits alone but their combined demand is four.
    // The local operational posting path is in memory; no SQLite or remote authority is used.
    let mut posting = ConfirmationFixture::new(PRODUCT, STOCK, SELL).expect("synthetic catalog");
    let original = draft(STOCK);
    posting
        .register_draft(original.clone())
        .expect("register synthetic draft");
    let review = posting
        .review_named(OWNER, DRAFT, RECEIVED)
        .expect("review the over-stock draft with a payment");
    let demand = review.amounts().expect("reviewed amounts").packets;
    assert_eq!(demand, 4);

    // When the Owner posts both lines (DEC-041: the HTML's saveBill has no stock check).
    let receipt = posting
        .confirm(OWNER, REQUEST, &review)
        .expect("a bill beyond the stock posts");

    // Then the sale, payment and ledgers post, and stock goes below zero.
    assert_eq!(
        receipt,
        Receipt {
            draft_id: DRAFT,
            invoice: 1,
            quantity: 4,
            total: Money::from_minor_units(400),
            received: Some(RECEIVED),
            due: Some(Money::from_minor_units(275)),
            customer_balance: Some(Money::from_minor_units(275)),
        },
    );
    let effects = (
        posting.stock(),
        posting.ledger().minor_units(),
        posting.received_ledger().minor_units(),
        posting.customer_due(CUSTOMER).minor_units(),
        posting.posted_count(),
    );
    assert_eq!(effects, (-1, 400, 125, 275, 1));
    println!(
        "l11_01 local post beyond stock: demand={demand} receipt={receipt:?} \
         (stock, sales ledger, received ledger, customer due, posted requests)={effects:?}"
    );

    // A lost response replays the same receipt without a second effect.
    assert_eq!(posting.confirm(OWNER, REQUEST, &review), Ok(receipt));
    assert_eq!((posting.stock(), posting.posted_count()), (-1, 1));
    println!(
        "l11_01 local replay: request={REQUEST:?} stock={}",
        posting.stock()
    );
}
