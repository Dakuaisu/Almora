//! The PO form, View and Receive Goods on the screens (E2, E4, E7).
use std::collections::HashMap;

use alm_core::{Money, ProductId, Role};
use alm_sync::{Intent, ProductTerms};

use crate::Trial;
use crate::billing_tests::day;
use crate::po_form::{PoForm, PoRow};
use crate::screen_tests::Root;

fn map(terms: &[(&str, &str)]) -> HashMap<String, String> {
    (terms.iter())
        .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
        .collect()
}

fn form(trial: &Trial) -> &PoForm {
    trial.po_form.as_ref().unwrap()
}

/// `(product, item, rate, quantity)` of each row.
fn rows(trial: &Trial) -> Vec<(Option<u64>, &str, &str, &str)> {
    (form(trial).rows.iter())
        .map(|row| {
            (
                row.product,
                row.item.as_str(),
                row.rate.as_str(),
                row.ordered.as_str(),
            )
        })
        .collect()
}

/// `poForm` (L6521): opened over the screen its button is on, with a row to fill; a picked item
/// brings its buy rate unless one is there; typed text outlives every redraw; refusals come in
/// the HTML's order and words; saving shows Purchases.
#[test]
fn a_new_order_is_typed_in_one_form_and_saved_to_purchases() {
    let root = Root::new("po-form-new");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    for screen in ["purchases", "stock", "reorder"] {
        let button = format!(
            r#"<button type="button" class="btn primary" data-action="po_new" data-from="{screen}">＋ New Purchase Order</button>"#
        );
        assert!(trial.render(screen).unwrap().contains(&button), "{screen}");
    }
    assert!(trial.po_new("counter").is_err());
    trial.po_new("stock").unwrap();
    assert!(
        !trial
            .render("purchases")
            .unwrap()
            .contains("New Purchase Order</h3>")
    );
    let html = trial.render("stock").unwrap();
    for part in [
        r#"<div class="modal lg" role="dialog" aria-modal="true" aria-label="New Purchase Order" data-guard="po_form">"#,
        "This is an <b>order</b> — stock does NOT change now; you receive the goods later. The PO No is given when it is saved.",
        r#"type="date" name="date" value="2025-04-30""#,
        r#"name="item_0" data-search="po_item_search""#,
        r#"<button type="submit" disabled hidden aria-hidden="true" tabindex="-1"></button>"#,
    ] {
        assert!(html.contains(part), "{part}: {html}");
    }
    assert!(!html.contains("Not in your product list") && !html.contains("<textarea"));

    // A pick, with everything typed so far.
    let from = trial
        .po_form_submit(map(&[
            ("supplier", "Synthetic <Depot>"),
            ("note", "gate 2"),
            ("item_0", "Synthetic Soda"),
            ("product_0", "2"),
            ("rate_0", " 0 "),
            ("ordered_0", "4"),
            ("intent", "pick:0"),
        ]))
        .unwrap();
    assert_eq!(from, "stock");
    assert_eq!(rows(&trial), [(Some(2), "Synthetic Soda", "38", "4")]);
    trial.po_form_submit(map(&[("intent", "add")])).unwrap();
    // A name typed whole is its product (`prodByItem`), and keeps the rate typed for it.
    trial
        .po_form_submit(map(&[
            ("item_1", "Synthetic Lime"),
            ("product_1", ""),
            ("rate_1", "61.5"),
            ("intent", "pick:1"),
        ]))
        .unwrap();
    trial.po_form_submit(map(&[("intent", "add")])).unwrap();
    trial
        .po_form_submit(map(&[("item_2", "Unlisted Fizz"), ("intent", "add")]))
        .unwrap();
    assert_eq!(
        rows(&trial),
        [
            (Some(2), "Synthetic Soda", "38", "4"),
            (Some(1), "Synthetic Lime", "61.5", ""),
            (None, "Unlisted Fizz", "", ""),
            (None, "", "", ""),
        ]
    );
    let html = trial.render("stock").unwrap();
    assert!(
        html.contains(r#"name="supplier" data-search="po_supplier_search" placeholder="Supplier…" autocomplete="off" value="Synthetic &lt;Depot&gt;""#)
            && html.contains(r#"name="note" value="gate 2""#)
            && html.contains(r#"value="Unlisted Fizz""#),
        "{html}"
    );
    trial
        .po_form_submit(map(&[("intent", "remove:3")]))
        .unwrap();

    let save = |trial: &mut Trial, terms: &[(&str, &str)]| {
        let mut terms = map(terms);
        terms.insert("intent".into(), "save".into());
        trial.po_form_submit(terms)
    };
    let refused = |trial: &mut Trial, terms: &[(&str, &str)]| save(trial, terms).unwrap_err();
    assert_eq!(
        refused(
            &mut trial,
            &[("supplier", " "), ("ordered_0", "0"), ("date", "")]
        ),
        "Enter supplier"
    );
    assert_eq!(
        refused(&mut trial, &[("supplier", "Synthetic Depot")]),
        "Add at least one item with an order quantity"
    );
    assert_eq!(
        refused(&mut trial, &[("ordered_0", "2.5005")]),
        "Pick the order date"
    );
    assert_eq!(
        refused(&mut trial, &[("date", "2025-04-30")]),
        "Synthetic Soda: Quantity must be a number with up to three decimals."
    );
    assert_eq!(
        refused(&mut trial, &[("ordered_0", "2.5")]),
        "Synthetic Soda has 1 piece in a packet: this quantity would split a piece. Enter one that comes to whole pieces."
    );
    assert_eq!(
        refused(&mut trial, &[("ordered_0", "4"), ("rate_0", "x")]),
        "Synthetic Soda: Enter the rate in rupees (0 or more)."
    );
    assert!(
        trial
            .posted
            .purchase_orders(Role::Owner)
            .unwrap()
            .is_empty()
    );
    let stock = trial.posted.product_stock(ProductId::new(2));
    // Rows without an item or a quantity are no lines.
    assert_eq!(
        save(&mut trial, &[("rate_0", "35.50"), ("ordered_2", "3")]).unwrap(),
        "purchases"
    );
    assert_eq!(
        trial.message,
        "Purchase Order PO-001 saved ✓ (stock unchanged)"
    );
    assert_eq!(trial.po_form, None);
    let order = &trial.posted.purchase_orders(Role::Owner).unwrap()[0];
    let lines: Vec<_> = (order.items.iter())
        .map(|saved| {
            let line = &saved.line;
            (
                line.item.as_str(),
                line.product_id.map(ProductId::value),
                line.ordered.whole().unwrap(),
                line.rate.minor_units(),
            )
        })
        .collect();
    assert_eq!(
        lines,
        [
            ("Synthetic Soda", Some(2), 4, 3_550),
            ("Unlisted Fizz", None, 3, 0)
        ]
    );
    assert_eq!((order.note.as_str(), order.date), ("gate 2", day()));
    assert_eq!(trial.posted.product_stock(ProductId::new(2)), stock);

    trial.set_owner(false).unwrap();
    assert!(trial.po_new("stock").is_err(), "ordering is the Owner's");
    for screen in ["purchases", "stock", "reorder"] {
        assert!(
            !trial.render(screen).unwrap().contains("po_new"),
            "{screen}"
        );
    }
}

/// The item box's second line is the buy rate and the stock (L6670); a pick fills its own row.
#[test]
fn the_order_forms_items_say_their_buy_rate_and_stock() {
    let root = Root::new("po-form-search");
    let trial = Trial::open(&root.0, Some(day())).unwrap();
    let options = trial.po_item_options("SODA", "item_3").unwrap();
    assert!(
        options.contains(
            r#"data-fill="product_3=2&amp;item_3=Synthetic%20Soda" data-submit="pick:3""#
        ) && options.contains("<small>buy ₹38 · stock 40</small>")
            && !options.contains("Synthetic Lime"),
        "{options}"
    );
    assert!(trial.po_item_options("", "supplier").is_err());
}

/// "📋 Paste from Excel / Sheet" (L6564-6620): the box opens and closes, says every one of the
/// HTML's messages, and fills the supplier, the date and the rows.
#[test]
fn a_pasted_sheet_fills_the_order_form_and_says_what_it_found() {
    let root = Root::new("po-form-paste");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.po_new("purchases").unwrap();
    let press = |trial: &mut Trial, terms: &[(&str, &str)]| {
        trial.po_form_submit(map(terms)).unwrap();
        trial.render("purchases").unwrap()
    };
    let html = press(&mut trial, &[("intent", "paste_box")]);
    assert!(
        html.contains("<textarea") && html.contains("→ Parse &amp; Fill"),
        "{html}"
    );
    let html = press(
        &mut trial,
        &[("paste", "nothing here"), ("intent", "paste")],
    );
    assert!(html.contains(r#"<b class="neg">Nothing usable found</b> — select the rows in the sheet, copy, and paste them here unchanged."#), "{html}");
    assert_eq!(rows(&trial), [(None, "", "", "")], "nothing filled");

    let sheet = concat!(
        "Date\tParty\tItem\tRate\tPacket\tTotal\n",
        "02-May-25\tM/s Synthetic Depot.\tsynthetic soda\t36\t1,200\t43,200\n",
        "\t\tUnknown <Fizz>\t10\t3\t90\n",
        "\tOther Traders\tSynthetic Lime\t69\t2\t138\n",
        "\t\tSynthetic Lime\t69\t\t\n",
    );
    let html = press(&mut trial, &[("paste", sheet), ("intent", "paste")]);
    for part in [
        "Filled <b>3</b> item(s) · 02-May-2025 · <b>Synthetic Depot</b>",
        r#"<b class="neg">⚠ Not in your product list:</b> Unknown &lt;Fizz&gt; — pick the right name from suggestions before saving"#,
        r#"<b class="neg">⚠ Rate × Packet ≠ Total:</b> Unknown &lt;Fizz&gt; — check those lines"#,
        "⚠ Paste had 2 parties — all rows went into this one PO",
        "1 row(s) skipped (no item/qty)",
        "Filled from paste — cross-check, then save",
    ] {
        assert!(html.contains(part), "{part}: {html}");
    }
    assert_eq!(
        (form(&trial).supplier.as_str(), form(&trial).date.as_str()),
        ("Synthetic Depot", "2025-05-02")
    );
    assert_eq!(
        rows(&trial),
        [
            (Some(2), "Synthetic Soda", "36", "1200"),
            (None, "Unknown <Fizz>", "10", "3"),
            (Some(1), "Synthetic Lime", "69", "2"),
        ]
    );
    let html = press(
        &mut trial,
        &[
            ("paste", "Item\tQty\tRate\nSynthetic Lime\t1\t5"),
            ("intent", "paste"),
        ],
    );
    assert!(
        html.contains(r#"Filled <b>1</b> item(s) · <b class="neg">no party found</b><br>Filled"#),
        "{html}"
    );
    assert_eq!(form(&trial).supplier, "Synthetic Depot", "kept");
    assert!(!press(&mut trial, &[("intent", "paste_box")]).contains("<textarea"));
}

/// Edit (L6340, L6749-6762): a Pending order in the same form, saved over it. A line keeps its
/// product though it was renamed since; an order changed meanwhile is refused, and says so.
#[test]
fn a_pending_order_is_edited_in_the_same_form() {
    let root = Root::new("po-form-edit");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.po_new("purchases").unwrap();
    trial
        .po_form_submit(map(&[
            ("item_0", "Synthetic Soda"),
            ("ordered_0", "10"),
            ("rate_0", "36.5"),
        ]))
        .unwrap();
    trial
        .po_form_save_as("Synthetic Depot", "2025-04-30", "first")
        .unwrap();
    trial
        .send(&Intent::SaveProduct(ProductTerms {
            id: 2,
            new: false,
            item: "Synthetic Cola".into(),
            brand: String::new(),
            buy: Money::from_minor_units(3_800),
            sell: Money::from_minor_units(6_250),
            reorder: None,
            reviewed: None,
            pack: None,
            label: None,
            tax: None,
            costs: None,
        }))
        .unwrap();
    trial.po_edit(0).unwrap();
    let html = trial.render("purchases").unwrap();
    assert!(
        html.contains(r#"aria-label="Edit Purchase Order""#)
            && html.contains("PO No: <b>PO-001</b>"),
        "{html}"
    );
    let row = PoRow {
        product: Some(2),
        item: "Synthetic Soda".into(),
        rate: "36.5".into(),
        ordered: "10".into(),
    };
    assert_eq!(form(&trial).rows, std::slice::from_ref(&row));
    // The page sends the whole form back, the untouched line too.
    let sent = map(&[
        ("item_0", "Synthetic Soda"),
        ("product_0", "2"),
        ("rate_0", "36.5"),
        ("ordered_0", "12"),
        ("intent", "save"),
    ]);
    trial.po_form_submit(sent.clone()).unwrap();
    assert_eq!(
        trial.message,
        "Purchase Order PO-001 saved ✓ (stock unchanged)"
    );
    let order = trial.posted.purchase_orders(Role::Owner).unwrap()[0].clone();
    let line = &order.items[0].line;
    assert_eq!(
        (
            order.edits(),
            order.note.as_str(),
            line.product_id,
            line.ordered
        ),
        (1, "first", Some(ProductId::new(2)), 12.into())
    );
    // Typed over, the line drops its product.
    trial.po_edit(0).unwrap();
    trial
        .po_form_submit(map(&[
            ("item_0", "Synthetic Sod"),
            ("product_0", "2"),
            ("intent", ""),
        ]))
        .unwrap();
    assert_eq!(form(&trial).rows[0].product, None);

    // Received on another device while the form was open.
    trial.po_edit(0).unwrap();
    trial
        .send(&Intent::ReceivePurchaseOrder {
            po: 0,
            date: None,
            today: day(),
            lines: vec![(5.into(), Money::from_minor_units(0))],
            remaining: vec![12.into()],
        })
        .unwrap();
    assert_eq!(
        trial.po_form_submit(sent).unwrap_err(),
        "This purchase order changed — open it again."
    );
    assert!(trial.po_form.is_some(), "what was typed stays");
    assert_eq!(
        trial.po_edit(0).unwrap_err(),
        "This purchase order changed — open it again."
    );
}

/// The form closes with its screen and its session, like every dialog.
#[test]
fn order_dialogs_close_with_their_screen_and_session() {
    let root = Root::new("po-form-close");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.po_new("purchases").unwrap();
    let state = std::sync::Mutex::new(trial);
    let go = |tab: &str| {
        let state = crate::ipc::State::for_test(&state, "screen").unwrap();
        crate::commands::screen(state, tab.into()).unwrap()
    };
    go("counter");
    assert!(!go("purchases").contains("po_form"));
    let mut trial = state.into_inner().unwrap();
    trial.po_new("purchases").unwrap();
    trial.set_owner(false).unwrap();
    assert_eq!(trial.po_form, None);
}

/// `showPO` (L6848-6922) and `receiveGoods` (L6924-7065): their titles, help, columns and
/// buttons; a Manager's View has Close and Receive Goods, its Receive no rate or Close Remaining.
#[test]
fn view_and_receive_goods_read_as_the_htmls_for_both_roles() {
    let root = Root::new("po-view");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.po_new("purchases").unwrap();
    trial
        .po_form_submit(map(&[
            ("item_0", "Synthetic Soda"),
            ("ordered_0", "10"),
            ("rate_0", "36.5"),
            ("intent", "add"),
        ]))
        .unwrap();
    trial
        .po_form_submit(map(&[("item_1", "Synthetic Lime"), ("ordered_1", "2")]))
        .unwrap();
    trial
        .po_form_save_as("Synthetic <Depot>", "2025-04-30", "")
        .unwrap();
    // A blank rate leaves the order's rate, the buy price and the supplier's price (DEC-042).
    trial.po_receive_open(0).unwrap();
    trial
        .po_receive_save(map(&[
            ("po", "0"),
            ("qty_0", "4"),
            ("rate_0", ""),
            ("qty_1", "2"),
            ("rate_1", ""),
        ]))
        .unwrap();
    assert_eq!(
        trial.message,
        "Goods received ✓ stock & supplier rates updated"
    );
    let soda = ProductId::new(2);
    let (_, buy, quote) = (trial
        .posted
        .purchase_cost(Role::Owner, soda, "Synthetic <Depot>"))
    .unwrap()
    .unwrap();
    assert_eq!((buy.minor_units(), quote), (3_800, None));
    let receipt = trial.posted.purchase_orders(Role::Owner).unwrap()[0].items[0].receipts()[0];
    assert_eq!(
        (receipt.date, receipt.rate.minor_units()),
        (day(), 0),
        "a cleared date is today"
    );

    trial.po_view_open(0).unwrap();
    let html = trial.render("purchases").unwrap();
    for part in [
        r#"<div class="modal lg" role="dialog" aria-modal="true" aria-label="Purchase Order PO-001">"#,
        "PO-001 · <b>Synthetic &lt;Depot&gt;</b> · 30-Apr-2025 · Status: <b>Partially Received</b>",
        r#"<th>Item</th><th>Pack</th><th class="num">MRP</th><th class="num">Ordered</th><th class="num">Received</th><th class="num">Cancelled</th><th class="num">Remaining</th>"#,
        r#"<td class="num">10</td><td class="num">4</td><td class="num">0</td><td class="num neg">6</td>"#,
        r#"<td class="num">2</td><td class="num">2</td><td class="num">0</td><td class="num">0</td>"#,
        r#"data-action="print_open" data-q="poprint" data-id="1">📄 Save PDF / Print</button>"#,
        r#"data-action="po_receive" data-id="0">📥 Receive Goods</button>"#,
    ] {
        assert!(html.contains(part), "{part}: {html}");
    }

    trial.po_receive_open(0).unwrap();
    let html = trial.render("purchases").unwrap();
    for part in [
        r#"aria-label="Receive Goods — PO-001" data-guard="po_receive">"#,
        "Enter <b>cases received now</b> per item — stock increases by that amount. Check the <b>Rate ₹</b> column if the delivered price changed: it is saved back to the PO line, to the product's last buy price, and as this supplier's price in the comparison list. Leave 0 for items that didn't arrive. PO-001 · <b>Synthetic &lt;Depot&gt;</b>",
        "(backdate if the truck came earlier — keeps FIFO order right)",
        r#"<div>Item</div><div class="num">Ord</div><div class="num">Recvd</div><div class="num">Remaining</div><div class="num">Rate ₹</div><div class="num">Receive now</div>"#,
        r#"<div class="num">10</div><div class="num">4</div><div class="num neg">6</div><div class="cell" data-label="Rate ₹"><input class="inp num" name="rate_0" inputmode="decimal" aria-label="Rate ₹, Synthetic Soda" value="36.5"></div><div class="cell" data-label="Receive now"><input class="inp num" name="qty_0" inputmode="decimal" aria-label="Receive now, Synthetic Soda" value="6">"#,
        r#"name="qty_1" inputmode="decimal" aria-label="Receive now, Synthetic Lime" value="0" disabled>"#,
        r#"name="intent" value="close">Close Remaining</button>"#,
    ] {
        assert!(html.contains(part), "{part}: {html}");
    }
    let refused =
        |trial: &mut Trial, terms: &[(&str, &str)]| trial.po_receive_save(map(terms)).unwrap_err();
    assert_eq!(
        refused(&mut trial, &[("po", "0"), ("qty_0", "1.5005")]),
        "Quantity must be a number with up to three decimals."
    );
    assert_eq!(
        refused(&mut trial, &[("po", "0"), ("qty_0", "1.5")]),
        "Synthetic Soda has 1 piece in a packet: this quantity would split a piece. Enter one that comes to whole pieces."
    );
    assert_eq!(
        refused(&mut trial, &[("po", "0"), ("qty_0", "0")]),
        "Enter at least one quantity to receive"
    );

    trial.set_owner(false).unwrap();
    trial.po_view_open(0).unwrap();
    let html = trial.render("purchases").unwrap();
    assert!(
        html.contains("📥 Receive Goods") && html.contains(r#"<td class="num neg">6</td>"#),
        "{html}"
    );
    for owners in [
        "WhatsApp",
        "Save PDF",
        "po_edit",
        "po_delete_open",
        "po_new",
    ] {
        assert!(!html.contains(owners), "{owners}: {html}");
    }
    trial.po_receive_open(0).unwrap();
    let html = trial.render("purchases").unwrap();
    assert!(
        html.contains("(backdate if the truck came earlier)")
            && !html.contains("Rate ₹")
            && !html.contains("Close Remaining"),
        "{html}"
    );
    let mut close = map(&[("po", "0"), ("intent", "close")]);
    assert!(trial.po_receive_save(close.clone()).is_err());
    close.remove("intent");
    trial.po_receive_save(close).unwrap();
    assert_eq!(trial.message, "Goods received ✓ stock updated");
}
