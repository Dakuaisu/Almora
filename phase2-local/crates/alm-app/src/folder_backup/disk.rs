//! Writes backups into the Owner's folder. Each file is written beside the old one, read back and
//! checked, and only then takes its place, so the folder holds whole files at every moment.
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read as _, Write as _};
use std::path::{Path, PathBuf};

use alm_core::synthetic_read_model::{HeldBook, ReadModel};
use alm_core::{BillDate, Role};

use super::record::Trouble;
use crate::backup::made::Made;

/// The HTML's names (`writeFileBackup`, L904-945).
const CURRENT: &str = "ALM_data.json";
const DATED: (&str, &str) = ("ALM_backup_", ".json");
/// How many dated files stay.
const KEPT: usize = 30;
/// More bytes than a backup needs to say whose it is.
const START: u64 = 512;

fn dated(date: BillDate) -> String {
    format!("{}{date}{}", DATED.0, DATED.1)
}

/// Whether `name` is one of this app's dated files, to the letter.
fn is_dated(name: &str) -> bool {
    name.strip_prefix(DATED.0)
        .and_then(|rest| rest.strip_suffix(DATED.1))
        .and_then(|date| date.parse().ok())
        .is_some_and(|date| dated(date) == name)
}

/// The current file of `folder`, when it is a full backup of this app, whichever shop's.
pub(super) fn newest(folder: &Path) -> Option<PathBuf> {
    let path = folder.join(CURRENT);
    let mut start = Vec::new();
    let mut file = File::open(&path).ok()?.take(START);
    file.read_to_end(&mut start).ok()?;
    HeldBook::of_file_start(&start).map(|_| path)
}

/// The steps that reach the disk, which a test makes fail.
pub(super) struct Disk<'a> {
    pub(super) write: &'a dyn Fn(&Path, &[u8]) -> io::Result<()>,
    pub(super) rename: &'a dyn Fn(&Path, &Path) -> io::Result<()>,
    /// Windows refuses to replace a file that another program has open.
    pub(super) windows: bool,
}

impl Disk<'_> {
    pub(super) const REAL: Disk<'static> = Disk {
        write: &write_new,
        rename: &|from, to| fs::rename(from, to),
        windows: cfg!(windows),
    };

    fn trouble(&self, error: &io::Error, replacing: bool) -> Trouble {
        // ERROR_SHARING_VIOLATION and ERROR_LOCK_VIOLATION, which have no kind of their own.
        let held_open = self.windows
            && (matches!(error.raw_os_error(), Some(32 | 33))
                || replacing && error.kind() == ErrorKind::PermissionDenied);
        match error.kind() {
            _ if held_open => Trouble::InUse,
            // The temporary file of a write that stopped is still held by something.
            ErrorKind::ResourceBusy | ErrorKind::AlreadyExists => Trouble::InUse,
            ErrorKind::NotFound | ErrorKind::NotADirectory => Trouble::Gone,
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Trouble::Full,
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => Trouble::Denied,
            _ => Trouble::Other,
        }
    }
}

fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes)?;
    match file.sync_all() {
        // Some network drives cannot confirm that the bytes are down; they are read back anyway.
        Err(error) if error.kind() == ErrorKind::Unsupported => Ok(()),
        synced => synced,
    }
}

/// A file already there. The old app gives its files the same names.
#[derive(Clone, Copy, Eq, PartialEq)]
enum There {
    /// No file, or an empty one.
    Nothing,
    /// This shop's backup from this app, with its checkpoint.
    Ours(u64),
    Foreign,
}

/// The folder, for the backups of one shop from one device.
pub(super) struct Folder<'a> {
    pub(super) path: &'a Path,
    pub(super) shop: &'a str,
    pub(super) device: &'a str,
    pub(super) disk: &'a Disk<'a>,
    /// The Owner asked for this backup, whatever the folder holds of this shop.
    pub(super) over_newer: bool,
}

