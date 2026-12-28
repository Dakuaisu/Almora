use alm_core::Role;
use alm_core::preferences::{Preference, Theme};
use alm_core::synthetic_read_model::Records;
use alm_store::preferences::Preferences;
use alm_store::synthetic_read_model::Store;
use alm_store::{ProjectionStore, SqliteSales};
use std::path::PathBuf;

struct Root(PathBuf);
impl Root {
    fn new(tag: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("alm-interrupted-{}-{tag}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        Self(root)
    }
}
impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_reserved_empty_store_initializes_at_its_derived_path() {
    let root = Root::new("sqlite");
    for (directory, file) in [
        ("manager-accounts", "account-61.sqlite3"),
        ("projections", "account-61-owner.sqlite3"),
    ] {
        std::fs::create_dir(root.0.join(directory)).unwrap();
        std::fs::File::create(root.0.join(directory).join(file)).unwrap();
    }
    let drafts = alm_core::LocalSales::open_manager_account(&root.0, "a").unwrap();
    assert!(drafts.draft_ids().unwrap().is_empty());
    let owner = ProjectionStore::open_scoped(&root.0, "a", Role::Owner).unwrap();
    assert!(owner.checkpoint().unwrap().is_none());
    drop(owner);
    std::fs::copy(
        root.0.join("projections/account-61-owner.sqlite3"),
        root.0.join("projections/account-62-owner.sqlite3"),
    )
    .unwrap();
    assert!(ProjectionStore::open_scoped(&root.0, "b", Role::Owner).is_err());
}

#[test]
fn stale_stages_neither_publish_partial_archives_nor_block_saves() {
    let root = Root::new("staged");
    let shop = root.0.join("shop.json");
    // Left over from an interrupted write; it is never mistaken for the published archive.
    std::fs::write(root.0.join("shop.json.stage-123-0"), b"{\"version\":").unwrap();
    std::fs::write(root.0.join("shop.setting-stage"), b"partial").unwrap();
    std::fs::write(root.0.join("theme.stage"), b"partial").unwrap();
    assert!(!shop.exists());
    let mut store = Store::create(
        &shop,
        Role::Owner,
        Records {
            reorder_default: 5,
            products: Vec::new(),
            customers: Vec::new(),
            sales: Vec::new(),
            receipts: Vec::new(),
        },
    )
    .unwrap();
    store.set_reorder_default(Role::Owner, 11).unwrap();
    assert_eq!(
        Store::open(&shop, Role::Owner)
            .unwrap()
            .records(Role::Owner)
            .unwrap()
            .reorder_default,
        11
    );
    Preferences::load(&root.0).set(Preference::Theme(Theme::Dark));
    assert_eq!(Preferences::load(&root.0).theme(), Theme::Dark);
}

#[test]
fn scrub_keeps_formatted_settings_file_without_replacing_it() {
    let root = Root::new("scrub-settings");
    let shop = root.0.join("shop.json");
    let original = br#"{
  "profile": {"name":"Current shop", "device":"current", "version":4},
  "records": {"receipts":[], "sales":[], "customers":[], "products":[], "reorder_default":17},
  "version": 1
}
"#;
    std::fs::write(&shop, original).unwrap();
    let mut store = Store::open(&shop, Role::Owner).unwrap();
    let link = root.0.join("original-link");
    std::fs::hard_link(&shop, &link).unwrap();

    store.scrub_to_settings(Role::Owner).unwrap();

    assert_eq!(std::fs::read(&shop).unwrap(), original);
    std::fs::write(&link, b"same file").unwrap();
    assert_eq!(std::fs::read(&shop).unwrap(), b"same file");
}

#[test]
fn scrub_uses_current_file_and_removes_extra_archive_sections() {
    let root = Root::new("scrub-current");
    let shop = root.0.join("shop.json");
    let settings = br#"{"version":1,"records":{"reorder_default":3,"products":[],"customers":[],"sales":[],"receipts":[]}}"#;
    std::fs::write(&shop, settings).unwrap();
    let mut store = Store::open(&shop, Role::Owner).unwrap();
    let current = br#"{"version":1,"records":{"reorder_default":17,"products":[],"customers":[],"sales":[],"receipts":[]},"profile":{"name":"Shop","tagline":"Tag","owner":"Owner","mobile":"123","address":"Address","loading_charge_minor":250,"fssai":"F","gstin":"G","show_fssai":false,"show_gstin":true,"version":4,"modified_at":5,"device":"device"},"gst":[]}"#;
    std::fs::write(&shop, current).unwrap();
    let expected = Store::open(&shop, Role::Owner)
        .unwrap()
        .business_profile(Role::Owner)
        .unwrap()
        .clone();

    store.scrub_to_settings(Role::Owner).unwrap();

    assert_eq!(store.records(Role::Owner).unwrap().reorder_default, 17);
    assert_eq!(store.business_profile(Role::Owner).unwrap(), &expected);
    assert_eq!(
        std::fs::read(&shop).unwrap(),
        store.settings_archive(Role::Owner).unwrap()
    );
}

#[test]
fn scrub_rejects_unrecognized_fields_without_rewriting() {
    let root = Root::new("scrub-unknown");
    let shop = root.0.join("shop.json");
    let settings = br#"{"version":1,"records":{"reorder_default":3,"products":[],"customers":[],"sales":[],"receipts":[]}}"#;
    std::fs::write(&shop, settings).unwrap();
    let mut store = Store::open(&shop, Role::Owner).unwrap();
    let unknown = br#"{"version":1,"records":{"reorder_default":3,"products":[],"customers":[],"sales":[],"receipts":[]},"unexpected":[]}"#;
    std::fs::write(&shop, unknown).unwrap();

    assert!(store.scrub_to_settings(Role::Owner).is_err());

    assert_eq!(std::fs::read(&shop).unwrap(), unknown);
}

#[test]
fn raw_manager_projection_checks_owner_only_fields_before_writing() {
    use alm_core::projection::{ProjectionBatch, StoredRows, stored::LIST_EDITS};
    let root = Root::new("manager-projection");
    let mut store = ProjectionStore::open_scoped(&root.0, "a", Role::Manager).unwrap();
    let batch = ProjectionBatch {
        role: Role::Manager,
        checkpoint: 1,
        as_of_ms: 1,
        snapshot: Some(Default::default()),
        rows: None,
    };
    let rows = |rest: &str, product: &str| StoredRows {
        format: LIST_EDITS,
        rest: rest.into(),
        lists: [(
            "manager.book.products".into(),
            vec![("row-1".into(), product.into())],
        )]
        .into(),
    };
    let good = rows(
        r#"{"manager":{"loading":0}}"#,
        r#"{"item":"Buy more tea","sell":123}"#,
    );
    store.apply_with_rows(&batch, &good).unwrap();
    for raw in [
        rows(
            r#"{"manager":{"owner":{"setting":42}}}"#,
            r#"{"item":"Tea"}"#,
        ),
        rows("{}", r#"{"item":"Tea","buy":41}"#),
        rows("{}", r#"{"item":"Tea","margin":42}"#),
        rows("{}", r#"{"item":"Tea","lots":[]}"#),
        rows("{}", r#"{"item":"Tea","owner":true}"#),
    ] {
        assert!(matches!(
            store.apply_with_rows(&batch, &raw),
            Err(alm_store::ProjectionError::Rejected)
        ));
        assert_eq!(store.stored_rows().unwrap().unwrap(), good);
    }
}
