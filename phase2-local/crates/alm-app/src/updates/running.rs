//! Which version of the app works on this device's files. A newer one changes them, so it waits
//! until the older one has closed, and an older one does not open them afterwards.
use std::fs::{File, TryLockError};
use std::path::Path;
use std::time::{Duration, Instant};

use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt as _;

use super::release::Version;
use super::{FOLDER, record};
use crate::text;

const STILL_OPEN: &str =
    "An earlier version of the app is still open. Close it, then open the app again.";

/// Held for as long as the app runs.
pub(crate) struct Claim {
    /// An earlier version had the files before.
    pub(crate) updated: bool,
    _lock: Option<File>,
}

/// The version that opened the files last. A first start, or the version before this was
/// written down, has none.
fn last_opened(shelf: &Path) -> Option<Version> {
    Version::parse(
        std::fs::read_to_string(shelf.join("opened-by.txt"))
            .ok()?
            .trim(),
    )
}

/// Takes the files under `root` for version `mine`, waiting up to `wait` for an earlier version
/// to close; says why when they cannot be opened.
pub(crate) fn claim(root: &Path, mine: Version, wait: Duration) -> Result<Claim, String> {
    let shelf = root.join(FOLDER);
    std::fs::create_dir_all(&shelf).map_err(text)?;
    // Android runs one version at a time, and closes it before it installs another.
    let lock = if cfg!(desktop) {
        // Not emptied: Windows may refuse that while another copy of the app holds it.
        let mut open = File::options();
        let open = open.write(true).create(true).truncate(false);
        Some(open.open(shelf.join("running.lock")).map_err(text)?)
    } else {
        None
    };
    let until = Instant::now() + wait;
    loop {
        let shared = lock.as_ref().map_or(Ok(()), File::try_lock_shared);
        let last = last_opened(&shelf);
        if let Some(last) = last.filter(|last| *last > mine) {
            return Err(format!(
                "This device's data was last opened by version {last} of the app, and this is version {mine}. Install version {last} or a later one: an older one could damage the data."
            ));
        }
        if taken(shared) && last == Some(mine) {
            return Ok(Claim {
                updated: false,
                _lock: lock,
            });
        }
        if let Some(lock) = &lock {
            lock.unlock().map_err(text)?;
        }
        if last != Some(mine) && taken(lock.as_ref().map_or(Ok(()), File::try_lock)) {
            record::write(&shelf.join("opened-by.txt"), mine.to_string().as_bytes())?;
            if let Some(lock) = &lock {
                lock.unlock().map_err(text)?;
                lock.lock_shared().map_err(text)?;
            }
            return Ok(Claim {
                updated: last.is_some(),
                _lock: lock,
            });
        }
        if Instant::now() >= until {
            return Err(STILL_OPEN.into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A disk that knows no locks does not keep the app closed.
fn taken(lock: Result<(), TryLockError>) -> bool {
    !matches!(lock, Err(TryLockError::WouldBlock))
}

/// Says why the app does not open, and closes it.
pub(crate) fn refuse_to_open(app: &AppHandle, why: &str) {
    let closing = app.clone();
    app.dialog()
        .message(why)
        .title("ALM")
        .show(move |_| closing.exit(1));
}

#[cfg(test)]
mod tests {
    use super::{STILL_OPEN, Version, claim};
    use crate::screen_tests::Root;
    use std::time::Duration;

    const OLD: Version = Version::new(0, 1, 0);
    const NEW: Version = Version::new(0, 2, 0);
    const SOON: Duration = Duration::from_millis(150);

    #[test]
    fn a_newer_version_waits_until_the_older_one_has_closed() {
        let root = Root::new("claim-waits");
        let first = claim(&root.0, OLD, SOON).unwrap();
        assert!(!first.updated, "a first start is no update");
        let second = claim(&root.0, OLD, SOON).unwrap();
        assert!(!second.updated, "one version may run twice, as before");
        assert_eq!(claim(&root.0, NEW, SOON).err().unwrap(), STILL_OPEN);
        drop(first);
        assert_eq!(claim(&root.0, NEW, SOON).err().unwrap(), STILL_OPEN);
        let closing = std::thread::spawn(move || {
            std::thread::sleep(SOON);
            drop(second);
        });
        let new = claim(&root.0, NEW, Duration::from_secs(10)).unwrap();
        closing.join().unwrap();
        assert!(new.updated);
        assert!(!claim(&root.0, NEW, SOON).unwrap().updated, "told once");
    }

    #[test]
    fn an_older_version_does_not_open_what_a_newer_one_had() {
        let root = Root::new("claim-older");
        drop(claim(&root.0, NEW, SOON).unwrap());
        let why = claim(&root.0, OLD, SOON).err().unwrap();
        assert!(why.contains("version 0.2.0") && why.contains("this is version 0.1.0"));
        assert!(claim(&root.0, NEW, SOON).is_ok());
    }
}
