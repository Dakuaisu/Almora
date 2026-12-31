//! What the page asks about updates: Settings' two buttons, and the page of an install itself,
//! which also comes before a sign-in.
use alm_core::projection::activity_time;

use super::record::Trouble;
use super::release::Offer;
use crate::ipc::State;
use crate::views::{UpdateOffer, UpdateState, UpdateView};
use crate::{AppState, Trial, with, with_html};

impl Trial {
    /// "Check now": what the newest release is, told at once; it is downloaded in the background.
    fn update_checked(&mut self, found: Result<Option<Offer>, Trouble>) -> Result<(), String> {
        let now = self.now_ms();
        let asked = found.as_ref().err().copied();
        let download = self.updates.found(found, now)?;
        if let Some(trouble) = asked {
            self.warn(trouble.words());
        } else if let Some(offer) = download {
            self.updates.next_ms = 0;
            self.message = format!(
                "Version {} found: it is being downloaded, and you can work on meanwhile ✓",
                offer.version
            );
        } else if let Some(version) = self.updates.ready() {
            self.message = format!("Version {version} is ready: press Update now to install it ✓");
        } else if let Some((trouble, _)) = self.updates.record.failed {
            self.warn(trouble.words());
        } else {
            self.message = "This is the newest version ✓".into();
        }
        Ok(())
    }

    /// The version, the last check and the version that waits, for Settings.
    pub(crate) fn update_view(&self) -> UpdateView {
        let updates = &self.updates;
        let at = |ms| activity_time(ms, self.utc_offset_minutes);
        UpdateView {
            version: updates.mine.to_string(),
            state: updates.on().then(|| UpdateState {
                checked: updates.record.checked_ms.map(at),
                failed: (updates.record.failed).map(|(trouble, ms)| (at(ms), trouble.words())),
                offer: updates.offer.as_ref().map(|offer| UpdateOffer {
                    version: offer.version.to_string(),
                    notes: offer.notes.clone(),
                    ready: updates.ready,
                }),
            }),
        }
    }
}

/// "Check now".
#[tauri::command(async)]
pub fn update_check(state: State<'_, AppState>) -> Result<String, String> {
    let source = (state.lock()?.updates.source.clone())
        .ok_or("This copy of the app does not update itself.")?;
    let found = source.newest();
    with(&state, "settings", |trial| trial.update_checked(found))
}

/// "Update now". The page says whether something typed on it is not saved.
#[tauri::command(async)]
pub fn update_now(state: State<'_, AppState>, typed: bool) -> Result<String, String> {
    with(&state, "settings", |trial| trial.update_now(typed))
}

/// Installs the version the page says is being installed.
#[tauri::command(async)]
pub fn update_open(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    drop(state.lock()?);
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    return super::install::install_with(&state, |offer| super::install::updater(&app, offer));
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let _ = app;
    #[cfg(mobile)]
    return super::install::hand_over(&state);
    #[cfg(not(any(target_os = "macos", target_os = "windows", mobile)))]
    super::install::install_with(&state, |_| Err(Trouble::NotInstalled))
}

/// The install did not happen: what Android answered, or `later` for the page's own button. An
/// empty answer: no install was under way, so the screen in use stays.
#[tauri::command(async)]
pub fn update_done(state: State<'_, AppState>, q: String) -> Result<String, String> {
    with_html(&state, |trial| {
        let trouble = (q != "later").then(|| Trouble::named(&q).unwrap_or(Trouble::NotInstalled));
        if trouble.is_some() && trial.installing_page().is_none() {
            return Ok(String::new());
        }
        let tab = trial.update_ended(trouble);
        trial.draw(tab)
    })
}
