//! Per-account, per-role read-only projection of posted data received from the authority.
//! A batch is applied with its checkpoint in one transaction; the file can be dropped and
//! rebuilt from the authority at any time. A Manager file refuses owner values, so costs and
//! FIFO values never reach a Manager device.
use std::fs::{self, OpenOptions};
use std::io::ErrorKind;
use std::path::Path;

use rusqlite::{Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior};
use serde_json::Value;

use alm_core::Role;
use alm_core::projection::stored::RowEdits;
use alm_core::projection::{ProjectionBatch, ProjectionSnapshot, StoredRows};

use super::{DraftStorageError, connect, scoped::account_key};

mod purge;
mod read;
mod schema;
mod write;
use read::{read_rows, read_snapshot};
use schema::{ROW_TABLES, SCOPE_TABLES, clear_rows, is_older, replace_older};
use write::{write_all, write_edits};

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
    /// The batch is for another role, older than the stored checkpoint, carries data this
    /// role's projection must not hold, or has changes that do not fit the stored rows.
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
    /// Opens (or creates) the projection file of `account` for `role` under `device_root`. An
    /// older file loses its rows and checkpoint, so the next pull brings everything.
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
            tx.execute_batch(SCOPE_TABLES)?;
            tx.execute_batch(ROW_TABLES)?;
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
            if is_older(&tx)? {
                replace_older(&tx)?;
            }
        }
        tx.commit()?;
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
        read_checkpoint(&self.conn)
    }

    /// The checkpoint, its time and the rows of `account`'s file at one moment, if any batch was
    /// applied. They are read over a connection of their own, so whoever holds the store goes on
    /// with it meanwhile.
    ///
    /// # Errors
    /// Fails when there is no such file, on storage errors, or with `InvalidOutput` for a list
    /// that cannot be proved.
    pub fn read_apart(
        device_root: &Path,
        account: &str,
        role: Role,
    ) -> Result<Option<(u64, u64, StoredRows)>, DraftStorageError> {
        let key = account_key(account)?;
        let path = device_root
            .canonicalize()?
            .join(DIRECTORY)
            .join(format!("account-{key}-{}.sqlite3", role_text(role)));
        let mut conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        conn.busy_timeout(super::BUSY_TIMEOUT)?;
        let tx = conn.transaction()?;
        let Some((checkpoint, as_of_ms)) = read_checkpoint(&tx)? else {
            return Ok(None);
        };
        Ok(read_rows(&tx)?.map(|rows| (checkpoint, as_of_ms, rows)))
    }

    /// Applies a batch and its checkpoint in one transaction: a snapshot replaces every row, and
    /// no later changes fit it; without one only the checkpoint time moves.
    ///
    /// # Errors
    /// `Rejected` for another role, an older checkpoint or owner values on a Manager file;
    /// nothing changes on any error.
    pub fn apply(&mut self, batch: &ProjectionBatch) -> Result<(), ProjectionError> {
        if let Some(snapshot) = &batch.snapshot {
            return self.apply_with_rows(batch, &StoredRows::unnamed(snapshot));
        }
        self.accept(batch)?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        write_checkpoint(&tx, batch)?;
        tx.commit()?;
        Ok(())
    }

    /// Applies a batch as the rows it came as, in one transaction: they replace every stored
    /// row, and the checkpoint moves.
    ///
    /// # Errors
    /// As [`Self::apply`]; also `Rejected` for owner rows on a Manager file.
    pub fn apply_with_rows(
        &mut self,
        batch: &ProjectionBatch,
        rows: &StoredRows,
    ) -> Result<(), ProjectionError> {
        self.accept(batch)?;
        self.write(batch, rows)
    }

    /// As [`Self::apply_with_rows`], whatever checkpoint is stored: an answer to a request for
    /// everything, from an authority whose history may have restarted behind this device.
    /// Without rows it is the snapshot that is stored, and without either nothing is.
    ///
    /// # Errors
    /// `Rejected` for another role or owner values on a Manager file; nothing changes on any
    /// error.
    pub fn replace(
        &mut self,
        batch: &ProjectionBatch,
        rows: Option<&StoredRows>,
    ) -> Result<(), ProjectionError> {
        self.check_role(batch)?;
        match (rows, &batch.snapshot) {
            (Some(rows), _) => self.write(batch, rows),
            (None, Some(snapshot)) => self.write(batch, &StoredRows::unnamed(snapshot)),
            (None, None) => Err(ProjectionError::Rejected),
        }
    }

    fn write(&mut self, batch: &ProjectionBatch, rows: &StoredRows) -> Result<(), ProjectionError> {
        let bodies = rows.lists.values().flatten().map(|(_, body)| body);
        if self.role != Role::Owner && !manager_rows_allowed(&rows.rest, rows.lists.keys(), bodies)
        {
            return Err(ProjectionError::Rejected);
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        write_all(&tx, rows)?;
        write_checkpoint(&tx, batch)?;
        tx.commit()?;
        Ok(())
    }

    /// Applies the changes since the stored checkpoint in one transaction, writing only the
    /// rows that went and came, and reads the result back before it is kept: `None` when only
    /// the checkpoint moved.
    ///
    /// # Errors
    /// As [`Self::apply_with_rows`]; also `Rejected` for changes from another checkpoint, for a
    /// list they do not prove and for rows no authority sends.
    pub fn apply_edits(
        &mut self,
        batch: &ProjectionBatch,
        edits: &RowEdits,
    ) -> Result<Option<StoredProjection>, ProjectionError> {
        self.accept(batch)?;
        let bodies = edits.lists.values().flat_map(|edit| &edit.put);
        if self.checkpoint()?.map(|(stored, _)| stored) != Some(edits.base)
            || self.role != Role::Owner
                && !manager_rows_allowed(
                    &edits.rest,
                    edits.lists.keys(),
                    bodies.map(|(_, _, body)| body),
                )
        {
            return Err(ProjectionError::Rejected);
        }
        let role = self.role;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let snapshot = if write_edits(&tx, edits)? {
            Some(read_snapshot(&tx, role).map_err(|error| match error {
                DraftStorageError::InvalidOutput => ProjectionError::Rejected,
                error => error.into(),
            })?)
        } else {
            None
        };
        write_checkpoint(&tx, batch)?;
        tx.commit()?;
        Ok(snapshot.map(|snapshot| StoredProjection {
            checkpoint: batch.checkpoint,
            as_of_ms: batch.as_of_ms,
            snapshot,
        }))
    }

    /// A batch is not older than the stored checkpoint, and as [`Self::check_role`] says.
    fn accept(&self, batch: &ProjectionBatch) -> Result<(), ProjectionError> {
        self.check_role(batch)?;
        match self.checkpoint()? {
            Some((stored, _)) if batch.checkpoint < stored => Err(ProjectionError::Rejected),
            _ => Ok(()),
        }
    }

    /// A batch is for this file's role, and free of owner values on a Manager file.
    fn check_role(&self, batch: &ProjectionBatch) -> Result<(), ProjectionError> {
        let snapshot = batch.snapshot.as_ref();
        if batch.role != self.role
            || match self.role {
                Role::Owner => snapshot.is_some_and(|s| s.manager.is_some()),
                Role::Manager => snapshot.is_some_and(|s| s.owner.is_some()),
            }
        {
            return Err(ProjectionError::Rejected);
        }
        Ok(())
    }

    /// The rows the stored projection came as, if any batch with rows was applied.
    ///
    /// # Errors
    /// Fails on storage errors, or with `InvalidOutput` for a list that cannot be proved.
    pub fn stored_rows(&self) -> Result<Option<StoredRows>, DraftStorageError> {
        read_rows(&self.conn)
    }

    /// Drops every projected row and the checkpoint, so the next pull rebuilds from scratch.
    ///
    /// # Errors
    /// Fails on storage errors.
    pub fn clear(&mut self) -> Result<(), DraftStorageError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        clear_rows(&tx)?;
        tx.execute("DELETE FROM projection_checkpoint", [])?;
        tx.commit()?;
        Ok(())
    }

    /// The stored projection, if any batch was applied.
    ///
    /// # Errors
    /// Fails on storage errors, or with `InvalidOutput` for corrupt rows and for a list that
    /// cannot be proved.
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

