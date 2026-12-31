//! Incremental pulls over the projection rows both authorities send. An authority names each row
//! of a list by a hash of its content and remembers, per role and format, when each (list, row)
//! was first seen and when it went, and when each list last changed, for a retained window of
//! revisions. Older checkpoints, a first sync or another role get the full rows.
//!
//! In [`NAMED_LISTS`], the format of a request that names none, the lists are the arrays at the
//! top of the rows object, of `owner`, of `owner.book` and of `manager.book`. A delta carries the
//! rows object with each list replaced by `{"$same": true}` (unchanged since the checkpoint) or
//! `{"$rows": [hash, ...]}` (its rows in order), the rows first seen after the checkpoint
//! (`added`, by hash) and the rows that went (`removed`, tombstones by list).
//!
//! In [`LIST_EDITS`] every array is a list, at any depth, except the Sales list and the bills'
//! costs, which a device computes from the book. A delta carries the rows object without its
//! lists (`rest`) and for each list the number of its rows and a checksum of their names (`n`,
//! `sum`), with the names that went (`gone`) and `[index, name, row]` of each that came (`put`),
//! so its size follows what changed and not what the shop holds.
use std::collections::{BTreeMap, BTreeSet};

use alm_core::projection::stored::{LIST_EDITS, NAMED_LISTS, RowEdits, list_sum, take_lists};
use alm_core::projection::{ProjectionBatch, PulledRows, StoredRows};
use serde_json::{Map, Value, json};

pub use alm_core::projection::stored::DeltaMismatch;

/// Revisions of change history an authority keeps by default.
pub const DEFAULT_KEEP: u64 = 10_000;

/// A row's name in its list: 64 bits of the SHA-256 of its JSON text (lists hold at most
/// some 10^5 rows, so a collision within one list is about one in 10^9).
pub fn row_hash(row: &Value) -> String {
    let mut hex = alm_core::legacy::sha256_hex(row.to_string().as_bytes());
    hex.truncate(16);
    hex
}

/// The names of a list's rows. In [`LIST_EDITS`] a row that repeats is numbered (`<hash>.2`),
/// so that each name stands for one row.
fn names(items: &[Value], format: u64) -> Vec<String> {
    let mut seen: BTreeMap<String, u32> = BTreeMap::new();
    items
        .iter()
        .map(|item| {
            let hash = row_hash(item);
            if format == NAMED_LISTS {
                return hash;
            }
            let count = seen.entry(hash.clone()).or_default();
            *count += 1;
            match count {
                1 => hash,
                _ => format!("{hash}.{count}"),
            }
        })
        .collect()
}

/// The lists [`NAMED_LISTS`] tracks in `rows`, with their rows in order: `(path, rows)`.
pub fn lists(rows: &Value) -> Vec<(String, &Vec<Value>)> {
    fn level<'a>(out: &mut Vec<(String, &'a Vec<Value>)>, object: &'a Value, prefix: &str) {
        if let Value::Object(map) = object {
            for (key, value) in map {
                if let Value::Array(items) = value {
                    out.push((format!("{prefix}{key}"), items));
                }
            }
        }
    }
    let mut out = Vec::new();
    level(&mut out, rows, "");
    level(&mut out, &rows["owner"], "owner.");
    level(&mut out, &rows["owner"]["book"], "owner.book.");
    level(&mut out, &rows["manager"]["book"], "manager.book.");
    out
}

fn place<'a>(rows: &'a mut Value, path: &str) -> Option<&'a mut Value> {
    let mut parts: Vec<&str> = path.split('.').collect();
    let last = parts.pop()?;
    let mut node = rows;
    for part in parts {
        node = node.get_mut(part)?;
    }
    node.get_mut(last)
}

#[derive(Clone, Debug, Default)]
struct RoleLog {
    floor: u64,
    synced: Option<u64>,
    rows: BTreeMap<(String, String), (u64, Option<u64>)>,
    lists: BTreeMap<String, (String, u64)>,
}

impl RoleLog {
    /// Whether changes since `base` can be told from this history.
    fn reaches(&self, base: u64) -> bool {
        base >= self.floor && self.synced.is_some_and(|synced| base <= synced)
    }
}

/// An authority's change history, per role (`"owner"`, `"manager"`) and format.
#[derive(Clone, Debug)]
pub struct Tracker {
    keep: u64,
    roles: BTreeMap<(String, u64), RoleLog>,
    manager_day: Option<alm_core::BillDate>,
}

impl Default for Tracker {
    fn default() -> Self {
        Self::new(DEFAULT_KEEP)
    }
}

