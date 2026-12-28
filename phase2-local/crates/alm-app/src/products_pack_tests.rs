//! Products' Pcs/Packet field (the HTML's editProduct `packetQty`) through the app's own handlers.
use std::collections::HashMap;

use alm_core::confirmation::{PACKET_QUANTITY_INVALID, PACKET_QUANTITY_WITH_STOCK};
use alm_core::{ProductId, Role};

use crate::Trial;
use crate::billing_tests::day;
use crate::screen_tests::Root;

pub(crate) const ITEM: &str = "Synthetic Six Pack";
const DATE: &str = "2025-04-30";

fn map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

pub(crate) fn form(pack: &str) -> crate::products::Form {
    crate::products::Form {
        item: ITEM.into(),
        brand: String::new(),
        buy: "30".into(),
        margin: String::new(),
        sell: "60".into(),
        reorder: String::new(),
        pack: pack.into(),
        changed: String::new(),
        pack_size: String::new(),
        uom: String::new(),
        mrp: String::new(),
        ..Default::default()
    }
}

/// Creates the product through Products with `pack`, receives five packets and sells a crate of
/// four loose pieces, as the Owner does on the screens.
pub(crate) fn sell_four_pieces_of_a_new_pack(trial: &mut Trial, pack: &str) -> ProductId {
    let id = trial.posted.next_product_id(Role::Owner).unwrap();
    trial.products.form = Some(trial.posted.begin_product_entry(Role::Owner, id).unwrap());
    trial.product_save(&form(pack)).unwrap();
    trial
        .order_add_line(&crate::order::Line {
            product: id.value().to_string(),
            qty: "5".into(),
        })
        .unwrap();
    trial.order_checkout().unwrap();
    trial
        .po_form_save_as("Synthetic Wholesale", DATE, "")
        .unwrap();
    let owner = trial.projected().unwrap().snapshot.owner.unwrap();
    let po = owner.purchase_orders.iter().map(|po| po.id).max().unwrap();
    trial.po_receive_open(po).unwrap();
    trial
        .po_receive_save(map(&[
            ("po", &po.to_string()),
            ("date", DATE),
            ("qty_0", "5"),
            ("rate_0", "30"),
        ]))
        .unwrap();
    trial.crate_form = Some(crate::views::CrateForm {
        rows: vec![(String::new(), String::new(), String::new())],
        ..Default::default()
    });
    let product = id.value().to_string();
    trial
        .crate_submit(map(&[
            ("name", "Loose Four"),
            ("price", "40"),
            ("product_0", &product),
            ("qty_0", "4"),
            ("unit_0", "Piece"),
            ("intent", "save"),
        ]))
        .unwrap();
    let template = trial
        .projected()
        .unwrap()
        .snapshot
        .crates
        .iter()
        .find(|c| c.name == "Loose Four")
        .unwrap()
        .id;
    crate::bill_entry::crate_row::sell_on_new_bill(
        trial,
        template,
        "batch1-customer",
        1,
        DATE,
        "0",
    )
    .unwrap();
    id
}

