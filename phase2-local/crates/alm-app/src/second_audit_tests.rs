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

pub(crate) fn profile(trial: &mut Trial) {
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

/// The tests' shop as the Owner saved it, for what prints or sends its name.
pub(crate) fn synthetic_shop(trial: &mut Trial) {
    let profile = alm_core::synthetic_read_model::BusinessProfile {
        name: crate::SELLER.name.into(),
        address: crate::SELLER.address.into(),
        gstin: crate::SELLER.gstin.into(),
        ..Default::default()
    };
    trial
        .shop
        .save_business_profile(Role::Owner, &profile, 1, "test")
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

/// Review 2, points 1 and 2: Enter in Add or Edit Customer, either role's, and in Receive Payment
/// presses the disabled first button, never Delete or Save Payment (editCustomer and
/// openPaymentModal have no form: L7211-7318, L5860-5965). Going to another screen drops these
/// dialogs, so none opens again, emptied, when its screen is next drawn.
#[test]
fn enter_in_a_customer_form_or_receive_payment_presses_nothing_and_leaving_drops_them() {
    let root = Root::new("audit-enter-dialogs");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let starts_disabled = |html: &str, action: &str| {
        let at = html
            .find(&format!(r#"<form data-action="{action}""#))
            .unwrap_or_else(|| panic!("{action}: {html}"));
        let form = &html[at..];
        let body = &form[form.find('>').unwrap() + 1..];
        assert!(body.starts_with(DEFAULT_SUBMIT), "{action}: {form}");
    };
    for owner in [true, false] {
        trial.set_owner(owner).unwrap();
        for id in ["new", "batch1-customer"] {
            trial.customer_edit(id).unwrap();
            starts_disabled(&trial.render("customers").unwrap(), "customer_save");
        }
        trial.customers.form = None;
        trial.receipt_open("counter", None).unwrap();
        starts_disabled(&trial.render("counter").unwrap(), "receipt_save");
    }

    trial.set_owner(true).unwrap();
    trial.receipt_open("counter", None).unwrap();
    trial.customer_edit("batch1-customer").unwrap();
    trial.customers.delete = Some("batch1-customer".into());
    trial.bill_question = Some(crate::bill_entry::question::BillQuestion {
        from: "counter",
        next: crate::bill_entry::question::Next::Fresh(None),
    });
    let state = std::sync::Mutex::new(trial);
    crate::commands::screen(
        crate::ipc::State::for_test(&state, "screen").unwrap(),
        "sales".into(),
    )
    .unwrap();
    let trial = state.lock().unwrap();
    assert!(trial.payment_dialog.is_none() && trial.bill_question.is_none());
    assert!(trial.customers.form.is_none() && trial.customers.delete.is_none());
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
        .po_form_save_as("Synthetic Wholesale", "2025-04-30", "")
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
    // Named as the HTML names its print window, with the way back; the window's own page rules
    // stay out of the app's page.
    let title = format!("Order-PO-{number:03}-Synthetic Wholesale");
    assert!(html.contains(&format!(r#"data-action="print" data-title="{title}""#)));
    assert!(html.contains(r#"data-action="screen" data-tab="purchases">Close</button>"#));
    assert!(
        !html.contains("@page") && !html.contains("<title>"),
        "{html}"
    );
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

/// L4282-4286, L4462: shop details not filled in stay blank on every page, picture, message and
/// backup; no other shop's stand in their place.
#[test]
fn blank_shop_details_stay_blank_on_all_that_is_printed_or_sent() {
    let root = Root::new("audit-blank-shop");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let bill = owner_bill(&mut trial);
    trial
        .order_add_line(&crate::order::Line {
            product: "1".into(),
            qty: "3".into(),
        })
        .unwrap();
    trial.order_checkout().unwrap();
    trial
        .po_form_save_as("Synthetic Wholesale", "2025-04-30", "")
        .unwrap();
    let backup = trial.backup_create().unwrap();
    let backup = std::fs::read_to_string(trial.backup_dir().join(&backup)).unwrap();
    let gst = trial.gst_invoice_html(crate::TRIAL_BILL).unwrap();
    let (_, order) = trial.po_print(1).unwrap();
    let mut out = vec![backup, gst, order, trial.po_whatsapp_url(1).unwrap()];
    out.push(trial.po_image_file(1).unwrap().text.unwrap());
    for owner in [true, false] {
        trial.set_owner(owner).unwrap();
        for tab in ["ratelist", "rateprint", "counter"] {
            out.push(trial.render(tab).unwrap());
        }
        let text = trial.rate_copy_text().unwrap();
        assert!(text.starts_with("* — Rate List*\n"), "{text}");
        let words = trial.bill_share_words(bill).unwrap().1;
        assert_eq!(words, " — Estimate #1");
        let message = trial.bill_whatsapp_url(bill).unwrap();
        assert!(message.contains("?text=**%0A%0A---"), "{message}");
        let estimate = trial.estimate_html(bill).unwrap();
        assert!(
            estimate.contains(r#"color:#1d4ed8"></div>"#),
            "the shop's own line, empty: {estimate}"
        );
        out.extend([text, words, message, estimate]);
    }
    // In a link the blanks between the words are written out.
    for text in out {
        let text = text.replace("%20", " ");
        for other in [
            "ALM Enterprises",
            crate::SELLER.address,
            crate::SELLER.gstin,
        ] {
            assert!(!text.contains(other), "{other}: {text}");
        }
    }

    // What is filled in is used, the rest stays blank.
    synthetic_shop(&mut trial);
    trial.set_owner(true).unwrap();
    let message = trial.bill_whatsapp_url(bill).unwrap();
    assert!(message.contains("?text=*ALM%20Enterprises%20(synthetic)*%0A%0A---"));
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

/// Edit Customer's Opening Balance box shows the opening as saved (`editCustomer` fills it,
/// L7241-7245), so a Save that changes nothing keeps it, and its date, as they were.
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
    trial.customer_edit("batch1-customer").unwrap();
    let html = trial.render("customers").unwrap();
    assert!(
        html.contains(r#"name="opening" inputmode="decimal" value="-125.5""#),
        "{html}"
    );
    let form = trial.customers.form.clone().unwrap();
    trial
        .customer_save(crate::customers::Contact {
            id: "batch1-customer".into(),
            name: form.name,
            mobile: form.mobile,
            addr1: form.addr1,
            addr2: form.addr2,
            gstin: form.gstin,
            opening: form.opening,
            intent: "save".into(),
        })
        .unwrap();
    let ledger = trial
        .posted
        .customer_ledger_with_opening(
            Role::Owner,
            &alm_core::DraftCustomerId::new("batch1-customer".into()),
        )
        .unwrap();
    let opening = &ledger.entries[0];
    assert_eq!(
        opening.kind,
        alm_core::confirmation::OpeningLedgerKind::Opening
    );
    assert_eq!(opening.date, Some("2025-04-01".parse().unwrap()));
    assert_eq!(
        opening.debit.minor_units() - opening.credit.minor_units(),
        -12_550
    );
}
