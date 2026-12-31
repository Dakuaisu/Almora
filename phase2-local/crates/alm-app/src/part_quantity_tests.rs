//! Half crates and part packets on the screens (ALM_Business_Manager.html L3724-3739, L4010,
//! L10255-10310; DEC-044): taken as typed when they come to whole pieces, kept, posted, printed
//! and edited as typed, and refused beside their own box when they would split a piece.
use std::collections::HashMap;
use std::num::NonZeroU32;

use alm_core::confirmation::bill_image::DrawOp;
use alm_core::confirmation::{part_piece, splits_piece};
use alm_core::{Money, ProductId, Quantity, Role};

use crate::Trial;
use crate::bill_entry::crate_row::CrateRowTerms;
use crate::bill_entry::{Header, HeaderIntent, LineTerms};
use crate::billing_tests::day;
use crate::dec039_tests::{pieces, row, six_pack};
use crate::screen_tests::Root;

const DATE: &str = "2025-04-30";
const ITEM: &str = "Synthetic Six Pack";

fn map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

fn split() -> String {
    splits_piece(ITEM, NonZeroU32::new(6).unwrap())
}

fn quantity(text: &str) -> Quantity {
    text.parse().unwrap()
}

/// A crate of a case and six pieces of the same item.
fn repeated_crate(trial: &mut Trial, id: ProductId) -> u64 {
    let six = [(id.value(), "1", "Case"), (id.value(), "6", "Piece")];
    crate::total_invariant_tests::save_template(trial, "Twice Crate", "100", &six)
}

fn posted(trial: &mut Trial) -> alm_core::DraftId {
    trial
        .bill_header(Header::new(
            "batch1-customer",
            DATE,
            Some("1.49"),
            HeaderIntent::Save,
        ))
        .unwrap();
    let id = trial.current.as_ref().unwrap().0.id();
    trial
        .sale_prepare(&crate::billing::Terms {
            date: DATE.into(),
            paid: "0".into(),
            mode: String::new(),
        })
        .unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    trial.sale_confirm(serial).unwrap();
    trial.refresh().unwrap();
    id
}

fn image_texts(trial: &mut Trial, id: alm_core::DraftId) -> Vec<String> {
    let (_, image) = trial.bill_image(id).unwrap();
    let text = |op: &DrawOp| match op {
        DrawOp::Text { text, .. } => Some(text.clone()),
        _ => None,
    };
    image.ops.iter().filter_map(text).collect()
}

