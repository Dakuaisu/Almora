//! An answer in the wire format, as `pull_projection` and `pull_changes` send them.
use alm_core::projection::rows::{drop_computed, encode_rows};
use alm_core::projection::stored::LIST_EDITS;
use alm_core::projection::{ProjectionBatch, PulledRows};
use serde_json::{Value, json};

use super::super::role_claim;

/// A batch as `pull_projection` returns it (always a full replacement when rows changed).
pub fn encode_batch(batch: &ProjectionBatch) -> Value {
    let mut value = json!({
        "role": role_claim(batch.role),
        "checkpoint": batch.checkpoint,
        "as_of_ms": batch.as_of_ms,
        "full": batch.snapshot.is_some(),
        "rows": batch.snapshot.as_ref().map(encode_rows),
        "removed": [],
    });
    match &batch.rows {
        Some(PulledRows::Full { format, hashes, .. }) => {
            if *format == LIST_EDITS {
                drop_computed(&mut value["rows"]);
                value["format"] = json!(LIST_EDITS);
            }
            value["row_hashes"] = hashes.clone();
        }
        Some(PulledRows::Changes(delta)) => {
            value["full"] = false.into();
            value["delta"] = delta.clone();
        }
        None => {}
    }
    value
}
