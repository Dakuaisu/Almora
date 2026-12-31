//! The shop's details are saved once, on the server: every device prints them, a save made on an
//! outdated form is refused, and a profile typed on a device before that waits for its Owner.
use alm_core::synthetic_read_model::BusinessProfile;
use alm_core::{Money, ProductId, Role};

use crate::Trial;
use crate::bill_entry::{Header, HeaderIntent};
use crate::billing_tests::day;
use crate::screen_tests::Root;
use crate::settings::Profile;

const NAME: &str = "Synthetic Chilled & Co";

pub(crate) fn form(version: &str) -> Profile {
    Profile {
        name: NAME.into(),
        tagline: "Cold all day".into(),
        owner: "Synthetic Proprietor".into(),
        mobile: "9000000077".into(),
        address: "Shop 77, Synthetic Chowk".into(),
        loading: "1.50".into(),
        gstin: "09ZZZZZ9999Z1Z9".into(),
        fssai: "12345678901234".into(),
        show_fssai: "on".into(),
        show_gstin: "on".into(),
        reorder: "9".into(),
        version: version.into(),
    }
}

/// The shop of `trial`'s simulated server on a device of its own.
fn other_device(from: &Root, name: &str) -> (Root, Trial) {
    let root = Root::new(name);
    let journal = "simulated-authority/journal.txt";
    std::fs::create_dir_all(root.0.join("simulated-authority")).unwrap();
    std::fs::copy(from.0.join(journal), root.0.join(journal)).unwrap();
    let trial = Trial::open(&root.0, Some(day())).unwrap();
    (root, trial)
}

/// What an earlier app's Settings left on the device.
fn typed_here(trial: &mut Trial) {
    let typed = BusinessProfile {
        name: "Typed Here Traders".into(),
        mobile: "9000000055".into(),
        loading_charge_minor: 250,
        ..Default::default()
    };
    trial
        .shop
        .save_business_profile(Role::Owner, &typed, 1, "this-device")
        .unwrap();
}

fn posted_bill(trial: &mut Trial) -> alm_core::DraftId {
    trial.render("bill").unwrap();
    trial
        .bill_add(ProductId::new(1), std::num::NonZeroU32::MIN)
        .unwrap();
    trial
        .bill_header(Header::new(
            "batch1-customer",
            "2025-04-30",
            None,
            HeaderIntent::Save,
        ))
        .unwrap();
    let terms = crate::billing::Terms {
        date: "2025-04-30".into(),
        paid: "0".into(),
        mode: String::new(),
    };
    trial.sale_prepare(&terms).unwrap();
    let serial = trial.posting.pending(trial.role()).unwrap().serial();
    trial.sale_confirm(serial).unwrap();
    trial.refresh().unwrap();
    trial.local_draft(1)
}

fn details_saved(trial: &mut Trial) -> usize {
    let owner = trial.projected().unwrap().snapshot.owner.unwrap();
    let saves = |row: &&alm_core::projection::book::ActivityRow| row.kind == "shop-details";
    owner.book.activity.iter().filter(saves).count()
}

