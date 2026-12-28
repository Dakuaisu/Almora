//! Reads the stored rows back, proving every list by its count and checksum.
use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension};
use serde_json::Value;

use alm_core::Role;
use alm_core::projection::rows::decode_rows;
use alm_core::projection::stored::{list_sum, put_list};
use alm_core::projection::{ProjectionSnapshot, StoredRows};

use super::DraftStorageError;

type Lists<T> = BTreeMap<String, Vec<(String, T)>>;

/// The format and text of the rows object without its lists.
pub(super) fn read_rest(conn: &Connection) -> Result<Option<(u64, String)>, DraftStorageError> {
    let rest: Option<(i64, String)> = conn
        .query_row("SELECT format, body FROM projection_rest", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .optional()?;
    rest.map(|(format, body)| Ok((super::unsigned(format)?, body)))
        .transpose()
}

/// Each list's number of rows and checksum, as they were when it was last written.
pub(super) fn read_proofs(
    conn: &Connection,
) -> Result<BTreeMap<String, (usize, String)>, DraftStorageError> {
    conn.prepare("SELECT path, count, sum FROM projection_lists")?
        .query_map([], |row| {
            Ok((row.get(0)?, (row.get::<_, u32>(1)? as usize, row.get(2)?)))
        })?
        .collect::<Result<_, _>>()
        .map_err(DraftStorageError::from)
}

/// Every list's rows in order, their text read by `parse`.
fn read_lists<T>(
    conn: &Connection,
    parse: impl Fn(&str) -> Option<T>,
) -> Result<Lists<T>, DraftStorageError> {
    let mut lists = Lists::new();
    let mut query =
        conn.prepare("SELECT name, body FROM projection_rows WHERE path = ?1 ORDER BY place")?;
    for (path, (count, sum)) in read_proofs(conn)? {
        let mut list: Vec<(String, T)> = Vec::with_capacity(count);
        let mut rows = query.query([&path])?;
        while let Some(row) = rows.next()? {
            let body = row.get_ref(1)?.as_str().ok().and_then(&parse);
            list.push((row.get(0)?, body.ok_or(DraftStorageError::InvalidOutput)?));
        }
        if list.len() != count || list_sum(list.iter().map(|(name, _)| name.as_str())) != sum {
            return Err(DraftStorageError::InvalidOutput);
        }
        lists.insert(path, list);
    }
    Ok(lists)
}

pub(super) fn read_rows(conn: &Connection) -> Result<Option<StoredRows>, DraftStorageError> {
    let Some((format, rest)) = read_rest(conn)? else {
        return Ok(None);
    };
    Ok(Some(StoredRows {
        format,
        rest,
        lists: read_lists(conn, |body| Some(body.to_owned()))?,
    }))
}

pub(super) fn read_snapshot(
    conn: &Connection,
    role: Role,
) -> Result<ProjectionSnapshot, DraftStorageError> {
    let invalid = || DraftStorageError::InvalidOutput;
    let (_, rest) = read_rest(conn)?.ok_or_else(invalid)?;
    let mut rows: Value = serde_json::from_str(&rest).map_err(|_| invalid())?;
    for (path, list) in read_lists(conn, |body| serde_json::from_str(body).ok())? {
        let items = list.into_iter().map(|(_, row)| row).collect();
        put_list(&mut rows, &path, items).map_err(|_| invalid())?;
    }
    decode_rows(&rows, role).map_err(|_| invalid())
}
