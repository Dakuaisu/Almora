use std::num::NonZeroU32;

use super::{BillImageParty, DrawOp, FontStyle};
use crate::confirmation::demo_fixture::{customer_id, directory, fixture};
use crate::confirmation::owner_billing::{OwnerPosting, SaleTerms};
use crate::confirmation::{BalanceMode, EstimateDisplay, EstimateLineDisplay, EstimateRequest};
use crate::{BillDate, DraftCustomer, DraftId, DraftLine, ProductId, ProvisionalDraft, Role};

/// A fixed-advance stand-in for font metrics: half the font size per character.
#[allow(clippy::cast_precision_loss)]
fn measure(text: &str, size: u32, _: FontStyle) -> f32 {
    text.chars().count() as f32 * size as f32 * 0.5
}

const PARTY: BillImageParty<'static> = BillImageParty {
    business: "ALM Enterprises (synthetic)",
    tagline: "Synthetic cold drinks",
    address: "Synthetic Market Road, Near The Old Clock Tower, Lucknow, Uttar Pradesh",
    mobile: "90000 00000",
    profile: None,
    customer_mobile: "",
    customer_address: "",
    lines: &[],
};

const LABELS: [EstimateLineDisplay<'static>; 1] = [EstimateLineDisplay {
    product: ProductId::new(1),
    label: "Synthetic Lime",
}];

fn request(role: Role, mode: BalanceMode) -> EstimateRequest<'static> {
    EstimateRequest {
        role,
        draft_id: DraftId::new(1),
        balance_mode: mode,
        display: EstimateDisplay {
            today: BillDate::new(2025, 5, 2).unwrap(),
            lines: &LABELS,
        },
    }
}

fn posted() -> crate::confirmation::ConfirmationFixture {
    let mut f = fixture().unwrap();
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
            &directory(),
            Role::Owner,
            Some(&draft),
            SaleTerms {
                date: "2025-04-30",
                paid: "20",
                mode: crate::confirmation::PaymentMode::Cash,
            },
        )
        .unwrap();
    posting.confirm(&mut f, Role::Owner, 1).unwrap();
    f
}

#[test]
fn golden_display_list_for_the_fixture_bill() {
    let f = posted();
    let image = f
        .bill_image(
            request(Role::Owner, BalanceMode::AsOnBillDate),
            &PARTY,
            &measure,
        )
        .unwrap();
    assert_eq!((image.width, image.height, image.scale), (760, 427, 2));
    assert_eq!(image.pixels(), (1520, 854));
    let golden = include_str!("bill_image_golden.txt");
    assert_eq!(format!("{:#?}\n", image.ops), golden);
}

#[test]
fn latest_mode_and_manager_denial() {
    let f = posted();
    let image = f
        .bill_image(request(Role::Owner, BalanceMode::Latest), &PARTY, &measure)
        .unwrap();
    let texts: Vec<_> = image
        .ops
        .iter()
        .filter_map(|op| match op {
            DrawOp::Text { text, color, .. } => Some((text.as_str(), *color)),
            _ => None,
        })
        .collect();
    assert!(texts.contains(&("Paid on this bill", 0x000000)));
    assert!(texts.contains(&("Total Due (as on 02-May-2025)", 0xb91c1c)));
    // DEC-034: a Manager shares the same bill image.
    assert_eq!(
        f.bill_image(
            request(Role::Manager, BalanceMode::Latest),
            &PARTY,
            &measure
        ),
        Ok(image.clone())
    );
}

