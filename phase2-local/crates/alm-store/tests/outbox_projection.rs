//! Outbox and projection storage: written before sending, unknown after a restart, scoped per
//! account and role, applied with checkpoint progress, and cost-free on a Manager device.
use alm_core::confirmation::manual_cashbook::CashBookAmounts;
use alm_core::projection::{
    OwnerValues, ProjectedCashDay, ProjectedCrate, ProjectedCustomer, ProjectedGodownRow,
    ProjectedGstBill, ProjectedProduct, ProjectedProductTerms, ProjectedPurchaseLine,
    ProjectedPurchaseOrder, ProjectedSale, ProjectedStock, ProjectedSupplier, ProjectionBatch,
    ProjectionSnapshot, ShopDetails, StoredRows,
    rows::encode_rows,
    stored::{LIST_EDITS, ListEdit, RowEdits, list_sum},
};
use alm_core::synthetic_read_model::BusinessProfile;
use alm_core::{BillDate, Money, Role};
use alm_store::{Outbox, OutboxError, OutboxStatus, ProjectionError, ProjectionStore};

#[path = "outbox_projection/scrub.rs"]
mod scrub;

mod scratch_retry {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../alm-store/tests/common/scratch_retry.rs"
    ));
}

struct Root(std::path::PathBuf);