#[test]
fn a_half_packet_and_a_half_crate_are_kept_posted_printed_edited_and_restored_as_typed() {
    let root = Root::new("part-bill");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = six_pack(&mut trial);
    let template = repeated_crate(&mut trial, id);
    trial.current = None;
    trial.render("bill").unwrap();
    trial.bill_add(id, NonZeroU32::MIN).unwrap();
    trial
        .bill_line(&row("1", "0.5", "Packet", "", "qty"))
        .unwrap();
    trial.bill_crate_add(template, quantity("0.5")).unwrap();
    trial
        .bill_header(Header::new(
            "batch1-customer",
            DATE,
            Some("1.49"),
            HeaderIntent::Save,
        ))
        .unwrap();
    let draft = trial.current.as_ref().unwrap().0.id();
    drop(trial);

    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.bill_open(draft).unwrap();
    let html = trial.render("bill").unwrap();
    for part in [
        r#"id="bill-qty-1" name="qty" inputmode="decimal" value="0.5""#,
        r#"id="bill-crates-0" name="quantity" inputmode="decimal" value="0.5""#,
        "<b>₹30.00</b>",
        "<b>₹50.00</b>",
    ] {
        assert!(html.contains(part), "{part}\n{html}");
    }
    let sale = posted(&mut trial);
    // 0.5 of a packet, and half of a case and six pieces: 3 + 3 + 3 pieces.
    assert_eq!(pieces(&mut trial, id), 21);
    let book = trial.projected().unwrap().snapshot.owner.unwrap().book;
    let shown = book.sales.iter().find(|row| row.draft == sale).unwrap();
    // ₹30 + ₹50 + 1.5 packets × ₹1.49 = ₹2.235, half up.
    assert_eq!(shown.total, Money::from_minor_units(8_224));

    let texts = image_texts(&mut trial, sale);
    assert!(texts.iter().any(|text| text == "0.5"), "{texts:?}");
    let estimate = trial.estimate_html(sale).unwrap();
    assert!(estimate.contains(">0.5</td>"), "{estimate}");
    for tab in ["dashboard", "reports", "sales", "stock", "customers"] {
        trial.render(tab).unwrap_or_else(|e| panic!("{tab}: {e}"));
    }

    trial.sale_edit_open(sale).unwrap();
    let edit = trial.render("sales").unwrap();
    assert!(edit.contains(r#"name="qty_0" inputmode="decimal" value="0.5""#));
    let terms = |qty: &str| {
        map(&[
            ("id", &sale.to_string()),
            ("intent", "save"),
            ("qty_0", qty),
            ("_changed", "qty_0"),
        ])
    };
    assert_eq!(
        trial.sale_edit_save(terms("0.25")).unwrap_err(),
        crate::field_error("edit-qty-0", &split())
    );
    trial.sale_edit_save(terms("1.5")).unwrap();
    assert_eq!(pieces(&mut trial, id), 15);
    trial
        .send(&alm_sync::Intent::CancelSale {
            draft: sale,
            reason: None,
        })
        .unwrap();
    assert_eq!(pieces(&mut trial, id), 30);
    trial
        .send(&alm_sync::Intent::RestoreSale { draft: sale })
        .unwrap();
    assert_eq!(pieces(&mut trial, id), 15);
}

/// A bill of a crate alone says its packets when it is posted: a part of a crate is not 0.
#[test]
fn half_a_crate_posted_alone_says_its_exact_packets() {
    let root = Root::new("part-crate-post");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = six_pack(&mut trial);
    let one = [(id.value(), "1", "Case")];
    let template =
        crate::total_invariant_tests::save_template(&mut trial, "One Crate", "100", &one);
    trial.current = None;
    trial.render("bill").unwrap();
    trial.bill_crate_add(template, quantity("0.5")).unwrap();
    trial
        .bill_header(Header::new(
            "batch1-customer",
            DATE,
            Some("1.49"),
            HeaderIntent::Save,
        ))
        .unwrap();
    trial.bill_crate_post("0").unwrap();
    assert_eq!(trial.message, "Crate bill #1 posted: 0.5 packets ✓");
    assert_eq!(pieces(&mut trial, id), 27);
}

#[test]
fn a_quantity_that_would_split_a_piece_is_refused_beside_its_box_on_new_bill() {
    let root = Root::new("part-refused");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = six_pack(&mut trial);
    let template = repeated_crate(&mut trial, id);
    trial.current = None;
    trial.render("bill").unwrap();
    trial.bill_add(id, NonZeroU32::MIN).unwrap();
    trial.bill_crate_add(template, NonZeroU32::MIN).unwrap();
    let kept = trial.current.clone();
    let line = |qty: &str, unit: &str| LineTerms {
        line: "1".into(),
        qty: qty.into(),
        unit: Some(unit.into()),
        rate: Some("9".into()),
        changed: "qty unit rate".into(),
    };
    for (qty, unit, words) in [
        ("0.25", "Packet", split()),
        ("0.5", "Piece", part_piece(ITEM)),
        ("0.0001", "Packet", crate::refusals::BAD_QUANTITY.to_owned()),
    ] {
        assert_eq!(
            trial.bill_live(&line(qty, unit)).unwrap_err(),
            crate::field_error("bill-qty-1", &words),
            "{qty} {unit}"
        );
    }
    assert_eq!(
        trial
            .bill_crate_row_live(&CrateRowTerms {
                line: "0".into(),
                quantity: "0.25".into(),
                rate: None,
                changed: "quantity".into(),
            })
            .unwrap_err(),
        crate::field_error("bill-crates-0", &split())
    );
    assert_eq!(trial.current, kept, "a refused quantity changes nothing");
}

#[test]
fn a_crate_is_saved_with_half_a_packet_and_refused_when_one_crate_would_split_a_piece() {
    let root = Root::new("part-crate");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = six_pack(&mut trial);
    let product = id.value().to_string();
    let open = |trial: &mut Trial, qty: &str, unit: &str| {
        trial.crate_open(None).unwrap();
        trial.crate_submit(map(&[
            ("name", "Half Crate"),
            ("price", "45"),
            ("product_q_0", ITEM),
            ("product_0", &product),
            ("qty_0", qty),
            ("unit_0", unit),
            ("intent", "save"),
        ]))
    };
    assert_eq!(open(&mut trial, "0.25", "Case").unwrap_err(), split());
    assert_eq!(
        open(&mut trial, "1.5", "Piece").unwrap_err(),
        part_piece(ITEM)
    );
    assert!(trial.projected().unwrap().snapshot.crates.is_empty());
    open(&mut trial, "0.5", "Case").unwrap();
    let held = trial.projected().unwrap().snapshot.crates;
    trial.crate_open(Some(held[0].id)).unwrap();
    let html = trial.render("crates").unwrap();
    assert!(
        html.contains(r#"name="qty_0" inputmode="decimal" value="0.5""#),
        "{html}"
    );
    trial.crate_builder = None;

    // Two of them are a packet; one of them is three pieces.
    trial.current = None;
    trial.render("bill").unwrap();
    trial
        .bill_crate_add(held[0].id, NonZeroU32::new(2).unwrap())
        .unwrap();
    posted(&mut trial);
    assert_eq!(pieces(&mut trial, id), 24);
}

/// An order for `ordered` of the item, saved from its form.
fn order_of(trial: &mut Trial, id: ProductId, ordered: &str) -> Result<u64, String> {
    trial.po_new("purchases").unwrap();
    trial
        .po_form_submit(map(&[
            ("product_0", &id.value().to_string()),
            ("item_0", ITEM),
            ("ordered_0", ordered),
            ("rate_0", "31"),
        ]))
        .unwrap();
    trial.po_form_save_as("Synthetic Wholesale", DATE, "")?;
    let owner = trial.projected().unwrap().snapshot.owner.unwrap();
    Ok(owner.purchase_orders.iter().map(|po| po.id).max().unwrap())
}

fn receive(trial: &mut Trial, po: u64, quantity: &str) -> Result<(), String> {
    trial.po_receive_open(po).unwrap();
    trial.po_receive_save(map(&[
        ("po", &po.to_string()),
        ("date", DATE),
        ("qty_0", quantity),
    ]))
}

/// L6716-6784 and L6940-7060: part packets are ordered and received by the Owner and by a
/// Manager, and what would split a piece is refused with the item's name and pack.
#[test]
fn part_packets_are_ordered_and_received_by_both_roles() {
    let root = Root::new("part-order");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = six_pack(&mut trial);
    assert_eq!(order_of(&mut trial, id, "2.25").unwrap_err(), split());
    let po = order_of(&mut trial, id, "2.5").unwrap();
    trial.po_view_open(po).unwrap();
    let html = trial.render("purchases").unwrap();
    assert!(html.contains(">2.5<"), "{html}");
    let number = trial.posted.purchase_order_list(Role::Owner).unwrap().rows[0]
        .selection
        .number;
    let (_, page) = trial.po_print(number).unwrap();
    assert!(page.contains(">2.5<"), "{page}");
    let message = trial.po_whatsapp_url(number).unwrap();
    assert!(message.contains("2.5"), "{message}");

    assert_eq!(receive(&mut trial, po, "0.25").unwrap_err(), split());
    assert_eq!(pieces(&mut trial, id), 30, "a refused receipt adds nothing");
    receive(&mut trial, po, "0.5").unwrap();
    assert_eq!(pieces(&mut trial, id), 33);
    trial.set_owner(false).unwrap();
    assert_eq!(receive(&mut trial, po, "0.75").unwrap_err(), split());
    receive(&mut trial, po, "1.5").unwrap();
    trial.po_receive_open(po).unwrap();
    let html = trial.render("purchases").unwrap();
    assert!(
        html.contains(r#"name="qty_0" inputmode="decimal""#) && html.contains(r#"value="0.5""#),
        "{html}"
    );
    trial.set_owner(true).unwrap();
    assert_eq!(pieces(&mut trial, id), 42);
    let owner = trial.projected().unwrap().snapshot.owner.unwrap();
    let order = (owner.purchase_orders.iter())
        .find(|order| order.id == po)
        .unwrap();
    assert_eq!(order.status, "PartiallyReceived");
    let line = &order.lines[0];
    assert_eq!(
        [line.received, line.remaining],
        [quantity("2"), quantity("0.5")]
    );
}

/// L10735-10760, L10671 and L10551: Order Qty and the cart keep a part packet as typed, up to
/// the order form.
#[test]
fn the_order_plan_keeps_part_packets_and_refuses_a_split() {
    let root = Root::new("part-plan");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = six_pack(&mut trial);
    let line = |qty: &str| crate::order::Line {
        product: id.value().to_string(),
        qty: qty.into(),
    };
    assert_eq!(trial.order_add_line(&line("0.25")).unwrap_err(), split());
    trial.order_add_line(&line("0.5")).unwrap();
    assert_eq!(trial.order_set(&line("1.1")).unwrap_err(), split());
    trial.order_set(&line("1.5")).unwrap();
    let html = trial.render("order").unwrap();
    assert!(html.contains(r#"value="1.5""#), "{html}");
    assert!(trial.order_copy_text().unwrap().contains("1.5"));
    trial.order_checkout().unwrap();
    let form = trial.po_form.as_ref().unwrap();
    assert_eq!(
        (form.rows[0].item.as_str(), form.rows[0].ordered.as_str()),
        (ITEM, "1.5")
    );
}

/// L5683-5700, L5773 and L5020: a GST invoice moves no stock, so it takes a part case of any
/// pack, live and saved, and prints it with its pieces; a part piece is refused.
#[test]
fn a_gst_invoice_takes_part_cases_and_prints_them_as_typed() {
    let root = Root::new("part-gst");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let stock = trial.posted.product_stock(ProductId::new(2));
    trial.gst_new_form().unwrap();
    let terms = |qty: &str, unit: &str| {
        map(&[
            ("customer", "Synthetic GST Buyer"),
            ("date", DATE),
            ("item_0", "Synthetic Soda"),
            ("unit_0", unit),
            ("qty_0", qty),
            ("rate_0", "10.01"),
            ("gst_0", "18"),
            ("pack_0", "5"),
            ("intent", "save"),
        ])
    };
    assert_eq!(
        trial.gst_submit(terms("1.5", "Piece"), 9).unwrap_err(),
        "A quantity of pieces must be a whole number"
    );
    let html = trial.render("gstsales").unwrap();
    assert!(
        html.contains(r#"name="qty_0" inputmode="decimal" aria-label="Quantity 1" value="1.5""#),
        "{html}"
    );
    let id = trial.gst_submit(terms("0.5", "Case"), 9).unwrap().unwrap();
    let page = trial.render("gst").unwrap();
    assert!(
        page.contains(r#">0.5 CASE <span style="font-size:9px;color:#666">(2.5 PCS)</span>"#)
            && page.contains(">0.5 CASE</td>"),
        "{page}"
    );
    let ledger = trial.posted.gst_bill_ledger(Role::Owner).unwrap();
    let line = &ledger
        .bills
        .iter()
        .find(|bill| bill.id == id)
        .unwrap()
        .lines[0];
    assert_eq!(
        (line.quantity, line.amount),
        (quantity("0.5"), Money::from_minor_units(501))
    );
    assert_eq!(trial.posted.product_stock(ProductId::new(2)), stock);
}

/// L10975-11010: the manual list has no pack size, so its cases stay as they were typed.
#[test]
fn the_godown_list_keeps_decimals_as_typed() {
    let root = Root::new("part-godown");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let save = |trial: &mut Trial, cases: &str| {
        crate::godown::save(
            trial,
            &crate::godown::Row {
                item: "Synthetic Soda".into(),
                cases: cases.into(),
                note: String::new(),
            },
        )
    };
    save(&mut trial, "1").unwrap();
    save(&mut trial, "1250.333").unwrap();
    assert_eq!(trial.message, "Synthetic Soda updated → 1,250.333 cases");
    for cases in ["", "-1", "0.0001"] {
        assert_eq!(
            save(&mut trial, cases).unwrap_err(),
            "Enter quantity (cases)",
            "{cases:?}"
        );
    }
    let html = trial.render("godown").unwrap();
    assert!(html.contains("1,250.333"), "{html}");
}