impl Folder<'_> {
    /// Replaces the current file and leaves the day's dated one if there is none yet. `false`:
    /// `go_on` said no before a file took its place, and nothing more was written.
    pub(super) fn save(
        &self,
        made: &Made,
        today: BillDate,
        go_on: &dyn Fn() -> bool,
    ) -> Result<bool, Trouble> {
        if !fs::metadata(self.path)
            .map_err(|error| self.disk.trouble(&error, false))?
            .is_dir()
        {
            return Err(Trouble::Gone);
        }
        self.clear_leftovers()?;
        let day = dated(today);
        let (current, of_today) = (self.there(CURRENT)?, self.there(&day)?);
        match current {
            There::Foreign => return Err(Trouble::Foreign),
            // The file may be all that is left of a shop whose data was lost.
            There::Ours(_) if made.empty => return Err(Trouble::Empty),
            There::Ours(held) if held > made.checkpoint && !self.over_newer => {
                return Err(Trouble::Newer);
            }
            There::Ours(_) | There::Nothing if of_today == There::Foreign => {
                return Err(Trouble::Foreign);
            }
            There::Ours(_) | There::Nothing => {}
        }
        if !self.put(CURRENT, &made.bytes, go_on)? {
            return Ok(false);
        }
        if of_today == There::Nothing {
            if !self.put(&day, &made.bytes, go_on)? {
                return Ok(false);
            }
            self.keep_newest(&day);
        }
        Ok(true)
    }

    fn put(&self, name: &str, bytes: &[u8], go_on: &dyn Fn() -> bool) -> Result<bool, Trouble> {
        let temporary = self.temporary(name);
        let put = self.write_whole(&temporary, bytes).and_then(|()| {
            if !go_on() {
                return Ok(false);
            }
            (self.disk.rename)(&temporary, &self.path.join(name))
                .map(|()| true)
                .map_err(|error| self.disk.trouble(&error, true))
        });
        if put != Ok(true) {
            // One that cannot go now is cleared by the next write.
            let _ = fs::remove_file(&temporary);
        }
        put
    }

    fn write_whole(&self, path: &Path, bytes: &[u8]) -> Result<(), Trouble> {
        (self.disk.write)(path, bytes).map_err(|error| self.disk.trouble(&error, false))?;
        let read = fs::read(path).map_err(|error| self.disk.trouble(&error, false))?;
        if read != bytes || ReadModel::open(Role::Owner, || Ok(read)).is_err() {
            return Err(Trouble::NotWhole);
        }
        Ok(())
    }

    fn temporary(&self, name: &str) -> PathBuf {
        self.path.join(format!("{name}.{}.tmp", self.device))
    }

    fn there(&self, name: &str) -> Result<There, Trouble> {
        let trouble = |error: io::Error| self.disk.trouble(&error, false);
        let file = match File::open(self.path.join(name)) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(There::Nothing),
            file => file.map_err(trouble)?,
        };
        let mut start = Vec::new();
        file.take(START).read_to_end(&mut start).map_err(trouble)?;
        Ok(match HeldBook::of_file_start(&start) {
            _ if start.is_empty() => There::Nothing,
            Some((shop, checkpoint)) if shop == self.shop => There::Ours(checkpoint),
            _ => There::Foreign,
        })
    }

    /// The plain files of the folder that `wanted` names.
    fn files(&self, wanted: impl Fn(&str) -> bool) -> Result<Vec<String>, Trouble> {
        let trouble = |error: io::Error| self.disk.trouble(&error, false);
        let mut names = Vec::new();
        for entry in fs::read_dir(self.path).map_err(trouble)? {
            let entry = entry.map_err(trouble)?;
            if let Ok(name) = entry.file_name().into_string()
                && wanted(&name)
                && entry.file_type().map_err(trouble)?.is_file()
            {
                names.push(name);
            }
        }
        Ok(names)
    }

    /// Removes what a write that stopped left behind. Another device may be writing its own.
    fn clear_leftovers(&self) -> Result<(), Trouble> {
        let suffix = format!(".{}.tmp", self.device);
        for name in self.files(|name| {
            name.strip_suffix(&suffix)
                .is_some_and(|name| name == CURRENT || is_dated(name))
        })? {
            // One that cannot go is met again when its name is needed.
            let _ = fs::remove_file(self.path.join(name));
        }
        Ok(())
    }

    /// Keeps the newest dated files of this shop, `day` among them whatever the clock says. The
    /// backup itself is made: what cannot be read or removed now stays until the next day's file.
    fn keep_newest(&self, day: &str) {
        let mut older = self
            .files(|name| is_dated(name) && name != day)
            .unwrap_or_default();
        older.retain(|name| matches!(self.there(name), Ok(There::Ours(_))));
        older.sort_unstable_by(|a, b| b.cmp(a));
        for name in older.iter().skip(KEPT - 1) {
            let _ = fs::remove_file(self.path.join(name));
        }
    }
}
