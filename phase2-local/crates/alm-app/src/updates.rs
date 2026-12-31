//! The app updates itself from its GitHub releases (DEC-045): it asks for the newest one when it
//! opens and once a day, downloads it in the background, and installs it when it is next opened
//! or on "Update now". Only a higher version whose whole file carries the shop's signature is
//! ever kept, and nothing is installed over unfinished work.
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tauri::{AppHandle, Manager as _};

use crate::ipc::State;
use crate::{AppState, text};

pub(crate) mod commands;
mod install;
mod record;
mod release;
mod running;
#[cfg(test)]
mod tests;
mod waits;

use record::{Record, Trouble};
pub(crate) use release::Version;
use release::{Offer, Source};
pub(crate) use running::{claim, refuse_to_open};

/// The device's folder for updates: what is remembered, and the version that waits.
const FOLDER: &str = "updates";
/// How often the app looks whether it is time to ask.
const LOOK: Duration = Duration::from_secs(5);
/// How long after an answer, and after a failure, the app asks again.
const DAILY_MS: u64 = 24 * 60 * 60 * 1000;
const AGAIN_MS: u64 = 60 * 60 * 1000;

/// Who began an install, which says where the page goes when it does not happen.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Begun {
    Opening,
    Asked,
}

#[derive(Default)]
pub(crate) struct Updates {
    mine: Version,
    /// Missing in a build without a key, which does not update itself.
    source: Option<Source>,
    record: Record,
    /// The newest version above this one, and whether its file waits on this device.
    offer: Option<Offer>,
    ready: bool,
    /// A release whose file was thrown away: the same one is not downloaded again.
    refused: Option<(Offer, Trouble)>,
    /// When to ask next.
    next_ms: u64,
    /// The install the page shows instead of a screen, and whether it is running.
    installing: Option<(Begun, bool)>,
    /// Whether to install was decided when the app was opened.
    opened: bool,
    /// What the next page says once, and whether it is a warning.
    news: Option<(String, bool)>,
    /// A page drawn before does not show that a version is ready, or is no longer.
    changed: bool,
    /// When a file was last given to the printer or another app.
    handed_ms: AtomicU64,
}

impl Updates {
    /// The updates of the app that opened `root`, with the updater's settings in
    /// `tauri.conf.json`. `updated`: an earlier version had the device's files before.
    pub(crate) fn open(
        root: &Path,
        settings: Option<&serde_json::Value>,
        mine: Version,
        updated: bool,
        now_ms: u64,
    ) -> Self {
        let shelf = root.join(FOLDER);
        let mut updates = Self {
            mine,
            source: settings.and_then(|settings| Source::configured(settings, mine, shelf.clone())),
            record: Record::read(&shelf),
            offer: record::kept(&shelf).filter(|offer| offer.version > mine),
            ..Self::default()
        };
        updates.ready = updates.offer.is_some();
        if updated {
            updates.record.failed = None;
            updates.record.tried = None;
            updates.news = Some((format!("Updated to version {mine} ✓"), false));
        }
        // The app closed for an install, and is still the version it was.
        if updates.ready && updates.was_tried() && updates.record.failed.is_none() {
            updates.record.failed = Some((Trouble::NotInstalled, now_ms));
            updates.news = Some((Trouble::NotInstalled.words().to_owned(), true));
        }
        let cleared = if updates.ready {
            Ok(())
        } else {
            record::clear(&shelf)
        };
        if let Err(error) = cleared.and_then(|()| updates.record.save(&shelf)) {
            crate::device_log::record(root, "update", &error);
        }
        updates
    }

