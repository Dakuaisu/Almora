use std::num::NonZeroU32;

use alm_core::confirmation::owner_billing::{BillingDirectory, DirectoryProduct};
use alm_core::confirmation::{ConfirmationFixture, ProductPriceInput};
use alm_core::projection::ProjectedProduct;
use alm_core::provisional_preview::ProvisionalPreviewError;
use alm_core::{DraftId, DraftLine, Money, ProductId, ProvisionalDraft, Role};

#[test]
fn gross_rate_matrix_prices_owner_and_manager_without_an_exact_gst_split() {
    let product = ProductId::new(2);
    let loading = Money::from_minor_units(149);
    for (rate_paise, gst_basis_points, total_paise) in [
        (1_200, 1_800, 1_349),
        (1_000, 1_200, 1_149),
        (700, 500, 849),
    ] {
        let case = (rate_paise, gst_basis_points);
        let rate = Money::from_minor_units(rate_paise);
        let mut fixture =
            ConfirmationFixture::new(ProductId::new(1), 0, Money::from_minor_units(0)).unwrap();
        let mut form = fixture.begin_product_entry(Role::Owner, product).unwrap();
        form.item = "Synthetic product".into();
        form.apply_price(ProductPriceInput::Sell(rate)).unwrap();
        fixture.save_product_entry(Role::Owner, &form).unwrap();
        let directory = BillingDirectory {
            customers: vec![],
            products: vec![DirectoryProduct {
                id: product,
                name: "Synthetic product",
                provisional_rate: rate,
                gst_basis_points,
                pack_size: "",
                uom: "Packet",
                packet_quantity: 1,
                mrp: None,
            }],
        };
        let catalog = [ProjectedProduct {
            id: product.value(),
            name: form.item,
            rate,
            label: alm_core::confirmation::ProductLabel::default(),
            pack: 1,
        }];
        let draft = ProvisionalDraft::new(
            DraftId::new(1),
            vec![DraftLine::new(product, NonZeroU32::MIN)],
        )
        .with_loading_rate(loading);

        for source in [None, Some(catalog.as_slice())] {
            let exact = match source {
                None => directory.preview(&fixture, &draft),
                Some(rows) => directory.catalog_preview(rows, &draft),
            };
            assert_eq!(
                exact,
                Err(ProvisionalPreviewError::UnsupportedRounding),
                "{case:?}"
            );

            let gross = directory
                .new_bill_pricing(&fixture, source, &draft)
                .unwrap();
            let [line] = gross.items.as_slice() else {
                panic!("expected one gross line for {case:?}");
            };
            assert_eq!(
                (line.product_id, line.inclusive_unit_price, line.amount),
                (product, rate, rate),
                "{case:?}"
            );
            assert_eq!(
                (gross.items_total, gross.loading, gross.total),
                (rate, loading, Money::from_minor_units(total_paise)),
                "{case:?}"
            );
            assert_eq!(gross.gst, None, "{case:?}");
        }
    }
}
