//! The projection file's tables. The rows are kept once, as the authority sent them; both roles
//! have the same tables, and what a Manager's may hold is checked before it is written.
use rusqlite::{Connection, Transaction};

pub(super) const SCOPE_TABLES: &str = "
CREATE TABLE projection_scope (account_hex TEXT NOT NULL, role TEXT NOT NULL) STRICT;
CREATE TABLE projection_checkpoint (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    checkpoint INTEGER NOT NULL CHECK (checkpoint >= 0),
    as_of_ms INTEGER NOT NULL CHECK (as_of_ms >= 0)
) STRICT;
";

/// The rows object without its lists, each list's count and checksum, and the lists' rows. A
/// row's place only orders it: places have gaps, so a new row moves no other.
pub(super) const ROW_TABLES: &str = "
CREATE TABLE projection_rest (
    id INTEGER PRIMARY KEY CHECK (id = 1), format INTEGER NOT NULL, body TEXT NOT NULL
) STRICT;
CREATE TABLE projection_lists (
    path TEXT PRIMARY KEY, count INTEGER NOT NULL, sum TEXT NOT NULL
) STRICT;
CREATE TABLE projection_rows (
    path TEXT NOT NULL, place INTEGER NOT NULL, name TEXT NOT NULL, body TEXT NOT NULL,
    PRIMARY KEY (path, place)
) STRICT;
";

/// Whether the file is from before the rows were kept once.
pub(super) fn is_older(conn: &Connection) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT NOT EXISTS (SELECT 1 FROM sqlite_schema WHERE name = 'projection_rest')",
        [],
        |row| row.get(0),
    )
}

/// Gives an older file these tables instead of its own. Nothing of its rows is kept: without a
/// checkpoint the next pull brings all of them.
pub(super) fn replace_older(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    let tables: Vec<String> = tx
        .prepare(
            "SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT GLOB 'sqlite_*'
                 AND name NOT IN ('projection_scope', 'projection_checkpoint')",
        )?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    for table in tables {
        tx.execute_batch(&format!("DROP TABLE \"{table}\""))?;
    }
    tx.execute("DELETE FROM projection_checkpoint", [])?;
    tx.execute_batch(ROW_TABLES)
}

pub(super) fn clear_rows(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "DELETE FROM projection_rows; DELETE FROM projection_lists; DELETE FROM projection_rest;",
    )
}
