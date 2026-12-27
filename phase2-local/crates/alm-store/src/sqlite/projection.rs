//! Per-account, per-role read-only projection of posted data received from the authority.
//! A batch is applied with its checkpoint in one transaction; the file can be dropped and
//! rebuilt from the authority at any time. Owner-only tables exist only in an Owner file, and a
//! Manager file refuses owner values, so costs and FIFO values never reach a Manager device.
use std::fs::{self, OpenOptions};
use std::io::ErrorKind;
use std::path::Path;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

use alm_core::Role;
use alm_core::projection::{ProjectionBatch, ProjectionSnapshot, StoredRows};

use super::{DraftStorageError, connect, scoped::account_key};

mod books;
mod purge;
mod read;
mod schema;
mod write;
use read::{date, id, money, read_snapshot};
use schema::{
    BOOK_TABLES, CASH_NOTE_TABLES, CUSTOMER_GSTIN_TABLES, DRAFT_TEXT_TABLES, LABEL_TABLES,
    MODE_TABLES, OWNER_BOOK_TABLES, OWNER_TABLES, RAW_TABLES, REASON_TABLES, SHARED_TABLES,
    SUPPLIER_TABLES, clear_rows, clear_snapshot_rows, has_numeric_draft_ids,
};
use write::write_snapshot;

const DIRECTORY: &str = "projections";

const fn role_text(role: Role) -> &'static str {
    match role {
        Role::Owner => "owner",
        Role::Manager => "manager",
    }
}

#[derive(Debug)]
pub enum ProjectionError {
    Storage(DraftStorageError),
    /// The batch is for another role, older than the stored checkpoint, or carries data this
    /// role's projection must not hold.
    Rejected,
}

impl From<DraftStorageError> for ProjectionError {
    fn from(error: DraftStorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<rusqlite::Error> for ProjectionError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Storage(error.into())
    }
}

/// The stored projection with the checkpoint it reflects.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredProjection {
    pub checkpoint: u64,
    pub as_of_ms: u64,
    pub snapshot: ProjectionSnapshot,
}

pub struct ProjectionStore {
    conn: Connection,
    role: Role,
}

