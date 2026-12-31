use std::fs;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use rusqlite::Connection;

use alm_core::confirmation::{DraftPayment, PaymentMode};
use alm_core::{
    BillDate, DraftCustomer, DraftCustomerId, DraftId, DraftLine, DurableDraftStore, LocalSales,
    Money, ProductId, ProvisionalDraft, Role, decode_crate_row,
};

use super::SqliteDraftStore;
use crate::SqliteSales;

// Frozen copy of the DDL the sqlite3 CLI store fed to `sqlite3` before the driver switch.
const CLI_SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS provisional_drafts (
    id TEXT PRIMARY KEY NOT NULL CHECK (
        length(id) BETWEEN 1 AND 20 AND instr(id, char(0)) = 0
        AND id NOT GLOB '*[^0-9]*' AND (id = '0' OR id NOT GLOB '0*')
        AND (length(id) < 20 OR id <= '18446744073709551615')
    )
) STRICT;
CREATE TABLE IF NOT EXISTS provisional_draft_lines (
    draft_id TEXT NOT NULL REFERENCES provisional_drafts(id),
    position INTEGER NOT NULL CHECK (position >= 0),
    product_id TEXT NOT NULL CHECK (
        length(product_id) BETWEEN 1 AND 20 AND instr(product_id, char(0)) = 0
        AND product_id NOT GLOB '*[^0-9]*'
        AND (product_id = '0' OR product_id NOT GLOB '0*')
        AND (length(product_id) < 20 OR product_id <= '18446744073709551615')
    ),
    quantity INTEGER NOT NULL CHECK (quantity BETWEEN 1 AND 4294967295),
    PRIMARY KEY (draft_id, position)
) STRICT;
CREATE TABLE IF NOT EXISTS provisional_draft_customers (
    draft_id TEXT PRIMARY KEY NOT NULL REFERENCES provisional_drafts(id),
    kind INTEGER NOT NULL CHECK (kind IN (1, 2)),
    customer_id TEXT,
    name TEXT NOT NULL,
    CHECK ((kind = 1 AND customer_id IS NULL) OR (kind = 2 AND customer_id IS NOT NULL))
) STRICT;
CREATE TABLE IF NOT EXISTS provisional_draft_crates (
    draft_id TEXT PRIMARY KEY NOT NULL REFERENCES provisional_drafts(id),
    definition TEXT NOT NULL CHECK (
        length(definition) > 0 AND instr(definition, char(0)) = 0
        AND definition NOT GLOB '*[^0-9,;]*'
    )
) STRICT;
CREATE TABLE IF NOT EXISTS provisional_draft_dates (
    draft_id TEXT PRIMARY KEY NOT NULL REFERENCES provisional_drafts(id),
    bill_date TEXT NOT NULL CHECK (
        length(bill_date) = 10 AND instr(bill_date, char(0)) = 0
        AND bill_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'
    )
) STRICT;
";

const CLI_PENDING: &str = "
CREATE TABLE IF NOT EXISTS pending_owner_confirmations (
    request_id TEXT PRIMARY KEY NOT NULL,
    snapshot TEXT NOT NULL
) STRICT;
";

// Rows exactly as the CLI `save` path wrote them, with hex-cast text literals.
const CLI_ROWS: &str = "
PRAGMA foreign_keys = ON;
BEGIN IMMEDIATE;
INSERT INTO provisional_drafts (id) VALUES ('43') ON CONFLICT(id) DO NOTHING;
INSERT INTO provisional_draft_dates VALUES ('43', '2024-02-29');
INSERT INTO provisional_draft_customers VALUES ('43', 2, CAST(X'63726174652D6275796572' AS TEXT), CAST(X'53796E74686574696320E282B9' AS TEXT));
INSERT INTO provisional_draft_lines (draft_id, position, product_id, quantity) VALUES ('43', 0, '1', 2);
INSERT INTO provisional_draft_lines (draft_id, position, product_id, quantity) VALUES ('43', 1, '12', 3);
INSERT INTO provisional_draft_crates VALUES ('43', CAST(X'323B322C392C303B312C322C31' AS TEXT));
INSERT INTO provisional_drafts (id) VALUES ('44') ON CONFLICT(id) DO NOTHING;
INSERT INTO provisional_draft_customers VALUES ('44', 1, NULL, CAST(X'27576F726B27' AS TEXT));
COMMIT;
";

struct Scratch(PathBuf);

