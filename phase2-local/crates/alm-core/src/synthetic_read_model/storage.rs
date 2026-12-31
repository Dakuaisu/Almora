use std::io;

use serde::{Deserialize, Serialize};

mod standalone_gst;

use super::{AccountScope, BusinessProfile, HistoricalGst, Records};
use super::{ArchivedPurchaseOrder, ScopedArchiveInput};
use crate::Role;
use crate::confirmation::{ConfirmationFixture, GstBill, GstBillId, ProductEntryError};

#[derive(Debug)]
pub enum Error {
    AccessDenied,
    InvalidArchive,
    VersionOverflow,
    ProductEntry(ProductEntryError),
    Io(std::io::Error),
    Json(serde_json::Error),
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}
impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    version: u32,
    records: Records,
    #[serde(default)]
    profile: BusinessProfile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scope: Option<AccountScope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gst: Option<Vec<HistoricalGst>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    purchase_orders: Option<Vec<ArchivedPurchaseOrder>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    standalone_gst: Option<Vec<GstBill>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    standalone_gst_deleted: Option<Vec<GstBillId>>,
}

impl Archive {
    fn new(records: Records) -> Self {
        Self {
            version: 1,
            records,
            profile: BusinessProfile::default(),
            scope: None,
            gst: None,
            purchase_orders: None,
            standalone_gst: None,
            standalone_gst_deleted: None,
        }
    }

    fn validate(&self) -> Result<(), Error> {
        if self.version != 1 {
            return Err(Error::InvalidArchive);
        }
        let mut sale_ids = std::collections::BTreeSet::new();
        if self
            .records
            .sales
            .iter()
            .any(|sale| sale.id.is_empty() || !sale_ids.insert(&sale.id))
        {
            return Err(Error::InvalidArchive);
        }
        if let Some(scope) = &self.scope {
            scope.validate(&self.records)?;
        }
        super::purchase_order::validate_orders(self.purchase_orders.as_deref())?;
        let mut ids = std::collections::BTreeSet::new();
        for bill in self.standalone_gst.iter().flatten() {
            if !ids.insert(bill.id) || bill.validate_saved().is_err() {
                return Err(Error::InvalidArchive);
            }
        }
        let mut deleted = std::collections::BTreeSet::new();
        for id in self.standalone_gst_deleted.iter().flatten() {
            if ids.contains(id) || !deleted.insert(*id) {
                return Err(Error::InvalidArchive);
            }
        }
        Ok(())
    }
}

pub(super) fn owner(role: Role) -> Result<(), Error> {
    match role {
        Role::Owner => Ok(()),
        Role::Manager => Err(Error::AccessDenied),
    }
}

/// The Owner-scoped archive state; the caller supplies the archive's durable bytes.
pub struct ReadModel {
    records: Records,
    profile: BusinessProfile,
    pub(super) scope: Option<AccountScope>,
    pub(super) gst: Option<Vec<HistoricalGst>>,
    pub(super) purchase_orders: Option<Vec<ArchivedPurchaseOrder>>,
    standalone_gst: Option<Vec<GstBill>>,
    standalone_gst_deleted: Option<Vec<GstBillId>>,
}

impl ReadModel {
    /// Creates an archive; `create_new` must fail if the archive already exists.
    pub fn create(
        role: Role,
        records: Records,
        create_new: impl FnOnce(&[u8]) -> io::Result<()>,
    ) -> Result<Self, Error> {
        owner(role)?;
        Self::create_archive(Archive::new(records), create_new)
    }

    pub fn create_scoped(
        role: Role,
        records: Records,
        scope: AccountScope,
        create_new: impl FnOnce(&[u8]) -> io::Result<()>,
    ) -> Result<Self, Error> {
        owner(role)?;
        Self::create_archive(
            Archive {
                scope: Some(scope),
                ..Archive::new(records)
            },
            create_new,
        )
    }

    pub fn create_scoped_with_gst(
        role: Role,
        records: Records,
        scope: AccountScope,
        gst: Vec<HistoricalGst>,
        create_new: impl FnOnce(&[u8]) -> io::Result<()>,
    ) -> Result<Self, Error> {
        owner(role)?;
        Self::create_archive(
            Archive {
                scope: Some(scope),
                gst: Some(gst),
                ..Archive::new(records)
            },
            create_new,
        )
    }

