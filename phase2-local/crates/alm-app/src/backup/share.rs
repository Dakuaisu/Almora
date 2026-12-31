//! Sharing an account's listed backup without leaving an automatic output copy.
use crate::Trial;
use crate::outputs::platform::ShareFile;

#[cfg(any(desktop, test))]
use crate::{AppState, ipc::State, outputs::platform::ShareOutput};
#[cfg(any(desktop, test))]
use tauri_plugin_dialog::FilePath;

fn allowed(trial: &Trial) -> Result<(), String> {
    trial.require_owner()?;
    if trial.rehearsal.is_some() {
        return Err("Sharing backups is disabled during the offline shop day.".into());
    }
    Ok(())
}

pub(super) fn file(trial: &Trial, name: &str) -> Result<ShareFile, String> {
    allowed(trial)?;
    let bytes = std::fs::read(trial.listed_backup(name)?).map_err(crate::text)?;
    trial.updates.handed_out(trial.now_ms());
    Ok(ShareFile {
        name: name.to_owned(),
        mime: "application/json",
        bytes,
        title: None,
        text: None,
    })
}

#[cfg(any(desktop, test))]
pub(super) fn save_with(
    state: &State<'_, AppState>,
    name: &str,
    choose: impl FnOnce(&str) -> Option<FilePath>,
) -> Result<Option<ShareOutput>, String> {
    let trial = state.lock()?;
    let backup = file(&trial, name)?;
    let generation = trial.sync.session_gen;
    drop(trial);

    let Some(selected) = choose(name) else {
        return Ok(None);
    };
    let path = match selected {
        FilePath::Path(path) => path,
        FilePath::Url(url) => url
            .to_file_path()
            .map_err(|()| "Choose a local save location.".to_owned())?,
    };
    let trial = state.lock()?;
    allowed(&trial)?;
    if trial.sync.session_gen != generation {
        return Err(
            "The session changed while choosing a location; share the backup again.".into(),
        );
    }
    trial.listed_backup(name)?;
    let root = trial.device_root.canonicalize().map_err(crate::text)?;
    let parent = path.parent().ok_or("Choose a local save location.")?;
    let parent = parent.canonicalize().map_err(crate::text)?;
    let resolved = path.canonicalize().ok();
    let output_dir = trial.outputs.canonicalize().ok();
    if parent.starts_with(&root)
        || resolved
            .as_ref()
            .is_some_and(|file| file.starts_with(&root))
        || output_dir.is_some_and(|output| {
            parent.starts_with(&output)
                || resolved
                    .as_ref()
                    .is_some_and(|file| file.starts_with(&output))
        })
    {
        return Err("Choose a location outside this app's data folder.".into());
    }
    write_copy(&path, &backup.bytes).map_err(crate::text)?;
    Ok(Some(ShareOutput::Saved(path.display().to_string())))
}

#[cfg(any(desktop, test))]
pub(super) fn write_copy(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::write(path, bytes)
}
