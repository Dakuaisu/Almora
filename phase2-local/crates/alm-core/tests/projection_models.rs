//! Screen models built from a stored projection agree with the authority's own reads.
#![cfg(feature = "demo-fixture")]
use std::num::NonZeroU32;

use alm_core::confirmation::demo_fixture::{customer_id, directory, fixture};
use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::confirmation::owner_billing::{
    CustomerFilter, OwnerPosting, ReceiptTerms, SaleTerms, save_receipt,
};
use alm_core::confirmation::{ReceiptMode, SalesPeriod};
use alm_core::{BillDate, DraftCustomer, DraftId, DraftLine, ProductId, ProvisionalDraft, Role};

#[test]
fn projected_sales_customers_and_stock_match_the_authority_reads() {
    let mut f = fixture().unwrap();
    let dir = directory();
    let draft = ProvisionalDraft::new(
        DraftId::new(1),
        vec![DraftLine::new(
            ProductId::new(1),
            NonZeroU32::new(2).unwrap(),
        )],
    )
    .with_customer(DraftCustomer::Selected {
        id: customer_id(),
        name: "Synthetic Customer".into(),
    });
    let mut posting = OwnerPosting::default();
    posting
        .prepare(
            &mut f,
            &dir,
            Role::Owner,
            Some(&draft),
            SaleTerms {
                date: "2025-04-30",
                paid: "20",
                mode: alm_core::confirmation::PaymentMode::Cash,
            },
        )
        .unwrap();
    posting.confirm(&mut f, Role::Owner, 1).unwrap();
    save_receipt(
        &mut f,
        &dir,
        Role::Owner,
        "batch1-customer",
        ReceiptTerms {
            date: "2025-05-01",
            amount: "10",
            mode: ReceiptMode::Online,
            note: "",
        },
    )
    .unwrap();
    let day = BillDate::new(2025, 5, 2).unwrap();
    let snapshot = f
        .projection(Role::Owner, &dir, &ManualCashBook::default())
        .unwrap();
    for period in [SalesPeriod::All, SalesPeriod::Today, SalesPeriod::ThisMonth] {
        let core = f.sales_history(Role::Owner, day, period, "").unwrap();
        let view = snapshot.sales_view(Role::Owner, day, period, "").unwrap();
        assert_eq!(view.rows.len(), core.rows.len());
        assert_eq!(view.sales, core.sales);
        assert_eq!(view.total_collected, core.total_collected);
        assert_eq!(view.packets, core.active_packets);
        assert_eq!(view.profit, core.profit.ok().map(|p| p.profit));
    }
    assert!(
        snapshot
            .sales_view(Role::Owner, day, SalesPeriod::All, "lime")
            .unwrap()
            .rows
            .len()
            == 1
    );
    assert!(
        snapshot
            .sales_view(Role::Owner, day, SalesPeriod::All, "nobody")
            .unwrap()
            .rows
            .is_empty()
    );
    for filter in [
        CustomerFilter::All,
        CustomerFilter::Due,
        CustomerFilter::Name("market".into()),
    ] {
        let core = dir.customer_book(&f, Role::Owner, &filter).unwrap();
        let view = snapshot.customer_view(Role::Owner, &filter).unwrap();
        assert_eq!(view.rows.len(), core.rows.len());
        assert_eq!(
            (view.receivable, view.advances, view.debtors),
            (core.receivable, core.advances, core.debtors)
        );
    }
    let core = f.stock_list(Role::Owner, "", true).unwrap();
    let view = snapshot.stock_view(Role::Owner, "", true).unwrap();
    assert_eq!(
        (view.skus, view.low, view.out, view.value),
        (core.skus, core.low, core.out, core.value)
    );
    assert_eq!(view.rows.len(), core.rows.len());
    let manager = f
        .projection(Role::Manager, &dir, &ManualCashBook::default())
        .unwrap();
    assert!(manager.owner.is_none() && manager.sales.is_empty() && manager.receipts.is_empty());
    // DEC-034: a Manager's stock view (from its own lists) has quantities and no value.
    let quantities = snapshot.stock_view(Role::Manager, "", false).unwrap();
    assert_eq!(quantities.value, None);
    assert_eq!(quantities.skus, view.skus);
    // DEC-034: a Manager's Sales view holds the same bills and totals and never the profit.
    let owner_sales = snapshot
        .sales_view(Role::Owner, day, SalesPeriod::All, "")
        .unwrap();
    let manager_sales = snapshot
        .sales_view(Role::Manager, day, SalesPeriod::All, "")
        .unwrap();
    assert!(owner_sales.profit.is_some());
    assert_eq!(manager_sales.profit, None);
    assert_eq!(
        (
            manager_sales.rows,
            manager_sales.sales,
            manager_sales.total_collected
        ),
        (
            owner_sales.rows,
            owner_sales.sales,
            owner_sales.total_collected
        )
    );
    // DEC-034: a Manager's Customers view holds the same balances.
    assert_eq!(
        snapshot.customer_view(Role::Manager, &CustomerFilter::All),
        snapshot.customer_view(Role::Owner, &CustomerFilter::All)
    );
}