    pub fn create_scoped_with_gst_and_purchase_orders(
        role: Role,
        input: ScopedArchiveInput,
        create_new: impl FnOnce(&[u8]) -> io::Result<()>,
    ) -> Result<Self, Error> {
        owner(role)?;
        Self::create_archive(
            Archive {
                scope: Some(input.scope),
                gst: Some(input.gst),
                purchase_orders: Some(input.purchase_orders),
                ..Archive::new(input.records)
            },
            create_new,
        )
    }

    fn create_archive(
        archive: Archive,
        create_new: impl FnOnce(&[u8]) -> io::Result<()>,
    ) -> Result<Self, Error> {
        archive.validate()?;
        let data = serde_json::to_vec(&archive)?;
        create_new(&data)?;
        Ok(Self::from_archive(archive))
    }

    fn from_archive(archive: Archive) -> Self {
        Self {
            records: archive.records,
            profile: archive.profile,
            scope: archive.scope,
            gst: archive.gst,
            purchase_orders: archive.purchase_orders,
            standalone_gst: archive.standalone_gst,
            standalone_gst_deleted: archive.standalone_gst_deleted,
        }
    }

    /// Opens an archive; `read` runs only after the Owner check.
    pub fn open(role: Role, read: impl FnOnce() -> io::Result<Vec<u8>>) -> Result<Self, Error> {
        owner(role)?;
        let archive: Archive = serde_json::from_slice(&read()?)?;
        archive.validate()?;
        Ok(Self::from_archive(archive))
    }

    pub fn restore(
        role: Role,
        bytes: &[u8],
        create_new: impl FnOnce(&[u8]) -> io::Result<()>,
    ) -> Result<Self, Error> {
        owner(role)?;
        Self::create_archive(serde_json::from_slice(bytes)?, create_new)
    }

    pub fn records(&self, role: Role) -> Result<&Records, Error> {
        owner(role)?;
        Ok(&self.records)
    }

    pub fn backup(&self, role: Role) -> Result<Vec<u8>, Error> {
        owner(role)?;
        self.archive_bytes(&self.records, &self.profile)
    }

    /// The settings restored to the live device are not a second copy of the archive book.
    pub fn settings_archive(&self, role: Role) -> Result<Vec<u8>, Error> {
        owner(role)?;
        Ok(serde_json::to_vec(&Archive {
            version: 1,
            records: Records {
                reorder_default: self.records.reorder_default,
                products: Vec::new(),
                customers: Vec::new(),
                sales: Vec::new(),
                receipts: Vec::new(),
            },
            profile: self.profile.clone(),
            scope: None,
            gst: None,
            purchase_orders: None,
            standalone_gst: None,
            standalone_gst_deleted: None,
        })?)
    }

    pub fn apply_product_settings(
        &self,
        role: Role,
        fixture: &mut ConfirmationFixture,
    ) -> Result<(), Error> {
        let default = self.records(role)?.reorder_default;
        fixture
            .save_product_reorder_default(role, default)
            .map_err(Error::ProductEntry)
    }

    /// Changes the default only after `replace` durably stores the new archive.
    pub fn set_reorder_default(
        &mut self,
        role: Role,
        value: u32,
        replace: impl FnOnce(&[u8]) -> io::Result<()>,
    ) -> Result<(), Error> {
        owner(role)?;
        let mut records = self.records.clone();
        records.reorder_default = value;
        self.save_archive(records, self.profile.clone(), replace)
    }

    /// The shop's header, printed on bills and estimates (DEC-034: a Manager prints them too).
    pub fn business_profile(&self, role: Role) -> Result<&BusinessProfile, Error> {
        crate::permissions::require(role, crate::permissions::Capability::PrintBill)
            .map_err(|_| Error::AccessDenied)?;
        Ok(&self.profile)
    }

    /// Changes the profile only after `replace` durably stores the new archive.
    pub fn save_business_profile(
        &mut self,
        role: Role,
        profile: &BusinessProfile,
        modified_at: u64,
        device: &str,
        replace: impl FnOnce(&[u8]) -> io::Result<()>,
    ) -> Result<(), Error> {
        owner(role)?;
        let mut profile = profile.clone();
        profile.version = self
            .profile
            .version
            .checked_add(1)
            .ok_or(Error::VersionOverflow)?;
        profile.modified_at = modified_at;
        profile.device = device.to_owned();
        self.save_archive(self.records.clone(), profile, replace)
    }