    /// The updates of an app whose updater could not be started.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub(crate) fn off(mine: Version) -> Self {
        Self {
            mine,
            ..Self::default()
        }
    }

    /// Whether this build updates itself.
    pub(crate) const fn on(&self) -> bool {
        self.source.is_some()
    }

    /// Notes that another program is given a file to print or share.
    pub(crate) fn handed_out(&self, now_ms: u64) {
        self.handed_ms.store(now_ms, Ordering::Relaxed);
    }

    /// Whether the page must be drawn again to show what became ready, once.
    pub(crate) fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// What the next page says once about an update.
    pub(crate) fn take_news(&mut self) -> Option<(String, bool)> {
        self.news.take()
    }

    /// The version that waits to be installed.
    pub(crate) fn ready(&self) -> Option<Version> {
        (self.offer.as_ref())
            .filter(|_| self.ready)
            .map(|offer| offer.version)
    }

    fn was_tried(&self) -> bool {
        self.record.tried.is_some() && self.record.tried == self.ready()
    }

    fn save(&self) -> Result<(), String> {
        (self.source.as_ref()).map_or(Ok(()), |source| self.record.save(&source.shelf))
    }

    /// Forgets the version that waits, and its file.
    fn drop_ready(&mut self) -> Result<(), String> {
        self.changed |= std::mem::take(&mut self.ready);
        self.offer = None;
        (self.source.as_ref()).map_or(Ok(()), |source| record::clear(&source.shelf))
    }

    /// Where to ask, when it is time to. A clock set back does not put it off.
    fn due(&self, now_ms: u64) -> Option<Source> {
        let waits = now_ms < self.next_ms && self.next_ms - now_ms <= DAILY_MS;
        (self.source.as_ref())
            .filter(|_| !waits && self.installing.is_none())
            .cloned()
    }

    /// Notes what the newest release is; returns the one to download.
    fn found(
        &mut self,
        found: Result<Option<Offer>, Trouble>,
        now_ms: u64,
    ) -> Result<Option<Offer>, String> {
        let offer = match found {
            Ok(offer) => offer,
            Err(trouble) => {
                self.next_ms = now_ms + AGAIN_MS;
                self.record.failed = Some((trouble, now_ms));
                self.save()?;
                return Ok(None);
            }
        };
        self.next_ms = now_ms + DAILY_MS;
        self.record.checked_ms = Some(now_ms);
        // An install that failed is still told while the same version waits.
        if !self.was_tried() || offer != self.offer {
            self.record.failed = None;
        }
        if self.ready && offer == self.offer {
            self.save()?;
            return Ok(None);
        }
        self.drop_ready()?;
        self.offer = offer;
        if let Some((_, trouble)) =
            (self.refused.as_ref()).filter(|(refused, _)| Some(refused) == self.offer.as_ref())
        {
            // The release may be put right at any time.
            self.next_ms = now_ms + AGAIN_MS;
            self.record.failed = Some((*trouble, now_ms));
            self.save()?;
            return Ok(None);
        }
        self.save()?;
        Ok(self.offer.clone())
    }

    /// Notes how the download of `offer` went, unless another release took its place meanwhile.
    fn downloaded(
        &mut self,
        offer: &Offer,
        kept: Result<(), Trouble>,
        now_ms: u64,
    ) -> Result<(), String> {
        if self.offer.as_ref() != Some(offer) {
            let next = self.offer.take();
            self.drop_ready()?;
            self.offer = next;
            return Ok(());
        }
        match kept {
            Ok(()) => {
                self.ready = true;
                self.changed = true;
                self.record.failed = None;
            }
            Err(trouble) => {
                self.next_ms = now_ms + AGAIN_MS;
                self.record.failed = Some((trouble, now_ms));
                if matches!(trouble, Trouble::Forged | Trouble::TooLarge) {
                    self.refused = Some((offer.clone(), trouble));
                }
                if let Some(source) = &self.source {
                    record::clear(&source.shelf)?;
                }
            }
        }
        self.save()
    }
}

/// Asks for the newest release when it is time to, and downloads it. A failure is remembered,
/// and shown in Settings.
pub(crate) fn look(state: &State<'_, AppState>) -> Result<(), String> {
    let source = {
        let trial = state.relock()?;
        trial.updates.due(trial.now_ms())
    };
    let Some(source) = source else {
        return Ok(());
    };
    let found = source.newest();
    let offer = {
        let mut trial = state.relock()?;
        let now = trial.now_ms();
        trial.updates.found(found, now)?
    };
    let Some(offer) = offer else {
        return Ok(());
    };
    let kept = source.download(&offer).and_then(|file| {
        record::keep(&source.shelf, &offer, &file).map_err(|error| {
            eprintln!("ALM update: {error}");
            Trouble::NotKept
        })
    });
    let mut trial = state.relock()?;
    let now = trial.now_ms();
    trial.updates.downloaded(&offer, kept, now)
}

/// Looks for new versions for as long as the app runs.
pub(crate) fn start(app: &AppHandle) -> Result<(), String> {
    let app = app.clone();
    std::thread::Builder::new()
        .name("updates".into())
        .spawn(move || {
            loop {
                std::thread::sleep(LOOK);
                let state = app.state::<AppState>();
                let state = State::for_updates(state.inner());
                let looked =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| look(&state)));
                if let Ok(Err(error)) = looked {
                    eprintln!("ALM update: {error}");
                }
            }
        })
        .map(drop)
        .map_err(text)
}
