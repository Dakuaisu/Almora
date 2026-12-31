use std::num::NonZeroU32;

use alm_core::confirmation::demo_fixture::{CUSTOMER, customer_id, fixture, seed_purchasing};
use alm_core::confirmation::{
    ConfirmationFixture, PhysicalCountInput, ProductTerms, PurchaseDraft, PurchaseLine,
    PurchaseSupplier, ReceiveLine, ReceiveRequest, RequestId,
};
use alm_core::{
    BillDate, CrateComponent, CrateRow, DraftCustomer, DraftId, DraftLine, Money, ProductId,
    ProvisionalDraft, Role, SaleUnit,
};

fn date(month: u8, day: u8) -> BillDate {
    BillDate::new(2025, month, day).unwrap()
}

fn terms(pack: u32) -> ProductTerms {
    ProductTerms {
        pack: NonZeroU32::new(pack).unwrap(),
        piece_price: Money::from_minor_units(100),
        case_price: Money::from_minor_units(100 * i64::from(pack)),
    }
}

fn sale(fixture: &mut ConfirmationFixture, id: u64, date: BillDate, items: &[(u64, u32)]) {
    let id = DraftId::new(id);
    let lines = items
        .iter()
        .map(|&(product, quantity)| {
            DraftLine::new(ProductId::new(product), NonZeroU32::new(quantity).unwrap())
        })
        .collect();
    fixture
        .register_draft(
            ProvisionalDraft::new(id, lines)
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
            id,
            &vec![SaleUnit::Piece; items.len()],
            Money::from_minor_units(0),
        )
        .unwrap();
    fixture
        .confirm(Role::Owner, RequestId::new(id.value()), &review)
        .unwrap();
}

pub(super) fn movement_fixture() -> ConfirmationFixture {
    let mut fixture = fixture().unwrap();
    seed_purchasing(&mut fixture).unwrap();
    fixture
        .set_checkout_product(ProductId::new(1), terms(3))
        .unwrap();
    fixture
        .set_checkout_product(ProductId::new(2), terms(6))
        .unwrap();
    sale(&mut fixture, 41, date(4, 29), &[(1, 1), (2, 1)]);
    sale(&mut fixture, 42, date(4, 30), &[(1, 2)]);

    let mut cancelled = ProvisionalDraft::new(DraftId::new(43), vec![])
        .with_customer(DraftCustomer::Selected {
            id: customer_id(),
            name: CUSTOMER.into(),
        })
        .with_bill_date(Some(date(4, 30)));
    cancelled.add_crate_row(
        CrateRow::new(
            NonZeroU32::MIN,
            vec![CrateComponent::new(
                ProductId::new(1),
                NonZeroU32::MIN,
                SaleUnit::Piece,
            )],
        )
        .with_price("Synthetic crate".into(), Money::from_minor_units(100)),
    );
    fixture.register_draft(cancelled).unwrap();
    let review = fixture
        .review_named(Role::Owner, DraftId::new(43), Money::from_minor_units(1))
        .unwrap();
    fixture
        .confirm(Role::Owner, RequestId::new(43), &review)
        .unwrap();
    fixture.cancel_sale(Role::Owner, DraftId::new(43)).unwrap();

    let order = fixture
        .save_purchase_order(
            Role::Owner,
            &PurchaseDraft {
                supplier: Some(PurchaseSupplier {
                    id: None,
                    name: "Synthetic supplier".into(),
                }),
                date: Some(date(4, 30)),
                note: String::new(),
                items: vec![PurchaseLine {
                    item: "Synthetic Lime".into(),
                    product_id: Some(ProductId::new(1)),
                    ordered: 1.into(),
                    rate: Money::from_minor_units(300),
                }],
            },
        )
        .unwrap();
    fixture
        .receive_purchase_order(ReceiveRequest {
            role: Role::Owner,
            id: order,
            date: Some(date(4, 30)),
            today: date(4, 30),
            lines: &[ReceiveLine {
                quantity: 1.into(),
                rate: Money::from_minor_units(300),
            }],
        })
        .unwrap();
    fixture
        .set_checkout_product(ProductId::new(1), terms(6))
        .unwrap();
    fixture
        .set_checkout_product(ProductId::new(2), terms(12))
        .unwrap();
    fixture
        .submit_physical_count(
            Role::Owner,
            PhysicalCountInput {
                product: ProductId::new(1),
                counted: "24",
                loose: Some("0"),
                on_hand_pieces: None,
                pack: None,
                fridge: None,
                date: date(5, 1),
                reason: None,
                note: None,
            },
        )
        .unwrap();
    fixture
}
