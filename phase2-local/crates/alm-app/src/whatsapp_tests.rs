//! WhatsApp as the HTML opens it (`waReminder` L5846, `waText` L4459, `waInvoice` L4768, `waPO`
//! L6806) and the saved bill after posting (`showInvoice` L4360). Each test checks the exact link
//! Rust gives the page; nothing is opened.
use std::num::NonZeroU32;

use alm_core::confirmation::owner_billing::CustomerContact;
use alm_core::{DraftId, Money, ProductId, Role};
use alm_sync::{Intent, PurchaseLineTerms, PurchaseOrderTerms};

use crate::Trial;
use crate::bill_entry::{Header, HeaderIntent};
use crate::billing::Terms;
use crate::billing_tests::day;
use crate::screen_tests::Root;

const CUSTOMER: &str = "batch1-customer";

fn mobile(trial: &mut Trial, mobile: &str) {
    trial
        .send(&Intent::SaveCustomer(CustomerContact {
            id: Some(CUSTOMER.into()),
            name: "Synthetic Customer".into(),
            mobile: mobile.into(),
            addr1: String::new(),
            addr2: String::new(),
            ..Default::default()
        }))
        .unwrap();
}

/// The Owner reviews and confirms 2 Synthetic Lime (₹120.50) for the Synthetic Customer.
fn post(trial: &mut Trial, paid: &str) -> DraftId {
    trial.current = None;
    trial.render("bill").unwrap();
    trial
        .bill_add(ProductId::new(1), NonZeroU32::new(2).unwrap())
        .unwrap();
    trial
        .bill_header(Header::new(
            CUSTOMER,
            "2025-04-30",
            None,
            HeaderIntent::Save,
        ))
        .unwrap();
    let id = trial.current.as_ref().unwrap().0.id();
    trial
        .sale_prepare(&Terms {
            date: "2025-04-30".into(),
            paid: paid.into(),
            mode: String::new(),
        })
        .unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    trial.sale_confirm(serial).unwrap();
    trial.refresh().unwrap();
    id
}