impl Tracker {
    pub fn new(keep: u64) -> Self {
        Self {
            keep,
            roles: BTreeMap::new(),
            manager_day: None,
        }
    }

    /// Drops the history: every checkpoint before now gets the full rows.
    #[cfg(feature = "local-authority")]
    pub(crate) fn forget(&mut self) {
        *self = Self::new(self.keep);
    }

    pub(crate) fn manager_day(&mut self, today: alm_core::BillDate) {
        if self.manager_day != Some(today) {
            self.roles.retain(|(role, _), _| role != "manager");
            self.manager_day = Some(today);
        }
    }

    /// Records `rows` as `role`'s projection at `revision`, as `format` names them.
    pub fn sync(&mut self, format: u64, role: &str, revision: u64, rows: &Value) {
        let keep = self.keep;
        let log = self
            .roles
            .entry((role.to_owned(), format))
            .or_insert_with(|| RoleLog {
                floor: revision,
                ..RoleLog::default()
            });
        if log.synced == Some(revision) {
            return;
        }
        let mut present = BTreeSet::new();
        let mut paths = BTreeSet::new();
        for (path, items) in take_lists(rows.clone(), format).1 {
            let hashes = names(&items, format);
            let whole = list_sum(hashes.iter().map(String::as_str));
            match log.lists.get_mut(&path) {
                Some((stored, _)) if *stored == whole => {}
                Some(entry) => *entry = (whole, revision),
                None => {
                    log.lists.insert(path.clone(), (whole, revision));
                }
            }
            for hash in hashes {
                present.insert((path.clone(), hash));
            }
            paths.insert(path);
        }
        log.lists.retain(|path, _| paths.contains(path));
        for (key, seen) in &mut log.rows {
            if seen.1.is_none() && !present.contains(key) {
                seen.1 = Some(revision);
            }
        }
        for key in present {
            let seen = log.rows.entry(key).or_insert((revision, None));
            if seen.1.is_some() {
                *seen = (revision, None);
            }
        }
        log.floor = log.floor.max(revision.saturating_sub(keep));
        let floor = log.floor;
        log.rows
            .retain(|_, (_, gone)| gone.is_none_or(|gone| gone >= floor));
        log.synced = Some(revision);
    }

    /// The delta from `base` to `rows` (already synced), or `None` when `base` is older than the
    /// retained history.
    pub fn delta(&self, format: u64, role: &str, base: u64, rows: &Value) -> Option<Value> {
        let log = self.roles.get(&(role.to_owned(), format))?;
        if !log.reaches(base) {
            return None;
        }
        Some(if format == NAMED_LISTS {
            named_delta(log, base, rows)
        } else {
            edits_delta(log, base, rows)
        })
    }
}

fn named_delta(log: &RoleLog, base: u64, rows: &Value) -> Value {
    let mut skeleton = rows.clone();
    let mut added = Map::new();
    for (path, items) in lists(rows) {
        let changed = log.lists.get(&path).is_none_or(|(_, at)| *at > base);
        let replacement = if changed {
            let mut hashes = Vec::with_capacity(items.len());
            for item in items {
                let hash = row_hash(item);
                let first = log.rows.get(&(path.clone(), hash.clone())).map(|s| s.0);
                if first.is_none_or(|first| first > base) {
                    added.entry(hash.clone()).or_insert_with(|| item.clone());
                }
                hashes.push(Value::String(hash));
            }
            json!({"$rows": hashes})
        } else {
            json!({"$same": true})
        };
        if let Some(slot) = place(&mut skeleton, &path) {
            *slot = replacement;
        }
    }
    let mut removed: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for ((path, hash), (first, gone)) in &log.rows {
        if gone.is_some_and(|gone| gone > base) && *first <= base {
            removed.entry(path.clone()).or_default().push(hash.clone());
        }
    }
    json!({"base": base, "rows": skeleton, "added": added, "removed": removed})
}

fn edits_delta(log: &RoleLog, base: u64, rows: &Value) -> Value {
    let (rest, lists) = take_lists(rows.clone(), LIST_EDITS);
    // First seen after the checkpoint too: a row may have gone, come back and gone again.
    let mut gone: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for ((path, name), (_, went)) in &log.rows {
        if went.is_some_and(|went| went > base) {
            gone.entry(path).or_default().push(name);
        }
    }
    let edits: Map<String, Value> = lists
        .into_iter()
        .map(|(path, items)| {
            let names = names(&items, LIST_EDITS);
            let mut edit =
                json!({"n": items.len(), "sum": list_sum(names.iter().map(String::as_str))});
            if let Some(gone) = gone.get(path.as_str()) {
                edit["gone"] = json!(gone);
            }
            let put: Vec<Value> = names
                .into_iter()
                .zip(items)
                .enumerate()
                .filter_map(|(at, (name, item))| {
                    let key = (path.clone(), name);
                    let held = log.rows.get(&key).is_some_and(|(first, _)| *first <= base);
                    (!held).then(|| json!([at, key.1, item]))
                })
                .collect();
            if !put.is_empty() {
                edit["put"] = Value::Array(put);
            }
            (path, edit)
        })
        .collect();
    json!({"format": LIST_EDITS, "base": base, "rest": rest, "lists": edits})
}

