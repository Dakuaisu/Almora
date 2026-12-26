use super::BALANCE_WORK;
use crate::confirmation::demo_fixture::{directory, fixture};
use crate::confirmation::{
    BalanceMode, ConfirmationFixture, CreationKey, CustomerReceiptMetadata, PreviewPayment,
    ReceiptMode, RequestId,
};
use crate::{BillDate, DraftId, DraftLine, Money, ProductId, ProvisionalDraft, Role};
use std::num::NonZeroU32;

fn history(size: usize) -> ConfirmationFixture {
    let mut fixture = fixture().unwrap();
    let directory = directory();
    let first = DraftId::new(1);
    let date = BillDate::new(2025, 1, 1).unwrap();
    let draft = ProvisionalDraft::new(
        first,
        vec![DraftLine::new(ProductId::new(1), NonZeroU32::MIN)],
    )
    .with_customer(
        directory
            .select_customer(&fixture, "batch1-customer")
            .unwrap(),
    )
    .with_bill_date(Some(date));
    fixture.register_draft(draft).unwrap();
    let review = fixture
        .review_named(Role::Owner, first, Money::from_minor_units(50))
        .unwrap();
    fixture
        .confirm(Role::Owner, RequestId::new(1), &review)
        .unwrap();
    let template = fixture.current_sales.get(&first).unwrap().clone();
    fixture.current_sales.clear();
    fixture.first_posts.clear();
    fixture.lifecycle.clear();

    for index in 0..size {
        let number = u64::try_from(index + 1).unwrap();
        let id = DraftId::new(number);
        let customer = if index % 2 == 0 {
            "batch1-customer"
        } else {
            "batch1-market"
        };
        let day = BillDate::new(2025, 1, u8::try_from(index % 28 + 1).unwrap()).unwrap();
        let (mut review, mut receipt, revision) = template.clone();
        review.draft = ProvisionalDraft::new(id, review.draft.lines().to_vec())
            .with_customer(directory.select_customer(&fixture, customer).unwrap())
            .with_bill_date(Some(day));
        receipt.draft_id = id;
        receipt.invoice = number;
        fixture
            .current_sales
            .insert(id, (review, receipt, revision));
        fixture.lifecycle.insert(id, (index % 11 == 0, 0));
        if index % 7 != 0 {
            let key = (index % 5 != 0).then_some(CreationKey::new(number * 2));
            fixture.first_posts.push((id, key));
        }
        if index % 4 == 0 {
            fixture.preview_payments.push(PreviewPayment {
                customer_id: customer.to_owned(),
                amount: Money::from_minor_units(175),
                date: day,
                after_invoice: number,
                mode: Some(ReceiptMode::Cash),
                metadata: (index % 8 == 0).then(|| CustomerReceiptMetadata {
                    selected_name: customer.into(),
                    creation_key: CreationKey::new(number * 2 + 1),
                    note: String::new(),
                }),
            });
        }
    }
    fixture
}

#[test]
fn archive_historical_balances_match_preview_with_bounded_work_when_history_grows() {
    // Given repeated customers, cancellations, receipts, and both forms of missing key.
    const N: usize = 32;
    for size in [N, 2 * N, 4 * N] {
        let fixture = history(size);
        BALANCE_WORK.with(|work| work.set(0));

        // When the full archive is created, measure only historical-balance operations.
        let records = fixture.archive_records(Role::Owner, &directory()).unwrap();
        let archive_work = BALANCE_WORK.with(|work| work.replace(0));

        // Then every archived bill agrees with an independent per-bill preview.
        assert_eq!(records.sales.len(), size);
        for sale in &records.sales {
            let id = DraftId::new(sale.number);
            let preview = fixture
                .bill_preview(Role::Owner, id, BalanceMode::AsOnBillDate)
                .unwrap();
            let archived = sale.as_on_bill_date.as_ref().unwrap();
            assert_eq!(
                archived.previous_minor,
                preview
                    .previous_balance
                    .map_or(0, |p| p.amount.minor_units())
            );
            assert_eq!(
                archived.previous_date,
                preview.previous_balance.and_then(|p| p.date)
            );
        }
        let legacy_work = BALANCE_WORK.with(|work| work.get());
        // Sorting and binary searches fit N log N; the old preview scanned the full ledger
        // for every sale, so its N² visits alone exceed this budget at 4N.
        let bound = 10 * size * (size.ilog2() as usize + 1);
        assert!(
            archive_work > 0 && archive_work <= bound,
            "size={size}, archive work={archive_work}"
        );
        assert!(
            legacy_work >= size * size,
            "legacy scans were not counted: {legacy_work}"
        );
        if size == 4 * N {
            assert!(
                legacy_work > bound,
                "the bound must reject the old per-bill scan"
            );
        }
    }
}
