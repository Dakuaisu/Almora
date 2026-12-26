//! The HTML's walk-in customer on New Bill ("🚶 Local - Neighbor (Cash)", L3480-3492): listed
//! first for both roles, kept across save, reopen and restart, posted paid in full only, and
//! shown on every screen that reads posted bills with no customer ledger or balance.
use alm_core::confirmation::{WALK_IN, WALK_IN_PAID_IN_FULL};
use alm_core::{DraftCustomer, DraftId, Money, ProductId, Role};
use alm_sync::Intent;

use crate::Trial;
use crate::bill_entry::{Header, HeaderIntent};
use crate::billing_tests::day;
use crate::screen_tests::Root;
use crate::views::WALK_IN_CHOICE;

const DATE: &str = "2025-04-30";
const OPTION: &str = "<span>🚶 Local - Neighbor (Cash)</span><small>walk-in</small>";

pub(crate) fn walk_in_bill(trial: &mut Trial, quantity: u32) -> DraftId {
    trial.current = None;
    trial.render("bill").unwrap();
    trial
        .bill_add(
            ProductId::new(1),
            std::num::NonZeroU32::new(quantity).unwrap(),
        )
        .unwrap();
    trial
        .bill_header(Header::new(WALK_IN_CHOICE, DATE, None, HeaderIntent::Save))
        .unwrap();
    let (draft, saved) = trial.current.as_ref().unwrap();
    assert!(*saved);
    assert_eq!(draft.customer(), &DraftCustomer::Typed(WALK_IN.into()));
    draft.id()
}

fn dues(trial: &Trial) -> (Money, Money) {
    (
        trial.posted.customer_due("batch1-customer"),
        trial.posted.customer_due("batch1-market"),
    )
}

fn terms(paid: &str) -> crate::billing::Terms {
    crate::billing::Terms {
        date: DATE.into(),
        paid: paid.into(),
        mode: String::new(),
    }
}

