//! Outbox and projection storage: written before sending, unknown after a restart, scoped per
//! account and role, applied with checkpoint progress, and cost-free on a Manager device.
use alm_core::confirmation::manual_cashbook::CashBookAmounts;
use alm_core::projection::{
    OwnerValues, ProjectedCashDay, ProjectedCrate, ProjectedCustomer, ProjectedGodownRow,
    ProjectedGstBill, ProjectedProduct, ProjectedProductTerms, ProjectedPurchaseLine,
    ProjectedPurchaseOrder, ProjectedSale, ProjectedStock, ProjectedSupplier, ProjectionBatch,
    ProjectionSnapshot,
};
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
            cases: 4,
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
                    ordered: 10,
                    received: 4,
                    remaining: 6,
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

/// A file written before the book rows and customer contacts (its Owner sections are the
/// simulation's old state) opens, gains the new tables and is rebuilt on the next pull.
#[test]
fn an_older_projection_file_is_upgraded_and_rebuilt() {
    let root = Root::new("older-file");
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    store
        .apply(&batch(Role::Owner, 3, Some(owner_snapshot())))
        .unwrap();
    drop(store);
    let file = std::fs::read_dir(root.0.join("projections"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.to_string_lossy().ends_with("-owner.sqlite3"))
        .unwrap();
    let conn = rusqlite::Connection::open(&file).unwrap();
    conn.execute_batch(
        "DROP TABLE projected_customer_contacts;
         DELETE FROM owner_state_sections;
         INSERT INTO owner_state_sections VALUES ('catalog', '{\"products\": {}}');",
    )
    .unwrap();
    drop(conn);
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    assert_eq!(store.load().unwrap(), None, "rebuilt from the authority");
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
        let mut store = ProjectionStore::open_scoped(&root.0, "trial", role).unwrap();
        store
            .apply(&batch(role, 3, Some(snapshot.clone())))
            .unwrap();
        drop(store);
        let suffix = match role {
            Role::Owner => "-owner.sqlite3",
            Role::Manager => "-manager.sqlite3",
        };
        let file = std::fs::read_dir(root.0.join("projections"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.to_string_lossy().ends_with(suffix))
            .unwrap();
        let conn = rusqlite::Connection::open(&file).unwrap();
        conn.execute_batch(
            "DROP TABLE projected_product_labels; DROP TABLE projected_catalog_labels;",
        )
        .unwrap();
        drop(conn);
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
    drop(ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap());
    let file = std::fs::read_dir(root.0.join("projections"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.to_string_lossy().ends_with("-owner.sqlite3"))
        .unwrap();
    let conn = rusqlite::Connection::open(&file).unwrap();
    conn.execute_batch(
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
         INSERT INTO projection_checkpoint VALUES (1, 5, 0);",
    )
    .unwrap();
    drop(conn);
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    assert_eq!(store.load().unwrap(), None, "rebuilt from the authority");
    let device = alm_core::DraftId::scoped("trial:dev-00000000000000aa", 1).unwrap();
    let mut snapshot = owner_snapshot();
    snapshot.sales[0].draft_id = device;
    snapshot.owner.as_mut().unwrap().sale_costs[0].0 = device;
    store
        .apply(&batch(Role::Owner, 6, Some(snapshot.clone())))
        .unwrap();
    assert_eq!(store.load().unwrap().unwrap().snapshot, snapshot);
}

/// DEC-040: a file from before the Payment Mode has no Credit table; it keeps its Sales rows
/// (all cash or online), gains the table, and then stores and reads Credit, Online and Cash.
#[test]
fn a_projection_file_from_before_the_payment_mode_keeps_its_rows_and_then_stores_credit() {
    use alm_core::confirmation::PaymentMode;
    let root = Root::new("before-payment-mode");
    let mut earlier = owner_snapshot();
    let mut online = earlier.sales[0].clone();
    online.draft_id = alm_core::DraftId::new(2);
    online.invoice = 2;
    online.mode = PaymentMode::Online;
    earlier.sales.push(online);
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    store
        .apply(&batch(Role::Owner, 3, Some(earlier.clone())))
        .unwrap();
    drop(store);
    let file = std::fs::read_dir(root.0.join("projections"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.to_string_lossy().ends_with("-owner.sqlite3"))
        .unwrap();
    let conn = rusqlite::Connection::open(&file).unwrap();
    conn.execute_batch("DROP TABLE projected_credit_sales;")
        .unwrap();
    drop(conn);
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    let kept = store
        .load()
        .unwrap()
        .expect("the rows are kept, not rebuilt");
    assert_eq!(kept.snapshot, earlier);
    let modes: Vec<_> = kept.snapshot.sales.iter().map(|s| s.mode).collect();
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
fn a_projection_file_from_before_cancel_reasons_keeps_its_rows_and_then_stores_a_reason() {
    let root = Root::new("before-cancel-reasons");
    let mut earlier = owner_snapshot();
    let mut cancelled = earlier.sales[0].clone();
    cancelled.draft_id = alm_core::DraftId::new(2);
    cancelled.invoice = 2;
    cancelled.cancelled = true;
    cancelled.balance = money(0);
    earlier.sales.push(cancelled);
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    store
        .apply(&batch(Role::Owner, 3, Some(earlier.clone())))
        .unwrap();
    drop(store);
    let file = std::fs::read_dir(root.0.join("projections"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.to_string_lossy().ends_with("-owner.sqlite3"))
        .unwrap();
    let conn = rusqlite::Connection::open(&file).unwrap();
    conn.execute_batch("DROP TABLE projected_cancel_reasons;")
        .unwrap();
    drop(conn);
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    let kept = store
        .load()
        .unwrap()
        .expect("the rows are kept, not rebuilt");
    assert_eq!(kept.snapshot, earlier);
    assert!(
        kept.snapshot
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
                "SELECT group_concat(body, ' ') FROM owner_state_sections",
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
    let rows = alm_core::projection::StoredRows {
        skeleton: "{}".into(),
        lists: [(
            "manager.book.sales".into(),
            vec![("row-1".into(), r#"{"draft":1,"shorts":[]}"#.into())],
        )]
        .into(),
    };
    assert!(matches!(
        store.apply_with_rows(&batch(Role::Manager, 3, Some(view)), &rows, true),
        Err(ProjectionError::Rejected)
    ));
    drop(store);
    let bytes = std::fs::read(file("manager")).unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("shorts"));
}

#[test]
fn a_projection_file_from_before_supplier_contacts_keeps_its_rows_and_then_stores_them() {
    let root = Root::new("before-supplier-contacts");
    let earlier = owner_snapshot();
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    store
        .apply(&batch(Role::Owner, 3, Some(earlier.clone())))
        .unwrap();
    drop(store);
    let file = std::fs::read_dir(root.0.join("projections"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.to_string_lossy().ends_with("-owner.sqlite3"))
        .unwrap();
    let conn = rusqlite::Connection::open(&file).unwrap();
    conn.execute_batch("DROP TABLE owner_supplier_contacts;")
        .unwrap();
    drop(conn);
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    let kept = store
        .load()
        .unwrap()
        .expect("the rows are kept, not rebuilt");
    assert_eq!(kept.snapshot, earlier);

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
        .query_row("SELECT count(*) FROM owner_supplier_contacts", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(stored, 2, "only the suppliers with a contact or a deletion");
}

#[test]
fn a_projection_file_from_before_cash_book_notes_keeps_its_rows_and_then_stores_them() {
    let root = Root::new("before-cash-notes");
    let mut earlier = owner_snapshot();
    earlier.cash_days[0].notes = Default::default();
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    store
        .apply(&batch(Role::Owner, 3, Some(earlier.clone())))
        .unwrap();
    drop(store);
    let file = std::fs::read_dir(root.0.join("projections"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.to_string_lossy().ends_with("-owner.sqlite3"))
        .unwrap();
    let conn = rusqlite::Connection::open(&file).unwrap();
    conn.execute_batch("DROP TABLE projected_cash_notes;")
        .unwrap();
    drop(conn);
    let mut store = ProjectionStore::open_scoped(&root.0, "trial", Role::Owner).unwrap();
    let kept = store
        .load()
        .unwrap()
        .expect("the rows are kept, not rebuilt");
    assert_eq!(kept.snapshot, earlier);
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
    let snap = owner_snapshot();

    let row = |id: &str, body: &str| (id.to_owned(), body.to_owned());
    let full_rows = alm_core::projection::StoredRows {
        skeleton:
            r#"{"sales":{"$rows":["s1"]},"customers":{"$rows":["c1"]},"stock":{"$rows":["k1"]}}"#
                .into(),
        lists: [
            ("sales".into(), vec![row("s1", r#"{"id":1}"#)]),
            ("customers".into(), vec![row("c1", r#"{"id":"c1"}"#)]),
            ("stock".into(), vec![row("k1", r#"{"product":1}"#)]),
        ]
        .into(),
    };
    store
        .apply_with_rows(&batch(Role::Owner, 1, Some(snap.clone())), &full_rows, true)
        .unwrap();
    let stored = store.stored_rows().unwrap().unwrap();
    assert_eq!(stored.lists, full_rows.lists);

    // Change 1: touches only "sales"; "customers" and "stock" must stay.
    let change_1 = alm_core::projection::StoredRows {
        skeleton: r#"{"sales":{"$rows":["s1","s2"]},"customers":{"$rows":["c1"]},"stock":{"$rows":["k1"]}}"#.into(),
        lists: [(
            "sales".into(),
            vec![row("s1", r#"{"id":1}"#), row("s2", r#"{"id":2}"#)],
        )]
        .into(),
    };
    store
        .apply_with_rows(&batch(Role::Owner, 2, Some(snap.clone())), &change_1, false)
        .unwrap();
    let stored = store.stored_rows().unwrap().unwrap();
    assert_eq!(stored.skeleton, change_1.skeleton);
    assert_eq!(stored.lists.get("sales"), change_1.lists.get("sales"));
    assert_eq!(
        stored.lists.get("customers"),
        full_rows.lists.get("customers")
    );
    assert_eq!(stored.lists.get("stock"), full_rows.lists.get("stock"));

    // Change 2: touches only "customers"; "sales" (from change 1) and "stock" (from full) must stay.
    let change_2 = alm_core::projection::StoredRows {
        skeleton: r#"{"sales":{"$rows":["s1","s2"]},"customers":{"$rows":["c1","c2"]},"stock":{"$rows":["k1"]}}"#.into(),
        lists: [(
            "customers".into(),
            vec![row("c1", r#"{"id":"c1"}"#), row("c2", r#"{"id":"c2"}"#)],
        )]
        .into(),
    };
    store
        .apply_with_rows(&batch(Role::Owner, 3, Some(snap)), &change_2, false)
        .unwrap();
    let stored = store.stored_rows().unwrap().unwrap();
    assert_eq!(stored.skeleton, change_2.skeleton);
    assert_eq!(stored.lists.get("sales"), change_1.lists.get("sales"));
    assert_eq!(
        stored.lists.get("customers"),
        change_2.lists.get("customers")
    );
    assert_eq!(stored.lists.get("stock"), full_rows.lists.get("stock"));
}
