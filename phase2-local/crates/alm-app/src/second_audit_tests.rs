//! Small fixes from the second HTML comparison (docs/RESULTS.md "HTML comparison, second
//! pass"): each test names the HTML behaviour it restores.
use std::num::NonZeroU32;

use alm_core::{ProductId, Role};

use crate::Trial;
use crate::bill_entry::{Header, HeaderIntent};
use crate::billing::Terms;
use crate::billing_tests::day;
use crate::screen_tests::Root;

const DEFAULT_SUBMIT: &str =
    r#"<button type="submit" disabled hidden aria-hidden="true" tabindex="-1"></button>"#;

fn profile(trial: &mut Trial) {
    trial
        .settings_profile(
            &crate::settings::Profile {
                name: "Shiv Cold Drinks".into(),
                tagline: "Chilled every day".into(),
                mobile: "9000000002".into(),
                address: "Shop 7, Synthetic Chowk".into(),
                gstin: "09ZZZZZ9999Z1Z9".into(),
                fssai: "12345678901234".into(),
                reorder: "5".into(),
                ..Default::default()
            },
            1,
        )
        .unwrap();
}

fn owner_bill(trial: &mut Trial) -> alm_core::DraftId {
    trial.current = None;
    trial.render("bill").unwrap();
    trial
        .bill_add(ProductId::new(1), NonZeroU32::new(2).unwrap())
        .unwrap();
    trial
        .bill_header(Header::new(
            "batch1-customer",
            "2025-04-30",
            None,
            HeaderIntent::Save,
        ))
        .unwrap();
    let id = trial.current.as_ref().unwrap().0.id();
    trial
        .sale_prepare(&Terms {
            date: "2025-04-30".into(),
            paid: "0".into(),
            mode: String::new(),
        })
        .unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    trial.sale_confirm(serial).unwrap();
    trial.refresh().unwrap();
    id
}

/// Enter in a Cash Book entry box does nothing (L8535-8661, no form): it no longer runs "Use
/// system figures" over the typed Cash, Paytm and PhonePe. The GST form's Enter adds no line.
#[test]
fn enter_in_the_cash_book_entry_and_the_gst_form_presses_nothing() {
    let root = Root::new("audit-enter");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.cash_form = Some((
        alm_core::confirmation::manual_cashbook::ManualCashBookDraft::new(
            Some(day()),
            alm_core::confirmation::manual_cashbook::CashBookAmounts::ZERO,
        ),
        None,
    ));
    let html = trial.render("expenses").unwrap();
    assert!(html.contains(&format!(r#"data-target="cash-system">{DEFAULT_SUBMIT}"#)));
    trial.cash_form = None;
    trial.gst_form = Some(alm_core::confirmation::GstBillFields::default());
    let html = trial.render("gstsales").unwrap();
    assert!(
        html.contains(&format!(r#"data-target="gst-lines">{DEFAULT_SUBMIT}"#)),
        "{html}"
    );
}

/// Confirm sale leaves New Bill fresh behind the saved bill (`DRAFT = null`, L3980), and the
/// saved bill and a purchase order print have their own page titles.
#[test]
fn confirming_a_sale_starts_new_bill_afresh_and_print_pages_are_titled() {
    let root = Root::new("audit-confirm");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    owner_bill(&mut trial);
    assert!(trial.current.is_none(), "the posted draft is not left open");
    let html = trial.render("estimate").unwrap();
    assert!(html.contains(r#"data-title="Estimate""#), "{html}");
}

/// The rate list and purchase order print pages offer Print and Save PDF only (the HTML's
/// have no Share, which shared a GST invoice); their headers, the rate list's text and the
/// GST invoice's seller come from Settings' Business Profile (`DB.meta`).
#[test]
fn print_pages_share_nothing_else_and_use_the_business_profile() {
    let root = Root::new("audit-print");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    profile(&mut trial);
    let html = trial.render("rateprint").unwrap();
    assert!(!html.contains(r#"data-action="share""#), "{html}");
    assert!(html.contains("Shiv Cold Drinks") && html.contains("Chilled every day"));
    assert!(
        !html.contains("Synthetic Market Road"),
        "the synthetic address is gone"
    );
    assert!(trial.rate_copy_text().unwrap().contains("Shiv Cold Drinks"));

    trial
        .order_add_line(&crate::order::Line {
            product: "1".into(),
            qty: "3".into(),
        })
        .unwrap();
    trial.order_checkout().unwrap();
    trial
        .order_po(&crate::order::Po {
            supplier: "Synthetic Wholesale".into(),
            date: "2025-04-30".into(),
            note: String::new(),
            paste: String::new(),
            intent: "save".into(),
        })
        .unwrap();
    let number = trial
        .posted
        .purchase_order_list(Role::Owner)
        .unwrap()
        .rows
        .iter()
        .map(|row| row.selection.number)
        .max()
        .unwrap();
    trial.print_view = Some(number.to_string());
    let html = trial.render("poprint").unwrap();
    assert!(!html.contains(r#"data-action="share""#));
    assert!(html.contains(r#"data-title="Purchase Order""#));
    assert!(html.contains("Shiv Cold Drinks") && html.contains("Shop 7, Synthetic Chowk"));
    assert!(html.contains("9000000002"), "{html}");

    let html = trial.render("gst").unwrap();
    assert!(
        html.contains(r#"data-action="share""#),
        "the GST invoice keeps its Share"
    );
    assert!(
        html.contains("Shiv Cold Drinks") && html.contains("09ZZZZZ9999Z1Z9"),
        "{html}"
    );
}

/// Purchases counts the suppliers on file: a deleted one is gone (`DB.suppliers.length`).
#[test]
fn a_deleted_supplier_is_not_counted_on_purchases() {
    let root = Root::new("audit-suppliers");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let count = |trial: &Trial| {
        trial
            .posted
            .purchase_order_list(Role::Owner)
            .unwrap()
            .suppliers
    };
    let before = count(&trial);
    let id = trial
        .posted
        .supplier_book(Role::Owner)
        .unwrap()
        .first()
        .unwrap()
        .id
        .index()
        .to_string();
    trial.supplier_delete(&id).unwrap();
    trial.refresh().unwrap();
    assert_eq!(count(&trial), before - 1);
}

/// The ledger's Opening Balance box shows the opening as saved (`editCustomer` fills it,
/// L7226), so a Save that changes nothing keeps it instead of clearing it.
#[test]
fn the_opening_balance_box_shows_the_saved_opening() {
    let root = Root::new("audit-opening");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    crate::customers::save_opening(
        &mut trial,
        crate::customers::Opening {
            customer: "batch1-customer".into(),
            amount: "-125.50".into(),
            date: "2025-04-01".into(),
        },
    )
    .unwrap();
    trial.customers.open = Some("batch1-customer".into());
    let html = trial.render("customers").unwrap();
    assert!(
        html.contains(r#"name="amount" inputmode="decimal" placeholder="0" value="-125.50""#),
        "{html}"
    );
    assert!(html.contains(r#"name="date" value="2025-04-01""#));
}
