//! DEC-039 on the screens: Products' Pack Size, Unit and MRP; New Bill lines sold by Packet or
//! Piece with an editable rate (`lineRow`, HTML L3684-3750), for the Owner's review and the
//! Manager's Post, listed customers and walk-ins, beside crates; kept across save, reopen and
//! restart; and the posted line's pack and MRP on the outputs.
use std::collections::HashMap;
use std::num::NonZeroU32;

use alm_core::confirmation::{PIECE_RATE_REQUIRED, WALK_IN_PAID_IN_FULL};
use alm_core::{DraftId, Money, ProductId, Role, SaleUnit};

use crate::Trial;
use crate::bill_entry::{Header, HeaderIntent, LineTerms};
use crate::billing_tests::day;
use crate::screen_tests::Root;

const DATE: &str = "2025-04-30";
const ITEM: &str = "Synthetic Six Pack";

fn map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

fn form(pack: &str, mrp: &str) -> crate::products::Form {
    crate::products::Form {
        item: ITEM.into(),
        brand: "Synthetic Co".into(),
        buy: "30".into(),
        margin: String::new(),
        sell: "60".into(),
        reorder: String::new(),
        pack: pack.into(),
        changed: String::new(),
        pack_size: " 500 ml ".into(),
        uom: "Bottle".into(),
        mrp: mrp.into(),
        ..Default::default()
    }
}

/// A pack of six with an MRP of ₹12.50 a piece, five packets received at ₹30.
pub(crate) fn six_pack(trial: &mut Trial) -> ProductId {
    let id = trial.posted.next_product_id(Role::Owner).unwrap();
    trial.products.form = Some(trial.posted.begin_product_entry(Role::Owner, id).unwrap());
    trial.product_save(&form("6", "12.50")).unwrap();
    trial
        .order_add_line(&crate::order::Line {
            product: id.value().to_string(),
            qty: "5".into(),
        })
        .unwrap();
    trial.order_checkout().unwrap();
    trial
        .order_po(&crate::order::Po {
            supplier: "Synthetic Wholesale".into(),
            date: DATE.into(),
            note: String::new(),
            paste: String::new(),
            intent: "save".into(),
        })
        .unwrap();
    let owner = trial.projected().unwrap().snapshot.owner.unwrap();
    let po = owner.purchase_orders.iter().map(|po| po.id).max().unwrap();
    trial
        .po_receive_save(map(&[
            ("po", &po.to_string()),
            ("date", DATE),
            ("qty_0", "5"),
            ("rate_0", "30"),
        ]))
        .unwrap();
    id
}

pub(crate) fn pieces(trial: &mut Trial, id: ProductId) -> i64 {
    trial.refresh().unwrap();
    trial.posted.product_stock_pieces(id).unwrap()
}

pub(crate) fn row(line: &str, qty: &str, unit: &str, rate: &str, changed: &str) -> LineTerms {
    LineTerms {
        line: line.into(),
        qty: qty.into(),
        unit: Some(unit.into()),
        rate: Some(rate.into()),
        changed: changed.into(),
    }
}

/// Applies a row as the screen sends it: a unit change first (it resets the rate), then the
/// edit itself.
pub(crate) fn apply(trial: &mut Trial, terms: &LineTerms) {
    if terms.unit.as_deref() == Some("Piece") && terms.changed != "unit" {
        trial
            .bill_line(&row(&terms.line, &terms.qty, "Piece", "", "unit"))
            .unwrap();
    }
    trial.bill_line(terms).unwrap();
}

/// A fresh bill for `customer` with one line of `id`, saved.
pub(crate) fn bill(trial: &mut Trial, id: ProductId, customer: &str, terms: &LineTerms) -> DraftId {
    trial.current = None;
    trial.render("bill").unwrap();
    trial.bill_add(id, NonZeroU32::MIN).unwrap();
    apply(trial, terms);
    trial
        .bill_header(Header::new(
            customer,
            DATE,
            Some("1.49"),
            HeaderIntent::Save,
        ))
        .unwrap();
    trial.current.as_ref().unwrap().0.id()
}

