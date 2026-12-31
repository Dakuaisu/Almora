//! The shop as an Owner's device holds it, kept in a full backup beside the records.
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Error, ReadModel, owner};
use crate::Role;
use crate::confirmation::ConfirmationFixture;
use crate::projection::rows::decode_rows;

/// Every row as the authority sent it, so the IDs, numbers, dates, frozen costs and lot links the
/// records leave out are in the file too, also those a later authority adds.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HeldBook {
    /// Names the server the rows came from.
    pub shop: String,
    pub checkpoint: u64,
    pub as_of_ms: u64,
    pub rows: Value,
}

impl HeldBook {
    /// The shop and the checkpoint of a full backup from the first bytes of its file, so it is
    /// known without reading all of it; `None` for any other file.
    pub fn of_file_start(start: &[u8]) -> Option<(String, u64)> {
        let head = format!(r#"{{"version":{},"held":{{"shop":"#, super::WITH_HELD_BOOK);
        let rest = start.strip_prefix(head.as_bytes())?;
        let mut parts = serde_json::Deserializer::from_slice(rest).into_iter::<String>();
        let shop = parts.next()?.ok()?;
        let rest = rest[parts.byte_offset()..].strip_prefix(br#","checkpoint":"#)?;
        let digits = rest.split(|byte| *byte == b',').next()?;
        let checkpoint = std::str::from_utf8(digits).ok()?.parse().ok()?;
        // Digits that go on past what was read are not the whole number.
        (digits.len() < rest.len()).then_some((shop, checkpoint))
    }

    /// The rows make a whole shop, as they do on a device.
    pub(super) fn validate(&self) -> Result<(), Error> {
        let snapshot = decode_rows(&self.rows, Role::Owner).map_err(|_| Error::InvalidArchive)?;
        let book = snapshot.owner.ok_or(Error::InvalidArchive)?.book;
        ConfirmationFixture::from_owner_book(&book).map_err(|_| Error::InvalidArchive)?;
        Ok(())
    }
}

impl ReadModel {
    /// The shop as the device held it; `None` in files made before backups kept it.
    ///
    /// # Errors
    /// Denies Managers.
    pub fn held_book(&self, role: Role) -> Result<Option<&HeldBook>, Error> {
        owner(role)?;
        Ok(self.held.as_ref())
    }
}
