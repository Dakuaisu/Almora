//! Installing the version that waits. The page shows only this meanwhile, so nothing new is begun;
//! whatever goes wrong leaves the app as it was, and says so.
use super::record::{self, Trouble};
use super::release::{Offer, Source};
use super::{Begun, Updates};
use crate::ipc::State;
use crate::{AppState, Trial, views};

/// Puts a checked file in the place of the app. It comes back only when it did not.
#[cfg(any(desktop, test))]
pub(super) type Install = Box<dyn FnOnce(Vec<u8>) -> Result<(), Trouble>>;

impl Updates {
    /// The version an install is begun for, once: a page drawn again does not begin a second.
    fn begin(&mut self) -> Option<(Source, Offer)> {
        let offer = self.offer.clone().filter(|_| self.ready)?;
        let source = self.source.clone()?;
        let (_, running) = self.installing.as_mut()?;
        (!std::mem::replace(running, true)).then_some((source, offer))
    }
}

impl Trial {
    /// Once, when the app opens: whether the version that waits is installed before a screen is
    /// used. One that was tried before waits for "Update now".
    pub(crate) fn update_at_opening(&mut self) {
        if std::mem::replace(&mut self.updates.opened, true)
            || self.updates.ready().is_none()
            || !self.updates.on()
            || self.updates.was_tried()
        {
            return;
        }
        if matches!(self.update_waits(false), Ok(None)) {
            self.updates.installing = Some((Begun::Opening, false));
        }
    }

    /// "Update now": the page shows the install, unless something stands in its way.
    pub(super) fn update_now(&mut self, typed: bool) -> Result<(), String> {
        // A second press shows the page of the install that is under way.
        if self.updates.installing.is_some() {
            return Ok(());
        }
        if !self.updates.on() || self.updates.ready().is_none() {
            return Err("No new version has been downloaded yet. Press Check now.".into());
        }
        if let Some(waits) = self.update_waits(typed)? {
            return Err(waits.into());
        }
        self.updates.installing = Some((Begun::Asked, false));
        Ok(())
    }

    /// The page while a version is installed: no screen, and no way to one but to go on without.
    pub(crate) fn installing_page(&self) -> Option<String> {
        self.updates.installing?;
        let version = self.updates.ready()?.to_string();
        Some(views::installing_screen(&version, cfg!(mobile)))
    }

    /// The whole file of the version that waits, checked again now, with nothing in its way.
    fn update_file(&mut self, source: &Source, offer: &Offer) -> Result<Vec<u8>, Trouble> {
        if !matches!(self.unfinished(false), Ok(None)) {
            return Err(Trouble::Busy);
        }
        let file = record::file(&source.shelf)?;
        source.verify(offer, &file).map_err(|_| Trouble::Lost)?;
        // Without this note the app would try again each time it opens.
        self.updates.record.tried = Some(offer.version);
        self.updates.record.failed = None;
        self.updates.save().map_err(|_| Trouble::NotKept)?;
        Ok(file)
    }

    /// The install did not happen: `trouble` says why, or nothing when the person went on
    /// without it. Returns the screen to draw.
    pub(super) fn update_ended(&mut self, trouble: Option<Trouble>) -> &'static str {
        let Some((begun, _)) = self.updates.installing.take() else {
            return "bill";
        };
        let tab = match begun {
            Begun::Opening => "bill",
            Begun::Asked => "settings",
        };
        let Some(trouble) = trouble else {
            return tab;
        };
        let now = self.now_ms();
        self.updates.record.failed = Some((trouble, now));
        let mut kept = Ok(());
        match trouble {
            Trouble::Lost | Trouble::Changed => {
                self.updates.record.tried = None;
                self.updates.next_ms = 0;
                kept = self.updates.drop_ready();
            }
            // The install itself was not begun.
            Trouble::NoConnection | Trouble::Busy | Trouble::Printing | Trouble::NotAllowed => {
                self.updates.record.tried = None;
            }
            _ => {}
        }
        if let Err(error) = kept.and_then(|()| self.updates.save()) {
            crate::device_log::record(&self.device_root, "update", &error);
        }
        // An app opened without a connection is not held up by it each time.
        if (begun, trouble) != (Begun::Opening, Trouble::NoConnection) {
            self.warn(trouble.words());
        }
        tab
    }
}

/// Installs the version that waits on a computer. `prepare` makes sure that it is still the
/// newest release, without holding up the app. An empty answer: the page has moved on.
#[cfg(any(desktop, test))]
pub(super) fn install_with(
    state: &State<'_, AppState>,
    prepare: impl FnOnce(&Offer) -> Result<Install, Trouble>,
) -> Result<String, String> {
    let (writing, (source, offer)) = {
        let mut trial = state.lock()?;
        let Some(begun) = trial.updates.begin() else {
            return Ok(String::new());
        };
        (trial.folder.writing(), begun)
    };
    let install = prepare(&offer);
    // A backup begun meanwhile is finished first, and no other begins.
    let _one = (writing.lock()).unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut trial = state.lock()?;
    if trial.updates.installing.is_none() {
        return Ok(String::new());
    }
    let done = install.and_then(|install| {
        let file = trial.update_file(&source, &offer)?;
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| install(file)))
            .unwrap_or(Err(Trouble::NotInstalled))
    });
    match done {
        Ok(()) => Ok(String::new()),
        Err(trouble) => {
            let tab = trial.update_ended(Some(trouble));
            trial.draw(tab)
        }
    }
}

/// Checks the version that waits on a tablet, and has the page give it to Android's installer:
/// `INSTALL`, and `ask` when the person pressed "Update now", so that a page of Android's
/// settings may be opened.
#[cfg(any(mobile, test))]
pub(super) fn hand_over(state: &State<'_, AppState>) -> Result<String, String> {
    let mut trial = state.lock()?;
    let Some((source, offer)) = trial.updates.begin() else {
        return Ok(String::new());
    };
    let asked = matches!(trial.updates.installing, Some((Begun::Asked, _)));
    match trial.update_file(&source, &offer) {
        Ok(_) => Ok(format!("INSTALL\t{}", if asked { "ask" } else { "" })),
        Err(trouble) => {
            let tab = trial.update_ended(Some(trouble));
            trial.draw(tab)
        }
    }
}

/// The Tauri updater, asked for the release again: it can install only one it found itself.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(super) fn updater(app: &tauri::AppHandle, offer: &Offer) -> Result<Install, Trouble> {
    use tauri_plugin_updater::UpdaterExt as _;
    let ask = async {
        app.updater_builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()?
            .check()
            .await
    };
    // A command runs inside the runtime, which would not let it wait here.
    let found = std::thread::scope(|scope| {
        scope
            .spawn(|| tauri::async_runtime::block_on(ask))
            .join()
            .map_err(|_| Trouble::NotInstalled)
    })?
    .map_err(|error| {
        eprintln!("ALM update: {error}");
        Trouble::NoConnection
    })?;
    let found = found
        .filter(|update| update.version == offer.version.to_string())
        .ok_or(Trouble::Changed)?;
    let app = app.clone();
    Ok(Box::new(move |file| {
        found.install(file).map_err(|error| {
            eprintln!("ALM update: {error}");
            Trouble::NotInstalled
        })?;
        app.restart()
    }))
}
