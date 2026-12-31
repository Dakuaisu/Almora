//! An authority without records takes the shop of a full backup, as the SQL
//! `alm_private.fill_from_backup_api`: checked against itself, then against what the authority
//! would send, and nothing of it is kept when either does not hold.
use alm_core::Role;
use alm_core::confirmation::filled::{
    FillError, FilledShop, HIGHEST_CHECKPOINT, REVISION_STEP, difference, records_in,
};
use alm_core::projection::rows::{decode_rows, encode_rows};
use serde_json::Value;

use super::{LocalAuthority, State, rejected};
use crate::{AuthorityError, ShopFill, gst_bill_key};

fn refused(error: &FillError) -> AuthorityError {
    AuthorityError::Rejected(format!("invalid_terms: {}", error.words()))
}

impl LocalAuthority {
    /// Fills this authority; the caller counts the revision up by one more, as for any command.
    /// The change history goes and the revision jumps past what any device can hold, also one
    /// that was ahead of the file, so every device takes a full copy.
    pub(super) fn fill(&mut self, fill: &ShopFill) -> Result<(), AuthorityError> {
        let own = self.state.owner_snapshot(&self.directory)?;
        let book = &own.owner.as_ref().ok_or(AuthorityError::Invalid)?.book;
        let numbered = (!self.state.gst.is_empty()).then_some("GST invoices");
        if let Some(what) = records_in(book).or(numbered) {
            return Err(refused(&FillError::Holds(what)));
        }
        let unreadable = || refused(&FillError::Unreadable);
        if fill.checkpoint > HIGHEST_CHECKPOINT {
            return Err(unreadable());
        }
        let mut rows: Value = serde_json::from_str(&fill.rows).map_err(|_| unreadable())?;
        // A file from before the shop's details were kept leaves the authority its own.
        if let Some(rows) = rows.as_object_mut()
            && rows.get("shop").is_none_or(Value::is_null)
        {
            rows.insert("shop".to_owned(), encode_rows(&own)["shop"].take());
        }
        let filled = FilledShop::from_rows(&rows).map_err(|error| refused(&error))?;
        let gst = filled
            .fixture
            .gst_bill_ledger(Role::Owner)
            .map_err(rejected)?
            .bills
            .iter()
            .map(|bill| (gst_bill_key(bill.id.0), bill.number.0))
            .collect();
        let next = State {
            fixture: filled.fixture,
            cashbook: filled.cashbook,
            gst,
            shop: filled.shop,
            activity: filled.activity,
            legacy: filled.legacy,
            // The file holds no source text: the same old file imported again brings its own.
            legacy_sources: std::collections::BTreeMap::new(),
        };
        // As this authority writes them: SQL leaves out what is empty where the core names it.
        let given = decode_rows(&rows, Role::Owner).map_err(|_| unreadable())?;
        let held = (next.owner_snapshot(&filled.directory)).map_err(|_| unreadable())?;
        if let Some(place) = difference(&encode_rows(&given), &encode_rows(&held)) {
            return Err(refused(&FillError::Differs(place)));
        }
        self.state = next;
        self.directory = filled.directory;
        self.checkpoint = self.checkpoint.max(fill.checkpoint) + REVISION_STEP - 1;
        self.changes
            .get_mut()
            .map_err(|_| AuthorityError::Unavailable)?
            .forget();
        self.filled = true;
        Ok(())
    }
}
