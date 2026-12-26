use super::{Header, Intent, Root, Trial};
use alm_core::confirmation::owner_billing::DirectoryProduct;
use alm_core::{Money, ProductId, Role};
use std::num::NonZeroU32;

const ITEM: &str = "Synthetic matrix product";
const BUY: &str = "4.23";
const CUSTOMER: &str = "batch1-customer";
const DATE: &str = "2025-05-01";

fn stocked_product(trial: &mut Trial, sell: &str) -> ProductId {
    let id = trial.posted.next_product_id(Role::Owner).unwrap();
    trial.products.form = Some(trial.posted.begin_product_entry(Role::Owner, id).unwrap());
    trial
        .product_save(&crate::products::Form {
            item: ITEM.into(),
            brand: "Synthetic".into(),
            buy: BUY.into(),
            margin: String::new(),
            sell: sell.into(),
            reorder: String::new(),
            pack: String::new(),
            changed: String::new(),
            pack_size: String::new(),
            uom: String::new(),
            mrp: String::new(),
            ..Default::default()
        })
        .unwrap();
    trial
        .stock_count(&crate::stock::Count {
            product: id.value().to_string(),
            on_hand: "0".into(),
            on_hand_pieces: "0".into(),
            pack: "1".into(),
            counted: "2".into(),
            loose: String::new(),
            fridge: String::new(),
            reason: "count".into(),
            note: String::new(),
        })
        .unwrap();
    id
}

#[test]
fn gross_rate_matrix_saves_and_posts_regular_bills_without_inventing_gst() {
    for (sell, rate_paise, gst_basis_points, total_paise) in [
        ("12.00", 1_200, 1_800, 1_349),
        ("10.00", 1_000, 1_200, 1_149),
        ("7.00", 700, 500, 849),
    ] {
        let root = Root::new();
        let mut trial = Trial::open(&root.0, Some(crate::billing_tests::day())).unwrap();
        let id = stocked_product(&mut trial, sell);
        let cost = trial
            .posted
            .open_product_entry(Role::Owner, id)
            .unwrap()
            .pricing()
            .buy();
        assert_eq!(cost.minor_units(), 423);
        trial.directory.products.push(DirectoryProduct {
            id,
            name: ITEM,
            provisional_rate: Money::from_minor_units(rate_paise),
            gst_basis_points,
            pack_size: "",
            uom: "Packet",
            packet_quantity: 1,
            mrp: None,
        });

        for (role, remaining) in [(Role::Owner, 1), (Role::Manager, 0)] {
            trial.set_owner(role == Role::Owner).unwrap();
            trial.render("bill").unwrap();
            trial.bill_add(id, NonZeroU32::MIN).unwrap();
            let header = |intent| Header::new(CUSTOMER, DATE, Some("1.49"), intent);
            trial.bill_header(header(Intent::Select)).unwrap();
            let before = trial.authority.posted_count();

            trial.bill_header(header(Intent::Save)).unwrap();

            assert_eq!(trial.authority.posted_count(), before);
            let draft = trial.current.as_ref().unwrap().0.id();
            trial.bill_open(draft).unwrap();
            let html = trial.render("bill").unwrap();
            assert_eq!(
                crate::total_invariant_tests::new_bill_amounts(&html),
                (rate_paise, 149, total_paise)
            );
            for label in ["Taxable", "CGST", "SGST"] {
                assert!(
                    !html.contains(label),
                    "{sell} at {gst_basis_points} bp: {html}"
                );
            }
            if role == Role::Manager {
                assert!(!html.contains("₹4.23"), "buy rate leaked: {html}");
            }

            let invoice = match role {
                Role::Owner => {
                    trial
                        .sale_prepare(&crate::billing::Terms {
                            date: DATE.into(),
                            paid: "0".into(),
                            mode: String::new(),
                        })
                        .unwrap();
                    let serial = trial.posting.pending(role).unwrap().serial();
                    trial.sale_confirm(serial).unwrap()
                }
                Role::Manager => trial.bill_post("0").unwrap(),
            };

            let stored = trial.projected().unwrap();
            let sale = trial
                .screen_rows(&stored)
                .sales
                .iter()
                .find(|sale| sale.draft_id == draft)
                .unwrap();
            assert_eq!(
                (sale.invoice, sale.total.minor_units()),
                (invoice, total_paise)
            );
            assert_eq!(trial.authority.product_stock(id), Some(remaining));
            if role == Role::Manager {
                assert!(stored.snapshot.owner.is_none());
                assert!(trial.posted.open_product_entry(role, id).is_err());
            }
        }
    }
}