#[test]
fn pack_mrp_savings_and_customer_contact_follow_bill_image_canvas() {
    let f = posted();
    let details = directory().bill_image_details("Synthetic Customer", None, [ProductId::new(1)]);
    assert_eq!(details.customer_mobile, "90000 00001");
    assert_eq!(details.customer_address, "12 Synthetic Lane, Kanpur");
    assert_eq!(details.lines[0].pack, "600 ml Crate");
    let party = BillImageParty {
        customer_mobile: &details.customer_mobile,
        customer_address: &details.customer_address,
        lines: &details.lines,
        ..PARTY
    };
    let image = f
        .bill_image(
            request(Role::Owner, BalanceMode::AsOnBillDate),
            &party,
            &measure,
        )
        .unwrap();
    // One address line (16) and the savings box (44) on top of the 427 px fixture bill.
    assert_eq!(image.height, 427 + 16 + 44);
    let texts: Vec<_> = image
        .ops
        .iter()
        .filter_map(|op| match op {
            DrawOp::Text { text, style, .. } => Some((text.as_str(), *style)),
            _ => None,
        })
        .collect();
    // 2 crates × 24 × ₹6 = ₹288 MRP against ₹241 billed.
    assert!(texts.contains(&("You saved ₹47 on MRP!", FontStyle::Bold)));
    assert!(texts.contains(&("600 ml Crate", FontStyle::Regular)));
    assert!(texts.contains(&("   90000 00001", FontStyle::Regular)));
    assert!(texts.contains(&("12 Synthetic Lane, Kanpur", FontStyle::Regular)));
    assert!(image.ops.iter().any(|op| matches!(
        op,
        DrawOp::StrokeRect {
            color: 0x15803d,
            dash: Some((5, 3)),
            ..
        }
    )));
    let no_mrp = [super::BillImageLine {
        mrp: None,
        ..details.lines[0].clone()
    }];
    let quiet = f
        .bill_image(
            request(Role::Owner, BalanceMode::AsOnBillDate),
            &BillImageParty {
                lines: &no_mrp,
                ..party
            },
            &measure,
        )
        .unwrap();
    assert_eq!(quiet.height, 427 + 16);
}

#[test]
fn a_shop_mobile_that_is_not_set_prints_no_mob_label() {
    let f = posted();
    let texts = |image: &super::BillImage| -> Vec<String> {
        image
            .ops
            .iter()
            .filter_map(|op| match op {
                DrawOp::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    };
    let blank = BillImageParty {
        mobile: "",
        ..PARTY
    };
    let req = request(Role::Owner, BalanceMode::AsOnBillDate);
    let canvas = f.bill_image(req, &blank, &measure).unwrap();
    let invoice = f.invoice_image(req, &blank, None, true, &measure).unwrap();
    for image in [&canvas, &invoice] {
        assert!(
            texts(image).iter().all(|text| !text.starts_with("Mob")),
            "{:?}",
            texts(image)
        );
    }
    // With the mobile set, both images print it.
    let canvas = f.bill_image(req, &PARTY, &measure).unwrap();
    assert!(texts(&canvas).contains(&"Mob: 90000 00000".to_owned()));
    let invoice = f.invoice_image(req, &PARTY, None, true, &measure).unwrap();
    assert!(
        texts(&invoice)
            .iter()
            .any(|text| text == "Mob: 90000 00000")
    );
    // The full invoice closes the gap the label left; the canvas keeps its fixed layout.
    let blank_invoice = f.invoice_image(req, &blank, None, true, &measure).unwrap();
    assert!(blank_invoice.height < invoice.height);
}

/// The contact comes from the bill's listed customer by id (the HTML's `cid`), so a namesake's
/// mobile never reaches the bill or its WhatsApp chat.
#[test]
fn the_customer_contact_is_the_listed_customer_by_id() {
    let mut dir = directory();
    let mut twin = dir.customers[0].clone();
    twin.id = "batch1-twin".into();
    twin.mobile = "90000 09999".into();
    dir.customers.insert(0, twin);
    let by_name = dir.bill_image_details("Synthetic Customer", None, [ProductId::new(1)]);
    assert_eq!(
        by_name.customer_mobile, "90000 09999",
        "the first of that name"
    );
    let by_id = dir.bill_image_details(
        "Synthetic Customer",
        Some("batch1-customer"),
        [ProductId::new(1)],
    );
    assert_eq!(by_id.customer_mobile, "90000 00001");
}

/// `mrpSavings` (L4339) opens a crate into its items: pieces × MRP of every item, and only when
/// every item has an MRP.
#[test]
fn a_crate_is_worth_its_items_at_mrp_only_when_every_item_has_one() {
    let mrp = |paise| Some(crate::Money::from_minor_units(paise));
    let one = || crate::Quantity::ONE;
    assert_eq!(
        super::crate_worth([(one(), false, mrp(1_250), 6), (3.into(), true, mrp(500), 6)]),
        mrp(6 * 1_250 + 3 * 500)
    );
    assert_eq!(
        super::crate_worth([
            (crate::Quantity::parse("0.5").unwrap(), false, mrp(1_250), 6),
            (one(), true, mrp(500), 6)
        ]),
        mrp(3 * 1_250 + 500)
    );
    assert_eq!(
        super::crate_worth([(one(), false, mrp(1_250), 6), (one(), false, None, 6)]),
        None
    );
    assert_eq!(
        super::crate_worth([(one(), false, mrp(1_250), 6), (one(), false, mrp(0), 6)]),
        None
    );
    assert_eq!(super::crate_worth(std::iter::empty()), None);
}
