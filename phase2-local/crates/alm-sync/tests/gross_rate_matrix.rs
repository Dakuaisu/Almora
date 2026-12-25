use std::num::NonZeroU32;

use alm_core::confirmation::ConfirmationFixture;
use alm_core::confirmation::demo_fixture::{customer_id, directory};
use alm_core::confirmation::owner_billing::DirectoryProduct;
use alm_core::{BillDate, DraftId, DraftLine, Money, ProductId, ProvisionalDraft, Role};
use alm_sync::{LocalAuthority, RequestId, SaleIntent, SalesAuthority};

#[test]
fn gross_rate_matrix_posts_exact_local_sales_and_keeps_manager_cost_free() {
    const ITEM: &str = "Synthetic matrix product";
    let product = ProductId::new(1);
    let date = BillDate::new(2025, 4, 30).unwrap();
    let cost = Money::from_minor_units(423);
    for (rate_paise, gst_basis_points, total_paise) in [
        (1_200, 1_800, 1_349),
        (1_000, 1_200, 1_149),
        (700, 500, 849),
    ] {
        let rate = Money::from_minor_units(rate_paise);
        let mut fixture =
            ConfirmationFixture::with_ordered_lots(product, &[(2, cost)], rate).unwrap();
        let mut form = fixture.open_product_entry(Role::Owner, product).unwrap();
        form.item = ITEM.into();
        fixture.save_product_entry(Role::Owner, &form).unwrap();
        let customer = customer_id();
        fixture.register_customer(Role::Owner, &customer).unwrap();
        let mut directory = directory();
        directory.products = vec![DirectoryProduct {
            id: product,
            name: ITEM,
            provisional_rate: rate,
            gst_basis_points,
            pack_size: "",
            uom: "Packet",
            packet_quantity: 1,
            mrp: None,
        }];
        let customer = directory
            .select_customer(&fixture, customer.value())
            .unwrap();
        let id = DraftId::new(1);
        let draft = ProvisionalDraft::new(id, vec![DraftLine::new(product, NonZeroU32::MIN)])
            .with_customer(customer)
            .with_bill_date(Some(date))
            .with_loading_rate(Money::from_minor_units(149));
        let gross = directory.new_bill_pricing(&fixture, None, &draft).unwrap();
        assert_eq!((gross.total.minor_units(), gross.gst), (total_paise, None));
        let mut authority =
            LocalAuthority::new(fixture, directory).with_clock(|| 1_700_000_000_000);
        authority.set_role_caller(Role::Owner, "matrix", "owner");
        authority.set_role_caller(Role::Manager, "matrix", "manager");
        let intent = SaleIntent {
            draft,
            date,
            paid: Money::from_minor_units(0),
            prices: vec![rate],
            mode: alm_core::confirmation::PaymentMode::Cash,
        };

        let receipt = authority
            .post_sale(
                Role::Manager,
                &RequestId::new("matrix-post").unwrap(),
                &intent,
            )
            .unwrap();

        assert_eq!(
            (receipt.draft, receipt.quantity, receipt.total.minor_units()),
            (id, 1, total_paise)
        );
        let owner = authority.pull(Role::Owner, None).unwrap().snapshot.unwrap();
        assert_eq!(
            (owner.sales[0].draft_id, owner.sales[0].total),
            (id, receipt.total)
        );
        assert_eq!(owner.stock[0].on_hand, 1);
        assert_eq!(owner.owner.unwrap().stock_value, Some(cost));

        let manager = authority.pull(Role::Manager, None).unwrap();
        let wire = alm_sync::wire::encode_batch(&manager).to_string();
        for key in ["cost", "buy", "margin", "lots", "allocations", "profit"] {
            assert!(!wire.contains(key), "{key} leaked in Manager projection");
        }
        let manager = manager.snapshot.unwrap();
        assert!(manager.owner.is_none());
        assert!(manager.sales.is_empty() && manager.stock.is_empty());
        assert_eq!(manager.catalog[0].rate, rate);
        assert_eq!(manager.manager.unwrap().book.sales.len(), 1);
    }
}