    fn archive_bytes(
        &self,
        records: &Records,
        profile: &BusinessProfile,
    ) -> Result<Vec<u8>, Error> {
        Ok(serde_json::to_vec(&Archive {
            version: 1,
            records: records.clone(),
            profile: profile.clone(),
            scope: self.scope.clone(),
            gst: self.gst.clone(),
            purchase_orders: self.purchase_orders.clone(),
            standalone_gst: self.standalone_gst.clone(),
            standalone_gst_deleted: self.standalone_gst_deleted.clone(),
        })?)
    }

    /// Backup bytes of this archive with the shop's details, the live records and standalone GST
    /// ledger swapped in. Scope, GST history and purchase orders are kept; the result is
    /// validated as a restore would validate it.
    ///
    /// # Errors
    /// Denies Managers and rejects records the archive would not reopen.
    pub fn backup_with(
        &self,
        role: Role,
        profile: BusinessProfile,
        records: Records,
        ledger: Option<crate::confirmation::GstBillLedger>,
        orders: Option<Vec<ArchivedPurchaseOrder>>,
    ) -> Result<Vec<u8>, Error> {
        owner(role)?;
        let (standalone_gst, standalone_gst_deleted) = match ledger {
            Some(ledger) => (Some(ledger.bills), Some(ledger.deleted)),
            None => (
                self.standalone_gst.clone(),
                self.standalone_gst_deleted.clone(),
            ),
        };
        let archive = Archive {
            version: 1,
            records,
            profile,
            scope: self.scope.clone(),
            gst: self.gst.clone(),
            purchase_orders: orders.or_else(|| self.purchase_orders.clone()),
            standalone_gst,
            standalone_gst_deleted,
        };
        archive.validate()?;
        Ok(serde_json::to_vec(&archive)?)
    }

    fn save_archive(
        &mut self,
        records: Records,
        profile: BusinessProfile,
        replace: impl FnOnce(&[u8]) -> io::Result<()>,
    ) -> Result<(), Error> {
        let data = self.archive_bytes(&records, &profile)?;
        replace(&data)?;
        self.records = records;
        self.profile = profile;
        Ok(())
    }
}

#[cfg(test)]
mod backup_with_tests {
    use super::{Error, ReadModel};
    use crate::Role;
    use crate::confirmation::demo_fixture::{directory, fixture};
    use crate::confirmation::{GstBillId, GstBillLedger};
    use crate::synthetic_read_model::BusinessProfile;

    #[test]
    fn backup_with_swaps_live_records_and_the_shops_details_and_validates() {
        let f = fixture().unwrap();
        let mut model = ReadModel::create(
            Role::Owner,
            f.archive_records(Role::Owner, &directory()).unwrap(),
            |_| Ok(()),
        )
        .unwrap();
        let profile = BusinessProfile {
            gstin: "09ABCDE1234F1Z5".into(),
            ..BusinessProfile::default()
        };
        model
            .save_business_profile(Role::Owner, &profile, 5, "device-a", |_| Ok(()))
            .unwrap();
        let live = BusinessProfile {
            gstin: "27AAAPL1234C1ZV".into(),
            version: 4,
            ..BusinessProfile::default()
        };
        let mut records = f.archive_records(Role::Owner, &directory()).unwrap();
        records.reorder_default = 11;
        let bytes = model
            .backup_with(Role::Owner, live.clone(), records.clone(), None, None)
            .unwrap();
        let restored = ReadModel::restore(Role::Owner, &bytes, |_| Ok(())).unwrap();
        assert_eq!(restored.records(Role::Owner).unwrap(), &records);
        assert_eq!(restored.business_profile(Role::Owner).unwrap(), &live);
        let clash = GstBillLedger {
            bills: vec![],
            deleted: vec![GstBillId(1), GstBillId(1)],
        };
        assert!(matches!(
            model.backup_with(
                Role::Owner,
                live.clone(),
                records.clone(),
                Some(clash),
                None
            ),
            Err(Error::InvalidArchive)
        ));
        assert!(matches!(
            model.backup_with(Role::Manager, live, records, None, None),
            Err(Error::AccessDenied)
        ));
    }
}
