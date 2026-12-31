use std::num::NonZeroU32;

use super::*;
use alm_core::confirmation::owner_billing::{OwnerPosting, SaleTerms};
use alm_core::{DraftCustomer, Money, Role};

mod gross_rate_matrix;

mod scratch_retry {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../alm-store/tests/common/scratch_retry.rs"
    ));
}

struct Root(std::path::PathBuf);

impl Root {
    fn new() -> Self {
        let path = scratch_retry::create(&std::env::temp_dir(), "alm-new-bill-").unwrap();
        Self(path)
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

fn header(customer: &str, intent: Intent) -> Header {
    Header {
        customer: customer.into(),
        customer_q: None,
        date: "2025-05-01".into(),
        loading: None,
        intent,
        note: None,
        paid: None,
        mode: None,
    }
}

fn effects(trial: &Trial) -> (usize, Option<i64>, Option<i64>, Money, Money, Money) {
    let authority = &trial.authority;
    (
        authority.posted_count(),
        authority.product_stock(ProductId::new(1)),
        authority.product_stock(ProductId::new(2)),
        authority.ledger(),
        authority.customer_due("batch1-customer"),
        authority.customer_due("batch1-market"),
    )
}

#[test]
fn manager_draft_reopens_with_nondefault_identity_and_exact_provisional_amounts() {
    let root = Root::new();
    let mut trial = Trial::open(&root.0, Some(crate::billing_tests::day())).unwrap();
    trial.set_owner(false).unwrap();
    trial.render("bill").unwrap();
    let before = effects(&trial);
    trial
        .bill_header(header("batch1-customer", Intent::Select))
        .unwrap();
    trial
        .bill_add(ProductId::new(1), quantity("1").unwrap())
        .unwrap();
    trial
        .bill_header(header("batch1-market", Intent::Select))
        .unwrap();
    trial
        .bill_add(ProductId::new(2), quantity("2").unwrap())
        .unwrap();
    assert_eq!(effects(&trial), before);
    assert!(trial.saved_ids().unwrap().is_empty());
    trial
        .bill_header(header("batch1-market", Intent::Save))
        .unwrap();
    assert_eq!(effects(&trial), before);
    drop(trial);

    let mut trial = Trial::open(&root.0, Some(crate::billing_tests::day())).unwrap();
    trial.set_owner(false).unwrap();
    trial.bill_open(trial.local_draft(1)).unwrap();
    let html = trial.render("bill").unwrap();
    for markup in [
        r#"name="customer_q" data-search="bill_customer_search" placeholder="Search customer…" autocomplete="off" value="Synthetic Market"><input type="hidden" name="customer" value="batch1-market">"#,
        r#"value="2025-05-01""#,
        r#"data-product="2" data-live="bill_live" data-target="bill-body"><input type="hidden" name="line" value="2"><b>Synthetic Soda"#,
        // DEC-039: the rate is an editable box (`lineRow`), at the selling rate the bill posts at.
        r#"id="bill-rate-2" name="rate" inputmode="decimal" value="62.50""#,
        r#"<b>₹125.00</b>"#,
        "Items total (3 pkt)</span><b>₹245.50</b>",
        "Bill Amount</span><b>₹246</b>",
        r#"data-set="paid=245.50">Paid Full</button>"#,
    ] {
        assert!(html.contains(markup), "missing {markup}");
    }
    assert!(!html.contains("₹38.00"));
    let html = trial.render("review").unwrap();
    // DEC-034 wording; the Owner review stays the Owner's.
    assert!(html.contains(crate::refusals::OWNER_ONLY));
    assert!(!html.contains("sale_prepare"));
}

#[test]
fn invalid_or_disconnected_choices_do_not_mutate_the_open_or_saved_draft() {
    let root = Root::new();
    let mut trial = Trial::open(&root.0, Some(crate::billing_tests::day())).unwrap();
    trial.render("bill").unwrap();
    trial.bill_add(ProductId::new(1), NonZeroU32::MIN).unwrap();
    trial
        .bill_header(header("batch1-customer", Intent::Save))
        .unwrap();
    let before = trial.current.clone();
    let ordinary = effects(&trial);
    for customer in ["", "Synthetic Market", "forged"] {
        assert!(trial.bill_header(header(customer, Intent::Save)).is_err());
    }
    assert!(
        trial
            .bill_add(ProductId::new(999), NonZeroU32::MIN)
            .is_err()
    );
    assert!(quantity("0").is_err());
    let connected = std::mem::replace(
        &mut *trial.authority,
        alm_core::confirmation::ConfirmationFixture::new(
            ProductId::new(1),
            0,
            Money::from_minor_units(0),
        )
        .unwrap(),
    );
    trial.refresh().unwrap();
    let disconnected = effects(&trial);
    assert!(
        trial
            .bill_header(header("batch1-market", Intent::Select))
            .is_err()
    );
    assert!(trial.bill_add(ProductId::new(2), NonZeroU32::MIN).is_err());
    assert_eq!(effects(&trial), disconnected);
    *trial.authority = connected;
    trial.refresh().unwrap();
    assert_eq!(trial.current, before);
    assert_eq!(effects(&trial), ordinary);
    trial.bill_open(trial.local_draft(1)).unwrap();
    assert_eq!(trial.current, before);
}

#[test]
fn only_explicit_owner_confirmation_posts_the_selected_customer_and_product() {
    let root = Root::new();
    let mut trial = Trial::open(&root.0, Some(crate::billing_tests::day())).unwrap();
    trial.render("bill").unwrap();
    trial
        .bill_add(ProductId::new(2), quantity("2").unwrap())
        .unwrap();
    trial
        .bill_header(header("batch1-market", Intent::Save))
        .unwrap();
    let before = effects(&trial);
    let (draft, _) = trial.current.as_ref().unwrap();
    let mut posting = OwnerPosting::default();
    let terms = SaleTerms {
        date: "2025-05-01",
        paid: "20.00",
        mode: alm_core::confirmation::PaymentMode::Cash,
    };
    posting
        .prepare(
            &mut trial.authority,
            &trial.directory,
            Role::Owner,
            Some(draft),
            terms,
        )
        .unwrap();
    assert_eq!(effects(&trial), before);
    let review = posting.pending(Role::Owner).unwrap();
    assert!(
        matches!(review.review().draft().customer(), DraftCustomer::Selected { id, .. } if id.value() == "batch1-market")
    );
    let serial = review.serial();
    assert!(
        posting
            .confirm(&mut trial.authority, Role::Manager, serial)
            .is_err()
    );
    assert_eq!(effects(&trial), before);
    let receipt = posting
        .confirm(&mut trial.authority, Role::Owner, serial)
        .unwrap();
    assert_eq!(receipt.total.minor_units(), 12_500);
    assert_eq!(effects(&trial).1, Some(50));
    assert_eq!(effects(&trial).2, Some(38));
    assert_eq!(effects(&trial).4.minor_units(), 0);
    assert_eq!(effects(&trial).5.minor_units(), 10_500);
}

#[test]
fn live_quantity_returns_core_totals_fragment_and_marks_the_draft_unsaved() {
    let root = Root::new();
    let mut trial = Trial::open(&root.0, Some(crate::billing_tests::day())).unwrap();
    trial.render("bill").unwrap();
    trial.bill_add(ProductId::new(1), NonZeroU32::MIN).unwrap();
    let html = trial.bill_live(&LineTerms::quantity("1", "3")).unwrap();
    assert!(html.starts_with(r#"<div id="bill-body">"#));
    assert!(html.contains(r#"id="bill-qty-1" name="qty" inputmode="decimal" value="3""#));
    assert!(
        html.contains("Items total (3 pkt)</span><b>₹361.50</b>"),
        "{html}"
    );
    assert!(html.contains("Bill Amount</span><b>₹362</b>"), "{html}");
    assert!(!trial.current.as_ref().unwrap().1);
    assert!(trial.bill_live(&LineTerms::quantity("1", "0")).is_err());
    assert!(trial.bill_live(&LineTerms::quantity("9", "1")).is_err());
    assert_eq!(trial.authority.posted_count(), 0);
}

#[test]
fn saved_product_with_non_exact_tax_can_be_rendered_and_saved_as_a_draft() {
    let root = Root::new();
    let mut trial = Trial::open(&root.0, Some(crate::billing_tests::day())).unwrap();
    let id = trial.posted.next_product_id(Role::Owner).unwrap();
    trial.products.form = Some(trial.posted.begin_product_entry(Role::Owner, id).unwrap());
    trial
        .product_save(&crate::products::Form {
            item: "Synthetic Soda Case".into(),
            brand: "Synthetic".into(),
            buy: "700".into(),
            margin: String::new(),
            sell: "1000".into(),
            reorder: String::new(),
            pack: String::new(),
            changed: String::new(),
            pack_size: String::new(),
            uom: String::new(),
            mrp: String::new(),
            ..Default::default()
        })
        .unwrap();
    trial.render("bill").unwrap();
    trial.bill_add(id, NonZeroU32::MIN).unwrap();
    let html = trial.render("bill").unwrap();
    assert!(html.contains("Bill Amount</span><b>₹1,000</b>"), "{html}");
    assert!(!html.contains("Totals unavailable"));
    trial
        .bill_header(header("batch1-customer", Intent::Save))
        .unwrap();
    let draft_id = trial.current.as_ref().unwrap().0.id();
    drop(trial);
    let mut reopened = Trial::open(&root.0, Some(crate::billing_tests::day())).unwrap();
    reopened.bill_open(draft_id).unwrap();
    let html = reopened.render("bill").unwrap();
    assert!(html.contains("Bill Amount</span><b>₹1,000</b>"), "{html}");
}

#[test]
fn bill_customer_picker_shows_due_or_mobile_and_balance_note_for_owner_and_manager() {
    let root = Root::new();
    let mut trial = Trial::open(&root.0, Some(crate::billing_tests::day())).unwrap();

    // Give Synthetic Market (batch1-market) an unpaid credit balance of ₹100;
    // Synthetic Customer (batch1-customer) has balance 0 and mobile 90000 00001.
    trial
        .send(&alm_sync::Intent::SaveOpening {
            customer: "batch1-market".into(),
            amount: Some(Money::from_minor_units(10_000)),
            date: None,
        })
        .unwrap();

    // Suggestions show "due ₹100" for due customer and mobile when balance <= 0.
    let opts = trial.bill_customer_search("");
    assert!(
        opts.contains("<span>Synthetic Market</span><small>due ₹100</small>"),
        "{opts}"
    );
    assert!(
        opts.contains("<span>Synthetic Customer</span><small>90000 00001</small>"),
        "{opts}"
    );

    // Selecting a zero-balance customer renders mobile (with phone icon) and "No old balance".
    trial.render("bill").unwrap();
    trial
        .bill_header(header("batch1-customer", Intent::Select))
        .unwrap();
    let html = trial.render("bill").unwrap();
    assert!(
        html.contains("90000 00001")
            && html.contains("No old balance")
            && html.contains("<rect x=\"5\" y=\"1.9\" width=\"6\" height=\"12.2\" rx=\"1.2\"/>"),
        "{html}"
    );

    // Selecting a due customer shows "Old balance: ₹100".
    trial
        .bill_header(header("batch1-market", Intent::Select))
        .unwrap();
    let html = trial.render("bill").unwrap();
    assert!(
        html.contains(r#"<b class="neg">Old balance: ₹100</b>"#),
        "{html}"
    );

    // Advance balance shows positive Advance note.
    trial
        .send(&alm_sync::Intent::SaveOpening {
            customer: "batch1-market".into(),
            amount: Some(Money::from_minor_units(-5_000)),
            date: None,
        })
        .unwrap();
    let html = trial.render("bill").unwrap();
    assert!(
        html.contains(r#"<span class="pos">Advance: ₹50</span>"#),
        "{html}"
    );

    // Twin customer names trigger the duplicate-name check mobile warning.
    let draft = trial.current.as_ref().unwrap().0.clone();
    let twins_html = crate::views::bill_screen(&crate::views::BillView {
        authority: trial.drafting(),
        directory: &trial.directory,
        draft: &draft,
        saved: false,
        saved_ids: &[],
        role: Role::Owner,
        crates: &[],
        catalog: None,
        paid: "0",
        mode: Default::default(),
        old: None,
        work: false,
        on_server: Default::default(),
        customer_note: Some(crate::views::BillCustomerNote {
            mobile: "90000 00002".into(),
            balance: Money::from_minor_units(0),
            twins: 2,
        }),
        focus_line: None,
        rows: &[],
        focus_row: None,
    });
    assert!(
        twins_html.contains("2 customers have this name — check the mobile"),
        "{twins_html}"
    );

    // Manager with manager_book() sees the same customer due/mobile in search and note (DEC-034).
    trial.set_owner(false).unwrap();
    trial.render("bill").unwrap();
    let mgr_opts = trial.bill_customer_search("customer");
    assert!(
        mgr_opts.contains("<span>Synthetic Customer</span><small>90000 00001</small>"),
        "{mgr_opts}"
    );
    trial
        .bill_header(header("batch1-customer", Intent::Select))
        .unwrap();
    let mgr_html = trial.render("bill").unwrap();
    assert!(
        mgr_html.contains("No old balance") && mgr_html.contains("90000 00001"),
        "{mgr_html}"
    );
}

fn customer_id(trial: &Trial) -> String {
    match trial.current.as_ref().unwrap().0.customer() {
        DraftCustomer::Selected { id, .. } => id.value().to_owned(),
        other => format!("{other:?}"),
    }
}

fn walk_in(trial: &Trial) -> bool {
    alm_core::confirmation::is_walk_in(trial.current.as_ref().unwrap().0.customer())
}

/// A listed customer of a name the device already lists, as legacy data can hold: the authority
/// refuses to add one.
fn add_namesake(trial: &mut Trial, id: &str, name: &str) {
    trial
        .posted
        .fixture
        .register_customer(Role::Owner, &alm_core::DraftCustomerId::new(id.to_owned()))
        .unwrap();
    trial
        .directory
        .customers
        .push(alm_core::confirmation::owner_billing::DirectoryCustomer {
            id: id.into(),
            name: name.into(),
            mobile: String::new(),
            addr1: String::new(),
            addr2: String::new(),
            gstin: String::new(),
        });
}

/// Review 5: the hidden id names the customer only while its own name is in the box.
#[test]
fn save_takes_the_customer_the_typed_name_names_or_refuses() {
    use crate::views::WALK_IN_CHOICE;
    use alm_core::confirmation::WALK_IN;
    let root = Root::new();
    let mut trial = Trial::open(&root.0, Some(crate::billing_tests::day())).unwrap();
    trial.render("bill").unwrap();
    trial.bill_add(ProductId::new(1), NonZeroU32::MIN).unwrap();
    trial
        .bill_header(header("batch1-customer", Intent::Save).typed(" Synthetic Market "))
        .unwrap();
    assert_eq!(
        customer_id(&trial),
        "batch1-market",
        "a different listed name"
    );
    let saved = trial.current.clone();
    for intent in [Intent::Select, Intent::Save] {
        assert_eq!(
            trial
                .bill_header(header("batch1-market", intent).typed("Bina"))
                .unwrap_err(),
            crate::refusals::NO_CUSTOMER,
            "an unlisted name"
        );
    }
    assert_eq!(trial.current, saved);

    add_namesake(&mut trial, "twin-market", "Synthetic Market");
    trial
        .bill_header(header("batch1-market", Intent::Save).typed("Synthetic Market"))
        .unwrap();
    assert_eq!(customer_id(&trial), "batch1-market", "the id's own name");
    for picked in ["", "batch1-customer"] {
        assert_eq!(
            trial
                .bill_header(header(picked, Intent::Save).typed("Synthetic Market"))
                .unwrap_err(),
            crate::refusals::NO_CUSTOMER,
            "two customers of one name"
        );
    }
    assert_eq!(customer_id(&trial), "batch1-market");

    trial
        .bill_header(header(WALK_IN_CHOICE, Intent::Save).typed(WALK_IN))
        .unwrap();
    assert!(walk_in(&trial));
    trial
        .bill_header(header(WALK_IN_CHOICE, Intent::Save).typed("Synthetic Customer"))
        .unwrap();
    assert_eq!(
        customer_id(&trial),
        "batch1-customer",
        "typed over the walk-in"
    );
    assert!(
        trial
            .bill_header(header(WALK_IN_CHOICE, Intent::Save).typed("Bina"))
            .is_err()
    );
    trial
        .bill_header(header("batch1-customer", Intent::Save).typed(WALK_IN))
        .unwrap();
    assert!(walk_in(&trial), "its name typed while no one listed has it");
}

/// Review 5: Post, Post crate bill and the Owner review take the bill as saved, so a header
/// changed after the save, or one that cannot be read, leaves the bill unsaved.
#[test]
fn a_header_changed_after_the_save_leaves_the_bill_unsaved_for_every_post() {
    const DATE: &str = "2025-05-01";
    let root = Root::new();
    let mut trial = Trial::open(&root.0, Some(crate::billing_tests::day())).unwrap();
    trial
        .send(&alm_sync::Intent::SaveCrate(alm_sync::CrateTerms {
            id: None,
            name: "Party".into(),
            price: Money::from_minor_units(40_000),
            components: vec![(1, 2.into(), false)],
        }))
        .unwrap();
    let template = trial.bill_crates()[0].0;
    let terms = crate::billing::Terms {
        date: DATE.into(),
        paid: "0".into(),
        mode: String::new(),
    };
    let typed = |name: &str, date: &str, loading: &str| {
        HeaderTyped::new("batch1-customer", name, date, loading)
    };
    let saved = |trial: &Trial| trial.current.as_ref().unwrap().1;
    let html = trial.render("bill").unwrap();
    for markup in [
        r#"<form id="bill-header" class="f3" data-action="bill_header" data-payload="header" data-live="bill_header_live" data-target="bill-body" data-flush>"#,
        r#"form="bill-header" name="loading""#,
    ] {
        assert!(html.contains(markup), "{markup}: {html}");
    }
    for (owner, crates) in [(true, false), (false, false), (true, true), (false, true)] {
        trial.set_owner(owner).unwrap();
        trial.current = None;
        trial.render("bill").unwrap();
        if crates {
            trial.bill_crate_add(template, NonZeroU32::MIN).unwrap();
        } else {
            trial.bill_add(ProductId::new(1), NonZeroU32::MIN).unwrap();
        }
        for (change, edited) in [
            ("a listed customer", typed("Synthetic Market", DATE, "2")),
            ("a name no one has", typed("Bina", DATE, "2")),
            ("the date", typed("Synthetic Customer", "2025-05-02", "2")),
            ("an unreadable date", typed("Synthetic Customer", "", "2")),
            ("the loading charge", typed("Synthetic Customer", DATE, "5")),
            (
                "an unreadable charge",
                typed("Synthetic Customer", DATE, "two"),
            ),
        ] {
            let case = format!("owner {owner}, crates {crates}: {change}");
            trial
                .bill_header(Header::new(
                    "batch1-customer",
                    DATE,
                    Some("2"),
                    Intent::Save,
                ))
                .unwrap();
            trial
                .bill_header_live(&typed(" Synthetic Customer", DATE, "2.00"))
                .unwrap();
            assert!(saved(&trial), "the header as drawn changes nothing: {case}");
            if owner && !crates {
                trial.sale_prepare(&terms).unwrap();
            }
            let body = trial.bill_header_live(&edited).unwrap();
            assert!(body.starts_with(r#"<div id="bill-body">"#), "{case}");
            assert!(!saved(&trial), "{case}");
            assert!(trial.posting.pending(Role::Owner).is_none(), "{case}");
            let (refused, words) = match (owner, crates) {
                (_, true) => (
                    trial.bill_crate_post("0"),
                    "Save the bill as a draft first.",
                ),
                (true, false) => (
                    trial.sale_prepare(&terms),
                    "Save or reopen the Manager draft first.",
                ),
                (false, false) => (
                    trial.bill_post("0").map(drop),
                    "Save the bill as a draft first.",
                ),
            };
            assert_eq!(refused.unwrap_err(), words, "{case}");
            if owner && !crates {
                assert!(trial.render("review").unwrap().contains(words), "{case}");
            }
        }
        let draft = &trial.current.as_ref().unwrap().0;
        assert_eq!(draft.loading_rate(), Money::from_minor_units(200), "kept");
        trial
            .bill_header_live(&typed("Synthetic Customer", "", "5"))
            .unwrap();
        let draft = &trial.current.as_ref().unwrap().0;
        assert_eq!(draft.bill_date(), None);
        if !crates {
            let body = trial.bill_live(&LineTerms::quantity("1", "1")).unwrap();
            assert!(
                body.contains(r#"name="loading" inputmode="decimal" value="5.00""#),
                "{body}"
            );
        }
    }
    assert_eq!(trial.authority.posted_count(), 0);
}

/// Review 5: a name that names no one stays in the box through a redraw and the earlier
/// customer goes; a new bill starts without it.
#[test]
fn a_typed_name_that_names_no_one_stays_in_the_box_without_the_earlier_customer() {
    use crate::views::WALK_IN_CHOICE;
    use alm_core::confirmation::WALK_IN;
    const DATE: &str = "2025-05-01";
    let root = Root::new();
    let mut trial = Trial::open(&root.0, Some(crate::billing_tests::day())).unwrap();
    trial.render("bill").unwrap();
    trial.bill_add(ProductId::new(1), NonZeroU32::MIN).unwrap();
    trial
        .bill_header(header("batch1-customer", Intent::Save))
        .unwrap();
    trial
        .bill_header_live(&HeaderTyped::new("batch1-customer", "Bina", DATE, "0"))
        .unwrap();
    let customer = |trial: &Trial| trial.current.as_ref().unwrap().0.customer().clone();
    assert_eq!(customer(&trial), DraftCustomer::Typed("Bina".into()));
    let html = trial.render("bill").unwrap();
    assert!(
        html.contains(r#"value="Bina"><input type="hidden" name="customer" value="">"#),
        "{html}"
    );
    assert!(html.contains("New / cash customer (not in list)"));
    assert_eq!(
        trial
            .bill_header(header("", Intent::Save).typed("Bina"))
            .unwrap_err(),
        crate::refusals::NO_CUSTOMER
    );

    // Two listed customers have the walk-in's name: typed alone it names no one.
    add_namesake(&mut trial, "twin-neighbor-1", WALK_IN);
    add_namesake(&mut trial, "twin-neighbor-2", WALK_IN);
    trial
        .bill_header_live(&HeaderTyped::new("", WALK_IN, DATE, "0"))
        .unwrap();
    assert_eq!(customer(&trial), DraftCustomer::Unassigned);
    trial
        .bill_header_live(&HeaderTyped::new(WALK_IN_CHOICE, WALK_IN, DATE, "0"))
        .unwrap();
    assert!(walk_in(&trial));

    trial
        .bill_header_live(&HeaderTyped::new("", "Bina", DATE, "0"))
        .unwrap();
    let saved = trial.saved_ids().unwrap();
    trial.fresh_bill(&saved).unwrap();
    assert_eq!(customer(&trial), DraftCustomer::Unassigned);
}

#[test]
fn bill_line_changed_list_applies_unit_and_rate_in_typed_order() {
    let root = Root::new();
    let mut trial = Trial::open(&root.0, Some(crate::billing_tests::day())).unwrap();
    let id = crate::dec039_tests::six_pack(&mut trial);
    trial.current = None;
    trial.render("bill").unwrap();
    trial.bill_add(id, NonZeroU32::MIN).unwrap();
    let line = |qty: &str, unit: &str, rate: &str, changed: &str| LineTerms {
        line: "1".into(),
        qty: qty.into(),
        unit: Some(unit.into()),
        rate: Some(rate.into()),
        changed: changed.into(),
    };

    // Rate 77 then qty 4 in one go keeps both.
    trial
        .bill_line(&line("4", "Packet", "77", "rate qty"))
        .unwrap();
    let got = trial.current.as_ref().unwrap().0.lines()[0];
    assert_eq!(
        (got.quantity(), got.rate()),
        (4.into(), Some(Money::from_minor_units(7_700)))
    );

    // Qty alone ignores a stale rate sitting in the box.
    trial.bill_line(&line("5", "Packet", "99", "qty")).unwrap();
    let got = trial.current.as_ref().unwrap().0.lines()[0];
    assert_eq!(
        (got.quantity(), got.rate()),
        (5.into(), Some(Money::from_minor_units(7_700)))
    );

    // Unit changed to Piece then rate 9 typed straight after keeps Piece and 9.
    trial
        .bill_line(&line("5", "Piece", "9", "unit rate"))
        .unwrap();
    let got = trial.current.as_ref().unwrap().0.lines()[0];
    assert_eq!(
        (got.unit(), got.rate()),
        (
            alm_core::SaleUnit::Piece,
            Some(Money::from_minor_units(900))
        )
    );

    // Rate typed first then unit changed after it resets to the unit's normal rate.
    trial
        .bill_line(&line("5", "Packet", "55", "rate unit"))
        .unwrap();
    let got = trial.current.as_ref().unwrap().0.lines()[0];
    assert_eq!((got.unit(), got.rate()), (alm_core::SaleUnit::Case, None));

    // Even when unit ends where it began, a named unit without a later rate resets to normal.
    trial.bill_line(&line("5", "Packet", "55", "rate")).unwrap();
    assert_eq!(
        trial.current.as_ref().unwrap().0.lines()[0].rate(),
        Some(Money::from_minor_units(5_500))
    );
    trial.bill_line(&line("5", "Packet", "55", "unit")).unwrap();
    assert_eq!(trial.current.as_ref().unwrap().0.lines()[0].rate(), None);
}

#[test]
fn new_bill_marks_focus_once_select_on_rate_qty_and_drop_controls() {
    let root = Root::new();
    let mut trial = Trial::open(&root.0, Some(crate::billing_tests::day())).unwrap();
    trial.render("bill").unwrap();
    trial.bill_add(ProductId::new(1), NonZeroU32::MIN).unwrap();
    let first = trial.render("bill").unwrap();
    assert!(first.contains(r#"id="bill-rate-1" name="rate" inputmode="decimal" value="120.50" aria-label="Rate for item 1" data-select>"#), "{first}");
    assert!(first.contains(r#"id="bill-qty-1" name="qty" inputmode="decimal" value="1" aria-label="Quantity for item 1" placeholder="crates" required data-select data-focus>"#), "{first}");
    assert!(first.contains(r#"data-drop data-action="bill_fresh">Clear</button>"#));
    assert!(first.contains(r#"data-drop data-action="bill_fresh">＋ Fresh Bill</button>"#));
    assert!(first.contains(r#"data-drop data-action="screen" data-tab="sales">"#));
    assert!(first.contains(r#"data-drop="self" data-action="bill_remove" data-id="1""#));
    // Owner review, Save, Set customer, Add Item and Add Crate must NOT carry data-drop.
    trial
        .bill_header(header("batch1-customer", Intent::Save))
        .unwrap();
    let saved_html = trial.render("bill").unwrap();
    assert!(!saved_html.contains(r#"id="bill-qty-1" name="qty" inputmode="decimal" value="1" aria-label="Quantity for item 1" placeholder="crates" required data-select data-focus>"#), "data-focus is for one draw only");
    assert!(
        saved_html.contains(r#"data-drop data-action="screen" data-tab="review">"#),
        "sidebar nav carries data-drop"
    );
    assert!(
        !saved_html
            .contains(r#"data-drop data-action="screen" data-tab="review">Owner review</button>"#),
        "Owner review action button must not carry data-drop"
    );
    assert!(saved_html.contains(r#"<button class="btn" type="button" data-action="screen" data-tab="review">Owner review</button>"#));
    assert!(!saved_html.contains(r#"data-drop data-action="bill_header""#));
    let live = trial.bill_live(&LineTerms::quantity("1", "2")).unwrap();
    assert!(
        !live.contains("data-focus"),
        "bill_live must not set data-focus"
    );
}

#[test]
fn crate_row_live_updates_rate_and_crates_and_changed_rate_goes_to_owner_review() {
    use crate::bill_entry::crate_row::CrateRowTerms;
    let root = Root::new();
    let mut trial = Trial::open(&root.0, Some(crate::billing_tests::day())).unwrap();
    trial
        .send(&alm_sync::Intent::SaveCrate(alm_sync::CrateTerms {
            id: None,
            name: "Party".into(),
            price: Money::from_minor_units(40_000),
            components: vec![(1, 2.into(), false)],
        }))
        .unwrap();
    let template = trial.bill_crates()[0].0;
    trial.render("bill").unwrap();
    trial.bill_crate_add(template, NonZeroU32::MIN).unwrap();
    trial
        .bill_header(header("batch1-customer", Intent::Save))
        .unwrap();
    let html = trial.render("bill").unwrap();
    assert!(
        html.contains(r#"data-live="bill_crate_row_live" data-target="bill-body" data-flush>"#),
        "{html}"
    );
    assert!(html.contains(r#"id="bill-crate-rate-0" name="rate" inputmode="decimal" value="400.00" aria-label="Rate for crate Party" data-select>"#), "{html}");
    assert!(html.contains(r#"id="bill-crates-0" name="quantity" inputmode="decimal" value="1" aria-label="Crates for Party" data-select required>"#), "{html}");
    assert!(
        html.contains(r#"data-drop="self" data-action="bill_crate_remove""#),
        "{html}"
    );
    let is_crate_sale = |trial: &Trial| {
        let (draft, _) = trial.current.as_ref().unwrap();
        crate::bill_entry::crate_row::single_crate(&trial.posted, Role::Owner, draft).is_some()
    };
    assert!(
        is_crate_sale(&trial),
        "unchanged saved crate posts via crate-sale"
    );

    // Bad quantities and rates are refused, naming the exact wrong box, without changing the draft.
    let split = |item| alm_core::confirmation::splits_piece(item, NonZeroU32::MIN);
    for (bad, words) in [
        ("0", crate::refusals::BAD_QUANTITY.to_owned()),
        ("2.5005", crate::refusals::BAD_QUANTITY.to_owned()),
        ("", crate::refusals::BAD_QUANTITY.to_owned()),
        ("2.25", split("Synthetic Lime")),
    ] {
        assert_eq!(
            trial
                .bill_crate_row_live(&CrateRowTerms {
                    line: "0".into(),
                    quantity: bad.into(),
                    rate: Some("400".into()),
                    changed: "quantity rate".into(),
                })
                .unwrap_err(),
            crate::field_error("bill-crates-0", &words),
            "should refuse qty {bad:?}"
        );
    }
    assert_eq!(
        trial
            .bill_crate_row_live(&CrateRowTerms {
                line: "0".into(),
                quantity: "1".into(),
                rate: Some("-5".into()),
                changed: "rate".into(),
            })
            .unwrap_err(),
        crate::field_error("bill-crate-rate-0", "Enter the rate in rupees (0 or more).")
    );
    // Blank rate keeps the last rate while updating crates.
    let body = trial
        .bill_crate_row_live(&CrateRowTerms {
            line: "0".into(),
            quantity: "3".into(),
            rate: Some("".into()),
            changed: "quantity rate".into(),
        })
        .unwrap();
    assert!(body.contains("<b>₹1,200.00</b>"), "{body}");
    // Un-named rate is ignored when only quantity changed.
    let body = trial
        .bill_crate_row_live(&CrateRowTerms {
            line: "0".into(),
            quantity: "2".into(),
            rate: Some("999".into()),
            changed: "quantity".into(),
        })
        .unwrap();
    assert!(body.contains("<b>₹800.00</b>"), "{body}");

    // Changing the crate's rate makes it no longer the saved crate -> no crate sale.
    let body = trial
        .bill_crate_row_live(&CrateRowTerms {
            line: "0".into(),
            quantity: "2".into(),
            rate: Some("350".into()),
            changed: "rate".into(),
        })
        .unwrap();
    assert!(body.contains("<b>₹700.00</b>"), "{body}");
    assert!(!is_crate_sale(&trial), "{body}");
    trial
        .bill_header(header("batch1-customer", Intent::Save))
        .unwrap();
    let html = trial.render("bill").unwrap();
    assert!(html.contains(">Owner review</button>"), "{html}");
    assert!(!is_crate_sale(&trial), "{html}");

    // Ordinary bill_line names the wrong box too, even when another box was edited after it.
    trial.bill_add(ProductId::new(1), NonZeroU32::MIN).unwrap();
    for (bad, words) in [
        ("2.5005", crate::refusals::BAD_QUANTITY.to_owned()),
        ("2.5", split("Synthetic Lime")),
    ] {
        assert_eq!(
            trial
                .bill_live(&LineTerms {
                    line: "1".into(),
                    qty: bad.into(),
                    unit: Some("Packet".into()),
                    rate: Some("99".into()),
                    changed: "qty rate".into(),
                })
                .unwrap_err(),
            crate::field_error("bill-qty-1", &words)
        );
    }
    assert_eq!(
        trial
            .bill_live(&LineTerms {
                line: "1".into(),
                qty: "2".into(),
                unit: Some("Packet".into()),
                rate: Some("-1".into()),
                changed: "qty rate".into(),
            })
            .unwrap_err(),
        crate::field_error("bill-rate-1", "Enter the rate in rupees (0 or more).")
    );
}

#[test]
fn new_bill_live_replies_update_saved_status_tag_without_redrawing_header() {
    use crate::bill_entry::crate_row::CrateRowTerms;
    const DATE: &str = "2025-04-30";
    const SAVED: &str = r#"<span class="tag" id="bill-status">SAVED</span>"#;
    const UNSAVED: &str = r#"<span class="tag" id="bill-status">UNSAVED</span>"#;

    let root = Root::new();
    let mut trial = Trial::open(&root.0, Some(crate::billing_tests::day())).unwrap();
    trial
        .send(&alm_sync::Intent::SaveCrate(alm_sync::CrateTerms {
            id: None,
            name: "Party".into(),
            price: Money::from_minor_units(40_000),
            components: vec![(1, 2.into(), false)],
        }))
        .unwrap();
    let template = trial.bill_crates()[0].0;
    trial.render("bill").unwrap();
    trial.bill_add(ProductId::new(1), NonZeroU32::MIN).unwrap();
    trial.bill_crate_add(template, NonZeroU32::MIN).unwrap();

    let save = |trial: &mut Trial, customer: &str, date: &str, loading: &str, note: &str| {
        let mut h = header(customer, Intent::Save).noted(note);
        h.date = date.into();
        h.loading = Some(loading.into());
        trial.bill_header(h).unwrap();
    };
    let check_live = |reply: &str, expected: &str, label: &str| {
        assert!(
            reply.starts_with(r#"<div id="bill-body">"#),
            "{label}: {reply}"
        );
        assert!(reply.ends_with(expected), "{label}: {reply}");
        assert!(!reply.contains(r#"id="bill-header""#), "{label}: {reply}");
        assert!(!reply.contains(r#"id="bill-date""#), "{label}: {reply}");
    };

    save(&mut trial, "batch1-customer", DATE, "0", "");
    let full = trial.render("bill").unwrap();
    assert!(full.contains(SAVED), "{full}");
    assert_eq!(full.matches(r#"id="bill-status""#).count(), 1, "{full}");

    // No-op live reply keeps SAVED.
    let noop = trial.bill_live(&LineTerms::quantity("1", "1")).unwrap();
    check_live(&noop, SAVED, "noop");

    // 1. Item quantity
    let reply = trial.bill_live(&LineTerms::quantity("1", "3")).unwrap();
    check_live(&reply, UNSAVED, "item qty");

    // 2. Date
    save(&mut trial, "batch1-customer", DATE, "0", "");
    let reply = trial
        .bill_header_live(
            &HeaderTyped::new("batch1-customer", "Synthetic Customer", "2025-05-01", "0").noted(""),
        )
        .unwrap();
    check_live(&reply, UNSAVED, "date");

    // 3. Customer
    save(&mut trial, "batch1-customer", "2025-05-01", "0", "");
    let reply = trial
        .bill_header_live(
            &HeaderTyped::new("batch1-market", "Synthetic Market", "2025-05-01", "0").noted(""),
        )
        .unwrap();
    check_live(&reply, UNSAVED, "customer");

    // 4. Loading
    save(&mut trial, "batch1-market", "2025-05-01", "0", "");
    let reply = trial
        .bill_header_live(
            &HeaderTyped::new("batch1-market", "Synthetic Market", "2025-05-01", "2").noted(""),
        )
        .unwrap();
    check_live(&reply, UNSAVED, "loading");

    // 5. Note
    save(&mut trial, "batch1-market", "2025-05-01", "2", "");
    let reply = trial
        .bill_header_live(
            &HeaderTyped::new("batch1-market", "Synthetic Market", "2025-05-01", "2").noted("gate"),
        )
        .unwrap();
    check_live(&reply, UNSAVED, "note");

    // 6. Crate row
    save(&mut trial, "batch1-market", "2025-05-01", "2", "gate");
    let reply = trial
        .bill_crate_row_live(&CrateRowTerms {
            line: "0".into(),
            quantity: "2".into(),
            rate: Some("400".into()),
            changed: "quantity".into(),
        })
        .unwrap();
    check_live(&reply, UNSAVED, "crate row");
}