fn read_checkpoint(conn: &Connection) -> Result<Option<(u64, u64)>, DraftStorageError> {
    let row: Option<(i64, i64)> = conn
        .query_row(
            "SELECT checkpoint, as_of_ms FROM projection_checkpoint",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    row.map(|(c, a)| Ok((unsigned(c)?, unsigned(a)?)))
        .transpose()
}

fn write_checkpoint(tx: &Transaction<'_>, batch: &ProjectionBatch) -> Result<(), ProjectionError> {
    tx.execute(
        "INSERT INTO projection_checkpoint (id, checkpoint, as_of_ms) VALUES (1, ?1, ?2)
         ON CONFLICT(id) DO UPDATE SET checkpoint = ?1, as_of_ms = ?2",
        (signed(batch.checkpoint)?, signed(batch.as_of_ms)?),
    )?;
    Ok(())
}

/// What a Manager file may hold: no owner value, in any row. Inspect keys rather than display
/// strings (which can legitimately contain e.g. "buy" in a name).
fn manager_rows_allowed<'a>(
    rest: &'a str,
    paths: impl IntoIterator<Item = &'a String>,
    bodies: impl IntoIterator<Item = &'a String>,
) -> bool {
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
    !paths
        .into_iter()
        .any(|path| path.split('.').any(restricted))
        && bodies
            .into_iter()
            .map(String::as_str)
            .chain([rest])
            .all(|text| serde_json::from_str::<Value>(text).is_ok_and(|value| allowed(&value)))
}

fn signed(value: u64) -> Result<i64, ProjectionError> {
    i64::try_from(value).map_err(|_| ProjectionError::Rejected)
}

fn unsigned(value: i64) -> Result<u64, DraftStorageError> {
    u64::try_from(value).map_err(|_| DraftStorageError::InvalidOutput)
}