mod scratch_retry {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../alm-store/tests/common/scratch_retry.rs"
    ));
}

impl Scratch {
    fn new() -> Self {
        let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
        fs::create_dir_all(&target).unwrap();
        Self(scratch_retry::create(&target, "cli-schema-").expect("create scratch"))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!("remove scratch: {error}");
        }
    }
}

fn line(product: u64, quantity: u32) -> DraftLine {
    DraftLine::new(ProductId::new(product), NonZeroU32::new(quantity).unwrap())
}

fn expected_drafts() -> [ProvisionalDraft; 2] {
    let mut crated = ProvisionalDraft::new(DraftId::new(43), vec![line(1, 2), line(12, 3)])
        .with_customer(DraftCustomer::Selected {
            id: DraftCustomerId::new("crate-buyer".into()),
            name: "Synthetic ₹".into(),
        })
        .with_bill_date(Some(BillDate::new(2024, 2, 29).unwrap()));
    crated.add_crate_row(decode_crate_row("2;2,9,0;1,2,1").unwrap());
    let typed = ProvisionalDraft::new(DraftId::new(44), vec![])
        .with_customer(DraftCustomer::Typed("'Work'".into()));
    [crated, typed]
}

fn cli_database(path: &Path, extra: &str) {
    Connection::open(path)
        .unwrap()
        .execute_batch(&format!(
            "BEGIN IMMEDIATE;\n{CLI_SCHEMA}\n{extra}\nCOMMIT;\n{CLI_ROWS}"
        ))
        .unwrap();
}

#[test]
fn legacy_cli_database_opens_and_round_trips_with_the_embedded_driver() {
    // Given: a legacy file built by the CLI code path, including a pending approval.
    let scratch = Scratch::new();
    let path = scratch.0.join("legacy.sqlite3");
    cli_database(&path, CLI_PENDING);
    Connection::open(&path)
        .unwrap()
        .execute_batch(
            "INSERT INTO pending_owner_confirmations VALUES ('987', CAST(X'367C327C61' AS TEXT));",
        )
        .unwrap();

    // When: the embedded driver opens the file.
    let mut sales = LocalSales::open_sqlite(&path, Money::from_minor_units(0)).unwrap();
    let store = SqliteDraftStore::open(&path).unwrap();

    // Then: every stored draft and approval decodes unchanged, and saves still work.
    let [crated, typed] = expected_drafts();
    let mut manager = sales.session(Role::Manager);
    assert_eq!(
        manager.reopen_draft(DraftId::new(43)).unwrap(),
        Some(crated)
    );
    assert_eq!(
        manager.reopen_draft(DraftId::new(44)).unwrap(),
        Some(typed.clone())
    );
    assert_eq!(store.load_pending("987").unwrap().as_deref(), Some("6|2|a"));
    let replaced = typed.with_bill_date(Some(BillDate::new(2024, 3, 1).unwrap()));
    manager.save_draft(replaced.clone()).unwrap();
    assert_eq!(
        manager.reopen_draft(DraftId::new(44)).unwrap(),
        Some(replaced)
    );
}

#[test]
fn scoped_cli_database_opens_for_its_bound_account_only() {
    // Given: a scoped file initialized by the CLI code path for account "A".
    let scratch = Scratch::new();
    let directory = scratch.0.join("manager-accounts");
    fs::create_dir(&directory).unwrap();
    cli_database(
        &directory.join("account-41.sqlite3"),
        "CREATE TABLE manager_account_scope (account_hex TEXT PRIMARY KEY NOT NULL) STRICT;\n\
         INSERT INTO manager_account_scope VALUES ('41');",
    );

    // When: the embedded driver opens the account slot.
    let store = LocalSales::open_manager_account(&scratch.0, "A").unwrap();

    // Then: the old drafts reopen unchanged under the same binding.
    for expected in expected_drafts() {
        assert_eq!(store.reopen_draft(expected.id()).unwrap(), Some(expected));
    }
}