#[test]
fn pcs_per_packet_renders_with_one_and_saves_through_the_authority() {
    let root = Root::new("products-pack");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = trial.posted.next_product_id(Role::Owner).unwrap();
    trial.products.form = Some(trial.posted.begin_product_entry(Role::Owner, id).unwrap());

    let blank = trial.render("products").unwrap();
    trial.product_save(&form("6")).unwrap();

    assert!(
        blank.contains(r#"<label>Pcs/Packet <input class="inp num" id="product-pack" name="pack" inputmode="numeric" value="1"></label>"#),
        "{blank}"
    );
    assert_eq!(trial.message, format!("{ITEM} saved ✓"));
    assert_eq!(
        trial
            .posted
            .open_physical_count(Role::Owner, id)
            .unwrap()
            .pack,
        6
    );
    let list = trial.render("products").unwrap();
    assert!(list.contains(r#"<th>Pack</th>"#), "{list}");
    assert!(
        // DEC-039: `packSize + " " + uom + " × " + packetQty`, blank Pack Size and Unit here.
        list.contains(&format!(r#"<b>{ITEM}</b><div class="muted" style="font-size:11px"></div></td><td class="muted">  × 6</td>"#)),
        "{list}"
    );
}

#[test]
fn pcs_per_packet_is_prefilled_on_edit_and_kept_while_typing() {
    let root = Root::new("products-pack-edit");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = trial.posted.next_product_id(Role::Owner).unwrap();
    trial.products.form = Some(trial.posted.begin_product_entry(Role::Owner, id).unwrap());
    trial.product_save(&form("6")).unwrap();

    trial.products.form = Some(trial.posted.open_product_entry(Role::Owner, id).unwrap());
    let edit = trial.render("products").unwrap();
    let typing = trial
        .product_preview(&crate::products::Form {
            changed: "pack".into(),
            ..form("")
        })
        .unwrap();

    assert!(
        edit.contains(r#"name="pack" inputmode="numeric" value="6""#),
        "{edit}"
    );
    assert!(
        typing.contains(r#"name="pack" inputmode="numeric" value="""#),
        "{typing}"
    );
}

#[test]
fn pcs_per_packet_refuses_text_that_is_not_a_whole_number() {
    let root = Root::new("products-pack-text");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = trial.posted.next_product_id(Role::Owner).unwrap();
    trial.products.form = Some(trial.posted.begin_product_entry(Role::Owner, id).unwrap());

    let refused = trial.product_save(&form("2.5"));

    assert_eq!(refused, Err(PACKET_QUANTITY_INVALID.to_owned()));
    assert!(trial.posted.open_product_entry(Role::Owner, id).is_err());
}

#[test]
fn a_pack_of_six_sells_loose_pieces_and_refuses_a_new_pack_while_they_are_on_hand() {
    let root = Root::new("products-pack-stock");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = sell_four_pieces_of_a_new_pack(&mut trial, "6");

    let stock = trial.render("stock").unwrap();
    trial.products.form = Some(trial.posted.open_product_entry(Role::Owner, id).unwrap());
    let refused = trial.product_save(&form("12"));

    assert!(stock.contains(ITEM) && stock.contains("4 + 2pc"), "{stock}");
    assert_eq!(refused, Err(PACKET_QUANTITY_WITH_STOCK.to_owned()));
    assert_eq!(
        trial
            .posted
            .open_physical_count(Role::Owner, id)
            .unwrap()
            .on_hand_pieces,
        26
    );
}

#[test]
fn product_preview_and_save_apply_changed_price_fields_in_typed_order() {
    let root = Root::new("products-changed-order");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = trial.posted.next_product_id(Role::Owner).unwrap();
    trial.products.form = Some(trial.posted.begin_product_entry(Role::Owner, id).unwrap());
    trial.product_save(&form("1")).unwrap();

    // Save pressed straight after typing margin (with stale sell box "60") saves buy + margin.
    trial.products.form = Some(trial.posted.open_product_entry(Role::Owner, id).unwrap());
    let mut typed = form("1");
    typed.buy = "999".into(); // stale
    typed.margin = "15".into();
    typed.sell = "60".into(); // stale
    typed.changed = "margin".into();
    trial.product_save(&typed).unwrap();
    let saved = trial.posted.open_product_entry(Role::Owner, id).unwrap();
    assert_eq!(saved.pricing().buy().minor_units(), 3_000);
    assert_eq!(saved.pricing().margin().minor_units(), 1_500);
    assert_eq!(saved.pricing().sell().minor_units(), 4_500);

    // Preview with "buy margin" applies buy first, then margin, computing sell = 40 + 12 = 52.
    trial.products.form = Some(saved);
    let mut preview = form("1");
    preview.buy = "40".into();
    preview.margin = "12".into();
    preview.sell = "45".into(); // stale
    preview.changed = "buy margin".into();
    let html = trial.product_preview(&preview).unwrap();
    assert!(
        html.contains(r#"id="product-sell" name="sell" inputmode="decimal" value="52.00""#),
        "{html}"
    );

    // Save with "buy margin" saves 52.00 even with stale sell box.
    trial.product_save(&preview).unwrap();
    let saved = trial.posted.open_product_entry(Role::Owner, id).unwrap();
    assert_eq!(saved.pricing().buy().minor_units(), 4_000);
    assert_eq!(saved.pricing().margin().minor_units(), 1_200);
    assert_eq!(saved.pricing().sell().minor_units(), 5_200);
}
