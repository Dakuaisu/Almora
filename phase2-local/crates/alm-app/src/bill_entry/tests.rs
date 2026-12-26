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
        date: "2025-05-01".into(),
        loading: None,
        intent,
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
        // DEC-039: the rate is an editable box (`lineRow`), at the provisional rate.
        r#"id="bill-rate-2" name="rate" inputmode="decimal" value="59.00""#,
        r#"<b>₹118.00</b>"#,
        "Bill Amount</span><b>₹236.00</b>",
    ] {
        assert!(html.contains(markup), "missing {markup}");
    }
    assert!(!html.contains("₹38.00"));
    // DEC-034: the saved bill posts at the selling rates; the Post form shows that amount.
    assert!(
        html.contains("Posts at today's rates: <b>₹245.50</b>"),
        "{html}"
    );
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
    assert!(html.contains(r#"id="bill-qty-1" name="qty" inputmode="numeric" value="3""#));
    assert!(html.contains("Bill Amount</span><b>₹354.00</b>"), "{html}");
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
    assert!(
        html.contains("Bill Amount</span><b>₹1,000.00</b>"),
        "{html}"
    );
    assert!(!html.contains("Totals unavailable"));
    trial
        .bill_header(header("batch1-customer", Intent::Save))
        .unwrap();
    let draft_id = trial.current.as_ref().unwrap().0.id();
    drop(trial);
    let mut reopened = Trial::open(&root.0, Some(crate::billing_tests::day())).unwrap();
    reopened.bill_open(draft_id).unwrap();
    let html = reopened.render("bill").unwrap();
    assert!(
        html.contains("Bill Amount</span><b>₹1,000.00</b>"),
        "{html}"
    );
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
        posts_at: None,
        payment: None,
        customer_note: Some(crate::views::BillCustomerNote {
            mobile: "90000 00002".into(),
            balance: Money::from_minor_units(0),
            twins: 2,
        }),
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