/// Balances shown and filtered are whole rupees per customer (HTML `custBalanceMap` L1125):
/// Total Receivable, Advances, Only Due and each row's side, for the Owner and a Manager. The
/// stored balance stays exact.
#[test]
fn customer_totals_only_due_and_sides_use_whole_rupees_for_both_roles() {
    use alm_core::confirmation::OpeningBalance;
    use alm_core::confirmation::owner_billing::BalanceSide;
    use alm_core::{DraftCustomerId, Money};
    let mut f = fixture().unwrap();
    let dir = directory();
    // ₹240.50 due rounds to ₹241; a ₹0.49 advance rounds to nothing.
    f.save_customer_opening(
        Role::Owner,
        &DraftCustomerId::new("batch1-market".into()),
        OpeningBalance {
            amount: Some(Money::from_minor_units(24_050)),
            date: None,
        },
    )
    .unwrap();
    save_receipt(
        &mut f,
        &dir,
        Role::Owner,
        "batch1-customer",
        ReceiptTerms {
            date: "2025-05-01",
            amount: "0.49",
            mode: ReceiptMode::Cash,
            note: "",
        },
    )
    .unwrap();
    let rupees = |r: i64| Money::from_minor_units(r * 100);
    let core = dir
        .customer_book(&f, Role::Owner, &CustomerFilter::All)
        .unwrap();
    assert_eq!((core.receivable, core.advances), (rupees(241), rupees(0)));
    let sides: Vec<_> = core.rows.iter().map(|r| (r.balance, r.side)).collect();
    assert_eq!(
        sides,
        [
            (Money::from_minor_units(-49), BalanceSide::Settled),
            (
                Money::from_minor_units(24_050),
                BalanceSide::Due(rupees(241))
            ),
        ]
    );
    for role in [Role::Owner, Role::Manager] {
        let snapshot = f
            .projection(role, &dir, &ManualCashBook::default())
            .unwrap();
        let view = snapshot.customer_view(role, &CustomerFilter::All).unwrap();
        assert_eq!((view.receivable, view.advances), (rupees(241), rupees(0)));
        let sides: Vec<_> = view.rows.iter().map(|(c, s)| (c.balance, *s)).collect();
        assert_eq!(sides, sides_of(&core));
        let due = snapshot.customer_view(role, &CustomerFilter::Due).unwrap();
        assert_eq!(due.rows.len(), 1, "{role:?}");
    }

    // ₹0.30 due is not due at all.
    f.save_customer_opening(
        Role::Owner,
        &DraftCustomerId::new("batch1-market".into()),
        OpeningBalance {
            amount: Some(Money::from_minor_units(30)),
            date: None,
        },
    )
    .unwrap();
    let due = dir
        .customer_book(&f, Role::Owner, &CustomerFilter::Due)
        .unwrap();
    assert!(due.rows.is_empty());
    assert_eq!(due.receivable, rupees(0));
    for role in [Role::Owner, Role::Manager] {
        let snapshot = f
            .projection(role, &dir, &ManualCashBook::default())
            .unwrap();
        let due = snapshot.customer_view(role, &CustomerFilter::Due).unwrap();
        assert!(due.rows.is_empty(), "{role:?}");
        assert_eq!(due.receivable, rupees(0));
    }
}

