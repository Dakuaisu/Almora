use crate::ipc::State;
use alm_core::Quantity;
use alm_core::confirmation::GODOWN_ROW_GONE;
use alm_core::permissions::Capability;

use crate::{AppState, Trial, with};

#[derive(Default, serde::Deserialize)]
pub struct Row {
    pub item: String,
    pub cases: String,
    pub note: String,
}

/// The form above the list, sent by its Save or by a row's ✕, which names the row to `remove`.
#[derive(serde::Deserialize)]
pub struct Form {
    #[serde(flatten)]
    row: Row,
    #[serde(default)]
    remove: String,
}

#[derive(serde::Deserialize)]
pub struct Filter {
    q: String,
}

pub fn save(trial: &mut Trial, row: &Row) -> Result<(), String> {
    let role = trial.require(Capability::SaveGodown)?;
    let name = row.item.trim();
    let listed = trial.posted.manual_godown_row(role, name).is_ok();
    trial.send(&alm_sync::Intent::SaveGodown {
        item: row.item.clone(),
        cases: row.cases.clone(),
        note: row.note.clone(),
    })?;
    trial.godown = Default::default();
    let cases = row.cases.trim();
    trial.message = if listed {
        let cases = Quantity::parse(cases).map_or(cases.to_owned(), Quantity::grouped);
        format!("{name} updated → {cases} cases")
    } else {
        format!("{name} added ✓")
    };
    Ok(())
}

impl Trial {
    /// A row's ✕ asks first (L11080). What is typed above the list is still there after Cancel.
    fn godown_delete_open(&mut self, Form { row, remove }: Form) -> Result<(), String> {
        let role = self.require(Capability::DeleteGodown)?;
        self.posted
            .manual_godown_row(role, &remove)
            .map_err(|_| GODOWN_ROW_GONE)?;
        self.godown.typed = row;
        self.godown.delete = Some(remove);
        Ok(())
    }

    /// Removes the row the question asked about. One that has left the list already, removed on
    /// another device, leaves this list too, and the page says so.
    pub(crate) fn godown_delete(&mut self, item: &str) -> Result<(), String> {
        let role = self.require(Capability::DeleteGodown)?;
        if self.godown.delete.as_deref() != Some(item) {
            return Err(GODOWN_ROW_GONE.into());
        }
        let intent = alm_sync::Intent::DeleteGodown {
            item: item.to_owned(),
        };
        let listed = |trial: &Self| trial.posted.manual_godown_row(role, item).is_ok();
        let gone = if !listed(self) && !self.unanswered(&intent)? {
            true
        } else if let Err(error) = self.send(&intent) {
            if !self.refused_last(&intent)? || self.refresh().is_err() || listed(self) {
                return Err(error);
            }
            true
        } else {
            false
        };
        self.godown = Default::default();
        if gone {
            self.warn(GODOWN_ROW_GONE);
        }
        Ok(())
    }
}

#[tauri::command(async)]
pub fn godown_save(state: State<'_, AppState>, terms: Form) -> Result<String, String> {
    with(&state, "godown", |trial| {
        if terms.remove.is_empty() {
            save(trial, &terms.row)
        } else {
            trial.godown_delete_open(terms)
        }
    })
}

#[tauri::command(async)]
pub fn godown_delete(state: State<'_, AppState>, q: String) -> Result<String, String> {
    with(&state, "godown", |trial| trial.godown_delete(&q))
}

#[tauri::command(async)]
pub fn godown_delete_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "godown", |trial| {
        trial.godown.delete = None;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn godown_filter(state: State<'_, AppState>, terms: Filter) -> Result<String, String> {
    with(&state, "godown", |trial| {
        trial.require(Capability::Godown)?;
        trial.godown_query = terms.q;
        Ok(())
    })
}

/// The search as it is typed: the list alone, so the form above keeps what is typed in it.
#[tauri::command(async)]
pub fn godown_filter_live(state: State<'_, AppState>, terms: Filter) -> Result<String, String> {
    crate::with_html(&state, |trial| {
        let role = trial.require(Capability::Godown)?;
        trial.godown_query = terms.q;
        crate::views::godown_list(&trial.posted, role, &trial.godown_query).map_err(crate::refusal)
    })
}
