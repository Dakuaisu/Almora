//! Settings > Backup & Restore > "Fill the empty server from this file": the server's own data was
//! lost, and a full backup brings the shop back (DEC-038 for every other server). The file is
//! checked here before it is sent, the server checks it again, and what this device then pulls is
//! put beside the file.
use std::fs;

use alm_core::Role;
use alm_core::confirmation::filled::{FilledShop, ShopTotals, difference, records_in};
use alm_core::permissions::Capability;
use alm_core::projection::rows::decode_rows;
use alm_core::projection::{local_date, time_of_day};
use alm_core::synthetic_read_model::ReadModel;
use alm_sync::{Intent, ShopFill};
use serde_json::Value;

use crate::device::SyncStatus;
use crate::ipc::State;
use crate::views::{FillReview, FillStage, FillView};
use crate::{AppState, Trial, field_error, refusal, text, with};

/// The backup folder's file, as the page names it; no listed backup has such a name.
const FOLDER: &str = "folder";
const NOT_A_COMPUTER: &str = "An empty server is filled in the app on a computer.";
const NOT_EMPTY: &str = "The server holds shop data: only an empty server is filled from a backup. Nothing was changed.";
const NOT_UP_TO_DATE: &str = "This device is not up to date with the server, so it cannot tell whether the server is empty. Try again once it is.";
const OLD_FILE: &str = "This backup is from before backups kept the whole shop, so it cannot fill a server. Restore brings back its shop settings.";
const NO_RECORDS: &str = "This backup holds no shop data either. Choose another one.";

/// The backup under review, and what became of it.
pub(crate) struct Fill {
    name: String,
    made: Option<String>,
    other_server: bool,
    intent: Intent,
    totals: ShopTotals,
    stage: Stage,
}

enum Stage {
    Asked,
    /// The server took it; this device has not compared it yet.
    Taken,
    Compared(ShopTotals, Option<String>),
}

fn totals(rows: &Value) -> Result<ShopTotals, String> {
    let snapshot = decode_rows(rows, Role::Owner).map_err(refusal)?;
    ShopTotals::of(&snapshot).map_err(refusal)
}

impl Trial {
    const fn up_to_date(&self) -> bool {
        matches!(self.sync.status, SyncStatus::Synced { .. })
    }

    /// Refuses unless this device is up to date and the server has no records.
    fn server_is_empty(&self) -> Result<(), String> {
        if !self.up_to_date() {
            return Err(NOT_UP_TO_DATE.into());
        }
        let owner = self.held_stored().snapshot.owner.as_ref();
        if owner.is_some_and(|owner| records_in(&owner.book).is_none()) {
            Ok(())
        } else {
            Err(NOT_EMPTY.into())
        }
    }

    fn may_fill(&self) -> Result<(), String> {
        self.require(Capability::FillFromBackup)?;
        if self.has_folder() {
            Ok(())
        } else {
            Err(NOT_A_COMPUTER.into())
        }
    }

    /// Reads and checks a file and shows what it holds. Nothing is sent.
    pub(crate) fn fill_open(&mut self, name: &str) -> Result<(), String> {
        self.may_fill()?;
        self.server_is_empty()?;
        let path = if name == FOLDER {
            self.folder_backup()
                .ok_or("There is no full backup in the backup folder.")?
        } else {
            self.listed_backup(name)?
        };
        let shown = path.file_name().unwrap_or(path.as_os_str());
        let shown = shown.to_string_lossy().into_owned();
        let bytes = fs::read(&path).map_err(text)?;
        let file = ReadModel::open(Role::Owner, || Ok(bytes))
            .map_err(|_| "Not a valid ALM backup — nothing was changed.")?;
        let held = (file.held_book(Role::Owner).map_err(refusal)?).ok_or(OLD_FILE)?;
        let snapshot = decode_rows(&held.rows, Role::Owner).map_err(refusal)?;
        let owner = snapshot.owner.as_ref().ok_or(OLD_FILE)?;
        if records_in(&owner.book).is_none() {
            return Err(NO_RECORDS.into());
        }
        FilledShop::from_rows(&held.rows).map_err(|error| error.words())?;
        let offset = self.utc_offset_minutes;
        self.fill = Some(Fill {
            name: shown,
            made: local_date(held.as_of_ms, offset)
                .map(|day| format!("{}, {}", day.display(), time_of_day(held.as_of_ms, offset))),
            other_server: held.shop != self.server_name(),
            intent: Intent::FillFromBackup(Box::new(ShopFill::new(held))),
            totals: ShopTotals::of(&snapshot).map_err(refusal)?,
            stage: Stage::Asked,
        });
        Ok(())
    }