impl ProjectionStore {
    /// Opens (or creates) the projection file of `account` for `role` under `device_root`.
    ///
    /// # Errors
    /// Rejects invalid IDs, unsafe locations and a file bound to another account or role.
    pub fn open_scoped(
        device_root: &Path,
        account: &str,
        role: Role,
    ) -> Result<Self, DraftStorageError> {
        let key = account_key(account)?;
        if !device_root.is_absolute() {
            return Err(DraftStorageError::InvalidPath);
        }
        let directory = device_root.canonicalize()?.join(DIRECTORY);
        match fs::create_dir(&directory) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.into()),
        }
        if !fs::symlink_metadata(&directory)?.is_dir() {
            return Err(DraftStorageError::InvalidPath);
        }
        let path = directory.join(format!("account-{key}-{}.sqlite3", role_text(role)));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => drop(file),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => (),
            Err(error) => return Err(error.into()),
        };
        if !fs::symlink_metadata(&path)?.is_file() {
            return Err(DraftStorageError::InvalidPath);
        }
        let mut conn = connect(&path)?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if super::scoped::uninitialized(&tx)? {
            tx.execute_batch(SHARED_TABLES)?;
            tx.execute_batch(BOOK_TABLES)?;
            tx.execute_batch(LABEL_TABLES)?;
            if role == Role::Owner {
                tx.execute_batch(OWNER_TABLES)?;
                tx.execute_batch(OWNER_BOOK_TABLES)?;
            }
            tx.execute(
                "INSERT INTO projection_scope VALUES (?1, ?2)",
                (&key, role_text(role)),
            )?;
        } else {
            let bound: Option<(String, String)> = tx
                .query_row(
                    "SELECT account_hex, role FROM projection_scope",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(|_| DraftStorageError::AccountStoreMismatch)?;
            if bound != Some((key, role_text(role).to_owned())) {
                return Err(DraftStorageError::AccountStoreMismatch);
            }
        }
        tx.commit()?;
        // The newest table: a file without it predates the book rows (its Owner sections are
        // the simulation's old state) or the customer contacts.
        let current: i64 = conn.query_row(
            "SELECT count(*) FROM sqlite_master WHERE name = 'projected_customer_contacts'",
            [],
            |row| row.get(0),
        )?;
        if current == 0 {
            // An older file: add the new tables and rebuild from the authority on next pull.
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute_batch(BOOK_TABLES)?;
            if role == Role::Owner {
                tx.execute_batch(OWNER_BOOK_TABLES)?;
            }
            clear_rows(&tx, role)?;
            tx.execute("DELETE FROM projection_checkpoint", [])?;
            tx.commit()?;
        }
        if has_numeric_draft_ids(&conn)? {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            for table in DRAFT_TEXT_TABLES {
                tx.execute(&format!("DROP TABLE IF EXISTS {table}"), [])?;
            }
            tx.execute_batch(&schema::tables_named(SHARED_TABLES, &DRAFT_TEXT_TABLES))?;
            if role == Role::Owner {
                tx.execute_batch(&schema::tables_named(OWNER_TABLES, &DRAFT_TEXT_TABLES))?;
            }
            clear_rows(&tx, role)?;
            tx.execute("DELETE FROM projection_checkpoint", [])?;
            tx.commit()?;
        }
        // DEC-039: a file from before Pack Size, Unit and MRP gets their tables and is rebuilt
        // from the authority on the next pull, so its rows carry them.
        let labelled: i64 = conn.query_row(
            "SELECT count(*) FROM sqlite_master WHERE name = 'projected_product_labels'",
            [],
            |row| row.get(0),
        )?;
        if labelled == 0 {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute_batch(LABEL_TABLES)?;
            tx.execute_batch(RAW_TABLES)?;
            clear_rows(&tx, role)?;
            tx.execute("DELETE FROM projection_checkpoint", [])?;
            tx.commit()?;
        }
        conn.execute_batch(RAW_TABLES)?;
        conn.execute_batch(MODE_TABLES)?;
        conn.execute_batch(REASON_TABLES)?;
        conn.execute_batch(CASH_NOTE_TABLES)?;
        if role == Role::Owner {
            conn.execute_batch(SUPPLIER_TABLES)?;
            conn.execute_batch(CUSTOMER_GSTIN_TABLES)?;
        }
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Ok(Self { conn, role })
    }

    pub const fn role(&self) -> Role {
        self.role
    }

    /// The checkpoint the stored rows reflect, if any batch was applied.
    ///
    /// # Errors
    /// Fails on storage errors.
    pub fn checkpoint(&self) -> Result<Option<(u64, u64)>, DraftStorageError> {
        let row: Option<(i64, i64)> = self
            .conn
            .query_row(
                "SELECT checkpoint, as_of_ms FROM projection_checkpoint",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        row.map(|(c, a)| Ok((unsigned(c)?, unsigned(a)?)))
            .transpose()
    }

    /// Applies a batch and its checkpoint in one transaction: a snapshot replaces every row;
    /// without one only the checkpoint time moves.
    ///
    /// # Errors
    /// `Rejected` for another role, an older checkpoint or owner values on a Manager file;
    /// nothing changes on any error.
    pub fn apply(&mut self, batch: &ProjectionBatch) -> Result<(), ProjectionError> {
        if batch.role != self.role {
            return Err(ProjectionError::Rejected);
        }
        if let Some((stored, _)) = self.checkpoint()?
            && batch.checkpoint < stored
        {
            return Err(ProjectionError::Rejected);
        }
        if self.role != Role::Owner && batch.snapshot.as_ref().is_some_and(|s| s.owner.is_some()) {
            return Err(ProjectionError::Rejected);
        }
        let checkpoint = signed(batch.checkpoint)?;
        let as_of = signed(batch.as_of_ms)?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(snapshot) = &batch.snapshot {
            write_snapshot(&tx, self.role, snapshot)?;
            // Rows that no longer match the snapshot: the next pull is a full one.
            tx.execute("DELETE FROM projection_raw_rows", [])?;
            tx.execute("DELETE FROM projection_raw_skeleton", [])?;
        }
        tx.execute(
            "INSERT INTO projection_checkpoint (id, checkpoint, as_of_ms) VALUES (1, ?1, ?2)
             ON CONFLICT(id) DO UPDATE SET checkpoint = ?1, as_of_ms = ?2",
            (checkpoint, as_of),
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Applies a batch with the rows it came as, in one transaction: the snapshot replaces every
    /// typed row, `rows` replaces the stored skeleton and the lists it holds (every list when
    /// `full`, else only those), and the checkpoint moves.
    ///
    /// # Errors
    /// As [`Self::apply`]; also `Rejected` without a snapshot, or for owner rows on a Manager
    /// file.
    pub fn apply_with_rows(
        &mut self,
        batch: &ProjectionBatch,
        rows: &StoredRows,
        full: bool,
    ) -> Result<(), ProjectionError> {
        if batch.role != self.role || batch.snapshot.is_none() {
            return Err(ProjectionError::Rejected);
        }
        if let Some((stored, _)) = self.checkpoint()?
            && batch.checkpoint < stored
        {
            return Err(ProjectionError::Rejected);
        }
        if self.role != Role::Owner
            && (batch.snapshot.as_ref().is_some_and(|s| s.owner.is_some())
                || !manager_raw_rows_allowed(rows))
        {
            return Err(ProjectionError::Rejected);
        }
        let checkpoint = signed(batch.checkpoint)?;
        let as_of = signed(batch.as_of_ms)?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(snapshot) = &batch.snapshot {
            write_snapshot(&tx, self.role, snapshot)?;
        }
        if full {
            tx.execute("DELETE FROM projection_raw_rows", [])?;
        }
        {
            let mut delete = tx.prepare("DELETE FROM projection_raw_rows WHERE path = ?1")?;
            let mut insert =
                tx.prepare("INSERT INTO projection_raw_rows VALUES (?1, ?2, ?3, ?4)")?;
            for (path, list) in &rows.lists {
                if !full {
                    delete.execute([path])?;
                }
                for (position, (hash, body)) in list.iter().enumerate() {
                    insert.execute((path, signed(position as u64)?, hash, body))?;
                }
            }
        }
        tx.execute(
            "INSERT INTO projection_raw_skeleton VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET skeleton = ?1",
            [&rows.skeleton],
        )?;
        tx.execute(
            "INSERT INTO projection_checkpoint (id, checkpoint, as_of_ms) VALUES (1, ?1, ?2)
             ON CONFLICT(id) DO UPDATE SET checkpoint = ?1, as_of_ms = ?2",
            (checkpoint, as_of),
        )?;
        tx.commit()?;
        Ok(())
    }

    /// The rows the stored projection came as, if the last full batch carried them.
    ///
    /// # Errors
    /// Fails on storage errors.
    pub fn stored_rows(&self) -> Result<Option<StoredRows>, DraftStorageError> {
        let skeleton: Option<String> = self
            .conn
            .query_row("SELECT skeleton FROM projection_raw_skeleton", [], |row| {
                row.get(0)
            })
            .optional()?;
        let Some(skeleton) = skeleton else {
            return Ok(None);
        };
        let mut lists: std::collections::BTreeMap<String, Vec<(String, String)>> =
            std::collections::BTreeMap::new();
        let mut query = self
            .conn
            .prepare("SELECT path, hash, body FROM projection_raw_rows ORDER BY path, position")?;
        let mut cursor = query.query([])?;
        while let Some(row) = cursor.next()? {
            lists
                .entry(row.get(0)?)
                .or_default()
                .push((row.get(1)?, row.get(2)?));
        }
        Ok(Some(StoredRows { skeleton, lists }))
    }

    /// Drops every projected row and the checkpoint, so the next pull rebuilds from scratch.
    ///
    /// # Errors
    /// Fails on storage errors.
    pub fn clear(&mut self) -> Result<(), DraftStorageError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        clear_rows(&tx, self.role)?;
        tx.execute("DELETE FROM projection_checkpoint", [])?;
        tx.commit()?;
        Ok(())
    }

    /// The stored projection, if any batch was applied.
    ///
    /// # Errors
    /// Fails on storage errors or corrupt rows.
    pub fn load(&self) -> Result<Option<StoredProjection>, DraftStorageError> {
        let Some((checkpoint, as_of_ms)) = self.checkpoint()? else {
            return Ok(None);
        };
        Ok(Some(StoredProjection {
            checkpoint,
            as_of_ms,
            snapshot: read_snapshot(&self.conn, self.role)?,
        }))
    }
}

/// Raw delta state must obey the same role boundary as the typed tables. Inspect keys rather
/// than display strings (which can legitimately contain e.g. "buy" in a name).
fn manager_raw_rows_allowed(rows: &StoredRows) -> bool {
    use serde_json::Value;
    fn restricted(key: &str) -> bool {
        matches!(
            key,
            "owner"
                | "buy"
                | "buy_minor"
                | "buy_rates"
                | "margin"
                | "lots"
                | "counts"
                | "cost"
                | "cost_minor"
                | "unit_cost_minor"
                | "stock_value"
                | "sale_costs"
                | "cost_basis"
                | "allocations"
                | "shorts"
                | "line_units"
                | "supplier_prices"
                | "purchase_avg_minor"
                | "purchase_buy_minor"
        )
    }
    fn allowed(value: &Value) -> bool {
        match value {
            Value::Object(entries) => entries
                .iter()
                .all(|(key, value)| !restricted(key) && allowed(value)),
            Value::Array(items) => items.iter().all(allowed),
            _ => true,
        }
    }
    let Ok(skeleton) = serde_json::from_str::<Value>(&rows.skeleton) else {
        return false;
    };
    allowed(&skeleton)
        && rows.lists.iter().all(|(path, rows)| {
            !path.split('.').any(restricted)
                && rows.iter().all(|(_, body)| {
                    serde_json::from_str::<Value>(body).is_ok_and(|value| allowed(&value))
                })
        })
}

fn signed(value: u64) -> Result<i64, ProjectionError> {
    i64::try_from(value).map_err(|_| ProjectionError::Rejected)
}

fn unsigned(value: i64) -> Result<u64, DraftStorageError> {
    u64::try_from(value).map_err(|_| DraftStorageError::InvalidOutput)
}
