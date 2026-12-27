use std::num::NonZeroU32;

use super::{BUSINESS, fixture_with_prior_receipt, output_request};
use crate::confirmation::bill_image::{BillImage, DrawOp, FontStyle, TextAlign};
use crate::confirmation::{ConfirmationFixture, PurchaseBusiness, PurchaseOutputRequest};
use crate::{Money, ProductId};

#[allow(clippy::cast_precision_loss)]
fn measure(text: &str, size: u32, _: FontStyle) -> f32 {
    text.chars().count() as f32 * size as f32 * 0.5
}

fn picture(fixture: &ConfirmationFixture, business: PurchaseBusiness<'_>) -> BillImage {
    let request = PurchaseOutputRequest {
        business,
        ..output_request(fixture)
    };
    fixture.purchase_order_image(request, &measure).unwrap()
}

/// Every text drawn, with where it starts and ends across the picture, and its baseline.
#[allow(clippy::cast_precision_loss)]
fn texts(image: &BillImage) -> Vec<(f32, f32, i32, &str)> {
    (image.ops.iter())
        .filter_map(|op| match op {
            DrawOp::Text {
                x,
                y,
                size,
                style,
                align,
                text,
                ..
            } => {
                let width = measure(text, *size, *style);
                let left = match align {
                    TextAlign::Left => *x as f32,
                    TextAlign::Center => *x as f32 - width / 2.0,
                    TextAlign::Right => *x as f32 - width,
                };
                Some((left, left + width, *y, text.as_str()))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn the_picture_says_what_the_orders_page_says_and_no_cost() {
    let (fixture, _) = fixture_with_prior_receipt();
    let image = picture(&fixture, BUSINESS);
    assert_eq!((image.width, image.scale), (760, 2));
    let drawn: Vec<_> = texts(&image).into_iter().map(|(.., text)| text).collect();
    // The title's letters are drawn one at a time, 1px apart.
    let title: Vec<_> = "PURCHASE ORDER"
        .split("")
        .filter(|c| !c.is_empty())
        .collect();
    assert!(drawn.windows(title.len()).any(|part| part == title));
    assert_eq!(
        drawn[title.len()..],
        [
            "PO-042",
            "Date:",
            " 02-Jan-2025",
            "Synthetic & Co.",
            "Fixture <Lane>",
            "Mob: 00000 00000",
            "To: ",
            "Synthetic Grove",
            "#",
            "Item",
            "Pack",
            "MRP",
            "Qty (cases)",
            "1",
            "Synthetic Orange",
            "24 tins & jars",
            "₹89.5",
            "4",
            "Total",
            "4 cases",
            "Kindly supply the above items at the earliest. Note: Prior PO",
            "For ",
            "Synthetic & Co.",
            "______________________",
            "Authorised Signatory",
        ]
    );

    // What the order costs changes nothing on it.
    let mut changed = fixture.clone();
    changed.purchases.orders[0].items[0].line.rate = Money::from_minor_units(2_222);
    assert_eq!(picture(&changed, BUSINESS), image);
}

/// An item without a pack or an MRP, a quantity past a thousand, and names, an address and a
/// note longer than a line: nothing leaves the paper, and the shop's name stops short of the
/// title beside it.
#[test]
fn long_words_wrap_inside_the_paper() {
    let (mut fixture, _) = fixture_with_prior_receipt();
    let order = &mut fixture.purchases.orders[0];
    order.supplier_name = "Synthetic Supplier And Sons ".repeat(5).trim().into();
    order.note = "leave the crates at the back gate ".repeat(8).trim().into();
    let mut plain = order.items[0].clone();
    plain.line.item = "Synthetic Extra Strong Soda ".repeat(5).trim().into();
    plain.line.product_id = Some(ProductId::new(77));
    plain.line.ordered = NonZeroU32::new(123_456).unwrap();
    order.items.push(plain);
    let business = PurchaseBusiness {
        name: "Synthetic Beverages And Cold Drinks Of Lucknow",
        address: "Shop 7, Synthetic Chowk, Beside The Old Clock Tower, Lucknow 226003",
        mobile: "",
    };
    let image = picture(&fixture, business);
    let drawn = texts(&image);
    for (left, right, _, text) in &drawn {
        assert!(
            *left >= 51.0 && *right <= 709.0,
            "{text:?}: {left} to {right}"
        );
    }
    let words = |part: &str| {
        drawn
            .iter()
            .filter(|(.., text)| part.contains(text))
            .count()
    };
    assert!(words(business.name) >= 2 && words(business.address) >= 2);
    // Above the rule, the shop's name stops before the title's first letter.
    let (title, _, top, _) = drawn[0];
    for (_, right, y, text) in &drawn {
        if *y < top + 60 && text.len() > 1 && business.name.contains(text) {
            assert!(*right < title, "{text:?} reaches {title}");
        }
    }
    // The narrowed columns wrap too, as an HTML table's do.
    let all: Vec<_> = drawn.iter().map(|(.., text)| *text).collect();
    let said = all.join(" ");
    for expected in ["Qty (cases)", "1,23,456 Total 1,23,460 cases"] {
        assert!(said.contains(expected), "{expected}: {said}");
    }
    assert_eq!(all.iter().filter(|text| **text == "—").count(), 2);
    // Each line below the last: nothing is drawn over anything else.
    let short = picture(&fixture_with_prior_receipt().0, business);
    assert!(image.height > short.height + 100);
}

/// DEC-038: a shop detail that is not set leaves no empty line, as on the page.
#[test]
fn a_shop_detail_that_is_not_set_leaves_no_line() {
    let (fixture, _) = fixture_with_prior_receipt();
    let tall = PurchaseBusiness {
        address: "Fixture Lane, first line of the shop's address, second line of it",
        ..BUSINESS
    };
    let bare = PurchaseBusiness {
        address: "",
        mobile: "",
        ..BUSINESS
    };
    let image = picture(&fixture, bare);
    assert!(image.height < picture(&fixture, tall).height);
    assert!(
        texts(&image)
            .iter()
            .all(|(.., text)| !text.is_empty() && !text.starts_with("Mob:"))
    );
}