#[test]
fn dec039_piece_and_typed_lines_survive_reopen_and_older_files_read_as_packet_lines() {
    // An older file (no line terms table) with its drafts: they read back unchanged.
    let scratch = Scratch::new();
    let path = scratch.0.join("older.sqlite3");
    cli_database(&path, "");
    let mut store = SqliteDraftStore::open(&path).unwrap();
    let [crated, typed] = expected_drafts();
    assert_eq!(
        store.reopen_rows(DraftId::new(43)).unwrap(),
        Some(crated.clone())
    );
    assert_eq!(store.reopen_rows(DraftId::new(44)).unwrap(), Some(typed));

    // A draft with a Piece line, a typed Packet rate and a typed free piece.
    let lines = vec![
        line(1, 4).with_unit(alm_core::SaleUnit::Piece),
        line(12, 1).with_rate(Some(Money::from_minor_units(5_500))),
        line(1, 2)
            .with_unit(alm_core::SaleUnit::Piece)
            .with_rate(Some(Money::from_minor_units(0))),
        line(12, 3),
    ];
    let mut draft = ProvisionalDraft::new(DraftId::new(45), lines)
        .with_bill_date(Some(BillDate::new(2025, 4, 30).unwrap()))
        .with_loading_rate(Money::from_minor_units(149));
    draft.add_crate_row(decode_crate_row("2;2,9,0;1,2,1").unwrap());
    store.save_rows(&draft).unwrap();
    drop(store);
    let store = SqliteDraftStore::open(&path).unwrap();
    assert_eq!(
        store.reopen_rows(DraftId::new(45)).unwrap(),
        Some(draft.clone())
    );

    // Saving the draft again as plain Packet lines leaves no stale terms behind.
    let mut store = store;
    let plain = ProvisionalDraft::new(DraftId::new(45), vec![line(1, 4)]);
    store.save_rows(&plain).unwrap();
    assert_eq!(store.reopen_rows(DraftId::new(45)).unwrap(), Some(plain));
    let rows: i64 = store
        .conn
        .query_row(
            "SELECT count(*) FROM provisional_draft_line_terms",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(rows, 0);
    assert_eq!(store.reopen_rows(DraftId::new(43)).unwrap(), Some(crated));
}

#[test]
fn part_quantities_survive_reopen_and_an_older_files_whole_ones_stay() {
    let scratch = Scratch::new();
    let path = scratch.0.join("older.sqlite3");
    cli_database(&path, "");
    let half = |text| alm_core::Quantity::parse(text).unwrap();
    let mut draft = ProvisionalDraft::new(
        DraftId::new(47),
        vec![
            DraftLine::new(ProductId::new(1), half("0.5")),
            DraftLine::new(ProductId::new(12), half("2.25")).with_rate(Some(rs(5_500))),
            line(12, 3),
        ],
    );
    draft.add_crate_row(decode_crate_row("0.5;2,9,0;1,2.125,1").unwrap());
    draft.add_crate_row(decode_crate_row("1;2,9,0").unwrap());
    let mut store = SqliteDraftStore::open(&path).unwrap();
    store.save_rows(&draft).unwrap();
    drop(store);
    let store = SqliteDraftStore::open(&path).unwrap();
    assert_eq!(store.reopen_rows(DraftId::new(47)).unwrap(), Some(draft));
    for expected in expected_drafts() {
        assert_eq!(store.reopen_rows(expected.id()).unwrap(), Some(expected));
    }
    let left: i64 = store
        .conn
        .query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name GLOB 'whole_*'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(left, 0, "the older tables are gone");
    let float = "UPDATE provisional_draft_lines SET quantity = '1e3' WHERE draft_id = '47'";
    assert!(store.conn.execute(float, []).is_err());
}

const fn rs(paise: i64) -> Money {
    Money::from_minor_units(paise)
}

#[test]
fn a_draft_payment_survives_reopen_and_older_files_read_as_unpaid_in_cash() {
    // An older file bound to the account, without the payments table.
    let scratch = Scratch::new();
    let directory = scratch.0.join("manager-accounts");
    fs::create_dir(&directory).unwrap();
    cli_database(
        &directory.join("account-41.sqlite3"),
        "CREATE TABLE manager_account_scope (account_hex TEXT PRIMARY KEY NOT NULL) STRICT;\n\
         INSERT INTO manager_account_scope VALUES ('41');",
    );
    let open = || LocalSales::open_manager_account(&scratch.0, "A").unwrap();
    let mut store = open();
    let [crated, typed] = expected_drafts();
    let unpaid = DraftPayment::default();
    assert_eq!(
        (unpaid.paid.minor_units(), unpaid.mode),
        (0, PaymentMode::Cash)
    );
    assert_eq!(store.draft_payment(crated.id()).unwrap(), unpaid);

    let paid = DraftPayment {
        paid: Money::from_minor_units(12_345),
        mode: PaymentMode::Online,
    };
    store.save_bill(&typed, paid).unwrap();
    drop(store);
    let mut store = open();
    assert_eq!(store.draft_payment(typed.id()).unwrap(), paid);
    assert_eq!(store.reopen_draft(typed.id()).unwrap(), Some(typed.clone()));
    assert_eq!(store.draft_payment(crated.id()).unwrap(), unpaid);

    // Saved again without naming a payment, it stays; saved as unpaid in cash, it goes.
    store.save_draft(typed.clone()).unwrap();
    assert_eq!(store.draft_payment(typed.id()).unwrap(), paid);
    store.save_bill(&typed, unpaid).unwrap();
    assert_eq!(store.draft_payment(typed.id()).unwrap(), unpaid);
}

/// A file from before returns refused a payment below zero; the payment it held stays.
#[test]
fn a_return_and_its_money_survive_reopen_and_an_older_files_payment_stays() {
    let scratch = Scratch::new();
    let path = scratch.0.join("older.sqlite3");
    cli_database(
        &path,
        "CREATE TABLE provisional_draft_paid (
            draft_id TEXT PRIMARY KEY NOT NULL REFERENCES provisional_drafts(id),
            paid INTEGER NOT NULL CHECK (paid >= 0),
            mode TEXT NOT NULL CHECK (mode IN ('Cash', 'Online', 'Credit'))
        ) STRICT;",
    );
    Connection::open(&path)
        .unwrap()
        .execute_batch("INSERT INTO provisional_draft_paid VALUES ('43', 12345, 'Online');")
        .unwrap();
    let mut store = SqliteDraftStore::open(&path).unwrap();
    let back = |text| alm_core::Quantity::parse_signed(text).unwrap();
    let mut draft = ProvisionalDraft::new(
        DraftId::new(48),
        vec![
            DraftLine::new(ProductId::new(1), back("-2")),
            DraftLine::new(ProductId::new(12), back("-0.5")).with_rate(Some(rs(5_500))),
        ],
    );
    draft.add_crate_row(decode_crate_row("-0.5;2,9,0;1,2,1").unwrap());
    let given_back = DraftPayment {
        paid: rs(-12_345),
        mode: PaymentMode::Cash,
    };
    store.save_with(&draft, Some(given_back)).unwrap();
    drop(store);
    let store = SqliteDraftStore::open(&path).unwrap();
    assert_eq!(store.reopen_rows(DraftId::new(48)).unwrap(), Some(draft));
    assert_eq!(store.payment_row(DraftId::new(48)).unwrap(), given_back);
    let paid = DraftPayment {
        paid: rs(12_345),
        mode: PaymentMode::Online,
    };
    assert_eq!(store.payment_row(DraftId::new(43)).unwrap(), paid);
    let nothing = "UPDATE provisional_draft_lines SET quantity = '0' WHERE draft_id = '48'";
    store.conn.execute(nothing, []).unwrap();
    assert!(store.reopen_rows(DraftId::new(48)).is_err(), "zero is junk");
}