#[test]
fn the_owners_details_are_on_what_every_device_prints_and_sends() {
    let root = Root::new("shop-details-first");
    let mut first = Trial::open(&root.0, Some(day())).unwrap();
    let bill = posted_bill(&mut first);
    first
        .send(&alm_sync::Intent::SaveCustomer(
            alm_core::confirmation::owner_billing::CustomerContact {
                id: Some("batch1-customer".into()),
                name: "Synthetic Customer".into(),
                mobile: "9000000011".into(),
                ..Default::default()
            },
        ))
        .unwrap();
    first
        .send(&alm_sync::Intent::SavePurchaseOrder(
            alm_sync::PurchaseOrderTerms {
                supplier: Some((None, "Synthetic Depot".into())),
                date: Some(day()),
                note: String::new(),
                lines: vec![alm_sync::PurchaseLineTerms {
                    product: Some(2),
                    item: "Synthetic Soda".into(),
                    ordered: 1.into(),
                    rate: Money::from_minor_units(3600),
                }],
            },
        ))
        .unwrap();
    first.settings_profile(&form("0")).unwrap();

    let (other, mut second) = other_device(&root, "shop-details-second");
    let shop = second.shop.business_profile(Role::Owner).unwrap();
    assert_eq!(shop, &BusinessProfile::default(), "nothing was typed on it");
    for owner in [true, false] {
        second.set_owner(owner).unwrap();
        let estimate = second.estimate_html(bill).unwrap();
        for line in [
            "Synthetic Chilled &amp; Co",
            "Cold all day",
            "Shop 77, Synthetic Chowk",
            "9000000077",
            "FSSAI: 12345678901234",
            "GSTIN: 09ZZZZZ9999Z1Z9",
        ] {
            assert!(estimate.contains(line), "{owner} {line}: {estimate}");
        }
        assert!(!estimate.contains("Synthetic Proprietor"));
        let (_, image) = second.bill_image(bill).unwrap();
        assert!(format!("{image:?}").contains(NAME), "the shared picture");
        let (text, _) = second.bill_text(bill).unwrap();
        assert!(text.starts_with(&format!("*{NAME}*")), "{text}");
        let (_, words) = second.bill_share_words(bill).unwrap();
        assert!(words.starts_with(NAME), "{words}");
        let reminder = second.customer_reminder_url("batch1-customer").unwrap();
        assert!(reminder.contains("Synthetic%20Chilled"), "{reminder}");
        second.render("ratelist").unwrap();
        assert!(second.rate_copy_text().unwrap().contains(NAME));
        assert!(second.render("rateprint").unwrap().contains("Cold all day"));
        assert!(
            second
                .render("counter")
                .unwrap()
                .contains("Synthetic Chilled")
        );
        second.current = None;
        second.render("bill").unwrap();
        let (draft, _) = second.current.clone().unwrap();
        assert_eq!(draft.loading_rate(), Money::from_minor_units(150));
    }

    // The Manager's device holds what is printed, and neither a form nor a way to save one.
    let page = second.render("settings").unwrap();
    assert!(!page.contains("Business Profile") && !page.contains("9000000077"));
    assert_eq!(
        second.settings_profile(&form("1")),
        Err(crate::refusals::OWNER_ONLY.into())
    );
    assert!(second.outbox.entries().unwrap().is_empty());
    let held = second.held_stored().snapshot.shop.clone().unwrap();
    assert_eq!(
        (held.profile.owner.as_str(), held.profile.version),
        ("", 0),
        "the proprietor's name is printed nowhere"
    );
    drop(second);
    let mut second = Trial::open(&other.0, Some(day())).unwrap();

    // The Owner's own documents.
    let invoice = second.render("gst").unwrap();
    assert!(invoice.contains("Synthetic Chilled &amp; Co"), "{invoice}");
    assert!(invoice.contains("Shop 77, Synthetic Chowk") && invoice.contains("09ZZZZZ9999Z1Z9"));
    let number = second.posted.purchase_order_list(Role::Owner).unwrap().rows[0]
        .selection
        .number;
    let (_, order) = second.po_print(number).unwrap();
    assert!(order.contains("Synthetic Chilled &amp; Co") && order.contains("9000000077"));
    let page = second.render("settings").unwrap();
    for field in [
        r#"name="owner" value="Synthetic Proprietor""#,
        r#"name="loading" inputmode="decimal" value="1.50""#,
        r#"name="reorder" inputmode="numeric" value="9""#,
        r#"name="version" value="1""#,
    ] {
        assert!(page.contains(field), "{field}: {page}");
    }
    assert!(!page.contains("Not yet on the server"));
    let log = &page[page.find("Activity Log").unwrap()..];
    assert!(log.contains("Shop details saved"), "{log}");
    assert!(!log.contains("Synthetic Chilled") && !log.contains("09ZZZZZ"));
}

#[test]
fn a_save_from_a_form_opened_before_another_one_is_refused_whole() {
    let root = Root::new("shop-details-outdated");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.settings_profile(&form("0")).unwrap();
    let held = trial.shop_profile().unwrap();
    let late = Profile {
        tagline: "Typed on the form opened first".into(),
        ..form("0")
    };
    let error = trial.settings_profile(&late).unwrap_err();
    assert!(error.contains("nothing was saved") && error.contains("Open Settings again"));
    assert_eq!(trial.shop_profile().unwrap(), held, "and nothing is merged");
    assert_eq!(details_saved(&mut trial), 1);
    let error = trial.settings_profile(&form("")).unwrap_err();
    assert!(
        error.contains("has not received the shop's details"),
        "{error}"
    );
    trial
        .settings_profile(&Profile {
            version: "1".into(),
            ..late
        })
        .unwrap();
    assert_eq!(
        trial.shop_profile().unwrap().tagline,
        "Typed on the form opened first"
    );
}