/// Each list's row names in order, as an authority sends them with full rows to a device that
/// named no format.
pub fn hashes(rows: &Value) -> Value {
    hashes_in(NAMED_LISTS, rows)
}

/// Each list's row names in order, as an authority sends them with full rows in `format`.
pub fn hashes_in(format: u64, rows: &Value) -> Value {
    Value::Object(
        take_lists(rows.clone(), format)
            .1
            .into_iter()
            .map(|(path, items)| (path, json!(names(&items, format))))
            .collect(),
    )
}

/// Applies a delta in [`NAMED_LISTS`] to the rows `held`.
///
/// # Errors
/// [`DeltaMismatch`] when a listed row is neither added nor held, or the delta is malformed.
pub fn merge(held: &StoredRows, delta: &Value) -> Result<StoredRows, DeltaMismatch> {
    if held.format != NAMED_LISTS {
        return Err(DeltaMismatch);
    }
    let mut rest = delta["rows"].clone();
    let added = delta["added"].as_object().ok_or(DeltaMismatch)?;
    let mut lists = BTreeMap::new();
    for prefix in ["", "owner.", "owner.book.", "manager.book."] {
        let mut node = Some(&mut rest);
        for part in prefix.split('.').filter(|part| !part.is_empty()) {
            node = node.and_then(|node| node.get_mut(part));
        }
        let Some(Value::Object(object)) = node else {
            continue;
        };
        let keys: Vec<String> = object.keys().cloned().collect();
        for key in keys {
            let slot = &object[&key];
            let path = format!("{prefix}{key}");
            let list = if slot.get("$same").is_some() {
                held.lists.get(&path).ok_or(DeltaMismatch)?.clone()
            } else if let Some(hashes) = slot.get("$rows") {
                let held: BTreeMap<&str, &str> = held
                    .lists
                    .get(&path)
                    .map(|l| l.iter().map(|(h, b)| (h.as_str(), b.as_str())).collect())
                    .unwrap_or_default();
                hashes
                    .as_array()
                    .ok_or(DeltaMismatch)?
                    .iter()
                    .map(|hash| {
                        let hash = hash.as_str().ok_or(DeltaMismatch)?;
                        let body = match added.get(hash) {
                            Some(row) => row.to_string(),
                            None => (*held.get(hash).ok_or(DeltaMismatch)?).to_owned(),
                        };
                        Ok((hash.to_owned(), body))
                    })
                    .collect::<Result<_, DeltaMismatch>>()?
            } else {
                continue;
            };
            object.remove(&key);
            lists.insert(path, list);
        }
    }
    Ok(StoredRows {
        format: NAMED_LISTS,
        rest: rest.to_string(),
        lists,
    })
}

/// The changes of a batch a device's store applies itself, without reading the rows that stay;
/// `None` for any other batch, which [`device_rows`] turns into rows.
///
/// # Errors
/// [`DeltaMismatch`] for changes in a format this app does not know.
pub fn edits(batch: &ProjectionBatch) -> Result<Option<RowEdits>, DeltaMismatch> {
    match &batch.rows {
        Some(PulledRows::Changes(delta)) if !delta["format"].is_null() => {
            RowEdits::read(delta).map(Some)
        }
        _ => Ok(None),
    }
}

/// The rows a device holds after `batch` (`None` when nothing changed).
///
/// # Errors
/// [`DeltaMismatch`] for changes that do not fit `held` (the device rebuilds from a full pull).
pub fn device_rows(
    held: Option<&StoredRows>,
    batch: &ProjectionBatch,
) -> Result<Option<StoredRows>, DeltaMismatch> {
    let next = match &batch.rows {
        Some(PulledRows::Full {
            format,
            rows,
            hashes,
        }) => StoredRows::named(rows.clone(), hashes, *format)?,
        Some(PulledRows::Changes(delta)) => {
            let held = held.ok_or(DeltaMismatch)?;
            match edits(batch)? {
                Some(edits) => edits.apply(held)?,
                None => merge(held, delta)?,
            }
        }
        None => return Ok(None),
    };
    Ok((held != Some(&next)).then_some(next))
}

