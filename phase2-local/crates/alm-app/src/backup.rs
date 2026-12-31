//! Backup & Restore (HTML L9273–9330 "💾 Backup & Restore"): backups are archive files in the
//! app-data `backups` folder. A restore validates the archive at a fresh path in `restored`
//! first; only a valid archive then replaces the live shop settings (staged and renamed into
//! place) and the account's projection is rebuilt from the authority. Posted sales stay the
//! authority's: a device backup never overwrites them. A rejected file changes nothing.
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::ipc::State;
use alm_core::Role;
use alm_store::synthetic_read_model::Store;

use crate::{AppState, Trial, refusal, with};

pub(crate) mod fill;
pub(crate) mod made;
mod share;
#[cfg(test)]
mod tests;

fn valid_name(name: &str) -> bool {
    name.ends_with(".json")
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

fn create_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// The first unused `<stem>-<n>.json` in `dir`.
fn fresh(dir: &Path, stem: &str) -> PathBuf {
    (1..)
        .map(|n| dir.join(format!("{stem}-{n}.json")))
        .find(|path| !path.exists())
        .unwrap_or_else(|| dir.join(format!("{stem}.json")))
}

/// `account-<hex>`: an account in the names of the app's own files.
pub(crate) fn account_name(account: &str) -> String {
    use std::fmt::Write as _;
    let mut name = String::from("account-");
    for byte in account.bytes() {
        let _ = write!(name, "{byte:02x}");
    }
    name
}

impl Trial {
    pub(crate) fn backup_dir(&self) -> PathBuf {
        self.device_root
            .join("backups")
            .join(account_name(&self.account))
    }

    /// Backup files, newest name first, with their sizes in bytes.
    pub(crate) fn backups(&self) -> Vec<(String, u64)> {
        if self
            .require(alm_core::permissions::Capability::Backup)
            .is_err()
        {
            return Vec::new();
        }
        let mut list: Vec<_> = fs::read_dir(self.backup_dir())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                if !entry.file_type().ok()?.is_file() {
                    return None;
                }
                let size = entry.metadata().ok()?.len();
                valid_name(&name).then_some((name, size))
            })
            .collect();
        list.sort_by(|a, b| b.0.cmp(&a.0));
        list
    }

    fn listed_backup(&self, name: &str) -> Result<PathBuf, String> {
        self.require(alm_core::permissions::Capability::Backup)?;
        if !valid_name(name) || !self.backups().iter().any(|(listed, _)| listed == name) {
            return Err("Unknown backup.".into());
        }
        Ok(self.backup_dir().join(name))
    }

    /// Writes a full backup of everything this device holds.
    #[cfg(test)]
    pub(crate) fn backup_create(&mut self) -> Result<String, String> {
        let made = self.backup_source()?.make()?;
        self.keep_backup(&made)
    }

    fn keep_backup(&mut self, made: &made::Made) -> Result<String, String> {
        let dir = self.backup_dir();
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = fresh(&dir, &format!("ALM-backup-{}", self.today()?));
        create_new(&path, &made.bytes).map_err(|e| e.to_string())?;
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_owned();
        self.message = format!("Backup saved ✓ {name}");
        Ok(name)
    }

    /// Validates a backup, pulls a fresh full copy before touching anything on disk, then opens
    /// the backup and replaces shared settings. Without a connection nothing changes.
    pub(crate) fn backup_restore(&mut self, name: &str) -> Result<(), String> {
        let role = self.require(alm_core::permissions::Capability::Backup)?;
        let bytes = fs::read(self.listed_backup(name)?).map_err(|e| e.to_string())?;
        if self.rest.is_some() {
            self.session_token()?;
        }
        let pulled = self.pull_full_for_restore(role)?;
        let dir = self.device_root.join("restored");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let stem = name.trim_end_matches(".json");
        let path = fresh(&dir, &format!("{stem}-restored"));
        let store = match Store::restore(&path, role, &bytes) {
            Ok(store) => store,
            Err(_) => {
                let _ = fs::remove_file(&path);
                return Err("Not a valid ALM backup — nothing was changed.".to_owned());
            }
        };
        self.replace_with_pulled_snapshot(&pulled)?;
        self.shop
            .apply_restored_settings(role, &store)
            .map_err(refusal)?;
        let level = self.shop.records(role).map_err(refusal)?.reorder_default;
        let profile = (self.shop.business_profile(role)).map_err(refusal)?.clone();
        let partial = "The backup was restored on this device, but there was no connection to finish updating the server. Press again when it is back.";
        if let Err(error) = self.restore_shop_details(&profile, level) {
            if error == crate::device::NOT_SENT_MSG {
                return Err(partial.into());
            }
            return Err(error);
        }
        // `logAct("restore", "Backup file restored")`, recorded by the authority.
        if let Err(error) = self.send(&alm_sync::Intent::RecordRestore) {
            if error == crate::device::NOT_SENT_MSG {
                return Err(partial.into());
            }
            return Err(error);
        }
        self.restored = Some((name.to_owned(), store));
        self.message =
            format!("Restored {name}: settings replaced, shop data loaded from the server ✓");
        Ok(())
    }
}

#[tauri::command(async)]
pub fn backup_create(state: State<'_, AppState>) -> Result<String, String> {
    let source = state.lock()?.backup_source()?;
    let made = source.make()?;
    with(&state, "settings", |trial| {
        if !trial.still_backs_up(&source) {
            return Err("The session changed while the backup was made: make it again.".into());
        }
        trial.keep_backup(&made).map(drop)
    })
}

#[tauri::command(async)]
pub fn backup_restore(state: State<'_, AppState>, q: String) -> Result<String, String> {
    with(&state, "settings", |trial| trial.backup_restore(&q))
}

/// Shares a listed backup as JSON, or asks where to save it on desktop.
#[tauri::command(async)]
pub fn backup_share(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    q: String,
    web_share: Option<bool>,
) -> Result<Option<crate::outputs::platform::ShareOutput>, String> {
    if web_share.unwrap_or(false) {
        let trial = state.lock()?;
        return Ok(Some(crate::outputs::platform::ShareOutput::File(
            share::file(&trial, &q)?,
        )));
    }
    #[cfg(desktop)]
    {
        use tauri_plugin_dialog::DialogExt as _;
        share::save_with(&state, &q, |name| {
            app.dialog()
                .file()
                .add_filter("ALM backup (.json)", &["json"])
                .set_file_name(name)
                .blocking_save_file()
        })
    }
    #[cfg(not(desktop))]
    {
        let _ = app;
        let trial = state.lock()?;
        trial.require_owner()?;
        trial.listed_backup(&q)?;
        Err("Saving a backup is unavailable on this device; use Share.".into())
    }
}

pub(crate) fn summary(store: &Store) -> Result<crate::views::RestoredSummary, String> {
    let role = Role::Owner;
    let records = store.records(role).map_err(refusal)?;
    let profile = store.business_profile(role).map_err(refusal)?;
    let gst = store.standalone_gst_ledger(role).map_err(refusal)?;
    Ok(crate::views::RestoredSummary {
        products: records.products.len(),
        customers: records.customers.len(),
        sales: records.sales.len(),
        receipts: records.receipts.len(),
        gst_bills: gst.bills.len(),
        reorder_default: records.reorder_default,
        profile_version: profile.version,
        gstin: profile.gstin.clone(),
    })
}