    /// Sends the file under review once `word` confirms it. Pressed again after a lost answer it
    /// goes on with the same request, also when what it saved is here already.
    pub(crate) fn fill_confirm(&mut self, word: &str) -> Result<(), String> {
        self.may_fill()?;
        let intent = match &self.fill {
            None => return Err("Choose the backup first.".into()),
            Some(fill) if !matches!(fill.stage, Stage::Asked) => return Ok(()),
            Some(fill) => fill.intent.clone(),
        };
        if !word.trim().eq_ignore_ascii_case(crate::views::FILL_WORD) {
            return Err(field_error(
                "fill-word",
                "Type FILL to go on. Nothing was changed.",
            ));
        }
        if !self.unanswered(&intent)? {
            self.server_is_empty()?;
        }
        self.send(&intent)?;
        self.message = "The server took the backup ✓".into();
        if !self.up_to_date() {
            // A large shop's full copy takes longer than a press waits for one.
            let pulled = self.pull_full_for_restore(Role::Owner);
            if let Err(error) = pulled.and_then(|new| self.replace_with_pulled_snapshot(&new)) {
                crate::device_log::record(&self.device_root, "backup", &error);
                self.warn("The server took the backup, but this device could not load it yet. It is compared with the file once it is here.");
            }
        }
        Ok(())
    }

    /// The server holds the shop `intent` brought; also after a restart, when only the waiting
    /// request says what the file held.
    pub(crate) fn fill_taken(&mut self, intent: &Intent) {
        if let Some(fill) = self.fill.as_mut().filter(|fill| fill.intent == *intent) {
            fill.stage = Stage::Taken;
            return;
        }
        let Intent::FillFromBackup(sent) = intent else {
            return;
        };
        match serde_json::from_str(&sent.rows)
            .map_err(text)
            .and_then(|rows| totals(&rows))
        {
            Ok(totals) => {
                self.fill = Some(Fill {
                    name: "the backup".into(),
                    made: None,
                    other_server: false,
                    intent: intent.clone(),
                    totals,
                    stage: Stage::Taken,
                });
            }
            Err(error) => crate::device_log::record(&self.device_root, "backup", &error),
        }
    }

    /// Puts the server's rows beside the file's, once this device holds them.
    pub(crate) fn compare_fill(&mut self) -> Result<(), String> {
        let Some(Fill {
            stage: Stage::Taken,
            intent: Intent::FillFromBackup(sent),
            ..
        }) = &self.fill
        else {
            return Ok(());
        };
        // A copy from before the fill is still an empty shop's.
        if !self.up_to_date() || self.server_is_empty().is_ok() {
            return Ok(());
        }
        let file: Value = serde_json::from_str(&sent.rows).map_err(text)?;
        let held = (self.projection.stored_rows().map_err(text)?)
            .ok_or("Posted data is not loaded yet.")?
            .rows()
            .map_err(refusal)?;
        let stage = Stage::Compared(totals(&held)?, difference(&file, &held));
        if let Some(fill) = &mut self.fill {
            fill.stage = stage;
        }
        Ok(())
    }

    /// The card: the file under review or taken, else the files an empty server can be filled from.
    pub(crate) fn fill_view(&mut self) -> Option<FillView<'_>> {
        if self.may_fill().is_err() {
            return None;
        }
        if self.fill.is_none() {
            self.server_is_empty().ok()?;
            let mut files = Vec::new();
            if self.folder_backup().is_some() {
                files.push((
                    FOLDER.to_owned(),
                    "ALM_data.json in the backup folder".to_owned(),
                ));
            }
            let listed = self.backups().into_iter();
            files.extend(listed.map(|(name, _)| (name.clone(), name)));
            return Some(FillView::Offer(files));
        }
        let fill = self.fill.as_ref()?;
        Some(FillView::Review(FillReview {
            name: &fill.name,
            made: fill.made.as_deref(),
            other_server: fill.other_server,
            file: &fill.totals,
            stage: match &fill.stage {
                Stage::Asked => FillStage::Asked,
                Stage::Taken => FillStage::Taken,
                Stage::Compared(server, place) => FillStage::Compared(server, place.as_deref()),
            },
        }))
    }
}

/// What the person typed to confirm.
#[derive(serde::Deserialize)]
pub struct FillTerms {
    word: String,
}

#[tauri::command(async)]
pub fn backup_fill_open(state: State<'_, AppState>, q: String) -> Result<String, String> {
    with(&state, "settings", |trial| trial.fill_open(&q))
}

#[tauri::command(async)]
pub fn backup_fill(state: State<'_, AppState>, terms: FillTerms) -> Result<String, String> {
    with(&state, "settings", |trial| trial.fill_confirm(&terms.word))
}

#[tauri::command(async)]
pub fn backup_fill_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "settings", |trial| {
        trial.fill = None;
        Ok(())
    })
}
