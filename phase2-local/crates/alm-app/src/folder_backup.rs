//! An automatic full backup in a folder of the computer (DEC-046; HTML L853-945, L9240-9300): the
//! Owner chooses the folder, and after changes have reached the device the app writes everything
//! it holds there again, and a dated copy each day. The folder lies outside the app, so its files
//! stay after a sign-out. A backup is made and written without holding up the app.
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use alm_core::BillDate;
use alm_core::permissions::Capability;
use alm_core::projection::{activity_time, local_date};
use tauri::{AppHandle, Manager as _};

use crate::backup::account_name;
use crate::backup::made::Source;
use crate::device::SyncStatus;
use crate::ipc::State;
use crate::views::FolderView;
use crate::{AppState, Trial, text};

pub(crate) mod commands;
mod disk;
mod record;
#[cfg(test)]
mod tests;

use disk::{Disk, Folder};
use record::{Good, Record, Trouble};

/// How often the app looks whether a backup is due, and the least time between two tries.
const LOOK: Duration = Duration::from_secs(20);
const BETWEEN_MS: u64 = 5 * 60 * 1000;
/// A backup older than this is told when the Owner opens the app.
const OLD_MS: u64 = 2 * 24 * 60 * 60 * 1000;

/// The signed-in account's backup folder.
#[derive(Default)]
pub(crate) struct FolderBackup {
    kept: Option<Kept>,
    /// Held while a backup is made and written, so two never write one file.
    writing: Arc<Mutex<()>>,
}

impl FolderBackup {
    /// Held while a backup is made and written: an update waits for it.
    pub(crate) fn writing(&self) -> Arc<Mutex<()>> {
        self.writing.clone()
    }
}

struct Kept {
    account: String,
    record: Record,
    /// The last automatic try since the app was opened.
    tried_ms: Option<u64>,
    /// The age of the last backup was looked at since the app was opened.
    age_told: bool,
}

struct Job {
    source: Source,
    folder: PathBuf,
    today: BillDate,
    device: String,
    /// The Owner asked for it with Save to Folder Now, so it may replace a newer one.
    asked: bool,
    writing: Arc<Mutex<()>>,
}

impl Job {
    /// Makes and writes the backup. `None` when `go_on` says that the session it is for ended,
    /// else the checkpoint it holds.
    fn run(&self, disk: &Disk<'_>, go_on: &dyn Fn() -> bool) -> Result<Option<u64>, Trouble> {
        let _one = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let made = self.source.make().map_err(|_| Trouble::NotMade)?;
        let folder = Folder {
            path: &self.folder,
            shop: &self.source.shop,
            device: &self.device,
            disk,
            over_newer: self.asked,
        };
        let saved = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            folder.save(&made, self.today, go_on)
        }))
        .unwrap_or(Err(Trouble::Other))?;
        Ok(saved.then_some(made.checkpoint))
    }

    /// As [`Self::run`] on the real disk, for as long as the session it was made for runs.
    fn run_for(&self, state: &State<'_, AppState>) -> Result<Option<u64>, Trouble> {
        self.run(&Disk::REAL, &|| {
            state
                .relock()
                .is_ok_and(|trial| trial.still_backs_up(&self.source))
        })
    }
}

impl Trial {
    /// On Windows and macOS the Owner has a backup folder. A tablet has no such folder, and the
    /// offline shop day leaves nothing outside its own.
    pub(crate) fn has_folder(&self) -> bool {
        cfg!(desktop) && self.rehearsal.is_none() && self.require(Capability::Backup).is_ok()
    }

    /// The newest full backup in the folder, if one of this app lies there.
    pub(crate) fn folder_backup(&mut self) -> Option<PathBuf> {
        disk::newest(self.folder_kept().record.folder.as_deref()?)
    }

    fn folder_file(&self, account: &str) -> PathBuf {
        let name = format!("{}.txt", account_name(account));
        self.device_root.join("backup-folder").join(name)
    }

    fn folder_kept(&mut self) -> &mut Kept {
        let (file, now) = (self.folder_file(&self.account), self.now_ms());
        let account = &self.account;
        self.folder.kept.take_if(|kept| kept.account != *account);
        self.folder.kept.get_or_insert_with(|| Kept {
            account: account.clone(),
            record: Record::read(&file, now),
            tried_ms: None,
            age_told: false,
        })
    }

    /// Changes what is remembered, on the device too, so it stays when the app closes.
    fn change_folder(&mut self, change: impl FnOnce(&mut Record)) -> Result<(), String> {
        let file = self.folder_file(&self.account);
        let record = &mut self.folder_kept().record;
        change(record);
        record.save(&file)
    }

    /// Whether `account` has backups outside the app, which stay when its own are removed.
    pub(crate) fn has_files_outside(&self, account: &str) -> bool {
        Record::read(&self.folder_file(account), self.now_ms()).leaves_files()
    }

    /// The next sign-in reads what is remembered again.
    pub(crate) fn forget_folder(&mut self) {
        self.folder.kept = None;
    }

    fn folder_job(&self, folder: PathBuf, asked: bool) -> Result<Job, String> {
        Ok(Job {
            source: self.backup_source()?,
            folder,
            today: self.today()?,
            device: self.device_id.clone(),
            asked,
            writing: self.folder.writing.clone(),
        })
    }