#[test]
fn a_draft_note_survives_reopen_and_older_files_read_as_without_one() {
    let scratch = Scratch::new();
    let path = scratch.0.join("older.sqlite3");
    cli_database(&path, "");
    let mut store = SqliteDraftStore::open(&path).unwrap();
    let [crated, typed] = expected_drafts();
    assert_eq!(crated.note(), "");
    assert_eq!(store.reopen_rows(DraftId::new(44)).unwrap(), Some(typed));
    let noted = ProvisionalDraft::new(DraftId::new(46), vec![line(1, 2)])
        .with_note("delivered by Ravi — gate 2");
    store.save_rows(&noted).unwrap();
    drop(store);
    let mut store = SqliteDraftStore::open(&path).unwrap();
    assert_eq!(
        store.reopen_rows(DraftId::new(46)).unwrap(),
        Some(noted.clone())
    );
    store.save_rows(&noted.with_note("")).unwrap();
    let rows: i64 = store
        .conn
        .query_row("SELECT count(*) FROM provisional_draft_notes", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(rows, 0, "a cleared note leaves no row");
    assert_eq!(
        store.reopen_rows(DraftId::new(46)).unwrap().unwrap().note(),
        ""
    );
    assert_eq!(store.reopen_rows(DraftId::new(43)).unwrap(), Some(crated));
}
