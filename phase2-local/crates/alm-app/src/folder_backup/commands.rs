//! What the Owner presses in Settings, Data Safety.
use tauri::AppHandle;
use tauri_plugin_dialog::FilePath;

use super::record::{Good, Record};
use crate::device::SyncStatus;
use crate::ipc::State;
use crate::{AppState, with};

const LEFT: &str = "The session changed before the backup was written: nothing was replaced.";

/// Asks for a folder and makes the first backup there; only a folder that took it is kept. An
/// empty answer means the dialog was closed.
pub(super) fn choose_with(
    state: &State<'_, AppState>,
    choose: impl FnOnce() -> Option<FilePath>,
) -> Result<String, String> {
    let before = {
        let trial = state.lock()?;
        if !trial.has_folder() {
            return Err("A backup folder is for the app on a computer.".into());
        }
        trial.backup_source()?
    };
    let folder = match choose() {
        None => return Ok(String::new()),
        Some(FilePath::Path(path)) => path,
        Some(FilePath::Url(url)) => url
            .to_file_path()
            .map_err(|()| "Choose a folder on this computer.".to_owned())?,
    };
    let job = {
        let trial = state.lock()?;
        if !trial.still_backs_up(&before) {
            return Err("The session changed while choosing: choose the folder again.".into());
        }
        trial.checked_folder(&folder)?;
        trial.folder_job(folder, false)?
    };
    let done = job.run_for(state);
    with(state, "settings", |trial| {
        let checkpoint = done
            .map_err(|trouble| trouble.words().to_owned())?
            .filter(|_| trial.still_backs_up(&job.source))
            .ok_or(LEFT)?;
        let good = Good {
            at_ms: trial.now_ms(),
            checkpoint,
        };
        trial.change_folder(|record| record.begin(Some(job.folder.clone()), Some(good)))?;
        let name = job.folder.file_name().unwrap_or(job.folder.as_os_str());
        trial.message = format!("Backup folder set: {} ✓", name.display());
        Ok(())
    })
}

/// "📁 Connect Backup Folder" and "📁 Change Backup Folder": the platform's folder dialog.
#[tauri::command(async)]
pub fn folder_choose(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    drop(state.lock()?);
    choose_with(&state, || {
        #[cfg(desktop)]
        {
            use tauri_plugin_dialog::DialogExt as _;
            app.dialog().file().blocking_pick_folder()
        }
        #[cfg(not(desktop))]
        {
            let _ = &app;
            None
        }
    })
}

/// "Save to Folder Now".
#[tauri::command(async)]
pub fn folder_save(state: State<'_, AppState>) -> Result<String, String> {
    let job = {
        let mut trial = state.lock()?;
        let folder = (trial.has_folder())
            .then(|| trial.folder_kept().record.folder.clone())
            .flatten()
            .ok_or("Choose a backup folder first.")?;
        trial.folder_job(folder, true)?
    };
    let done = job.run_for(&state);
    with(&state, "settings", |trial| {
        trial.folder_done(&job, done)?;
        match done {
            Ok(Some(_)) => {
                trial.message = "Saved to folder ✓".into();
                if !matches!(trial.sync.status, SyncStatus::Synced { .. }) {
                    trial.message += " It holds the shop as this device last had it: the server has not answered since.";
                }
            }
            Ok(None) => return Err(LEFT.into()),
            Err(trouble) => {
                trial.change_folder(Record::told)?;
                trial.warn(trouble.words());
            }
        }
        Ok(())
    })
}

/// Ends the automatic backups; the files stay.
#[tauri::command(async)]
pub fn folder_stop(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "settings", |trial| {
        trial.change_folder(|record| record.begin(None, None))?;
        trial.message = "Folder backup stopped. The files in the folder stay there.".into();
        Ok(())
    })
}