/// Customers, their suggestions and the suppliers by name as the browser sorts them, and the
/// items under each brand of the rate list. What the server is sent keeps its own order.
#[test]
fn lists_by_name_have_the_browsers_order_and_look_for_what_was_typed() {
    use alm_core::Money;
    use alm_core::confirmation::owner_billing::{BillingDirectory, CustomerContact};
    use alm_core::confirmation::rate_list::RateListSelection;
    use alm_core::confirmation::{
        ProductPriceInput, PurchaseDraft, PurchaseLine, PurchaseSupplier,
    };
    let (mut f, mut dir) = (fixture().unwrap(), directory());
    let day = BillDate::new(2025, 4, 30).unwrap();
    for (index, name) in ["Zed Store", "zed", "राम", "apple mart", "Zed 2"]
        .into_iter()
        .enumerate()
    {
        let contact = CustomerContact {
            name: name.into(),
            mobile: format!("98 {index}"),
            ..CustomerContact::default()
        };
        dir.save_customer(&mut f, Role::Owner, &contact).unwrap();
        let line = PurchaseLine {
            item: "Synthetic Lime".into(),
            product_id: Some(ProductId::new(1)),
            ordered: NonZeroU32::MIN,
            rate: Money::from_minor_units(100),
        };
        let order = PurchaseDraft {
            supplier: Some(PurchaseSupplier {
                id: None,
                name: name.into(),
            }),
            date: Some(day),
            note: String::new(),
            items: vec![line],
        };
        f.save_purchase_order(Role::Owner, &order).unwrap();
        let id = f.next_product_id(Role::Owner).unwrap();
        let mut entry = f.begin_product_entry(Role::Owner, id).unwrap();
        entry.item = name.into();
        entry
            .apply_price(ProductPriceInput::Sell(Money::from_minor_units(100)))
            .unwrap();
        f.save_product_entry(Role::Owner, &entry).unwrap();
    }
    let in_order = ["apple mart", "zed", "Zed 2", "Zed Store", "राम"];
    let added = |names: Vec<&str>| -> Vec<String> {
        names
            .into_iter()
            .filter(|name| in_order.contains(name))
            .map(str::to_owned)
            .collect()
    };
    for role in [Role::Owner, Role::Manager] {
        let snapshot = f
            .projection(role, &dir, &ManualCashBook::default())
            .unwrap();
        let shown = |filter| -> Vec<String> {
            let view = snapshot.customer_view(role, &filter).unwrap();
            added(view.rows.iter().map(|(c, _)| c.name.as_str()).collect())
        };
        let name = |text: &str| CustomerFilter::Name(text.into());
        assert_eq!(shown(CustomerFilter::All), in_order, "{role:?}");
        // As typed, spaces and all, by name or by mobile.
        assert_eq!(shown(name("ZED ")), ["Zed 2", "Zed Store"], "{role:?}");
        assert_eq!(shown(name(" 4")), ["Zed 2"], "{role:?}");
        assert!(shown(name("mart ")).is_empty(), "{role:?}");
        let names = BillingDirectory::search_customer_names(&snapshot.customer_names, "");
        if role == Role::Manager {
            let names = names.iter().map(|row| row.name.as_str()).collect();
            assert_eq!(added(names), in_order);
        }
    }
    let found = dir.search_customers(&f, "");
    assert_eq!(
        added(found.iter().map(|c| c.name.as_str()).collect()),
        in_order
    );
    let suppliers = f.supplier_book(Role::Owner).unwrap();
    let names = suppliers.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(added(names), in_order);
    let rates = f
        .rate_list_rows(Role::Owner, &mut RateListSelection::default())
        .unwrap();
    let items = rates.iter().map(|row| row.item.as_str()).collect();
    assert_eq!(added(items), in_order);
}

fn sides_of(
    book: &alm_core::confirmation::owner_billing::CustomerBook,
) -> Vec<(
    alm_core::Money,
    alm_core::confirmation::owner_billing::BalanceSide,
)> {
    book.rows.iter().map(|r| (r.balance, r.side)).collect()
}
