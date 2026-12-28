//! Writes the rows of an answer: all of them, or only those that went and came.
use std::collections::HashSet;

use rusqlite::Transaction;

use alm_core::projection::StoredRows;
use alm_core::projection::stored::{LIST_EDITS, ListEdit, RowEdits, RowSource, list_sum};

use super::read::{read_proofs, read_rest};
use super::{ProjectionError, schema::clear_rows, signed};

/// The room left between two rows written one after the other.
const GAP: i64 = 1 << 40;

pub(super) fn write_all(tx: &Transaction<'_>, rows: &StoredRows) -> Result<(), ProjectionError> {
    clear_rows(tx)?;
    tx.execute(
        "INSERT INTO projection_rest VALUES (1, ?1, ?2)",
        (signed(rows.format)?, &rows.rest),
    )?;
    let mut insert = tx.prepare("INSERT INTO projection_rows VALUES (?1, ?2, ?3, ?4)")?;
    for (path, list) in &rows.lists {
        let sum = list_sum(list.iter().map(|(name, _)| name.as_str()));
        tx.execute(
            "INSERT INTO projection_lists VALUES (?1, ?2, ?3)",
            (path, signed(list.len() as u64)?, sum),
        )?;
        let places = places_between(None, None, list.len()).ok_or(ProjectionError::Rejected)?;
        for (place, (name, body)) in places.iter().zip(list) {
            insert.execute((path, place, name, body))?;
        }
    }
    Ok(())
}

/// Applies `edits` to the rows held; `false` when they change none. Nothing is read of a list
/// that did not change but its count and checksum.
pub(super) fn write_edits(tx: &Transaction<'_>, edits: &RowEdits) -> Result<bool, ProjectionError> {
    let Some((LIST_EDITS, rest)) = read_rest(tx)? else {
        return Err(ProjectionError::Rejected);
    };
    let proofs = read_proofs(tx)?;
    if !proofs.keys().eq(edits.lists.keys()) {
        return Err(ProjectionError::Rejected);
    }
    let mut changed = rest != edits.rest;
    if changed {
        tx.execute("UPDATE projection_rest SET body = ?1", [&edits.rest])?;
    }
    for ((path, edit), (count, sum)) in edits.lists.iter().zip(proofs.values()) {
        if edit.is_unchanged() {
            if edit.count != *count || edit.sum != *sum {
                return Err(ProjectionError::Rejected);
            }
        } else if write_list(tx, path, edit)? {
            changed = true;
        }
    }
    Ok(changed)
}

fn write_list(tx: &Transaction<'_>, path: &str, edit: &ListEdit) -> Result<bool, ProjectionError> {
    let held: Vec<(i64, String)> = tx
        .prepare("SELECT place, name FROM projection_rows WHERE path = ?1 ORDER BY place")?
        .query_map([path], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let names: Vec<&str> = held.iter().map(|(_, name)| name.as_str()).collect();
    let list = edit.fit(&names).map_err(|_| ProjectionError::Rejected)?;
    let kept: HashSet<usize> = list
        .iter()
        .filter_map(|source| match source {
            RowSource::Held(at) => Some(*at),
            RowSource::Put(_) => None,
        })
        .collect();
    let mut delete = tx.prepare("DELETE FROM projection_rows WHERE path = ?1 AND place = ?2")?;
    for (at, (place, _)) in held.iter().enumerate() {
        if !kept.contains(&at) {
            delete.execute((path, place))?;
        }
    }
    let mut insert = tx.prepare("INSERT INTO projection_rows VALUES (?1, ?2, ?3, ?4)")?;
    let mut before = None;
    let mut run = Vec::new();
    for source in list.iter().map(Some).chain([None]) {
        if let Some(RowSource::Put(at)) = source {
            run.push(&edit.put[*at]);
            continue;
        }
        let after = match source {
            Some(RowSource::Held(at)) => Some(held[*at].0),
            _ => None,
        };
        // No room left between two rows: a full pull spaces them again.
        let places = places_between(before, after, run.len()).ok_or(ProjectionError::Rejected)?;
        for (place, (_, name, body)) in places.iter().zip(run.drain(..)) {
            insert.execute((path, place, name, body))?;
        }
        before = after;
    }
    tx.execute(
        "UPDATE projection_lists SET count = ?2, sum = ?3 WHERE path = ?1",
        (path, signed(edit.count as u64)?, &edit.sum),
    )?;
    Ok(kept.len() < held.len() || !edit.put.is_empty())
}

/// `count` ascending places after `before` and ahead of `after`.
fn places_between(before: Option<i64>, after: Option<i64>, count: usize) -> Option<Vec<i64>> {
    let count = i64::try_from(count).ok()?;
    let (first, step) = match (before, after) {
        (None, None) => (0, GAP),
        (Some(before), None) => (before.checked_add(GAP)?, GAP),
        (None, Some(after)) => (after.checked_sub(count.checked_mul(GAP)?)?, GAP),
        (Some(before), Some(after)) => {
            let step = after.checked_sub(before)? / (count + 1);
            (before + step, step)
        }
    };
    if count > 0 && step == 0 {
        return None;
    }
    (0..count)
        .map(|n| first.checked_add(step.checked_mul(n)?))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{GAP, places_between};

    #[test]
    fn new_rows_find_a_place_at_either_end_and_between_until_there_is_no_room() {
        assert_eq!(places_between(None, None, 2), Some(vec![0, GAP]));
        assert_eq!(
            places_between(Some(GAP), None, 2),
            Some(vec![2 * GAP, 3 * GAP])
        );
        assert_eq!(places_between(None, Some(0), 2), Some(vec![-2 * GAP, -GAP]));
        assert_eq!(places_between(Some(0), Some(8), 3), Some(vec![2, 4, 6]));
        assert_eq!(places_between(Some(4), Some(5), 0), Some(vec![]));
        assert_eq!(places_between(Some(4), Some(5), 1), None);
        assert_eq!(places_between(Some(i64::MAX - 1), None, 1), None);
        // A row written instead of another gets its place, so edits use up no room.
        assert_eq!(places_between(Some(0), Some(2 * GAP), 1), Some(vec![GAP]));
    }
}