impl Root {
    fn new(label: &str) -> Self {
        let path =
            scratch_retry::create(&std::env::temp_dir(), &format!("alm-store-{label}-")).unwrap();
        Self(path)
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn money(paise: i64) -> Money {
    Money::from_minor_units(paise)
}

fn owner_snapshot() -> ProjectionSnapshot {
    let day = BillDate::new(2025, 4, 30).unwrap();
    ProjectionSnapshot {
        sales_unsupported: None,
        sales: vec![ProjectedSale {
            draft_id: alm_core::DraftId::new(1),
            invoice: 1,
            date: day,
            customer: "Synthetic Customer".into(),
            items: vec!["Synthetic Lime".into(), "Synthetic Soda".into()],
            lines: 2,
            packets: 3,
            total: money(30_350),
            paid: money(2_000),
            mode: alm_core::confirmation::PaymentMode::Cash,
            cancelled: false,
            cancel_reason: None,
            balance: money(28_350),
        }],
        receipts: Vec::new(),
        customers: vec![ProjectedCustomer {
            id: "batch1-customer".into(),
            name: "Synthetic Customer".into(),
            balance: money(28_350),
            mobile: "90000 00001".into(),
            addr1: "12 Synthetic Lane".into(),
            addr2: "Kanpur".into(),
            gstin: String::new(),
        }],
        customer_names: Vec::new(),
        stock: vec![ProjectedStock {
            product: 1,
            item: "Synthetic Lime".into(),
            brand: String::new(),
            on_hand: 48,
            reorder_level: 5,
        }],
        catalog: vec![ProjectedProduct {
            id: 1,
            name: "Synthetic Lime".into(),
            rate: money(12_050),
            label: alm_core::confirmation::ProductLabel {
                pack_size: "600 ml".into(),
                uom: "Crate".into(),
                mrp: Some(money(600)),
            },
            pack: 24,
        }],
        cash_days: vec![ProjectedCashDay {
            id: 1,
            date: day,
            amounts: CashBookAmounts {
                cash: money(2_000),
                ..CashBookAmounts::ZERO
            },
            notes: alm_core::confirmation::manual_cashbook::CashDayNotes {
                goods: "Water Sure".into(),
                misc: String::new(),
            },
        }],
        products: vec![ProjectedProductTerms {
            id: 1,
            item: "Synthetic Lime".into(),
            brand: "Synthetic".into(),
            sell: money(12_050),
            reorder_level: 5,
            label: alm_core::confirmation::ProductLabel {
                pack_size: "600 ml".into(),
                uom: "Crate".into(),
                mrp: None,
            },
        }],
        suppliers: vec![ProjectedSupplier {
            id: 0,
            name: "Synthetic Wholesale".into(),
            mobile: String::new(),
            note: String::new(),
            deleted: false,
        }],
        crates: vec![ProjectedCrate {
            id: 1,
            name: "Party crate".into(),
            price: money(50_000),
            components: 2,
        }],
        godown: vec![ProjectedGodownRow {
            item: "Synthetic Soda".into(),
            cases: 4.into(),
            note: "back room".into(),
        }],
        gst_bills: vec![ProjectedGstBill {
            id: 1,
            number: 1,
            date: day,
            customer: "Synthetic GST Buyer".into(),
            cancelled: false,
        }],
        owner: Some(OwnerValues {
            sale_costs: vec![(
                alm_core::DraftId::new(1),
                money(30_350),
                Some(money(17_777)),
            )],
            stock_value: Some(money(333_333)),
            buy_rates: vec![(1, money(7_000))],
            supplier_prices: vec![(1, 0, money(6_900))],
            purchase_orders: vec![ProjectedPurchaseOrder {
                id: 0,
                supplier: "Synthetic Wholesale".into(),
                date: day,
                status: "PartiallyReceived".into(),
                lines: vec![ProjectedPurchaseLine {
                    item: "Synthetic Lime".into(),
                    product: Some(1),
                    ordered: 10.into(),
                    received: 4.into(),
                    remaining: 6.into(),
                    rate: money(6_900),
                }],
            }],
            book: alm_core::projection::book::OwnerBook {
                settings: alm_core::projection::book::BookSettings {
                    reorder_default: 7,
                    ..Default::default()
                },
                gst_deleted: vec![3],
                ..Default::default()
            },
        }),
        manager: None,
        shop: Some(ShopDetails {
            saved: true,
            profile: BusinessProfile {
                name: "Synthetic Drinks".into(),
                owner: "Synthetic Proprietor".into(),
                loading_charge_minor: 150,
                show_fssai: Some(true),
                show_gstin: Some(false),
                version: 3,
                ..BusinessProfile::default()
            },
        }),
    }
}

fn batch(role: Role, checkpoint: u64, snapshot: Option<ProjectionSnapshot>) -> ProjectionBatch {
    ProjectionBatch {
        role,
        checkpoint,
        as_of_ms: 1_700_000_000_000 + checkpoint,
        snapshot,
        rows: None,
    }
}

#[test]
fn outbox_stores_before_sending_and_marks_in_flight_intents_unknown_after_restart() {
    let root = Root::new("outbox");
    let mut outbox = Outbox::open_scoped(&root.0, "trial").unwrap();
    let id = outbox.next_request_id("trial").unwrap();
    assert_eq!(id, "trial-1");
    let entry = outbox.record(&id, "cancel draft=1").unwrap();
    assert_eq!(entry.status, OutboxStatus::Pending);
    assert_eq!(outbox.record(&id, "cancel draft=1").unwrap(), entry);
    assert!(matches!(
        outbox.record(&id, "cancel draft=2"),
        Err(OutboxError::Conflict)
    ));
    let done = outbox.next_request_id("trial").unwrap();
    outbox.record(&done, "restore draft=1").unwrap();
    outbox
        .mark(&done, OutboxStatus::Confirmed, Some("done"))
        .unwrap();
    drop(outbox);

    let outbox = Outbox::open_scoped(&root.0, "trial").unwrap();
    let entries = outbox.entries().unwrap();
    assert_eq!(
        entries[0].status,
        OutboxStatus::Unknown,
        "in flight at restart"
    );
    assert_eq!(entries[1].status, OutboxStatus::Confirmed);
    assert_eq!(entries[1].outcome.as_deref(), Some("done"));
    assert_eq!(outbox.unresolved().unwrap().len(), 1);
    assert_eq!(outbox.next_request_id("trial").unwrap(), "trial-3");
    let other = Outbox::open_scoped(&root.0, "other").unwrap();
    assert!(
        other.entries().unwrap().is_empty(),
        "accounts never share an outbox"
    );
}

#[test]
fn projection_applies_with_checkpoint_survives_restart_and_rebuilds() {
    let root = Root::new("projection");
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    assert_eq!(store.load().unwrap(), None);
    store
        .apply(&batch(Role::Owner, 3, Some(owner_snapshot())))
        .unwrap();
    drop(store);
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    let stored = store.load().unwrap().unwrap();
    assert_eq!((stored.checkpoint, stored.as_of_ms), (3, 1_700_000_000_003));
    assert_eq!(stored.snapshot, owner_snapshot());
    store.apply(&batch(Role::Owner, 4, None)).unwrap();
    let stored = store.load().unwrap().unwrap();
    assert_eq!(stored.checkpoint, 4);
    assert_eq!(
        stored.snapshot,
        owner_snapshot(),
        "no change keeps the rows"
    );
    assert!(matches!(
        store.apply(&batch(Role::Owner, 2, Some(ProjectionSnapshot::default()))),
        Err(ProjectionError::Rejected)
    ));
    assert!(matches!(
        store.apply(&batch(Role::Manager, 9, None)),
        Err(ProjectionError::Rejected)
    ));
    assert_eq!(store.load().unwrap().unwrap().checkpoint, 4);
    store.clear().unwrap();
    assert_eq!(store.load().unwrap(), None);
    store
        .apply(&batch(Role::Owner, 1, Some(owner_snapshot())))
        .unwrap();
    assert_eq!(store.load().unwrap().unwrap().snapshot, owner_snapshot());
    assert!(
        ProjectionStore::open_scoped(&root.0, "other", Role::Owner)
            .unwrap()
            .load()
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_manager_projection_file_holds_no_costs_margins_or_fifo_values() {
    let root = Root::new("manager-projection");
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Manager).unwrap();
    assert!(matches!(
        store.apply(&batch(Role::Manager, 1, Some(owner_snapshot()))),
        Err(ProjectionError::Rejected)
    ));
    let manager = ProjectionSnapshot {
        catalog: owner_snapshot().catalog,
        ..ProjectionSnapshot::default()
    };
    store
        .apply(&batch(Role::Manager, 1, Some(manager.clone())))
        .unwrap();
    assert_eq!(store.load().unwrap().unwrap().snapshot, manager);
    drop(store);
    let dir = root.0.canonicalize().unwrap().join("projections");
    let files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    let mut bytes = Vec::new();
    for file in &files {
        bytes.extend(std::fs::read(file).unwrap());
    }
    let text = String::from_utf8_lossy(&bytes).to_lowercase();
    for word in [
        "cost", "margin", "fifo", "profit", "owner_", "buy", "17777", "333333",
    ] {
        assert!(
            !text.contains(word),
            "{word} in the Manager projection file"
        );
    }
    assert!(text.contains("synthetic lime"));
}

/// The tables and columns of a file, as SQLite lists them.
fn schema(file: &std::path::Path) -> Vec<(String, String)> {
    rusqlite::Connection::open(file)
        .unwrap()
        .prepare("SELECT name, sql FROM sqlite_schema WHERE sql IS NOT NULL ORDER BY name")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// Puts a file at checkpoint 3 under `root` as the app wrote it before the rows were kept once
/// (`older_projection`), then changed by `change` into one from before that.
fn older_file(root: &Root, role: Role, change: &str) -> std::path::PathBuf {
    let (name, dump) = match role {
        Role::Owner => ("owner", include_str!("older_projection/owner.sql")),
        Role::Manager => ("manager", include_str!("older_projection/manager.sql")),
    };
    let directory = root.0.join("projections");
    std::fs::create_dir(&directory).unwrap();
    let file = directory.join(format!("account-747269616c-{name}.sqlite3"));
    let conn = rusqlite::Connection::open(&file).unwrap();
    conn.execute_batch(dump).unwrap();
    conn.execute_batch(change).unwrap();
    file
}

/// Opens an older file: it shows nothing and asks for everything.
fn open_older(root: &Root, role: Role) -> ProjectionStore {
    let store = ProjectionStore::open_scoped(&root.0, "trial", role).unwrap();
    assert_eq!(store.load().unwrap(), None, "{role:?}: rebuilt by a pull");
    assert_eq!(store.checkpoint().unwrap(), None, "{role:?}");
    assert_eq!(store.stored_rows().unwrap(), None, "{role:?}");
    store
}

/// A file from before the rows were kept once becomes the same as a new one: none of its tables
/// or rows stay, and the next full pull fills it. The drafts, the outbox and the settings
/// beside it are not touched.
#[test]
fn a_projection_file_from_before_the_rows_were_kept_once_is_replaced_by_one_full_pull() {
    use alm_core::{DraftId, DraftLine, LocalSales, ProductId, ProvisionalDraft};
    use alm_store::SqliteSales as _;
    use alm_store::preferences::Preferences;
    let fresh = Root::new("fresh-file");
    for role in [Role::Owner, Role::Manager] {
        let root = Root::new(&format!("before-kept-once-{role:?}"));
        let line = DraftLine::new(ProductId::new(1), std::num::NonZeroU32::MIN);
        let draft = ProvisionalDraft::new(DraftId::new(1), vec![line]);
        LocalSales::open_manager_account(&root.0, "trial")
            .unwrap()
            .save_draft(draft.clone())
            .unwrap();
        let settings = root.0.join("preferences");
        std::fs::create_dir(&settings).unwrap();
        Preferences::load(&settings).set(alm_core::preferences::Preference::Privacy(true));
        let saved = files(&settings);
        assert!(!saved.is_empty());
        let mut outbox = Outbox::open_scoped(&root.0, "trial").unwrap();
        let id = outbox.next_request_id("trial").unwrap();
        outbox.record(&id, "cancel draft=1").unwrap();
        outbox
            .mark(&id, OutboxStatus::Confirmed, Some("done"))
            .unwrap();
        let waiting = outbox.entries().unwrap();
        drop(outbox);
        let file = older_file(&root, role, "");
        let mut store = open_older(&root, role);
        let snapshot = match role {
            Role::Owner => owner_snapshot(),
            Role::Manager => ProjectionSnapshot {
                catalog: owner_snapshot().catalog,
                ..ProjectionSnapshot::default()
            },
        };
        // A lower checkpoint than the older file's: nothing of it is compared any more.
        store
            .replace(&batch(role, 1, Some(snapshot.clone())), None)
            .unwrap();
        drop(store);
        let store = ProjectionStore::open_scoped(&root.0, "trial", role).unwrap();
        let stored = store.load().unwrap().unwrap();
        assert_eq!((stored.checkpoint, stored.snapshot), (1, snapshot));
        drop(store);
        drop(ProjectionStore::open_scoped(&fresh.0, "trial", role).unwrap());
        let new = fresh.0.join("projections").join(file.file_name().unwrap());
        assert_eq!(schema(&file), schema(&new), "{role:?}");
        let outbox = Outbox::open_scoped(&root.0, "trial").unwrap();
        assert_eq!(outbox.entries().unwrap(), waiting);
        let drafts = LocalSales::open_manager_account(&root.0, "trial").unwrap();
        assert_eq!(drafts.reopen_draft(DraftId::new(1)).unwrap(), Some(draft));
        assert_eq!(files(&settings), saved);
    }
}

/// The files of one directory with what they hold.
fn files(directory: &std::path::Path) -> std::collections::BTreeMap<std::path::PathBuf, Vec<u8>> {
    std::fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .map(|path| (path.clone(), std::fs::read(&path).unwrap()))
        .collect()
}

/// A file written before the book rows and customer contacts (its Owner sections are the
/// simulation's old state) opens, gains the new tables and is rebuilt on the next pull.
#[test]
fn an_older_projection_file_is_upgraded_and_rebuilt() {
    let root = Root::new("older-file");
    older_file(
        &root,
        Role::Owner,
        "DROP TABLE projected_customer_contacts;
         DELETE FROM owner_state_sections;
         INSERT INTO owner_state_sections VALUES ('catalog', '{\"products\": {}}');",
    );
    let mut store = open_older(&root, Role::Owner);
    store
        .apply(&batch(Role::Owner, 4, Some(owner_snapshot())))
        .unwrap();
    assert_eq!(store.load().unwrap().unwrap().snapshot, owner_snapshot());
}

/// DEC-039: a device file from before Pack Size, Unit and MRP (no label tables) opens, gains
/// the tables and is rebuilt on the next pull, which then carries the labels for both roles.
#[test]
fn a_projection_file_from_before_product_labels_is_upgraded_and_rebuilt() {
    for role in [Role::Owner, Role::Manager] {
        let root = Root::new(&format!("before-labels-{role:?}"));
        let snapshot = match role {
            Role::Owner => owner_snapshot(),
            Role::Manager => ProjectionSnapshot {
                catalog: owner_snapshot().catalog,
                ..ProjectionSnapshot::default()
            },
        };
        older_file(
            &root,
            role,
            "DROP TABLE projected_product_labels; DROP TABLE projected_catalog_labels;",
        );
        let mut store = ProjectionStore::open_scoped(&root.0, "trial", role).unwrap();
        assert_eq!(
            store.load().unwrap(),
            None,
            "{role:?}: rebuilt from the authority"
        );
        store
            .apply(&batch(role, 4, Some(snapshot.clone())))
            .unwrap();
        let loaded = store.load().unwrap().unwrap().snapshot;
        assert_eq!(loaded, snapshot, "{role:?}");
        assert_eq!(loaded.catalog[0].label.mrp, Some(money(600)));
        assert_eq!(loaded.catalog[0].pack, 24);
    }
}

/// A file from before drafts carried their device (draft IDs in INTEGER columns) is recreated
/// with text draft IDs and rebuilt on the next pull; a device's draft ID then round-trips.
#[test]
fn a_projection_file_with_numeric_draft_ids_is_rebuilt_with_device_draft_ids() {
    let root = Root::new("numeric-drafts");
    older_file(
        &root,
        Role::Owner,
        "DROP TABLE projected_sales; DROP TABLE owner_sale_costs; DROP TABLE projected_notes;
         CREATE TABLE projected_notes (id INTEGER PRIMARY KEY CHECK (id = 1),
             sales_unsupported INTEGER) STRICT;
         CREATE TABLE projected_sales (position INTEGER PRIMARY KEY, draft_id INTEGER NOT NULL,
             invoice INTEGER NOT NULL, date TEXT NOT NULL, customer TEXT NOT NULL,
             items TEXT NOT NULL, lines INTEGER NOT NULL, packets INTEGER NOT NULL,
             total INTEGER NOT NULL, paid INTEGER NOT NULL, online INTEGER NOT NULL,
             cancelled INTEGER NOT NULL, balance INTEGER NOT NULL) STRICT;
         CREATE TABLE owner_sale_costs (draft_id INTEGER PRIMARY KEY, revenue INTEGER NOT NULL,
             cost INTEGER) STRICT;
         UPDATE projection_checkpoint SET checkpoint = 5, as_of_ms = 0;",
    );
    let mut store = open_older(&root, Role::Owner);
    let device = alm_core::DraftId::scoped("trial:dev-00000000000000aa", 1).unwrap();
    let mut snapshot = owner_snapshot();
    snapshot.sales[0].draft_id = device;
    snapshot.owner.as_mut().unwrap().sale_costs[0].0 = device;
    store
        .apply(&batch(Role::Owner, 6, Some(snapshot.clone())))
        .unwrap();
    assert_eq!(store.load().unwrap().unwrap().snapshot, snapshot);
}

/// DEC-040: a file from before the Payment Mode has no Credit table; it is rebuilt on the next
/// pull, and then stores and reads Credit, Online and Cash.
#[test]
fn a_projection_file_from_before_the_payment_mode_is_rebuilt_and_then_stores_credit() {
    use alm_core::confirmation::PaymentMode;
    let root = Root::new("before-payment-mode");
    let mut earlier = owner_snapshot();
    let mut online = earlier.sales[0].clone();
    online.draft_id = alm_core::DraftId::new(2);
    online.invoice = 2;
    online.mode = PaymentMode::Online;
    earlier.sales.push(online);
    older_file(&root, Role::Owner, "DROP TABLE projected_credit_sales;");
    let mut store = open_older(&root, Role::Owner);
    store
        .apply(&batch(Role::Owner, 3, Some(earlier.clone())))
        .unwrap();
    let held = store.load().unwrap().unwrap();
    assert_eq!(held.snapshot, earlier);
    let modes: Vec<_> = held.snapshot.sales.iter().map(|s| s.mode).collect();
    assert_eq!(modes, [PaymentMode::Cash, PaymentMode::Online]);

    let mut later = earlier.clone();
    let mut credit = later.sales[0].clone();
    credit.draft_id = alm_core::DraftId::new(3);
    credit.invoice = 3;
    credit.mode = PaymentMode::Credit;
    later.sales.insert(0, credit);
    store
        .apply(&batch(Role::Owner, 4, Some(later.clone())))
        .unwrap();
    let loaded = store.load().unwrap().unwrap().snapshot;
    assert_eq!(loaded, later);
    assert!(loaded.sales[0].is_credit() && !loaded.sales[1].is_credit());
    assert_eq!(loaded.sales[2].mode, PaymentMode::Online);
}

#[test]
fn a_projection_file_from_before_cancel_reasons_is_rebuilt_and_then_stores_a_reason() {
    let root = Root::new("before-cancel-reasons");
    let mut earlier = owner_snapshot();
    let mut cancelled = earlier.sales[0].clone();
    cancelled.draft_id = alm_core::DraftId::new(2);
    cancelled.invoice = 2;
    cancelled.cancelled = true;
    cancelled.balance = money(0);
    earlier.sales.push(cancelled);
    older_file(&root, Role::Owner, "DROP TABLE projected_cancel_reasons;");
    let mut store = open_older(&root, Role::Owner);
    store
        .apply(&batch(Role::Owner, 3, Some(earlier.clone())))
        .unwrap();
    let held = store.load().unwrap().unwrap();
    assert_eq!(held.snapshot, earlier);
    assert!(
        held.snapshot
            .sales
            .iter()
            .all(|s| s.cancel_reason.is_none())
    );

    let mut later = earlier.clone();
    later.sales[1].cancel_reason = Some("order returned — 2 crates".into());
    store
        .apply(&batch(Role::Owner, 4, Some(later.clone())))
        .unwrap();
    let loaded = store.load().unwrap().unwrap().snapshot;
    assert_eq!(loaded, later);
    assert_eq!(
        loaded.sales[1].cancel_reason.as_deref(),
        Some("order returned — 2 crates")
    );
    drop(store);
    let reopened = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner)
        .unwrap()
        .load()
        .unwrap()
        .unwrap()
        .snapshot;
    assert_eq!(reopened, later);
}

/// DEC-041: shortage keys appear only once there is a shortage; a Manager file holds none.
#[test]
fn a_projection_file_stores_stock_below_zero_and_files_from_before_load_as_they_are() {
    use alm_core::confirmation::demo_fixture::{CUSTOMER, customer_id, directory, fixture};
    use alm_core::confirmation::manual_cashbook::ManualCashBook;
    use alm_core::confirmation::owner_billing::{SaleTerms, post_saved_sale};
    use alm_core::confirmation::{PaymentMode, PhysicalCountInput, StockCountReason};
    use alm_core::{DraftCustomer, DraftId, DraftLine, ProductId, ProvisionalDraft};
    let root = Root::new("below-zero");
    let day = BillDate::new(2025, 4, 30).unwrap();
    let cashbook = ManualCashBook::default();
    let mut shop = fixture().unwrap();
    let file = |role: &str| {
        std::fs::read_dir(root.0.join("projections"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.to_string_lossy().ends_with(&format!("-{role}.sqlite3")))
            .unwrap()
    };
    let sections = || -> String {
        rusqlite::Connection::open(file("owner"))
            .unwrap()
            .query_row(
                "SELECT group_concat(body, ' ') FROM (SELECT body FROM projection_rest
                     UNION ALL SELECT body FROM projection_rows)",
                [],
                |row| row.get(0),
            )
            .unwrap()
    };
    let keys = ["count_short", "\"shorts\"", "next_short"];

    let before = shop
        .projection(Role::Owner, &directory(), &cashbook)
        .unwrap();
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    store
        .apply(&batch(Role::Owner, 1, Some(before.clone())))
        .unwrap();
    drop(store);
    let text = sections();
    for key in keys {
        assert!(!text.contains(key), "{key} in a file with no shortage");
    }
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    assert_eq!(store.load().unwrap().unwrap().snapshot, before);

    let draft = ProvisionalDraft::new(
        DraftId::new(1),
        vec![DraftLine::new(
            ProductId::new(1),
            std::num::NonZeroU32::new(53).unwrap(),
        )],
    )
    .with_customer(DraftCustomer::Selected {
        id: customer_id(),
        name: CUSTOMER.into(),
    })
    .with_bill_date(Some(day));
    let terms = SaleTerms {
        date: "2025-04-30",
        paid: "0",
        mode: PaymentMode::Credit,
    };
    post_saved_sale(&mut shop, &directory(), Role::Owner, &draft, terms).unwrap();
    shop.submit_physical_count(
        Role::Owner,
        PhysicalCountInput {
            product: ProductId::new(2),
            counted: "-2",
            loose: None,
            on_hand_pieces: None,
            pack: None,
            fridge: None,
            date: day,
            reason: Some(StockCountReason::CountCorrection),
            note: None,
        },
    )
    .unwrap();
    let after = shop
        .projection(Role::Owner, &directory(), &cashbook)
        .unwrap();
    let on_hand = |s: &ProjectionSnapshot, product: u64| {
        s.stock
            .iter()
            .find(|r| r.product == product)
            .map(|r| r.on_hand)
    };
    assert_eq!(
        (on_hand(&after, 1), on_hand(&after, 2)),
        (Some(-3), Some(-2))
    );
    let book = &after.owner.as_ref().unwrap().book;
    assert_eq!(book.settings.next_short, 1);
    assert_eq!(
        book.products
            .iter()
            .find(|p| p.id == 2)
            .unwrap()
            .count_short,
        2
    );
    assert_eq!(book.sales[0].shorts.len(), 1);
    store
        .apply(&batch(Role::Owner, 2, Some(after.clone())))
        .unwrap();
    drop(store);
    let text = sections();
    for key in keys {
        assert!(text.contains(key), "{key} in the stored book");
    }
    let store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    assert_eq!(store.load().unwrap().unwrap().snapshot, after);

    let view = shop
        .projection(Role::Manager, &directory(), &cashbook)
        .unwrap();
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Manager).unwrap();
    store
        .apply(&batch(Role::Manager, 2, Some(view.clone())))
        .unwrap();
    drop(store);
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Manager).unwrap();
    let loaded = store.load().unwrap().unwrap().snapshot;
    assert_eq!(loaded, view);
    let book = &loaded.manager.as_ref().unwrap().book;
    let lime = book.products.iter().find(|p| p.id == 1);
    assert_eq!(lime.map(|p| p.piece_qty), Some(-3), "the same stock");
    assert!(
        book.sales
            .iter()
            .all(|s| s.shorts.is_empty() && s.cost.is_none())
    );
    let rows = StoredRows {
        format: LIST_EDITS,
        rest: "{}".into(),
        lists: [(
            "manager.book.sales".into(),
            vec![("row-1".into(), r#"{"draft":1,"shorts":[]}"#.into())],
        )]
        .into(),
    };
    assert!(matches!(
        store.apply_with_rows(&batch(Role::Manager, 3, Some(view)), &rows),
        Err(ProjectionError::Rejected)
    ));
    drop(store);
    let bytes = std::fs::read(file("manager")).unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("shorts"));
}

#[test]
fn a_projection_file_from_before_supplier_contacts_is_rebuilt_and_then_stores_them() {
    let root = Root::new("before-supplier-contacts");
    let earlier = owner_snapshot();
    let file = older_file(&root, Role::Owner, "DROP TABLE owner_supplier_contacts;");
    let mut store = open_older(&root, Role::Owner);
    store
        .apply(&batch(Role::Owner, 3, Some(earlier.clone())))
        .unwrap();
    assert_eq!(store.load().unwrap().unwrap().snapshot, earlier);

    let mut later = earlier.clone();
    later.suppliers.push(ProjectedSupplier {
        id: 1,
        name: "Synthetic Depot".into(),
        mobile: "98765 43210".into(),
        note: "Market Road".into(),
        deleted: false,
    });
    later.suppliers.push(ProjectedSupplier {
        id: 2,
        name: "Synthetic Gone".into(),
        mobile: String::new(),
        note: String::new(),
        deleted: true,
    });
    store
        .apply(&batch(Role::Owner, 4, Some(later.clone())))
        .unwrap();
    assert_eq!(store.load().unwrap().unwrap().snapshot, later);
    drop(store);
    let conn = rusqlite::Connection::open(&file).unwrap();
    let stored: i64 = conn
        .query_row(
            "SELECT count(*) FROM projection_rows WHERE path = 'suppliers'
                 AND (body LIKE '%\"mobile\"%' OR body LIKE '%\"note\"%'
                     OR body LIKE '%\"deleted\"%')",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(stored, 2, "only the suppliers with a contact or a deletion");
}

#[test]
fn a_projection_file_from_before_cash_book_notes_is_rebuilt_and_then_stores_them() {
    let root = Root::new("before-cash-notes");
    let mut earlier = owner_snapshot();
    earlier.cash_days[0].notes = Default::default();
    older_file(&root, Role::Owner, "DROP TABLE projected_cash_notes;");
    let mut store = open_older(&root, Role::Owner);
    store
        .apply(&batch(Role::Owner, 3, Some(earlier.clone())))
        .unwrap();
    assert_eq!(store.load().unwrap().unwrap().snapshot, earlier);
    let mut later = earlier.clone();
    later.cash_days[0].notes.misc = "Polythene".into();
    store
        .apply(&batch(Role::Owner, 4, Some(later.clone())))
        .unwrap();
    assert_eq!(store.load().unwrap().unwrap().snapshot, later);
}

#[test]
fn incremental_updates_keep_unchanged_raw_lists() {
    let root = Root::new("incremental-raw-lists");
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    // Counts each row written or deleted from here on, whoever does it.
    let file = root.0.join("projections/account-747269616c-owner.sqlite3");
    let conn = rusqlite::Connection::open(&file).unwrap();
    conn.execute_batch(
        "CREATE TABLE written (path TEXT NOT NULL, name TEXT NOT NULL);
         CREATE TRIGGER came AFTER INSERT ON projection_rows
             BEGIN INSERT INTO written VALUES (new.path, new.name); END;
         CREATE TRIGGER went AFTER DELETE ON projection_rows
             BEGIN INSERT INTO written VALUES (old.path, old.name); END;
         CREATE TRIGGER moved AFTER UPDATE ON projection_rows
             BEGIN INSERT INTO written VALUES (new.path, new.name); END;",
    )
    .unwrap();
    let written = || -> Vec<String> {
        let names = conn
            .prepare("SELECT path || ' ' || name FROM written ORDER BY rowid")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        conn.execute("DELETE FROM written", []).unwrap();
        names
    };

    let full_rows = small_rows(&[
        ("godown", &[("g1", r#"{"item":"Soda","cases":1}"#)]),
        ("customers", &[("c1", r#"{"id":"c1"}"#)]),
        ("stock", &[("k1", r#"{"product":1}"#)]),
    ]);
    store
        .apply_with_rows(&batch(Role::Owner, 1, None), &full_rows)
        .unwrap();
    assert_eq!(store.stored_rows().unwrap(), Some(full_rows.clone()));
    assert_eq!(written(), ["customers c1", "godown g1", "stock k1"]);

    // Change 1: touches only "godown"; "customers" and "stock" must stay.
    let change_1 = small_rows(&[
        (
            "godown",
            &[
                ("g1", r#"{"item":"Soda","cases":1}"#),
                ("g2", r#"{"item":"Lime","cases":2}"#),
            ],
        ),
        ("customers", &[("c1", r#"{"id":"c1"}"#)]),
        ("stock", &[("k1", r#"{"product":1}"#)]),
    ]);
    let stored = store
        .apply_edits(
            &batch(Role::Owner, 2, None),
            &edits(1, &full_rows, &change_1),
        )
        .unwrap()
        .unwrap();
    assert_eq!(store.stored_rows().unwrap(), Some(change_1.clone()));
    assert_eq!(store.load().unwrap().unwrap(), stored);
    assert_eq!(stored.checkpoint, 2);
    assert_eq!(stored.snapshot, change_1.snapshot(Role::Owner).unwrap());
    assert_eq!(written(), ["godown g2"]);

    // Change 2: touches only "customers"; "godown" (from change 1) and "stock" must stay.
    let change_2 = small_rows(&[
        (
            "godown",
            &[
                ("g1", r#"{"item":"Soda","cases":1}"#),
                ("g2", r#"{"item":"Lime","cases":2}"#),
            ],
        ),
        (
            "customers",
            &[
                ("c0", r#"{"id":"c0"}"#),
                ("c1b", r#"{"id":"c1","balance":5}"#),
                ("c2", r#"{"id":"c2"}"#),
            ],
        ),
        ("stock", &[("k1", r#"{"product":1}"#)]),
    ]);
    store
        .apply_edits(
            &batch(Role::Owner, 3, None),
            &edits(2, &change_1, &change_2),
        )
        .unwrap()
        .unwrap();
    assert_eq!(store.stored_rows().unwrap(), Some(change_2.clone()));
    assert_eq!(
        written(),
        [
            "customers c1",
            "customers c0",
            "customers c1b",
            "customers c2"
        ]
    );

    // Nothing changed: only the checkpoint moves.
    let none = store
        .apply_edits(
            &batch(Role::Owner, 4, None),
            &edits(3, &change_2, &change_2),
        )
        .unwrap();
    assert_eq!(none, None);
    assert_eq!(store.checkpoint().unwrap().unwrap().0, 4);
    assert_eq!(store.stored_rows().unwrap(), Some(change_2));
    assert_eq!(written(), [""; 0]);
}

/// Rows of the Owner's with an empty book, each with a name.
fn small_rows(lists: &[(&str, &[(&str, &str)])]) -> StoredRows {
    StoredRows {
        format: LIST_EDITS,
        rest: r#"{"sales_unsupported":null}"#.into(),
        lists: lists
            .iter()
            .map(|(path, rows)| {
                let row = |(name, body): &(&str, &str)| ((*name).to_owned(), (*body).to_owned());
                ((*path).to_owned(), rows.iter().map(row).collect())
            })
            .collect(),
    }
}

/// What an authority sends a device that holds `before` since checkpoint `base`.
fn edits(base: u64, before: &StoredRows, now: &StoredRows) -> RowEdits {
    let lists = now.lists.iter().map(|(path, list)| {
        let held = &before.lists[path];
        let edit = ListEdit {
            count: list.len(),
            sum: list_sum(list.iter().map(|(name, _)| name.as_str())),
            gone: held
                .iter()
                .filter(|row| !list.contains(row))
                .map(|(name, _)| name.clone())
                .collect(),
            put: list
                .iter()
                .enumerate()
                .filter(|(_, row)| !held.contains(row))
                .map(|(at, (name, body))| (at, name.clone(), body.clone()))
                .collect(),
        };
        (path.clone(), edit)
    });
    RowEdits {
        base,
        rest: now.rest.clone(),
        lists: lists.collect(),
    }
}

/// Changes that do not prove what they make, from another checkpoint, for rows in another
/// format, or no authority's: refused, and the rows held stay whole.
#[test]
fn changes_that_cannot_be_proved_leave_the_file_as_it_was() {
    let root = Root::new("unproved-changes");
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    let customers = |rows: &[(&str, &str)]| small_rows(&[("customers", rows), ("stock", &[])]);
    let held = customers(&[("a", r#"{"id":"a"}"#), ("b", r#"{"id":"b"}"#)]);
    let now = customers(&[("a", r#"{"id":"a"}"#), ("c", r#"{"id":"c"}"#)]);
    let good = edits(5, &held, &now);
    store
        .apply_with_rows(&batch(Role::Owner, 5, None), &held)
        .unwrap();
    let before = store.load().unwrap();
    let refused = |store: &mut ProjectionStore, edits: &RowEdits, why: &str| {
        let answer = store.apply_edits(&batch(Role::Owner, 6, None), edits);
        assert!(
            matches!(answer, Err(ProjectionError::Rejected)),
            "{why}: {answer:?}"
        );
        assert_eq!(store.stored_rows().unwrap(), Some(held.clone()), "{why}");
        assert_eq!(store.load().unwrap(), before, "{why}");
    };
    let with = |change: &dyn Fn(&mut RowEdits)| {
        let mut edits = good.clone();
        change(&mut edits);
        edits
    };
    fn list(edits: &mut RowEdits) -> &mut ListEdit {
        edits.lists.get_mut("customers").unwrap()
    }
    let cases: [(&str, RowEdits); 9] = [
        ("wrong checksum", with(&|e| list(e).sum = "0".repeat(16))),
        ("wrong count", with(&|e| list(e).count = 3)),
        ("missing row", with(&|e| list(e).put.clear())),
        (
            "a row that went is not named",
            with(&|e| list(e).gone.clear()),
        ),
        (
            "an unchanged list with another checksum",
            with(&|e| e.lists.get_mut("stock").unwrap().sum = "0".repeat(16)),
        ),
        ("another checkpoint", with(&|e| e.base = 4)),
        (
            "a list is not stated",
            with(&|e| {
                e.lists.remove("stock");
            }),
        ),
        (
            "a list the device does not hold",
            with(&|e| {
                e.lists.insert("godown".into(), ListEdit::default());
            }),
        ),
        (
            "a row no authority sends",
            edits(
                5,
                &held,
                &small_rows(&[
                    (
                        "customers",
                        &[("a", r#"{"id":"a"}"#), ("b", r#"{"id":"b"}"#)],
                    ),
                    (
                        "stock",
                        &[("k", r#"{"product":1,"reorder_level":99999999999}"#)],
                    ),
                ]),
            ),
        ),
    ];
    for (why, edits) in &cases {
        refused(&mut store, edits, why);
    }
    store
        .apply_edits(&batch(Role::Owner, 6, None), &good)
        .unwrap()
        .unwrap();
    assert_eq!(store.stored_rows().unwrap(), Some(now.clone()));

    // Rows that came in another format take none of these.
    let other = StoredRows {
        format: 1,
        ..held.clone()
    };
    store
        .replace(&batch(Role::Owner, 5, None), Some(&other))
        .unwrap();
    let answer = store.apply_edits(&batch(Role::Owner, 6, None), &good);
    assert!(matches!(answer, Err(ProjectionError::Rejected)));
    assert_eq!(store.stored_rows().unwrap(), Some(other));
}

/// The write stops at its last statement, as when the app is ended in the middle: the rows and
/// the checkpoint from before are there, for changes and for everything.
#[test]
fn an_interrupted_write_leaves_the_old_rows_and_checkpoint() {
    let root = Root::new("interrupted-write");
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    let held = small_rows(&[("customers", &[("a", r#"{"id":"a"}"#)])]);
    let now = small_rows(&[("customers", &[("b", r#"{"id":"b"}"#)])]);
    store
        .apply_with_rows(&batch(Role::Owner, 5, None), &held)
        .unwrap();
    let file = root.0.join("projections/account-747269616c-owner.sqlite3");
    let conn = rusqlite::Connection::open(&file).unwrap();
    conn.execute_batch(
        "CREATE TRIGGER stop BEFORE INSERT ON projection_checkpoint
             BEGIN SELECT RAISE(ABORT, 'stopped'); END;",
    )
    .unwrap();
    let next = batch(Role::Owner, 6, None);
    assert!(store.apply_edits(&next, &edits(5, &held, &now)).is_err());
    assert!(store.replace(&next, Some(&now)).is_err());
    assert!(store.apply_with_rows(&next, &now).is_err());
    drop(store);
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    assert_eq!(store.stored_rows().unwrap(), Some(held.clone()));
    assert_eq!(store.checkpoint().unwrap().unwrap().0, 5);
    conn.execute_batch("DROP TRIGGER stop").unwrap();
    store
        .apply_edits(&next, &edits(5, &held, &now))
        .unwrap()
        .unwrap();
    assert_eq!(store.stored_rows().unwrap(), Some(now));
}

/// A row changed, lost or moved in the file itself: nothing is read of a list that is not the
/// one the authority proved.
#[test]
fn a_file_that_lost_a_row_shows_nothing() {
    for damage in [
        "DELETE FROM projection_rows WHERE name = 'b'",
        "UPDATE projection_rows SET name = 'x' WHERE name = 'b'",
        "UPDATE projection_rows SET place = -1 WHERE name = 'b'",
        "UPDATE projection_lists SET sum = '0000000000000000'",
        "UPDATE projection_rows SET body = '{' WHERE name = 'b'",
        "DELETE FROM projection_rest",
    ] {
        let root = Root::new("lost-row");
        let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
        let held = small_rows(&[(
            "customers",
            &[("a", r#"{"id":"a"}"#), ("b", r#"{"id":"b"}"#)],
        )]);
        store
            .apply_with_rows(&batch(Role::Owner, 5, None), &held)
            .unwrap();
        let file = root.0.join("projections/account-747269616c-owner.sqlite3");
        rusqlite::Connection::open(&file)
            .unwrap()
            .execute_batch(damage)
            .unwrap();
        assert!(
            matches!(
                store.load(),
                Err(alm_store::DraftStorageError::InvalidOutput)
            ),
            "{damage}"
        );
        store
            .replace(&batch(Role::Owner, 1, None), Some(&held))
            .unwrap();
        assert_eq!(store.stored_rows().unwrap(), Some(held), "{damage}");
    }
}

/// A backup reads the file beside the store that is open: rows with the checkpoint they belong
/// to, without waiting for a write, and none it cannot prove.
#[test]
fn the_rows_are_read_apart_from_the_open_store() {
    let root = Root::new("read-apart");
    let read = |account| ProjectionStore::read_apart(&root.0, account, Role::Owner);
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    assert_eq!(read("trial").unwrap(), None);
    let held = small_rows(&[("customers", &[("a", r#"{"id":"a"}"#)])]);
    let received = batch(Role::Owner, 5, None);
    store.apply_with_rows(&received, &held).unwrap();
    let expected = Some((5, received.as_of_ms, held));
    assert_eq!(read("trial").unwrap(), expected);

    let file = root.0.join("projections/account-747269616c-owner.sqlite3");
    let conn = rusqlite::Connection::open(&file).unwrap();
    conn.execute_batch("BEGIN IMMEDIATE; DELETE FROM projection_rows")
        .unwrap();
    assert_eq!(read("trial").unwrap(), expected, "while another writes");
    conn.execute_batch("COMMIT").unwrap();
    assert!(matches!(
        read("trial"),
        Err(alm_store::DraftStorageError::InvalidOutput)
    ));

    assert!(read("other").is_err());
    let other = root.0.join("projections/account-6f74686572-owner.sqlite3");
    assert!(!other.exists(), "reading makes no file");
}

/// A Manager file refuses changes that name an Owner's value, in any part of them.
#[test]
fn a_manager_projection_file_refuses_changes_with_a_cost() {
    let root = Root::new("manager-changes");
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Manager).unwrap();
    let rows = |path: &str, rest: &str, body: &str| StoredRows {
        format: LIST_EDITS,
        rest: rest.to_owned(),
        lists: [
            ("catalog".to_owned(), Vec::new()),
            (
                path.to_owned(),
                vec![(format!("n{}", body.len()), body.to_owned())],
            ),
        ]
        .into(),
    };
    let held = rows("customers", "{}", r#"{"id":"a","name":"Buy more"}"#);
    store
        .apply_with_rows(&batch(Role::Manager, 1, None), &held)
        .unwrap();
    let mut with_owner_list = edits(1, &held, &held);
    with_owner_list
        .lists
        .insert("owner.buy_rates".into(), ListEdit::default());
    for bad in [
        edits(1, &held, &rows("customers", "{}", r#"{"id":"a","buy":1}"#)),
        edits(
            1,
            &held,
            &rows("customers", "{}", r#"{"id":"a","in":[{"lots":1}]}"#),
        ),
        edits(
            1,
            &held,
            &rows("customers", r#"{"stock_value":1}"#, r#"{"id":"b"}"#),
        ),
        with_owner_list,
    ] {
        assert!(matches!(
            store.apply_edits(&batch(Role::Manager, 2, None), &bad),
            Err(ProjectionError::Rejected)
        ));
        assert_eq!(store.stored_rows().unwrap(), Some(held.clone()));
    }
    let good = rows("customers", "{}", r#"{"id":"a","name":"Cost cutter"}"#);
    store
        .apply_edits(&batch(Role::Manager, 2, None), &edits(1, &held, &good))
        .unwrap()
        .unwrap();
}

/// The rows of a snapshot are the ones an authority sends for it, so both read the same.
#[test]
fn a_snapshot_and_its_rows_are_stored_alike() {
    let root = Root::new("snapshot-and-rows");
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    let snapshot = owner_snapshot();
    store
        .apply(&batch(Role::Owner, 1, Some(snapshot.clone())))
        .unwrap();
    let rows = store.stored_rows().unwrap().unwrap();
    assert_eq!(rows.rows().unwrap(), encode_rows(&snapshot));
    assert_eq!(rows.snapshot(Role::Owner).unwrap(), snapshot);
}