#[test]
fn reminders_go_to_the_customer_from_customers_the_ledger_and_the_dashboard() {
    let root = Root::new("wa-reminders");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    crate::second_audit_tests::synthetic_shop(&mut trial);
    post(&mut trial, "0");
    mobile(&mut trial, "");
    let html = trial.render("customers").unwrap();
    assert!(
        !html.contains(&format!(
            r#"data-command="customer_reminder_url" data-id="{CUSTOMER}""#
        )),
        "no Remind without a mobile"
    );
    // A mobile without ten digits shows Remind, which warns as the HTML does and opens nothing.
    mobile(&mut trial, "12345");
    assert!(
        trial
            .render("customers")
            .unwrap()
            .contains("Remind</button>")
    );
    assert_eq!(
        trial.customer_reminder_url(CUSTOMER),
        Err("No valid mobile for Synthetic Customer".into())
    );
    mobile(&mut trial, "+91 98765-43210");
    let expected = "https://wa.me/919876543210?text=Dear%20Synthetic%20Customer%2C%0AThis%20is%20a%20gentle%20reminder%20from%20*ALM%20Enterprises%20(synthetic)*.%0AYour%20pending%20balance%20is%20*%E2%82%B9241*.%0AKindly%20clear%20at%20your%20convenience.%20Thank%20you!%20%F0%9F%99%8F";
    assert_eq!(trial.customer_reminder_url(CUSTOMER).unwrap(), expected);

    let remind = format!(
        r#"data-action="open_url" data-command="customer_reminder_url" data-id="{CUSTOMER}""#
    );
    let html = trial.render("customers").unwrap();
    assert!(
        html.contains(&format!(
            r#"<button class="btn sm wa" type="button" {remind} aria-label="Remind Synthetic Customer">Remind</button>"#
        )),
        "{html}"
    );
    trial.customers.open = Some(CUSTOMER.into());
    let html = trial.render("customers").unwrap();
    assert!(html.contains(&format!(
        r#"<button class="btn wa sm" type="button" {remind}>💬 Send Reminder</button>"#
    )));
    trial.customers.open = None;

    let html = trial.render("dashboard").unwrap();
    assert!(html.contains(&format!(
        r#"<button class="btn wa sm" type="button" {remind}>WA</button>"#
    )));
    trial.dash_detail = crate::views::DashDetail::parse("receivables");
    let html = trial.render("dashboard").unwrap();
    assert!(
        html.contains(r#"aria-label="Udhaar — full list""#),
        "{html}"
    );
    assert!(html.contains(r#"<th>Customer</th><th>Mobile</th><th>Last payment</th><th class="num">Balance</th><th class="num">Actions</th>"#));
    assert!(html.contains(r#"<td class="muted">+91 98765-43210</td><td class="muted">never</td><td class="num" style="font-weight:800"><span class="neg">₹241</span></td>"#), "{html}");
    assert!(html.contains("Total udhaar ₹"));
    trial.dash_detail = crate::views::DashDetail::parse("d15");
    let html = trial.render("dashboard").unwrap();
    assert!(
        html.contains(r#"aria-label="Udhaar — 0–15 days""#),
        "{html}"
    );
    assert!(html.contains("Every unpaid amount that has been outstanding 0–15 days."));
    assert!(html.contains(r#"<th>Customer</th><th>Mobile</th><th>From</th><th>Dated</th><th class="num">Age</th><th class="num">Amount</th><th class="num">Remind</th>"#));
    assert!(html.contains(&remind));

    // A Manager reminds from Customers with the balance its book holds; no Dashboard.
    trial.dash_detail = None;
    trial.set_owner(false).unwrap();
    assert_eq!(trial.customer_reminder_url(CUSTOMER).unwrap(), expected);
    assert!(
        trial
            .render("customers")
            .unwrap()
            .contains("Remind</button>")
    );
    assert!(
        !trial
            .render("dashboard")
            .unwrap()
            .contains("customer_reminder_url")
    );

    // Paid up: no Remind.
    trial.set_owner(true).unwrap();
    trial
        .send(&Intent::RecordReceipt {
            customer: CUSTOMER.into(),
            date: day(),
            amount: Money::from_minor_units(24_100),
            online: false,
            note: String::new(),
        })
        .unwrap();
    assert!(
        !trial
            .render("customers")
            .unwrap()
            .contains("Remind</button>")
    );
}

#[test]
fn a_bill_goes_to_its_customer_as_text_beside_the_image_and_opens_after_posting() {
    let root = Root::new("wa-bill");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    crate::second_audit_tests::synthetic_shop(&mut trial);
    mobile(&mut trial, "9876543210");
    let id = post(&mut trial, "41");
    // The saved bill opens straight after posting, with Next Bill.
    assert_eq!(trial.print_view.as_deref(), Some(id.to_string().as_str()));
    let html = trial.render("estimate").unwrap();
    for control in [
        r#"<button class="btn" type="button" data-action="invoice_close">Close</button>"#,
        r#"data-action="print" data-title="Estimate-1-Synthetic Customer">🖨️ Print</button>"#,
        r#"data-action="print" data-title="Estimate-1-Synthetic Customer">📄 Save PDF</button>"#,
        r#"<button class="btn wa" type="button" data-action="share_file" data-command="bill_image_share" data-id=""#,
        r#"data-chat="bill_chat_url" data-fallback="bill_whatsapp_url">💬 WhatsApp</button>"#,
        r#"data-command="bill_image_share" data-id=""#,
        r#"<button class="btn primary" type="button" data-action="bill_fresh">＋ Next Bill</button>"#,
        r#"<div id="printable">"#,
    ] {
        assert!(html.contains(control), "{control}\n{html}");
    }
    // waInvoice shares the picture; when it can only save it, the customer's chat opens.
    assert_eq!(
        trial.bill_chat_url(id).unwrap(),
        "https://wa.me/919876543210"
    );
    let url = trial.bill_whatsapp_url(id).unwrap();
    let text = "*ALM Enterprises (synthetic)*\n\n----------------------\n*Estimate #1*  (30-Apr-2025)\nParty: Synthetic Customer\n\nSynthetic Lime  ×2 = ₹241\nLoading/Delivery: ₹0\n----------------------\n*Bill Amount: ₹241*\nPaid: ₹41\n*Balance Due: ₹200*\n\nThank you! 🙏";
    let mut expected = String::from("https://wa.me/919876543210?text=");
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            expected.push(char::from(byte));
        } else {
            expected.push_str(&format!("%{byte:02X}"));
        }
    }
    assert_eq!(url, expected);

    // Sales: View, Edit, WA and Cancel, as the HTML's row (L6142-6161); the image is in the bill.
    // Close goes back where it came from.
    let sales = trial.render("sales").unwrap();
    assert!(sales.contains(&format!(
        r#"<button class="btn sm" data-action="print_open" data-q="estimate" data-id="{id}" data-from="sales">View</button> <button class="btn sm" data-action="sale_edit_open" data-id="{id}">✎ Edit</button> <button class="btn sm wa" type="button" data-action="share_file" data-command="bill_image_share" data-id="{id}" data-chat="bill_chat_url" data-fallback="bill_whatsapp_url">WA</button> <button class="btn sm danger" data-action="sale_cancel_open" data-id="{id}">🚫 Cancel</button></td>"#
    )), "{sales}");
    trial.print_view = Some(id.to_string());
    trial.invoice_fresh = false;
    let html = trial.render("estimate").unwrap();
    assert!(!html.contains("Next Bill"));
    // Balance to print, for a customer with a running balance.
    assert!(html.contains("Balance to print:"), "{html}");
    assert!(
        html.contains("What they owed on 30-Apr-2025 — ₹200"),
        "{html}"
    );

    // A walk-in has no mobile: the text goes to a chat the person picks, as in the HTML.
    crate::walk_in_tests::walk_in_bill(&mut trial, 1);
    let walk_in = trial.current.as_ref().unwrap().0.id();
    let total = trial.walk_in_total().unwrap();
    trial
        .sale_prepare(&Terms {
            date: "2025-04-30".into(),
            paid: total.to_rupee_text(),
            mode: String::new(),
        })
        .unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    trial.sale_confirm(serial).unwrap();
    assert!(
        trial
            .bill_whatsapp_url(walk_in)
            .unwrap()
            .starts_with("https://wa.me/?text=*ALM%20Enterprises")
    );
    assert_eq!(trial.bill_chat_url(walk_in).unwrap(), "", "no chat to open");

    // A Manager shares bills too (DEC-034), and its own post opens the saved bill.
    trial.set_owner(false).unwrap();
    assert_eq!(trial.bill_whatsapp_url(id).unwrap(), expected);
    crate::walk_in_tests::walk_in_bill(&mut trial, 1);
    let total = trial.walk_in_total().unwrap();
    trial.bill_post(&total.to_rupee_text()).unwrap();
    assert!(trial.invoice_fresh);
    let html = trial.render("estimate").unwrap();
    assert!(html.contains("＋ Next Bill"));
    assert!(
        !html.contains("Balance to print:"),
        "a walk-in has no running balance"
    );
}

/// E6 (`waPO` L6806): the order goes as its picture; the supplier's chat opens beside a saved
/// one, and the text is for when no picture can be made.
#[test]
fn a_purchase_order_goes_to_its_supplier_as_a_picture_or_the_html_text() {
    let root = Root::new("wa-po");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    crate::second_audit_tests::synthetic_shop(&mut trial);
    let order = |trial: &mut Trial, supplier: &str| {
        trial
            .send(&Intent::SavePurchaseOrder(PurchaseOrderTerms {
                supplier: Some((None, supplier.into())),
                date: Some(day()),
                note: String::new(),
                lines: vec![PurchaseLineTerms {
                    product: Some(2),
                    item: "Synthetic Soda".into(),
                    ordered: 1_200.into(),
                    rate: Money::from_minor_units(3_600),
                }],
            }))
            .unwrap();
    };
    order(&mut trial, "Synthetic Depot");
    let number = trial.posted.purchase_order_list(Role::Owner).unwrap().rows[0]
        .selection
        .number;
    // Inside View, as in the HTML (L6903-6910).
    assert!(!trial.render("purchases").unwrap().contains("WhatsApp"));
    trial.po_view_open(number - 1).unwrap();
    let html = trial.render("purchases").unwrap();
    assert!(html.contains(&format!(
        r#"<button class="btn wa" type="button" data-action="share_file" data-command="po_image_share" data-id="{number}" data-chat="po_chat_url" data-fallback="po_whatsapp_url" data-saved="Order image saved">💬 WhatsApp</button>"#
    )), "{html}");
    let file = trial.po_image_file(number).unwrap();
    assert_eq!(
        (
            file.name.as_str(),
            file.mime,
            file.title.as_deref(),
            file.text.as_deref()
        ),
        (
            "Order-PO-001.png",
            "image/png",
            Some("Order PO-001"),
            Some("ALM Enterprises (synthetic) — order PO-001")
        )
    );
    assert_eq!(&file.bytes[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(trial.po_chat_url(number).unwrap(), "", "no chat to open");
    let text = "https://wa.me/?text=*Order%20%E2%80%94%20ALM%20Enterprises%20(synthetic)*%20(30-Apr-2025)%0A%0ASynthetic%20Soda%20%E2%80%94%201%2C200%20cases%0A";
    assert_eq!(
        trial.po_whatsapp_url(number).unwrap(),
        text,
        "no mobile: no number"
    );

    let depot = trial
        .posted
        .purchase_suppliers(Role::Owner)
        .unwrap()
        .iter()
        .find(|s| s.name == "Synthetic Depot")
        .unwrap()
        .id
        .index();
    trial
        .send(&Intent::EditSupplier {
            id: depot as u64,
            name: "Synthetic Depot".into(),
            mobile: "09876543210".into(),
            note: String::new(),
        })
        .unwrap();
    assert_eq!(
        trial.po_whatsapp_url(number).unwrap(),
        text.replace("wa.me/?", "wa.me/919876543210?")
    );
    assert_eq!(
        trial.po_chat_url(number).unwrap(),
        "https://wa.me/919876543210"
    );

    // The shop's details on the picture are those on the page, the text and the words beside it.
    crate::second_audit_tests::profile(&mut trial);
    let file = trial.po_image_file(number).unwrap();
    assert_eq!(
        file.text.as_deref(),
        Some("Shiv Cold Drinks — order PO-001")
    );
    assert!(
        (trial.po_whatsapp_url(number).unwrap()).contains("?text=*Order%20%E2%80%94%20Shiv%20Cold")
    );
    let (_, page) = trial.po_print(number).unwrap();
    let page = page_text(&page);
    let image = trial
        .po_output(number, |output| {
            (trial.posted)
                .purchase_order_image(output, &crate::image::measure)
                .map_err(|error| error.to_string())
        })
        .unwrap();
    for op in &image.ops {
        if let alm_core::confirmation::bill_image::DrawOp::Text { text, .. } = op {
            assert!(
                page.contains(text.trim()),
                "{text:?} is not on the page: {page}"
            );
        }
    }

    // Ordering is the Owner's (DEC-034), and an order that is gone has no picture.
    assert!(trial.po_image_file(number + 1).is_err());
    trial.set_owner(false).unwrap();
    trial.po_view_open(number - 1).unwrap();
    assert!(trial.po_image_file(number).is_err());
    assert!(trial.po_chat_url(number).is_err());
    assert!(trial.po_whatsapp_url(number).is_err());
    let html = trial.render("purchases").unwrap();
    assert!(
        !html.contains("po_image_share") && !html.contains("po_whatsapp_url"),
        "{html}"
    );
}

/// The connection drops after the authority took the bill: the device does not hold it yet, so
/// the screen it was posted from shows the posted message and says when the bill appears, for
/// Owner review, a Manager's Post and a crate bill's Post.
#[test]
fn a_bill_posted_while_the_connection_drops_says_it_posted_and_appears_later() {
    const LATER: &str = "The bill appears here when the connection is back.";
    let root = Root::new("posted-offline");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    // Owner review.
    trial.current = None;
    trial.render("bill").unwrap();
    trial
        .bill_add(ProductId::new(1), NonZeroU32::new(2).unwrap())
        .unwrap();
    trial
        .bill_header(Header::new(
            CUSTOMER,
            "2025-04-30",
            None,
            HeaderIntent::Save,
        ))
        .unwrap();
    trial
        .sale_prepare(&Terms {
            date: "2025-04-30".into(),
            paid: "0".into(),
            mode: String::new(),
        })
        .unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    trial.authority.fail_next_pulls(1_000);
    let invoice = trial.sale_confirm(serial).unwrap();
    let html = trial.after_post("sales").unwrap();
    assert!(!html.contains("Not found"), "{html}");
    // What the press did is a toast; that the bill is not listed yet stays on every page drawn
    // meanwhile.
    let toast = format!(
        r#"<template id="screen-toast" data-kind="good">Bill #{invoice} posted ✓</template>"#
    );
    assert!(html.contains(&toast), "{html}");
    assert!(html.contains(LATER));
    assert!(!trial.invoice_fresh && trial.print_view.is_none());
    for tab in ["sales", "stock"] {
        let html = trial.draw(tab).unwrap();
        assert!(!html.contains("screen-toast"), "{html}");
        assert!(html.contains(LATER), "{html}");
    }
    // Back online, Sales lists it and the line goes.
    trial.authority.fail_next_pulls(0);
    let html = trial.render("sales").unwrap();
    assert!(html.contains(&format!("<b>#{invoice}</b>")), "{html}");
    assert!(!html.contains(LATER), "{html}");

    // A Manager's Post.
    trial.set_owner(false).unwrap();
    crate::walk_in_tests::walk_in_bill(&mut trial, 1);
    let total = trial.walk_in_total().unwrap();
    trial.authority.fail_next_pulls(1_000);
    let invoice = trial.bill_post(&total.to_rupee_text()).unwrap();
    let html = trial.after_post("bill").unwrap();
    assert!(
        html.contains(&format!("Bill #{invoice} posted ✓")) && html.contains(LATER),
        "{html}"
    );
    trial.authority.fail_next_pulls(0);
    // Online, a post opens the saved bill.
    crate::walk_in_tests::walk_in_bill(&mut trial, 1);
    let total = trial.walk_in_total().unwrap();
    trial.bill_post(&total.to_rupee_text()).unwrap();
    assert!(
        trial
            .after_post("bill")
            .unwrap()
            .contains("data-action=\"invoice_close\"")
    );
}

/// The saved bill's Close goes back to where it was opened (HTML `showInvoice` over the screen):
/// Counter, Dashboard, Customers (whose ledger it closes) or Sales; Edit Bill's Save Changes
/// opens it too (L4190-4194).
#[test]
fn the_saved_bill_opens_from_each_list_and_closes_back_to_it() {
    let root = Root::new("saved-bill-from");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = post(&mut trial, "0");
    let link = |from: &str| {
        format!(r#"data-action="print_open" data-q="estimate" data-id="{id}" data-from="{from}""#)
    };
    assert!(trial.render("counter").unwrap().contains(&link("counter")));
    assert!(trial.render("sales").unwrap().contains(&format!(
        r#"<td><button class="list-link" type="button" {}>Synthetic Customer</button></td>"#,
        link("sales")
    )));
    trial.customers.open = Some(CUSTOMER.into());
    assert!(
        trial
            .render("customers")
            .unwrap()
            .contains(&link("customers"))
    );
    trial.dash_detail = crate::views::DashDetail::parse("d15");
    assert!(
        trial
            .render("dashboard")
            .unwrap()
            .contains(&link("dashboard"))
    );
    trial.dash_detail = None;
    for from in ["counter", "dashboard", "customers", "sales"] {
        trial.print_view = Some(id.to_string());
        trial.invoice_fresh = false;
        trial.invoice_from = match from {
            "counter" => Some("counter"),
            "dashboard" => Some("dashboard"),
            "customers" => Some("customers"),
            _ => Some("sales"),
        };
        assert_eq!(trial.invoice_close_tab(), from);
    }
    trial.invoice_from = None;
    assert_eq!(
        trial.invoice_close_tab(),
        "sales",
        "a bill opened from elsewhere"
    );
    trial.invoice_fresh = true;
    assert_eq!(
        trial.invoice_close_tab(),
        "bill",
        "after posting: the fresh New Bill"
    );
    trial.invoice_fresh = false;

    // Save Changes opens the saved bill, without Next Bill.
    trial.sale_edit_open(id).unwrap();
    trial
        .sale_edit_save(
            [
                ("id", id.to_string()),
                ("qty_0", "3".into()),
                ("rate_0", "120.50".into()),
            ]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect(),
        )
        .unwrap();
    let html = trial.after_post("sales").unwrap();
    assert!(html.contains("data-action=\"invoice_close\""), "{html}");
    assert!(!html.contains("Next Bill"));
    assert_eq!(trial.invoice_close_tab(), "sales");
}

/// The HTML's balances are whole rupees (`custBalance`, `custBalanceMap` round, L1125, L1172):
/// ₹240.50 due asks for ₹241, and ₹0.30 due is no udhaar at all.
#[test]
fn reminders_and_the_udhaar_list_use_whole_rupees() {
    let root = Root::new("wa-rounded");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    mobile(&mut trial, "9876543210");
    post(&mut trial, "0.50");
    let url = trial.customer_reminder_url(CUSTOMER).unwrap();
    assert!(url.contains("balance%20is%20*%E2%82%B9241*."), "{url}");
    trial
        .send(&Intent::RecordReceipt {
            customer: CUSTOMER.into(),
            date: day(),
            amount: Money::from_minor_units(24_020),
            online: false,
            note: String::new(),
        })
        .unwrap();
    // ₹0.30 due rounds to ₹0: no Remind, no WA and not in the udhaar list.
    let html = trial.render("customers").unwrap();
    assert!(
        !html.contains(&format!(
            r#"data-command="customer_reminder_url" data-id="{CUSTOMER}""#
        )),
        "{html}"
    );
    trial.customers.open = Some(CUSTOMER.into());
    assert!(!trial.render("customers").unwrap().contains("Send Reminder"));
    trial.customers.open = None;
    trial.dash_detail = crate::views::DashDetail::parse("receivables");
    let html = trial.render("dashboard").unwrap();
    assert!(
        !html.contains(&format!(
            r#"data-action="customer_open" data-id="{CUSTOMER}">Synthetic Customer</button></td>"#
        )),
        "{html}"
    );
}

/// Save Changes while the connection drops: the device still holds the bill as it was, so it
/// is not opened under "Bill #N saved ✓" (its Print and WhatsApp would send the old amounts).
#[test]
fn an_edit_saved_while_the_connection_drops_does_not_open_the_old_bill() {
    const LATER: &str = "The bill appears here when the connection is back.";
    let root = Root::new("edit-offline");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = post(&mut trial, "0");
    trial.sale_edit_open(id).unwrap();
    trial.authority.fail_next_pulls(1_000);
    trial
        .sale_edit_save(
            [
                ("id", id.to_string()),
                ("qty_0", "3".into()),
                ("rate_0", "120.50".into()),
            ]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect(),
        )
        .unwrap();
    let html = trial.after_post("sales").unwrap();
    assert!(!html.contains("data-action=\"invoice_close\""), "{html}");
    assert!(html.contains(LATER), "{html}");
    assert!(trial.print_view.is_none());
    // Back online, once refreshed the edited bill opens.
    trial.authority.fail_next_pulls(0);
    trial.refresh().unwrap();
    trial.open_bill_after(id, false, Some("sales"));
    let html = trial.after_post("sales").unwrap();
    assert!(html.contains("data-action=\"invoice_close\""), "{html}");
    assert!(html.contains("₹361.5<"), "the edited amount: {html}");
}

/// Review 3, point 2: a listed customer's other balances are whole rupees too (`custBalanceMap`,
/// `custBalance`): ₹0.30 due shows "—" in Sales (L6112-6115), "No old balance" on New Bill and
/// Edit Bill (L3510), no Old Balance line (L3916), the mobile in the customer lists (L3490),
/// and "₹0 due" in Receive Payment's list (L5881). New Balance stays exact.
#[test]
fn a_listed_customers_other_balances_are_whole_rupees() {
    let root = Root::new("whole-elsewhere");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    mobile(&mut trial, "9876543210");
    // ₹241 billed, ₹240.70 paid.
    post(&mut trial, "240.70");
    let sales = trial.render("sales").unwrap();
    assert!(sales.contains(r#"<td class="num " title="Customer's current balance (all bills &amp; payments)">—</td>"#), "{sales}");
    assert!(!sales.contains(">₹0</td>"));

    // New Bill for the customer: the note, the totals and the lists.
    trial.current = None;
    trial.render("bill").unwrap();
    trial
        .bill_add(ProductId::new(1), NonZeroU32::new(1).unwrap())
        .unwrap();
    trial
        .bill_header(Header::new(
            CUSTOMER,
            "2025-04-30",
            None,
            HeaderIntent::Save,
        ))
        .unwrap();
    let bill = trial.render("bill").unwrap();
    assert!(
        bill.contains("No old balance") && !bill.contains("Old balance:"),
        "{bill}"
    );
    let totals = trial.pay_live("0").unwrap();
    assert!(!totals.contains("Old Balance"), "{totals}");
    assert!(
        totals.contains("₹121"),
        "New Balance stays exact: ₹120.50 + ₹0.30: {totals}"
    );
    let options = trial.bill_customer_search("Synthetic Cus");
    assert!(
        options.contains("9876543210") && !options.contains("due ₹0"),
        "{options}"
    );
    let state = std::sync::Mutex::new(trial);
    let receive = crate::copy::receipt_customer_search(
        crate::ipc::State::for_test(&state, "receipt_customer_search").unwrap(),
        "Synthetic Cus".into(),
    )
    .unwrap();
    assert!(
        receive.contains("₹0 due") && !receive.contains("balance ₹"),
        "{receive}"
    );
    let mut trial = state.into_inner().unwrap();

    // Edit Bill of a second bill: its old balance (without this bill) is the ₹0.30.
    trial
        .bill_header(Header::new(
            CUSTOMER,
            "2025-04-30",
            None,
            HeaderIntent::Save,
        ))
        .unwrap();
    trial
        .sale_prepare(&Terms {
            date: "2025-04-30".into(),
            paid: "120.50".into(),
            mode: String::new(),
        })
        .unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    trial.sale_confirm(serial).unwrap();
    trial.refresh().unwrap();
    let second = trial.local_draft(2);
    trial.sale_edit_open(second).unwrap();
    let edit = trial.render("sales").unwrap();
    assert!(
        edit.contains("No old balance") && !edit.contains("Old balance:"),
        "{edit}"
    );
    trial.sale_edit_close();
    let options = trial.sale_edit_customer_search("Synthetic Cus");
    assert!(options.contains("9876543210"), "{options}");
}

/// Review 3, point 1 on this device's own authority: the bill keeps the pack it was sold with
/// through the product's first Pcs/Packet (the REST test runs the same against SQL).
#[test]
fn a_bill_sold_before_the_first_pcs_per_packet_keeps_its_pack() {
    let root = Root::new("as-sold-local");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    crate::rest_e2e::a_bill_sold_before_the_first_pcs_per_packet(&mut trial);
}

/// The page's text, without tags and with the entities `invoiceHTML` writes read back.
fn page_text(html: &str) -> String {
    let mut text = String::new();
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' => inside = false,
            c if !inside => text.push(c),
            _ => {}
        }
    }
    [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&times;", "×"),
        ("&#8377;", "₹"),
        ("&amp;", "&"),
    ]
    .iter()
    .fold(text, |text, (entity, character)| {
        text.replace(entity, character)
    })
}

/// C2 (L4235-4320): the saved bill, and so Print and Save PDF, is `invoiceHTML(s)` from the data
/// the shared picture is drawn from: the customer's mobile and address, the loading line with
/// its packets and rate, and the note. Every text of the picture but its MRP savings line (the
/// WhatsApp variant's alone) is on the page, for the Owner and a Manager.
#[test]
fn the_saved_bill_is_the_full_invoice_from_the_pictures_data_for_both_roles() {
    let root = Root::new("wa-full-invoice");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial
        .send(&Intent::SaveCustomer(CustomerContact {
            id: Some(CUSTOMER.into()),
            name: "Synthetic Customer".into(),
            mobile: "9876543210".into(),
            addr1: "Gate 2".into(),
            addr2: "Sadar".into(),
            ..Default::default()
        }))
        .unwrap();
    trial.current = None;
    trial.render("bill").unwrap();
    trial
        .bill_add(ProductId::new(1), NonZeroU32::new(2).unwrap())
        .unwrap();
    trial
        .bill_header(
            Header::new(CUSTOMER, "2025-04-30", Some("2"), HeaderIntent::Save)
                .noted("delivered by Ravi"),
        )
        .unwrap();
    let id = trial.current.as_ref().unwrap().0.id();
    trial
        .sale_prepare(&Terms {
            date: "2025-04-30".into(),
            paid: "41".into(),
            mode: String::new(),
        })
        .unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    trial.sale_confirm(serial).unwrap();
    trial.refresh().unwrap();
    for owner in [true, false] {
        trial.set_owner(owner).unwrap();
        trial.print_view = Some(id.to_string());
        let html = trial.render("estimate").unwrap();
        let (_, printable) = html
            .split_once(r#"<div id="printable"><div class="invoice""#)
            .unwrap_or_else(|| panic!("the invoice is the printable part: {html}"));
        for part in [
            r#"Bill To:</span> <b>Synthetic Customer</b> · <span style="font-weight:400">9876543210</span><div style="color:#000;font-size:12px;max-width:380px;overflow-wrap:break-word;word-break:normal">Gate 2, Sadar</div>"#,
            r#"<th style="padding:7px">Pcs/Pkt</th>"#,
            r#"Loading/Delivery <span style="font-size:11px">(2 pkt &times; &#8377;2/pkt)</span></td><td style="padding:3px 10px;text-align:right">₹4</td>"#,
            r#"Bill Amount</td><td style="padding:3px 10px;text-align:right;font-weight:700">₹245</td>"#,
            r#"<div style="font-size:11.5px;color:#000;margin-top:8px">Note: delivered by Ravi</div>"#,
        ] {
            assert!(
                printable.contains(part),
                "owner {owner}: {part}\n{printable}"
            );
        }
        let shown = page_text(printable);
        let (_, image) = trial.bill_image(id).unwrap();
        for op in &image.ops {
            if let alm_core::confirmation::bill_image::DrawOp::Text { text, .. } = op
                && !text.starts_with("You saved")
            {
                assert!(
                    shown.contains(text.trim()),
                    "owner {owner}: the picture's {text:?} is not on the page: {shown}"
                );
            }
        }
    }
}
