use rusqlite::Transaction;

pub(super) fn draft_tables(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    with_older_rows(
        tx,
        DRAFT_TABLES,
        &[
            (
                "provisional_draft_lines",
                "quantity TEXT",
                "draft_id, position, product_id, quantity",
            ),
            (
                "provisional_draft_crates",
                "0-9,;.-",
                "draft_id, definition",
            ),
        ],
    )
}

/// Money given back is a payment below zero (DEC-044), which the table's first form refused.
pub(super) fn payment_table(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    with_older_rows(
        tx,
        PAYMENT_TABLE,
        &[(
            "provisional_draft_paid",
            "paid INTEGER NOT NULL,",
            "draft_id, paid, mode",
        )],
    )
}

/// Creates `tables`. A file from before part quantities (DEC-044) has a line's quantity in a
/// column, and a crate's in a check, that no part fits: the rows of each table in `held` (its
/// name, what its definition holds now, its columns) move into the new one as they are, a whole
/// number as its text. A table the file never had is only created.
pub(super) fn with_older_rows(
    tx: &Transaction<'_>,
    tables: &str,
    held: &[(&str, &str, &str)],
) -> rusqlite::Result<()> {
    let mut older = Vec::new();
    for (table, now, columns) in held {
        let is_older: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE name = ?1 AND instr(sql, ?2) = 0)",
            [table, now],
            |row| row.get(0),
        )?;
        if is_older {
            tx.execute_batch(&format!("ALTER TABLE {table} RENAME TO whole_{table}"))?;
            older.push((table, columns));
        }
    }
    tx.execute_batch(tables)?;
    for (table, columns) in older {
        tx.execute_batch(&format!(
            "INSERT INTO {table} ({columns}) SELECT {columns} FROM whole_{table};
             DROP TABLE whole_{table};"
        ))?;
    }
    Ok(())
}

// IDs use canonical decimal text because SQLite integers are signed 64-bit; a quantity is the
// text a person entered, because a part one is no integer.
const DRAFT_TABLES: &str = "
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
    quantity TEXT NOT NULL CHECK (
        length(quantity) BETWEEN 1 AND 20 AND instr(quantity, char(0)) = 0
        AND quantity NOT GLOB '*[^0-9.-]*'
    ),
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
        AND definition NOT GLOB '*[^0-9,;.-]*'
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

pub(super) const OWNER_PENDING_TABLE: &str = "
CREATE TABLE IF NOT EXISTS pending_owner_confirmations (
    request_id TEXT PRIMARY KEY NOT NULL,
    snapshot TEXT NOT NULL
) STRICT;
";

/// The per-draft loading rate; also added to files created before it existed.
pub(super) const LOADING_TABLE: &str = "
CREATE TABLE IF NOT EXISTS provisional_draft_loading (
    draft_id TEXT PRIMARY KEY NOT NULL REFERENCES provisional_drafts(id),
    rate INTEGER NOT NULL CHECK (rate > 0)
) STRICT;
";

/// A draft's "Note (optional)", when it has one; also added to files created before it existed.
pub(super) const NOTE_TABLE: &str = "
CREATE TABLE IF NOT EXISTS provisional_draft_notes (
    draft_id TEXT PRIMARY KEY NOT NULL REFERENCES provisional_drafts(id),
    note TEXT NOT NULL CHECK (note <> '')
) STRICT;
";

/// DEC-044: a draft's Paid Now (in paise) and Payment Mode, when it has any; also added to files
/// created before it existed. A draft without a row is unpaid, in cash.
const PAYMENT_TABLE: &str = "
CREATE TABLE IF NOT EXISTS provisional_draft_paid (
    draft_id TEXT PRIMARY KEY NOT NULL REFERENCES provisional_drafts(id),
    paid INTEGER NOT NULL,
    mode TEXT NOT NULL CHECK (mode IN ('Cash', 'Online', 'Credit'))
) STRICT;
";

/// DEC-039: a draft line sold by Piece or at a typed rate (in paise); also added to files
/// created before it existed. A line without a row is a Packet line at the current price.
pub(super) const LINE_TERMS_TABLE: &str = "
CREATE TABLE IF NOT EXISTS provisional_draft_line_terms (
    draft_id TEXT NOT NULL REFERENCES provisional_drafts(id),
    position INTEGER NOT NULL CHECK (position >= 0),
    piece INTEGER NOT NULL CHECK (piece IN (0, 1)),
    rate INTEGER CHECK (rate >= 0),
    PRIMARY KEY (draft_id, position)
) STRICT;
";
