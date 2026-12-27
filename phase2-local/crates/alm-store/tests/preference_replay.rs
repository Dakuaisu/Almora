// allow: SIZE_OK - One shared fixture drives the explicit failure and recovery matrix.
use alm_core::confirmation::{
    BalanceMode, ConfirmationError, ConfirmationFixture, CustomerReceiptInput, EstimateDisplay,
    EstimateLineDisplay, EstimateRequest, ReceiptMode, RequestId,
};
use alm_core::preferences::{Preference, Theme};
use alm_core::synthetic_read_model::{BusinessProfile, Customer, Records};
use alm_core::{
    AccessDenied, BillDate, DraftCustomer, DraftCustomerId, DraftId, DraftLine, LocalSales, Money,
    ProductId, ProvisionalDraft, Role,
};
use alm_store::preferences::Preferences;
use alm_store::synthetic_read_model::Store;

mod scratch_retry {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../alm-store/tests/common/scratch_retry.rs"
    ));
}

fn projection(preferences: &Preferences) -> (&'static str, Option<Money>, BalanceMode) {
    (
        preferences.theme().data_theme(),
        preferences.present_money(Money::from_minor_units(12345)),
        preferences.balance_mode(),
    )
}
use std::{
    fs,
    num::NonZeroU32,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn preference_failures_replay_without_changing_business_or_permissions() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = scratch_retry::create(&root, &format!("preference-replay-{nonce}-")).unwrap();
    let keys = dir.join("preferences");
    fs::create_dir(&keys).unwrap();
    let records = Records {
        reorder_default: 9,
        products: vec![],
        customers: vec![Customer {
            name: "Replay Buyer".into(),
            mobile: String::new(),
            address: String::new(),
            balance_minor: 12345,
            gstin: String::new(),
        }],
        sales: vec![],
        receipts: vec![],
    };
    let archive = dir.join("business.json");
    let mut store = Store::create(&archive, Role::Owner, records.clone()).unwrap();
    let profile = BusinessProfile {
        fssai: "fixture-license".into(),
        ..BusinessProfile::default()
    };
    store
        .save_business_profile(Role::Owner, &profile, 1, "fixture")
        .unwrap();
    let saved_profile = store.business_profile(Role::Owner).unwrap().clone();
    let archive_bytes = fs::read(&archive).unwrap();

    let mut preferences = Preferences::load(&keys);
    assert_eq!(preferences.theme(), Theme::Light);
    assert_eq!(preferences.theme().data_theme(), "light");
    assert_eq!(preferences.balance_mode(), BalanceMode::AsOnBillDate);
    assert_eq!(
        preferences.present_money(Money::from_minor_units(12345)),
        Some(Money::from_minor_units(12345))
    );
    for value in [
        Preference::Theme(Theme::Dark),
        Preference::Privacy(true),
        Preference::Balance(BalanceMode::Latest),
    ] {
        preferences.set(value);
    }
    let loaded = Preferences::load(&keys);
    assert_eq!(loaded.theme(), Theme::Dark);
    assert_eq!(loaded.theme().data_theme(), "dark");
    assert_eq!(loaded.present_money(Money::from_minor_units(12345)), None);
    assert_eq!(loaded.balance_mode(), BalanceMode::Latest);
    assert_eq!(fs::read(&archive).unwrap(), archive_bytes);

    let product = ProductId::new(17);
    let sale = DraftId::new(31);
    let buyer = DraftCustomerId::new("replay-buyer".into());
    let date = BillDate::new(2025, 2, 21).unwrap();
    let today = BillDate::new(2025, 3, 1).unwrap();
    let draft = ProvisionalDraft::new(
        sale,
        vec![DraftLine::new(product, NonZeroU32::new(2).unwrap())],
    )
    .with_bill_date(Some(date))
    .with_customer(DraftCustomer::Selected {
        id: buyer.clone(),
        name: "Replay Buyer".into(),
    });
    let mut fixture = ConfirmationFixture::with_ordered_lots(
        product,
        &[(3, Money::from_minor_units(1000))],
        Money::from_minor_units(12500),
    )
    .unwrap();
    // A customer on file, as the Latest estimate needs (`invLiveOk`, L4222-4224).
    fixture.register_customer(Role::Owner, &buyer).unwrap();
    fixture.register_draft(draft.clone()).unwrap();
    let review = fixture
        .review_named(Role::Owner, sale, Money::from_minor_units(10000))
        .unwrap();
    fixture
        .confirm(Role::Owner, RequestId::new(1), &review)
        .unwrap();
    fixture
        .record_customer_receipt(
            Role::Owner,
            CustomerReceiptInput {
                customer_id: buyer,
                date: today,
                amount: Money::from_minor_units(6000),
                mode: ReceiptMode::Cash,
            },
        )
        .unwrap();
    let lines = [EstimateLineDisplay {
        product,
        label: "Replay Cola",
    }];
    let render = |mode| {
        let mut docs = Vec::new();
        fixture
            .print_estimate(
                EstimateRequest {
                    role: Role::Owner,
                    draft_id: sale,
                    balance_mode: mode,
                    display: EstimateDisplay {
                        today,
                        lines: &lines,
                    },
                },
                &mut |doc| docs.push(doc),
            )
            .unwrap();
        docs.remove(0).html
    };
    let balance_row = |mode| match mode {
        BalanceMode::AsOnBillDate => {
            r#"Balance Due</td><td style="padding:7px 10px;text-align:right;font-weight:800;color:#b91c1c">₹150</td>"#
        }
        BalanceMode::Latest => {
            r#"Total Due <span style="font-size:11px;font-weight:600">(as on 01-Mar-2025)</span></td><td style="padding:7px 10px;text-align:right;font-weight:800;color:#b91c1c">₹90</td>"#
        }
    };
    let saved_html = render(loaded.balance_mode());
    assert!(saved_html.contains("Bill To:</span> <b>Replay Buyer</b>"));
    assert!(saved_html.contains(balance_row(BalanceMode::Latest)));

    let visible = Some(Money::from_minor_units(12345));
    let defaults = ("light", visible, BalanceMode::AsOnBillDate);
    let saved = ("dark", None, BalanceMode::Latest);
    for (saved_baseline, cases) in [
        (
            true,
            [
                (
                    "theme",
                    Preference::Theme(Theme::Light),
                    ("light", None, BalanceMode::Latest),
                ),
                (
                    "privacy",
                    Preference::Privacy(false),
                    ("dark", visible, BalanceMode::Latest),
                ),
                (
                    "balance",
                    Preference::Balance(BalanceMode::AsOnBillDate),
                    ("dark", None, BalanceMode::AsOnBillDate),
                ),
            ],
        ),
        (
            false,
            [
                (
                    "theme",
                    Preference::Theme(Theme::Dark),
                    ("dark", visible, BalanceMode::AsOnBillDate),
                ),
                (
                    "privacy",
                    Preference::Privacy(true),
                    ("light", None, BalanceMode::AsOnBillDate),
                ),
                (
                    "balance",
                    Preference::Balance(BalanceMode::Latest),
                    ("light", visible, BalanceMode::Latest),
                ),
            ],
        ),
    ] {
        for (key, failed, expected_current) in cases {
            let case_dir = dir.join(format!("case-{saved_baseline}-{key}"));
            fs::create_dir(&case_dir).unwrap();
            if saved_baseline {
                for name in ["theme", "privacy", "balance"] {
                    fs::copy(keys.join(name), case_dir.join(name)).unwrap();
                }
            }
            let mut session = Preferences::load(&case_dir);
            let expected_reopened = if saved_baseline { saved } else { defaults };
            assert_eq!(projection(&session), expected_reopened);
            // A real publication error, not an orphaned stage that later saves can ignore.
            let path = case_dir.join(key);
            let prior = case_dir.join("prior-value");
            if saved_baseline {
                fs::rename(&path, &prior).unwrap();
            }
            fs::create_dir(&path).unwrap();
            session.set(failed);
            let current = projection(&session);
            assert_eq!(current, expected_current);
            let current_row = balance_row(expected_current.2);
            assert!(render(current.2).contains(current_row));
            fs::remove_dir(&path).unwrap();
            if saved_baseline {
                fs::rename(&prior, &path).unwrap();
            }
            let reopened = projection(&Preferences::load(&case_dir));
            assert_eq!(reopened, expected_reopened);
            let reopened_row = balance_row(expected_reopened.2);
            assert!(render(reopened.2).contains(reopened_row));
            println!(
                "write {key} saved={saved_baseline}: current expected={expected_current:?} observed={current:?} {current_row}; reopened expected={expected_reopened:?} observed={reopened:?} {reopened_row}"
            );
        }
    }
    assert!(
        render(BalanceMode::AsOnBillDate)
            .contains(r#"<td>Replay Cola</td><td style="text-align:center"></td><td class="num"></td><td class="num"></td><td class="num">125</td><td class="num">2</td><td class="num">₹250</td>"#)
    );
    let mut local = LocalSales::new(Money::from_minor_units(500));
    for privacy in [true, false] {
        preferences.set(Preference::Privacy(privacy));
        assert_eq!(
            preferences.present_money(Money::from_minor_units(12345)),
            if privacy { None } else { visible }
        );
        assert_eq!(
            fixture.review_named(Role::Manager, sale, Money::from_minor_units(0)),
            Err(ConfirmationError::AccessDenied)
        );
        assert!(matches!(
            store.backup(Role::Manager),
            Err(alm_core::synthetic_read_model::Error::AccessDenied)
        ));
        assert_eq!(
            local.session(Role::Manager).total_profit(),
            Err(AccessDenied)
        );
        local
            .session(Role::Manager)
            .save_draft(draft.clone())
            .unwrap();
        assert_eq!(
            local.session(Role::Manager).reopen_draft(sale).unwrap(),
            Some(draft.clone())
        );
        println!("privacy={privacy}: expected/observed manager denial and provisional save/reopen");
    }
    preferences.set(Preference::Privacy(true));

    for key in ["theme", "privacy", "balance"] {
        fs::rename(keys.join(key), keys.join(format!("{key}.saved"))).unwrap();
        fs::create_dir(keys.join(key)).unwrap();
        assert!(fs::read(keys.join(key)).is_err());
    }
    let failed_reads = Preferences::load(&keys);
    assert_eq!(failed_reads.theme(), Theme::Light);
    assert_eq!(
        failed_reads.present_money(Money::from_minor_units(12345)),
        Some(Money::from_minor_units(12345))
    );
    assert_eq!(failed_reads.balance_mode(), BalanceMode::AsOnBillDate);
    let failed_html = render(failed_reads.balance_mode());
    assert!(failed_html.contains(r#"Balance Due</td><td style="padding:7px 10px;text-align:right;font-weight:800;color:#b91c1c">₹150</td>"#));
    assert!(failed_html.contains(r#"<td>Replay Cola</td><td style="text-align:center"></td><td class="num"></td><td class="num"></td><td class="num">125</td><td class="num">2</td><td class="num">₹250</td>"#));
    assert_eq!(fs::read(&archive).unwrap(), archive_bytes);
    let reopened = Store::open(&archive, Role::Owner).unwrap();
    assert_eq!(reopened.records(Role::Owner).unwrap(), &records);
    assert_eq!(
        reopened.business_profile(Role::Owner).unwrap(),
        &saved_profile
    );
    for key in ["theme", "privacy", "balance"] {
        fs::remove_dir(keys.join(key)).unwrap();
        fs::rename(keys.join(format!("{key}.saved")), keys.join(key)).unwrap();
    }
    let restored = Preferences::load(&keys);
    assert_eq!(projection(&restored), saved);
    let restored_html = render(restored.balance_mode());
    assert!(restored_html.contains(r#"Total Due <span style="font-size:11px;font-weight:600">(as on 01-Mar-2025)</span></td><td style="padding:7px 10px;text-align:right;font-weight:800;color:#b91c1c">₹90</td>"#));
    assert!(
        restored_html.contains(r#"<td>Replay Cola</td><td style="text-align:center"></td><td class="num"></td><td class="num"></td><td class="num">125</td><td class="num">2</td><td class="num">₹250</td>"#)
    );
    assert_eq!(fs::read(&archive).unwrap(), archive_bytes);
    let reopened = Store::open(&archive, Role::Owner).unwrap();
    assert_eq!(reopened.records(Role::Owner).unwrap(), &records);
    assert_eq!(
        reopened.business_profile(Role::Owner).unwrap(),
        &saved_profile
    );
    println!(
        "read failure expected={defaults:?} observed={:?}; restored expected={saved:?} observed={:?}; business bytes/profile/records unchanged",
        projection(&failed_reads),
        projection(&restored)
    );
    fs::remove_dir_all(dir).unwrap();
}