#[test]
fn new_bill_lists_the_walk_in_first_with_the_html_label_and_filter() {
    let root = Root::new("walk-in-picker");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    for owner in [true, false] {
        trial.set_owner(owner).unwrap();
        let all = trial.bill_customer_search("");
        let walk_in = all.find(OPTION).expect("listed");
        assert!(
            walk_in < all.find("<span>Synthetic Customer</span>").unwrap(),
            "first: {all}"
        );
        assert!(trial.bill_customer_search("  NEIGH ").contains(OPTION));
        assert!(!trial.bill_customer_search("synthetic").contains(OPTION));
        assert!(
            all.contains(r#"data-fill="customer=walk-in&amp;customer_q=Local%20-%20Neighbor""#)
        );
    }
}

#[test]
fn the_cash_customer_note_shows_until_a_listed_customer_is_picked() {
    let root = Root::new("walk-in-note");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let note = "New / cash customer (not in list)";
    assert!(trial.render("bill").unwrap().contains(note), "a blank bill");
    trial
        .bill_header(Header::new(
            WALK_IN_CHOICE,
            DATE,
            None,
            HeaderIntent::Select,
        ))
        .unwrap();
    let html = trial.render("bill").unwrap();
    assert!(html.contains(note), "the walk-in");
    assert!(html.contains(
        r#"value="Local - Neighbor"><input type="hidden" name="customer" value="walk-in">"#
    ));
    trial
        .bill_header(Header::new(
            "batch1-customer",
            DATE,
            None,
            HeaderIntent::Select,
        ))
        .unwrap();
    assert!(
        !trial.render("bill").unwrap().contains(note),
        "a listed customer"
    );
}

#[test]
fn an_owner_walk_in_survives_restart_and_posts_paid_in_full_on_every_screen() {
    let root = Root::new("walk-in-owner");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = walk_in_bill(&mut trial, 2);
    drop(trial);
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.bill_open(id).unwrap();
    assert_eq!(
        trial.current.as_ref().unwrap().0.customer(),
        &DraftCustomer::Typed(WALK_IN.into()),
        "the walk-in survives a restart"
    );
    let total = trial.walk_in_total().unwrap();
    let review = trial.render("review").unwrap();
    assert!(
        review.contains(&format!(
            r#"name="paid" inputmode="decimal" value="{}""#,
            total.to_rupee_text()
        )),
        "the Paid field holds the bill total: {review}"
    );
    assert!(review.contains(
        "Local - Neighbor is a walk-in bill: paid in full, in cash or online, no udhaar."
    ));
    let before = dues(&trial);
    for paid in [
        "0",
        "1.00",
        &Money::from_minor_units(total.minor_units() + 1).to_rupee_text(),
    ] {
        assert_eq!(
            trial.sale_prepare(&terms(paid)),
            Err(WALK_IN_PAID_IN_FULL.to_owned())
        );
    }
    trial.sale_prepare(&terms(&total.to_rupee_text())).unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    assert!(trial.render("review").unwrap().contains("Confirm sale"));
    let invoice = trial.sale_confirm(serial).unwrap();
    trial.refresh().unwrap();
    assert_eq!(dues(&trial), before, "no customer balance moved");
    let day_close = trial.posted.cashbook_day_close(Role::Owner, day()).unwrap();
    assert_eq!(day_close.cash, total, "the Cash Book counts it");

    let sales = trial.render("sales").unwrap();
    assert!(
        sales.contains(&format!("#{invoice}")) && sales.contains(WALK_IN),
        "{sales}"
    );
    let counter = trial.render("counter").unwrap();
    assert!(counter.contains(WALK_IN), "the Counter lists it: {counter}");
    for tab in [
        "dashboard",
        "reports",
        "expenses",
        "customers",
        "stock",
        "settings",
    ] {
        trial.render(tab).unwrap_or_else(|e| panic!("{tab}: {e}"));
    }
    let (_, png) = trial.bill_image_png(id).unwrap();
    assert_eq!(&png[..4], b"\x89PNG");
    assert!(trial.estimate_html(id).unwrap().contains(WALK_IN));
    let backup = trial.backup_create().unwrap();
    trial.backup_restore(&backup).unwrap();

    trial
        .send(&Intent::CancelSale {
            draft: id,
            reason: None,
        })
        .unwrap();
    trial.refresh().unwrap();
    assert_eq!(dues(&trial), before);
    assert_eq!(
        trial
            .posted
            .cashbook_day_close(Role::Owner, day())
            .unwrap()
            .cash,
        Money::from_minor_units(0)
    );
    trial.send(&Intent::RestoreSale { draft: id }).unwrap();
    trial.refresh().unwrap();
    assert_eq!(dues(&trial), before);
    assert_eq!(
        trial
            .posted
            .cashbook_day_close(Role::Owner, day())
            .unwrap()
            .cash,
        total
    );
}

#[test]
fn a_manager_posts_a_walk_in_paid_in_full_and_sees_no_costs() {
    let root = Root::new("walk-in-manager");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.set_owner(false).unwrap();
    assert!(trial.bill_customer_search("").contains(OPTION));
    walk_in_bill(&mut trial, 1);
    let total = trial.walk_in_total().unwrap();
    let html = trial.render("bill").unwrap();
    assert!(
        html.contains(&format!(
            r#"name="paid" inputmode="decimal" value="{}""#,
            total.to_rupee_text()
        )),
        "{html}"
    );
    assert_eq!(trial.bill_post("0"), Err(WALK_IN_PAID_IN_FULL.to_owned()));
    let invoice = trial.bill_post(&total.to_rupee_text()).unwrap();
    let stored = trial.projected().unwrap();
    assert!(
        stored.snapshot.owner.is_none(),
        "a Manager holds no Owner book"
    );
    let sale = trial
        .screen_rows(&stored)
        .sales
        .iter()
        .find(|s| s.invoice == invoice)
        .cloned()
        .unwrap();
    assert_eq!(
        (sale.customer.as_str(), sale.paid, sale.balance),
        (WALK_IN, total, Money::from_minor_units(0))
    );
    for tab in ["sales", "counter", "stock", "customers"] {
        let html = trial.render(tab).unwrap();
        for owner_only in [
            "Profit",
            "STOCK VALUE",
            "Stock value",
            "📅 Lots",
            "Buy Rate",
        ] {
            assert!(!html.contains(owner_only), "{tab} shows {owner_only}");
        }
    }
}

#[test]
fn a_listed_customer_named_local_neighbor_stays_a_listed_customer() {
    let root = Root::new("walk-in-namesake");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial
        .send(&Intent::SaveCustomer(
            alm_core::confirmation::owner_billing::CustomerContact {
                id: None,
                name: WALK_IN.into(),
                mobile: "90000 22222".into(),
                addr1: String::new(),
                addr2: String::new(),
                ..Default::default()
            },
        ))
        .unwrap();
    trial.refresh().unwrap();
    let options = trial.bill_customer_search("neighbor");
    assert!(options.contains(OPTION), "the walk-in");
    assert!(
        options.contains("<span>Local - Neighbor</span><small>90000 22222</small>"),
        "and the listed namesake: {options}"
    );
    let id = trial
        .directory
        .customers
        .iter()
        .find(|c| c.name == WALK_IN)
        .unwrap()
        .id
        .clone();
    trial.render("bill").unwrap();
    trial
        .bill_header(Header::new(&id, DATE, None, HeaderIntent::Select))
        .unwrap();
    assert!(matches!(
        trial.current.as_ref().unwrap().0.customer(),
        DraftCustomer::Selected { id: picked, .. } if picked.value() == id
    ));
    assert!(
        trial
            .render("bill")
            .unwrap()
            .contains("90000 22222 · No old balance")
    );
    // Review 5: typed, the name is the walk-in only while the walk-in is the pick.
    trial
        .bill_header(Header::new("", DATE, None, HeaderIntent::Select).typed(WALK_IN))
        .unwrap();
    assert!(matches!(
        trial.current.as_ref().unwrap().0.customer(),
        DraftCustomer::Selected { id: picked, .. } if picked.value() == id
    ));
    trial
        .bill_header(Header::new(WALK_IN_CHOICE, DATE, None, HeaderIntent::Select).typed(WALK_IN))
        .unwrap();
    assert_eq!(
        trial.current.as_ref().unwrap().0.customer(),
        &DraftCustomer::Typed(WALK_IN.into())
    );
}

fn sales_row(trial: &mut Trial, invoice: u64) -> String {
    let html = trial.render("sales").unwrap();
    let start = html
        .find(&format!("<b>#{invoice}</b>"))
        .unwrap_or_else(|| panic!("bill #{invoice} in Sales: {html}"));
    html[start..start + html[start..].find("</tr>").unwrap()].to_owned()
}

fn owner_posts(trial: &mut Trial, paid: &str) -> u64 {
    trial.sale_prepare(&terms(paid)).unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    let invoice = trial.sale_confirm(serial).unwrap();
    trial.refresh().unwrap();
    invoice
}

fn edit_terms(id: DraftId) -> std::collections::HashMap<String, String> {
    [
        ("id", id.to_string()),
        ("qty_0", "3".into()),
        ("rate_0", "12.00".into()),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect()
}

#[test]
fn sales_offers_no_edit_on_a_walk_in_and_the_edit_commands_refuse_it() {
    use alm_core::confirmation::WALK_IN_NOT_EDITABLE;
    let root = Root::new("walk-in-no-edit");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    for owner in [true, false] {
        trial.set_owner(owner).unwrap();
        let id = walk_in_bill(&mut trial, 1);
        let total = trial.walk_in_total().unwrap().to_rupee_text();
        let invoice = if owner {
            owner_posts(&mut trial, &total)
        } else {
            trial.bill_post(&total).unwrap()
        };
        let row = sales_row(&mut trial, invoice);
        assert!(!row.contains("sale_edit_open"), "no Edit: {row}");
        for kept in [
            r#"data-q="estimate""#,
            r#"data-command="bill_image_share""#,
            r#"data-action="sale_cancel_open""#,
        ] {
            assert!(row.contains(kept), "{kept}: {row}");
        }
        let before = trial.projected().unwrap().snapshot.sales;
        assert_eq!(
            trial.sale_edit_open(id),
            Err(WALK_IN_NOT_EDITABLE.to_owned())
        );
        assert_eq!(trial.sale_edit, None);
        assert_eq!(
            trial.sale_edit_save(edit_terms(id)),
            Err(WALK_IN_NOT_EDITABLE.to_owned())
        );
        assert_eq!(trial.projected().unwrap().snapshot.sales, before);
        trial.estimate_html(id).unwrap();
        trial.bill_image_png(id).unwrap();
        trial
            .send(&Intent::CancelSale {
                draft: id,
                reason: None,
            })
            .unwrap();
        trial.refresh().unwrap();
        let cancelled = sales_row(&mut trial, invoice);
        assert!(cancelled.contains("CANCELLED"));
        assert_eq!(
            cancelled.contains("sale_restore"),
            owner,
            "Undo is the Owner's"
        );
        trial.set_owner(true).unwrap();
        trial.send(&Intent::RestoreSale { draft: id }).unwrap();
        trial.refresh().unwrap();
    }
}

#[test]
fn a_listed_namesake_keeps_edit_on_its_bill() {
    let root = Root::new("walk-in-namesake-edit");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial
        .send(&Intent::SaveCustomer(
            alm_core::confirmation::owner_billing::CustomerContact {
                id: None,
                name: WALK_IN.into(),
                mobile: String::new(),
                addr1: String::new(),
                addr2: String::new(),
                ..Default::default()
            },
        ))
        .unwrap();
    trial.refresh().unwrap();
    let namesake = trial
        .directory
        .customers
        .iter()
        .find(|c| c.name == WALK_IN)
        .unwrap()
        .id
        .clone();
    trial.current = None;
    trial.render("bill").unwrap();
    trial
        .bill_add(ProductId::new(1), std::num::NonZeroU32::MIN)
        .unwrap();
    trial
        .bill_header(Header::new(&namesake, DATE, None, HeaderIntent::Save))
        .unwrap();
    let id = trial.current.as_ref().unwrap().0.id();
    let invoice = owner_posts(&mut trial, "0");
    let row = sales_row(&mut trial, invoice);
    assert!(
        row.contains(WALK_IN) && row.contains("sale_edit_open"),
        "{row}"
    );
    trial.sale_edit_open(id).unwrap();
    assert_eq!(trial.sale_edit, Some(id));
}
