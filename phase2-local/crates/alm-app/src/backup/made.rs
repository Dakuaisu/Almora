//! The bytes of a full backup. What only the app knows is taken from it in one moment; the shop is
//! read from the device's file, so making a backup keeps nobody waiting for the app.
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use alm_core::Role;
use alm_core::confirmation::ConfirmationFixture;
use alm_core::confirmation::filled::records_in;
use alm_core::confirmation::owner_billing::BillingDirectory;
use alm_core::permissions::Capability;
use alm_core::projection::rows::decode_rows;
use alm_core::synthetic_read_model::{HeldBook, ReadModel};
use alm_store::ProjectionStore;

use crate::{Trial, refusal, text};

pub(crate) const NOT_COMPLETE: &str = "This device's copy of the shop is not complete, so no backup was made. Try again once it is up to date.";

/// The shop as the offline simulation names itself in a backup.
const SIMULATION: &str = "simulation";

/// What a backup is made of, as it is when it is asked for.
pub(crate) struct Source {
    device_root: PathBuf,
    account: String,
    session_gen: u64,
    /// This device's settings file, with the shop's details typed here.
    settings: ReadModel,
    /// Names the server, so the backup of one shop is never taken for another's.
    pub(crate) shop: String,
    reading: Arc<Mutex<()>>,
}

pub(crate) struct Made {
    pub(crate) bytes: Vec<u8>,
    pub(crate) checkpoint: u64,
    /// The shop held no records.
    pub(crate) empty: bool,
}

impl Trial {
    pub(crate) fn backup_source(&self) -> Result<Source, String> {
        self.require(Capability::Backup)?;
        if self.posted.unproved() {
            return Err(NOT_COMPLETE.into());
        }
        Ok(Source {
            device_root: self.device_root.clone(),
            account: self.account.clone(),
            session_gen: self.sync.session_gen,
            settings: ReadModel::clone(&self.shop),
            shop: self.server_name(),
            reading: self.device_file_reading.clone(),
        })
    }

    /// The server as a backup names it.
    pub(crate) fn server_name(&self) -> String {
        let Some(config) = &self.rest_config else {
            return SIMULATION.to_owned();
        };
        let url = config.url.trim_end_matches('/');
        let mut name = alm_core::legacy::sha256_hex(url.as_bytes());
        name.truncate(16);
        name
    }

    /// Whether the session a backup was asked for in still runs.
    pub(crate) fn still_backs_up(&self, source: &Source) -> bool {
        self.require(Capability::Backup).is_ok()
            && self.account == source.account
            && self.sync.session_gen == source.session_gen
    }
}

impl Source {
    /// The backup's bytes, checked as a restore checks them.
    pub(crate) fn make(&self) -> Result<Made, String> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.pack()))
            .unwrap_or_else(|_| Err("Making the backup stopped unexpectedly.".into()))
    }

    fn pack(&self) -> Result<Made, String> {
        let role = Role::Owner;
        let held = {
            let _reading = self.reading.lock().unwrap_or_else(PoisonError::into_inner);
            ProjectionStore::read_apart(&self.device_root, &self.account, role).map_err(text)?
        };
        let (checkpoint, as_of_ms, rows) = held.ok_or(NOT_COMPLETE)?;
        let rows = rows.rows().map_err(refusal)?;
        let snapshot = decode_rows(&rows, role).map_err(refusal)?;
        let book = &snapshot.owner.as_ref().ok_or(NOT_COMPLETE)?.book;
        let (posted, _) = ConfirmationFixture::from_owner_book(book).map_err(refusal)?;
        let directory = BillingDirectory {
            customers: crate::device::directory_customers(&snapshot),
            products: Vec::new(),
        };
        let typed = self.settings.business_profile(role).map_err(refusal)?;
        let profile = crate::settings::shop_details(snapshot.shop.as_ref(), typed);
        let orders =
            crate::outputs::purchase::archived_orders(role, &posted, &directory, &profile)?;
        let records = posted.archive_records(role, &directory).map_err(refusal)?;
        let ledger = posted.gst_bill_ledger(role).map_err(refusal)?;
        let held = HeldBook {
            shop: self.shop.clone(),
            checkpoint,
            as_of_ms,
            rows,
        };
        let bytes = self
            .settings
            .backup_with(
                role,
                profile,
                records,
                Some(ledger),
                Some(orders),
                Some(held),
            )
            .map_err(refusal)?;
        Ok(Made {
            bytes,
            checkpoint,
            empty: records_in(book).is_none(),
        })
    }
}