    /// The backup to make now, if any: this device is up to date, and it holds changes, or a new
    /// day, that the folder does not have yet.
    fn folder_due(&mut self) -> Option<Job> {
        if !self.has_folder() || !matches!(self.sync.status, SyncStatus::Synced { .. }) {
            return None;
        }
        let today = self.today().ok()?;
        let (now, offset) = (self.now_ms(), self.utc_offset_minutes);
        let (checkpoint, _) = self.projection.checkpoint().ok()??;
        let kept = self.folder_kept();
        let folder = kept.record.folder.clone()?;
        let has_it = kept.record.failed.is_none()
            && kept.record.good.is_some_and(|good| {
                good.checkpoint == checkpoint && local_date(good.at_ms, offset) == Some(today)
            });
        let just_tried = kept
            .tried_ms
            .is_some_and(|tried| now >= tried && now - tried < BETWEEN_MS);
        if has_it || just_tried {
            return None;
        }
        kept.tried_ms = Some(now);
        self.folder_job(folder, false).ok()
    }

    /// Notes how a backup went, unless its session or its folder is no longer the one here.
    fn folder_done(&mut self, job: &Job, done: Result<Option<u64>, Trouble>) -> Result<(), String> {
        if !self.still_backs_up(&job.source)
            || self.folder_kept().record.folder.as_ref() != Some(&job.folder)
        {
            return Ok(());
        }
        let now = self.now_ms();
        match done {
            Ok(None) => Ok(()),
            Ok(Some(checkpoint)) => self.change_folder(|record| {
                record.good = Some(Good {
                    at_ms: now,
                    checkpoint,
                });
                record.failed = None;
            }),
            Err(trouble) => self.change_folder(|record| record.fail(trouble, now)),
        }
    }

    /// What the page says once: a failure not told yet, or, once after the app was opened, that
    /// the last backup is old.
    pub(crate) fn folder_news(&mut self) -> Option<String> {
        if !self.has_folder() {
            return None;
        }
        let (now, offset) = (self.now_ms(), self.utc_offset_minutes);
        let kept = self.folder_kept();
        let opened = !std::mem::replace(&mut kept.age_told, true);
        let record = &kept.record;
        let failed = record.failed;
        let new = failed.is_some_and(|failed| !failed.told);
        let old = opened
            && record.folder.is_some()
            && record
                .good
                .is_none_or(|good| now.saturating_sub(good.at_ms) > OLD_MS);
        if !new && !old {
            return None;
        }
        let last = record.good.map_or_else(
            || "There is no backup in the backup folder yet.".to_owned(),
            |good| {
                let when = activity_time(good.at_ms, offset);
                format!("The last backup in the backup folder is more than two days old ({when}).")
            },
        );
        let why = match failed {
            Some(failed) => failed.trouble.words(),
            None => "A new one is made once this device is up to date.",
        };
        if new && let Err(error) = self.change_folder(Record::told) {
            // It is told again when the app is opened next, which is better than not at all.
            crate::device_log::record(&self.device_root, "backup", &error);
        }
        Some(if old {
            format!("{last} {why}")
        } else {
            format!("Folder backup failed. {why}")
        })
    }

    pub(crate) fn folder_view(&mut self) -> Option<FolderView> {
        if !self.has_folder() {
            return None;
        }
        let offset = self.utc_offset_minutes;
        let record = &self.folder_kept().record;
        Some(FolderView {
            folder: (record.folder.as_ref()).map(|folder| folder.display().to_string()),
            saved_at: record.good.map(|good| activity_time(good.at_ms, offset)),
            failed: (record.failed)
                .map(|failed| (activity_time(failed.at_ms, offset), failed.trouble.words())),
        })
    }

    /// The folder the Owner chose, when backups can go there: not inside the app's own folders,
    /// which a sign-out empties.
    fn checked_folder(&self, chosen: &std::path::Path) -> Result<(), String> {
        let real = chosen
            .canonicalize()
            .map_err(|_| Trouble::Gone.words().to_owned())?;
        if !chosen
            .to_str()
            .is_some_and(|path| !path.contains(char::is_control))
        {
            return Err("The folder's name cannot be kept. Choose another folder.".into());
        }
        let own = [&self.device_root, &self.outputs];
        if own
            .iter()
            .filter_map(|dir| dir.canonicalize().ok())
            .any(|dir| real.starts_with(dir))
        {
            return Err("Choose a folder outside this app's data folder.".into());
        }
        Ok(())
    }
}

/// Makes the backup that is due, if any. A failure is remembered, and told by the next check.
pub(crate) fn look(state: &State<'_, AppState>) -> Result<(), String> {
    let Some(job) = state.relock()?.folder_due() else {
        return Ok(());
    };
    let done = job.run_for(state);
    state.relock()?.folder_done(&job, done)
}

/// Looks for a due backup for as long as the app runs.
pub(crate) fn start(app: &AppHandle) -> Result<(), String> {
    if !cfg!(desktop) {
        return Ok(());
    }
    let app = app.clone();
    std::thread::Builder::new()
        .name("folder-backup".into())
        .spawn(move || {
            loop {
                std::thread::sleep(LOOK);
                let state = app.state::<AppState>();
                let state = State::for_backup(state.inner());
                let looked =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| look(&state)));
                if let Ok(Err(error)) = looked {
                    eprintln!("ALM folder backup: {error}");
                }
            }
        })
        .map(drop)
        .map_err(text)
}
