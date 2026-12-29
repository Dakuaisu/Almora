//! The Crates screen: a saved crate is made and changed in New Bill's crate builder (HTML
//! `openCrateBuilder` with `opts.template`), and deleted after a question.
use std::collections::HashMap;

use alm_core::permissions::Capability;

use crate::bill_entry::crate_builder::{CrateBuilder, Template};
use crate::ipc::State;
use crate::{AppState, Trial, ipc::IpcId, refusal, with};

impl Trial {
    /// Opens the builder for a new saved crate, or for the one with `id`.
    pub(crate) fn crate_open(&mut self, id: Option<u64>) -> Result<(), String> {
        let role = self.require(Capability::Crates)?;
        let mut builder = CrateBuilder {
            template: Some(id.map_or(Template::New, Template::Saved)),
            ..CrateBuilder::blank()
        };
        if let Some(id) = id {
            let held = self.posted.crate_template_id(role, id).map_err(refusal)?;
            self.load_saved(&mut builder, held)?;
        }
        self.show_builder(builder)
    }

    /// The builder's buttons on the Crates screen: as on New Bill, but it saves the crate.
    pub(crate) fn crate_submit(&mut self, terms: HashMap<String, String>) -> Result<(), String> {
        let role = self.require(Capability::SaveCrate)?;
        let id = match self.crate_builder.as_ref().and_then(|b| b.template) {
            Some(Template::New) => None,
            Some(Template::Saved(id)) => Some(id),
            None => return Err("No crate is open.".into()),
        };
        if !self.builder_buttons(terms)? {
            return Ok(());
        }
        let built = self.built_crate()?;
        if let Some(id) = id {
            self.posted.crate_template_id(role, id).map_err(refusal)?;
        }
        self.send_saying(&built.saved(id), |_| "Crate saved ✓".into())?;
        self.crate_builder = None;
        Ok(())
    }

    /// Delete's question.
    pub(crate) fn crate_delete_open(&mut self, id: u64) -> Result<(), String> {
        let role = self.require(Capability::DeleteCrate)?;
        let id = self.posted.crate_template_id(role, id).map_err(refusal)?;
        self.crate_delete = Some(id.value());
        Ok(())
    }

    pub(crate) fn crate_delete(&mut self, id: u64) -> Result<(), String> {
        let role = self.require(Capability::DeleteCrate)?;
        let intent = alm_sync::Intent::DeleteCrate { id };
        if !self.unanswered(&intent)? {
            self.posted.crate_template_id(role, id).map_err(refusal)?;
        }
        self.send(&intent)?;
        self.crate_delete = None;
        Ok(())
    }
}

#[tauri::command(async)]
pub fn crate_new(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "crates", |trial| trial.crate_open(None))
}

#[tauri::command(async)]
pub fn crate_edit(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    with(&state, "crates", |trial| trial.crate_open(Some(id.value())))
}

#[tauri::command(async)]
pub fn crate_submit(
    state: State<'_, AppState>,
    terms: HashMap<String, String>,
) -> Result<String, String> {
    with(&state, "crates", |trial| trial.crate_submit(terms))
}

/// The builder's × and Cancel, and those of Delete's question.
#[tauri::command(async)]
pub fn crate_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "crates", |trial| {
        trial.crate_builder = None;
        trial.crate_delete = None;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn crate_delete_open(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    with(&state, "crates", |trial| {
        trial.crate_delete_open(id.value())
    })
}

#[tauri::command(async)]
pub fn crate_delete(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    with(&state, "crates", |trial| trial.crate_delete(id.value()))
}