#[test]
fn products_save_pack_size_unit_and_mrp_and_show_them_on_the_list_and_outputs() {
    let root = Root::new("dec039-products");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = six_pack(&mut trial);
    let list = trial.render("products").unwrap();
    assert!(
        list.contains("<th>Pack</th><th class=\"num\">MRP</th>"),
        "{list}"
    );
    assert!(
        list.contains(r#"<td class="muted">500 ml Bottle × 6</td><td class="num">₹12.5</td>"#),
        "the HTML's Pack and MRP cells: {list}"
    );
    trial
        .products
        .form
        .replace(trial.posted.open_product_entry(Role::Owner, id).unwrap());
    let edit = trial.render("products").unwrap();
    for field in [
        r#"name="pack_size" value="500 ml""#,
        r#"name="uom" value="Bottle""#,
        r#"name="pack" inputmode="numeric" value="6""#,
        r#"name="mrp" inputmode="decimal" value="12.50""#,
    ] {
        assert!(edit.contains(field), "prefilled on edit: {field}");
    }
    // MRP: exact rupees, never negative; blank means not set.
    for bad in ["-1", "12.505", "abc"] {
        trial.products.form = Some(trial.posted.open_product_entry(Role::Owner, id).unwrap());
        assert_eq!(
            trial.product_save(&form("6", bad)),
            Err(alm_core::confirmation::MRP_INVALID.to_owned()),
            "{bad}"
        );
    }
    trial.products.form = Some(trial.posted.open_product_entry(Role::Owner, id).unwrap());
    trial.product_save(&form("6", "")).unwrap();
    trial.refresh().unwrap();
    assert_eq!(trial.posted.product_label(id).unwrap().mrp, None);
    assert!(
        trial
            .render("products")
            .unwrap()
            .contains(r#"<td class="muted">500 ml Bottle × 6</td><td class="num">—</td>"#)
    );
    // A new product starts with the HTML's Unit "ml".
    trial.render("products").unwrap();
    let next = trial.posted.next_product_id(Role::Owner).unwrap();
    trial.products.form = Some(trial.posted.begin_product_entry(Role::Owner, next).unwrap());
    trial.products.form.as_mut().unwrap().label = Some(alm_core::confirmation::ProductLabel {
        uom: "ml".into(),
        ..Default::default()
    });
    assert!(
        trial
            .render("products")
            .unwrap()
            .contains(r#"name="uom" value="ml""#)
    );

    // Rate List, PO print and the crate suggestions read them.
    trial.products.form = Some(trial.posted.open_product_entry(Role::Owner, id).unwrap());
    trial.product_save(&form("6", "12.50")).unwrap();
    trial.refresh().unwrap();
    let rate = trial
        .posted
        .rate_list_html(
            Role::Owner,
            &mut trial.rates,
            (crate::SELLER.name, "", ""),
            day(),
        )
        .unwrap()
        .unwrap();
    assert!(
        rate.contains(">500 ml Bottle ×6</td>") && rate.contains(">₹12.5</td>"),
        "{rate}"
    );
    let picker = trial.render("ratelist").unwrap();
    assert!(
        picker
            .contains(r#"<span style="flex:1">Synthetic Six Pack</span><span class="muted" style="font-size:12px;min-width:82px;text-align:right">500 ml Bottle</span>"#),
        "the picker's Pack: {picker}"
    );
    let po = trial.po_print_html(1).unwrap();
    assert!(po.contains("500 ml Bottle") && po.contains("₹12.5"), "{po}");
    let receive = {
        trial.receiving = trial
            .posted
            .purchase_order_list(Role::Owner)
            .unwrap()
            .rows
            .first()
            .map(|row| row.id);
        trial.render("purchases").unwrap()
    };
    assert!(
        receive.contains("<th>Pack</th><th class=\"num\">MRP</th>"),
        "{receive}"
    );
    let options = trial
        .crate_item_options("six", "product_q_0", None)
        .unwrap();
    assert!(options.contains("MRP ₹12.5"), "{options}");
    // The workbook's Products sheet.
    let (_, workbook) = trial.export(crate::outputs::Export::Workbook).unwrap();
    assert!(
        workbook.contains("500 ml") && workbook.contains("Bottle") && workbook.contains("12.5"),
        "{workbook}"
    );
}

#[test]
fn four_loose_pieces_of_a_six_pack_post_from_owner_review_exact_in_stock_cost_and_loading() {
    let root = Root::new("dec039-owner");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = six_pack(&mut trial);
    assert_eq!(pieces(&mut trial, id), 30);
    let draft = bill(
        &mut trial,
        id,
        "batch1-customer",
        &row("1", "4", "Piece", "", "unit"),
    );
    let html = trial.render("bill").unwrap();
    assert!(
        html.contains(r#"<option value="Piece" selected>Piece</option>"#)
            && html.contains(r#"id="bill-rate-1" name="rate" inputmode="decimal" value="12.50""#)
            && html.contains(r#"placeholder="pcs""#)
            && html.contains(r#"<span class="num muted" style="font-size:12px">6</span>"#),
        "the Piece line starts at the MRP: {html}"
    );
    // 4 × ₹12.50 and loading 4/6 × ₹1.49 = ₹0.99.
    assert!(html.contains("Bill Amount</span><b>₹50.99</b>"), "{html}");

    // Survives reopen and restart.
    drop(trial);
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.bill_open(draft).unwrap();
    let line = trial.current.as_ref().unwrap().0.lines()[0];
    assert_eq!((line.unit(), line.rate()), (SaleUnit::Piece, None));

    trial
        .sale_prepare(&crate::billing::Terms {
            date: DATE.into(),
            paid: "10".into(),
            mode: String::new(),
        })
        .unwrap();
    let review = trial.render("review").unwrap();
    assert!(review.contains(">4 pc</td>"), "{review}");
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    trial.sale_confirm(serial).unwrap();
    assert_eq!(pieces(&mut trial, id), 26);
    let stock = trial.render("stock").unwrap();
    assert!(stock.contains("4 + 2pc"), "{stock}");
    let book = trial.projected().unwrap().snapshot.owner.unwrap();
    let cost = book
        .sale_costs
        .iter()
        .find(|(d, ..)| d.value() == draft.value())
        .unwrap();
    assert_eq!(
        (cost.1, cost.2),
        (
            Money::from_minor_units(5_000),
            Some(Money::from_minor_units(2_000))
        ),
        "revenue ₹50, cost 4/6 of ₹30 = ₹20: profit ₹30"
    );
    let sale = &book.book.sales.last().unwrap();
    assert_eq!(sale.total, Money::from_minor_units(5_099));
    assert_eq!(sale.loading_rate, Money::from_minor_units(149));

    // The outputs: the bill image's Pack and MRP, the estimate's pieces, the CSV and edit.
    let id_posted = sale.draft;
    let estimate = trial.estimate_html(id_posted).unwrap();
    assert!(
        estimate.contains(r#"<td class="num">4pc</td>"#),
        "{estimate}"
    );
    let (_, image) = trial.bill_image(id_posted).unwrap();
    let texts: Vec<String> = image
        .ops
        .iter()
        .filter_map(|op| match op {
            alm_core::confirmation::bill_image::DrawOp::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert!(texts.iter().any(|t| t == "500 ml Bottle"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "₹12.5"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "4pc"), "{texts:?}");
    trial.sale_edit_open(id_posted).unwrap();
    let edit = trial.render("sales").unwrap();
    assert!(
        edit.contains(r#"<option value="Piece" selected>Piece</option>"#),
        "{edit}"
    );
    trial
        .sale_edit_save(map(&[
            ("id", &id_posted.to_string()),
            ("qty_0", "5"),
            ("rate_0", "11"),
        ]))
        .unwrap();
    assert_eq!(pieces(&mut trial, id), 25, "the edit keeps counting pieces");
    trial
        .send(&alm_sync::Intent::CancelSale {
            draft: id_posted,
            reason: None,
        })
        .unwrap();
    assert_eq!(pieces(&mut trial, id), 30);
    trial
        .send(&alm_sync::Intent::RestoreSale { draft: id_posted })
        .unwrap();
    assert_eq!(pieces(&mut trial, id), 25);
    for tab in ["dashboard", "reports", "sales", "counter", "customers"] {
        trial.render(tab).unwrap_or_else(|e| panic!("{tab}: {e}"));
    }
    let (_, csv) = trial.export(crate::outputs::Export::SalesCsv).unwrap();
    assert!(csv.contains("500 mlBottle"), "the HTML's Pack cell: {csv}");
}

#[test]
fn a_typed_rate_posts_as_typed_and_an_untouched_rate_follows_the_current_price() {
    let root = Root::new("dec039-typed");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = six_pack(&mut trial);
    // Changing the unit resets the rate to that unit's default.
    trial.current = None;
    trial.render("bill").unwrap();
    trial.bill_add(id, NonZeroU32::MIN).unwrap();
    trial
        .bill_line(&row("1", "2", "Packet", "55", "rate"))
        .unwrap();
    assert_eq!(
        trial.current.as_ref().unwrap().0.lines()[0].rate(),
        Some(Money::from_minor_units(5_500))
    );
    trial
        .bill_line(&row("1", "2", "Piece", "55", "unit"))
        .unwrap();
    assert_eq!(trial.current.as_ref().unwrap().0.lines()[0].rate(), None);
    trial
        .bill_line(&row("1", "2", "Packet", "", "unit"))
        .unwrap();
    // A rate typed equal to the default is still a typed rate; clearing it goes back.
    trial
        .bill_line(&row("1", "2", "Packet", "60", "rate"))
        .unwrap();
    assert!(
        trial.current.as_ref().unwrap().0.lines()[0]
            .rate()
            .is_some()
    );
    trial
        .bill_line(&row("1", "2", "Packet", "", "rate"))
        .unwrap();
    assert_eq!(trial.current.as_ref().unwrap().0.lines()[0].rate(), None);
    // Set with the shown rate keeps it untouched; another rate is typed.
    trial
        .bill_line(&row("1", "2", "Packet", "60.00", ""))
        .unwrap();
    assert_eq!(trial.current.as_ref().unwrap().0.lines()[0].rate(), None);
    trial.bill_line(&row("1", "2", "Packet", "58", "")).unwrap();
    assert_eq!(
        trial.current.as_ref().unwrap().0.lines()[0].rate(),
        Some(Money::from_minor_units(5_800))
    );
    assert!(
        trial
            .bill_line(&row("1", "2", "Packet", "-1", "rate"))
            .is_err()
    );
    assert!(trial.bill_line(&row("1", "2", "Box", "", "unit")).is_err());

    // The Manager's typed rate posts as typed, even after the price changes.
    trial.set_owner(false).unwrap();
    let typed = bill(
        &mut trial,
        id,
        "batch1-customer",
        &row("1", "1", "Packet", "55", "rate"),
    );
    trial.set_owner(true).unwrap();
    trial.products.form = Some(trial.posted.open_product_entry(Role::Owner, id).unwrap());
    let mut dearer = form("6", "12.50");
    dearer.sell = "65".into();
    trial.product_save(&dearer).unwrap();
    trial.set_owner(false).unwrap();
    trial.bill_open(typed).unwrap();
    trial.bill_post("10").unwrap();
    trial.refresh().unwrap();
    let (_, receipt) = trial.posted.current_sale(Role::Manager, typed).unwrap();
    assert_eq!(receipt.total, Money::from_minor_units(5_500 + 149));

    // An untouched rate still follows the authority's current price: reviewed at ₹65, sent
    // after the Owner changed it to ₹66, it comes back stale; the typed one above did not.
    let untouched = bill(
        &mut trial,
        id,
        "batch1-customer",
        &row("1", "1", "Packet", "", "qty"),
    );
    trial.set_owner(true).unwrap();
    trial.products.form = Some(trial.posted.open_product_entry(Role::Owner, id).unwrap());
    let mut dearer = form("6", "12.50");
    dearer.sell = "66".into();
    trial.product_save(&dearer).unwrap();
    trial.set_owner(false).unwrap();
    trial.bill_open(untouched).unwrap();
    let stale = alm_sync::SaleIntent {
        date: day(),
        paid: Money::from_minor_units(1_000),
        draft: trial.current.clone().unwrap().0,
        prices: vec![Money::from_minor_units(6_500)],
        mode: alm_core::confirmation::PaymentMode::Cash,
    };
    let refused = trial.send(&alm_sync::Intent::PostSale(stale)).unwrap_err();
    assert!(refused.contains("review again"), "{refused}");
    // Posted from the refreshed book, it posts at the current ₹66.
    trial.bill_post("10").unwrap();
    trial.refresh().unwrap();
    let (_, receipt) = trial.posted.current_sale(Role::Manager, untouched).unwrap();
    assert_eq!(receipt.total, Money::from_minor_units(6_600 + 149));
    for word in ["30", "cost", "buy"] {
        assert!(!refused.contains(word), "no cost in {refused}");
    }
}

#[test]
fn a_piece_line_with_no_mrp_needs_a_typed_rate_for_both_roles_and_walk_ins_pay_in_full() {
    let root = Root::new("dec039-nomrp");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    // The seeded Soda has no MRP.
    let soda = ProductId::new(2);
    for owner in [true, false] {
        trial.set_owner(owner).unwrap();
        trial.current = None;
        trial.render("bill").unwrap();
        trial.bill_add(soda, NonZeroU32::MIN).unwrap();
        trial
            .bill_line(&row("1", "3", "Piece", "", "unit"))
            .unwrap();
        let html = trial.render("bill").unwrap();
        assert!(html.contains(PIECE_RATE_REQUIRED), "{owner}: {html}");
        assert_eq!(
            trial.bill_header(Header::new(
                "batch1-customer",
                DATE,
                None,
                HeaderIntent::Save
            )),
            Err(PIECE_RATE_REQUIRED.to_owned()),
            "{owner}: a blank default is refused"
        );
        apply(&mut trial, &row("1", "3", "Piece", "6", "rate"));
        trial
            .bill_header(Header::new(
                "batch1-customer",
                DATE,
                None,
                HeaderIntent::Save,
            ))
            .unwrap();
    }
    // A Manager's walk-in with a typed Piece rate, still paid in full.
    let walk_in = bill(
        &mut trial,
        soda,
        crate::views::WALK_IN_CHOICE,
        &row("1", "2", "Piece", "7", "rate"),
    );
    let total = trial.walk_in_total().unwrap();
    // The Soda's Pcs/Packet is 1, so each piece is a packet of loading.
    assert_eq!(total, Money::from_minor_units(1_400 + 2 * 149));
    assert_eq!(trial.bill_post("5"), Err(WALK_IN_PAID_IN_FULL.to_owned()));
    trial.bill_post(&total.to_rupee_text()).unwrap();
    trial.refresh().unwrap();
    assert!(trial.posted.current_sale(Role::Manager, walk_in).is_ok());
    let manager = trial.projected().unwrap().snapshot;
    assert!(
        manager.owner.is_none(),
        "a Manager pull holds no Owner costs"
    );
    let book = &manager.manager.unwrap().book;
    let sale = book.sales.iter().find(|s| s.draft == walk_in).unwrap();
    assert!(sale.lines[0].piece && sale.cost.is_none() && sale.allocations.is_empty());
}

#[test]
fn a_piece_line_beside_a_crate_posts_for_a_manager_and_survives_restart() {
    let root = Root::new("dec039-mixed");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = six_pack(&mut trial);
    trial.crate_form = Some(crate::views::CrateForm {
        rows: vec![(String::new(), String::new(), String::new())],
        ..Default::default()
    });
    trial
        .crate_submit(map(&[
            ("name", "Soda Case"),
            ("price", "90"),
            ("product_0", "2"),
            ("qty_0", "1"),
            ("unit_0", "Case"),
            ("intent", "save"),
        ]))
        .unwrap();
    let template = trial
        .projected()
        .unwrap()
        .snapshot
        .crates
        .iter()
        .find(|c| c.name == "Soda Case")
        .unwrap()
        .id;
    trial.set_owner(false).unwrap();
    trial.current = None;
    trial.render("bill").unwrap();
    trial.bill_add(id, NonZeroU32::MIN).unwrap();
    apply(&mut trial, &row("1", "3", "Piece", "9", "rate"));
    trial.bill_crate_add(template, NonZeroU32::MIN).unwrap();
    trial
        .bill_header(Header::new(
            "batch1-customer",
            DATE,
            None,
            HeaderIntent::Save,
        ))
        .unwrap();
    let draft = trial.current.as_ref().unwrap().0.id();
    drop(trial);
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.set_owner(false).unwrap();
    trial.bill_open(draft).unwrap();
    let saved = trial.current.as_ref().unwrap().0.clone();
    assert_eq!(saved.lines()[0].unit(), SaleUnit::Piece);
    assert_eq!(saved.lines()[0].rate(), Some(Money::from_minor_units(900)));
    assert_eq!(saved.crate_rows().len(), 1);
    trial.bill_post("10").unwrap();
    assert_eq!(pieces(&mut trial, id), 27);
}

/// The HTML's bill starts at `paid: 0` (`newDraft`), so an ordinary bill never starts with money
/// received, and reviewing it again uses the reviewed terms, not the starting ones.
#[test]
fn owner_review_starts_unpaid_and_keeps_the_reviewed_date_and_amount() {
    let root = Root::new("owner-review-paid");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = six_pack(&mut trial);
    let packet = row("1", "1", "Packet", "", "unit");
    let first = bill(&mut trial, id, "batch1-customer", &packet);
    let boxes = |trial: &mut Trial| {
        let html = trial.render("review").unwrap();
        let form = html.split(r#"data-action="sale_prepare""#).nth(1).unwrap();
        let value = |name: &str| {
            let input = form.split(&format!(r#"name="{name}""#)).nth(1).unwrap();
            let start = input.find(r#"value=""#).unwrap() + 7;
            input[start..start + input[start..].find('"').unwrap()].to_owned()
        };
        (value("date"), value("paid"))
    };
    assert_eq!(boxes(&mut trial), (DATE.to_owned(), "0".to_owned()));

    trial
        .sale_prepare(&crate::billing::Terms {
            date: "2025-04-29".into(),
            paid: "35.50".into(),
            mode: String::new(),
        })
        .unwrap();
    assert_eq!(
        boxes(&mut trial),
        ("2025-04-29".to_owned(), "35.50".to_owned())
    );

    bill(&mut trial, id, "batch1-customer", &packet);
    assert_eq!(
        boxes(&mut trial),
        (DATE.to_owned(), "0".to_owned()),
        "another bill does not take over the first one's payment"
    );
    trial.bill_open(first).unwrap();
    assert_eq!(boxes(&mut trial), (DATE.to_owned(), "0".to_owned()));
}

/// Review 7, point 3: `mrpSavings` (L4339) opens a crate into its items, each at the MRP and
/// pack it was sold with: 2 crates of one six-pack at ₹12.50 a bottle are worth ₹150 at MRP,
/// so 2 crates at ₹60 save ₹30; the picture says so. A crate with an item that has no MRP
/// saves nothing.
#[test]
fn a_crate_saves_on_mrp_what_its_items_would_have_cost() {
    let root = Root::new("dec039-crate-mrp");
    let mut trial = Trial::open(&root.0, Some(crate::billing_tests::day())).unwrap();
    trial.set_owner(true).unwrap();
    let id = six_pack(&mut trial);
    let saved = |trial: &mut Trial, components: Vec<(u64, u32, bool)>, name: &str| {
        trial
            .send(&alm_sync::Intent::SaveCrate(alm_sync::CrateTerms {
                id: None,
                name: name.into(),
                price: Money::from_minor_units(6_000),
                components,
            }))
            .unwrap();
        let template = trial
            .bill_crates()
            .into_iter()
            .find(|(_, crate_name)| crate_name == name)
            .unwrap()
            .0;
        crate::bill_entry::crate_row::sell_on_new_bill(
            trial,
            template,
            "batch1-customer",
            2,
            DATE,
            "0",
        )
        .unwrap();
        let draft = trial
            .projected()
            .unwrap()
            .snapshot
            .sales
            .iter()
            .max_by_key(|sale| sale.invoice)
            .unwrap()
            .draft_id;
        let (_, image) = trial.bill_image(draft).unwrap();
        image
            .ops
            .iter()
            .filter_map(|op| match op {
                alm_core::confirmation::bill_image::DrawOp::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let texts = saved(&mut trial, vec![(id.value(), 1, false)], "Six-pack crate");
    assert!(
        texts.iter().any(|text| text == "You saved ₹30 on MRP!"),
        "{texts:?}"
    );
    let plain = trial.posted.next_product_id(Role::Owner).unwrap();
    trial.products.form = Some(
        trial
            .posted
            .begin_product_entry(Role::Owner, plain)
            .unwrap(),
    );
    trial
        .product_save(&crate::products::Form {
            item: "Synthetic Plain".into(),
            ..form("1", "")
        })
        .unwrap();
    let texts = saved(
        &mut trial,
        vec![(id.value(), 1, false), (plain.value(), 1, false)],
        "Mixed crate",
    );
    assert!(
        !texts.iter().any(|text| text.contains("You saved")),
        "{texts:?}"
    );
}