#[test]
fn a_lost_answer_pressed_again_is_the_same_save() {
    let root = Root::new("shop-details-lost");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.authority.lose_next_response();
    trial.settings_profile(&form("0")).unwrap_err();
    trial.settings_profile(&form("0")).unwrap();
    assert_eq!(trial.message, "Profile saved ✓");
    assert_eq!(trial.shop_profile().unwrap().version, 1);
    assert_eq!(details_saved(&mut trial), 1);
    assert_eq!(trial.outbox.entries().unwrap().len(), 1);
    assert_eq!(trial.shop_profile().unwrap().name, NAME);
}

#[test]
fn a_profile_typed_on_this_device_waits_for_the_owner_to_save_it() {
    let root = Root::new("shop-details-typed");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    const NOTE: &str = "Not yet on the server";
    assert!(!trial.render("settings").unwrap().contains(NOTE));
    typed_here(&mut trial);
    drop(trial);
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.render("counter").unwrap();
    let page = trial.render("settings").unwrap();
    assert!(page.contains(NOTE) && page.contains(r#"value="Typed Here Traders""#));
    assert!(page.contains(r#"name="loading" inputmode="decimal" value="2.50""#));
    assert!(page.contains(r#"name="version" value="0""#));
    assert!(
        trial.outbox.entries().unwrap().is_empty(),
        "nothing is sent"
    );
    // Another command later, the server still has none of it.
    trial.send(&alm_sync::Intent::RecordRestore).unwrap();
    let (_second, other) = other_device(&root, "shop-details-typed-b");
    assert_eq!(other.shop_profile().unwrap(), BusinessProfile::default());
    // This device prints it as before until then.
    assert_eq!(trial.shop_header().unwrap().0, "Typed Here Traders");
    trial.set_owner(false).unwrap();
    assert_eq!(trial.shop_header().unwrap().0, "Typed Here Traders");
    trial.set_owner(true).unwrap();

    trial.settings_profile(&form("0")).unwrap();
    let page = trial.render("settings").unwrap();
    assert!(!page.contains(NOTE) && !page.contains("Typed Here Traders"));
    assert_eq!(trial.shop_header().unwrap().0, NAME);
    // What another device typed is not shown over what the server has.
    let (_third, mut other) = other_device(&root, "shop-details-typed-c");
    typed_here(&mut other);
    let page = other.render("settings").unwrap();
    assert!(!page.contains(NOTE) && page.contains("Synthetic Chilled &amp; Co"));
}

#[test]
fn a_restored_backup_puts_its_details_on_the_server() {
    let root = Root::new("shop-details-restore");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let blank = trial.backup_create().unwrap();
    typed_here(&mut trial);
    let typed = trial.backup_create().unwrap();
    trial.settings_profile(&form("0")).unwrap();
    let full = trial.backup_create().unwrap();
    let later = Profile {
        name: "Renamed Since".into(),
        reorder: "3".into(),
        ..form("1")
    };
    trial.settings_profile(&later).unwrap();

    trial.backup_restore(&full).unwrap();
    let details = trial.shop_profile().unwrap();
    assert_eq!((details.name.as_str(), details.version), (NAME, 3));
    assert_eq!(details.owner, "Synthetic Proprietor");
    assert_eq!(trial.held_reorder_default(), 9);
    let (_second, other) = other_device(&root, "shop-details-restore-b");
    assert_eq!(other.shop_profile().unwrap(), details);

    // The same backup again has nothing new to save.
    trial.backup_restore(&full).unwrap();
    assert_eq!(details_saved(&mut trial), 3);
    // One from before the first profile holds none, so the shop's stay.
    trial.backup_restore(&blank).unwrap();
    assert_eq!(trial.shop_profile().unwrap().name, NAME);
    assert_eq!(trial.held_reorder_default(), 5);
    // What was typed on a device before the server kept it is a profile as well.
    trial.backup_restore(&typed).unwrap();
    assert_eq!(trial.shop_profile().unwrap().name, "Typed Here Traders");
    assert_eq!(
        trial.shop_profile().unwrap().loading_charge(),
        Money::from_minor_units(250)
    );
}