#[cfg(test)]
mod tests {
    use super::{Tracker, hashes, hashes_in, merge};
    use alm_core::projection::StoredRows;
    use alm_core::projection::stored::{LIST_EDITS, NAMED_LISTS, RowEdits};
    use serde_json::{Value, json};

    fn split(rows: &Value) -> StoredRows {
        StoredRows::named(rows.clone(), &hashes(rows), NAMED_LISTS).unwrap()
    }

    #[test]
    fn deltas_rebuild_the_full_rows_and_name_what_went() {
        let mut t = Tracker::new(5);
        let v1 = json!({"sales": [{"id": 1}, {"id": 2}], "catalog": [{"id": 9}], "note": null,
            "owner": {"stock_value": 3, "book": {"sales": [{"d": 1}]}}});
        t.sync(NAMED_LISTS, "owner", 1, &v1);
        let held = split(&v1);
        let v2 = json!({"sales": [{"id": 3}, {"id": 1}], "catalog": [{"id": 9}], "note": 7,
            "owner": {"stock_value": 4, "book": {"sales": [{"d": 1}, {"d": 2}]}}});
        t.sync(NAMED_LISTS, "owner", 2, &v2);
        let delta = t.delta(NAMED_LISTS, "owner", 1, &v2).unwrap();
        assert_eq!(delta["rows"]["catalog"], json!({"$same": true}));
        assert_eq!(delta["added"].as_object().unwrap().len(), 2);
        assert_eq!(delta["removed"]["sales"].as_array().unwrap().len(), 1);
        let next = merge(&held, &delta).unwrap();
        assert_eq!(next.rows().unwrap(), v2);
        assert_eq!(next, split(&v2));
        // Unknown history, a checkpoint past the window, or a row the device lacks.
        assert!(t.delta(NAMED_LISTS, "manager", 1, &v2).is_none());
        for rev in 3..10 {
            t.sync(NAMED_LISTS, "owner", rev, &json!({"sales": [{"id": rev}]}));
        }
        assert!(
            t.delta(NAMED_LISTS, "owner", 2, &json!({"sales": [{"id": 9}]}))
                .is_none()
        );
        assert!(merge(&split(&json!({"sales": []})), &delta).is_err());
    }

    #[test]
    fn edits_from_any_retained_checkpoint_rebuild_the_full_rows() {
        // Rows that repeat, move with others, go, come back and go again, and lists in objects.
        let states = [
            json!({"a": [1, 1, 2], "n": 0, "owner": {"book": {"crates": {"templates": [5]}}}}),
            json!({"a": [1, 2], "n": 1, "owner": {"book": {"crates": {"templates": []}}}}),
            json!({"a": [1, 3, 2, 1], "n": 1, "owner": {"book": {"crates": {"templates": [6, 5]}}}}),
            json!({"a": [], "n": 2, "owner": {"book": {"crates": {"templates": [6]}}}}),
            json!({"a": [1, 3, 1, 1], "n": 2, "owner": {"book": {"crates": {"templates": [5, 6]}}}}),
        ];
        let split = |rows: &Value| {
            StoredRows::named(rows.clone(), &hashes_in(LIST_EDITS, rows), LIST_EDITS).unwrap()
        };
        let mut t = Tracker::new(100);
        for (now, rows) in states.iter().enumerate() {
            t.sync(LIST_EDITS, "owner", now as u64, rows);
            for (base, before) in states[..now].iter().enumerate() {
                let delta = t.delta(LIST_EDITS, "owner", base as u64, rows).unwrap();
                let next = RowEdits::read(&delta).unwrap().apply(&split(before));
                assert_eq!(next, Ok(split(rows)), "{base} to {now}: {delta}");
            }
        }
    }

    #[test]
    fn an_unchanged_row_out_of_its_order_is_not_shown() {
        let split = |rows: &Value| {
            StoredRows::named(rows.clone(), &hashes_in(LIST_EDITS, rows), LIST_EDITS).unwrap()
        };
        let (before, after) = (json!({"a": [1, 2, 3]}), json!({"a": [2, 1, 3]}));
        let mut t = Tracker::new(100);
        t.sync(LIST_EDITS, "owner", 1, &before);
        t.sync(LIST_EDITS, "owner", 2, &after);
        let delta = t.delta(LIST_EDITS, "owner", 1, &after).unwrap();
        assert!(
            RowEdits::read(&delta)
                .unwrap()
                .apply(&split(&before))
                .is_err()
        );
    }
}
