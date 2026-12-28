//! A pull's answer, both ways. Its rows are the core's ([`alm_core::projection::rows`]), which
//! the device's own store reads too.
use alm_core::Role;
use alm_core::projection::rows::decode_rows;
use alm_core::projection::stored::{LIST_EDITS, NAMED_LISTS};
use alm_core::projection::{ProjectionBatch, PulledRows};
use serde_json::Value;

use super::{number, role_claim};
use crate::AuthorityError;

mod encode;
pub use encode::encode_batch;

/// Reads a `pull_projection` result asked for as `requested`. The authority answers with the
/// role it grants now: an Owner asking may get a Manager batch (a downgrade), never the reverse.
///
/// # Errors
/// `Invalid` for a role above the one asked for, rows in a format this app does not know or
/// malformed rows.
pub fn decode_batch(value: &Value, requested: Role) -> Result<ProjectionBatch, AuthorityError> {
    let role = match value["role"].as_str() {
        Some(text) if text == role_claim(requested) => requested,
        Some(text) if text == role_claim(Role::Manager) => Role::Manager,
        _ => return Err(AuthorityError::Invalid),
    };
    // Changes since the device's checkpoint: it rebuilds the snapshot from what it holds.
    if value["delta"].is_object() {
        return Ok(ProjectionBatch {
            role,
            checkpoint: number(&value["checkpoint"]),
            as_of_ms: number(&value["as_of_ms"]),
            snapshot: None,
            rows: Some(PulledRows::Changes(value["delta"].clone())),
        });
    }
    let (snapshot, rows) = match &value["rows"] {
        Value::Null => (None, None),
        rows => {
            let format = match &value["format"] {
                Value::Null => NAMED_LISTS,
                format if format.as_u64() == Some(LIST_EDITS) => LIST_EDITS,
                _ => return Err(AuthorityError::Invalid),
            };
            (
                Some(decode_rows(rows, role).map_err(|_| AuthorityError::Invalid)?),
                Some(PulledRows::Full {
                    format,
                    rows: rows.clone(),
                    hashes: value["row_hashes"].clone(),
                }),
            )
        }
    };
    Ok(ProjectionBatch {
        role,
        checkpoint: number(&value["checkpoint"]),
        as_of_ms: number(&value["as_of_ms"]),
        snapshot,
        rows,
    })
}
