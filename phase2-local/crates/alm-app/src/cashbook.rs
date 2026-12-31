use crate::ipc::State;
use alm_core::Money;
use alm_core::confirmation::manual_cashbook::{
    CashBookAmounts, ManualCashBookDraft, parse_cash_book_amount,
};

use crate::{AppState, Trial, ipc::IpcId, refusal, with};

const FORM_CLOSED: &str = "This entry form is closed — nothing was saved. Open it again.";

#[derive(serde::Deserialize)]
pub struct Entry {
    pub id: String,
    pub date: String,
    pub cash: String,
    pub paytm: String,
    pub phonepe: String,
    pub debt: String,
    pub salary: String,
    pub goods: String,
    pub misc: String,
    /// "Goods Purchase — note" and "Misc Expense — note" (`goodsDesc`, `miscDesc`).
    #[serde(default)]
    pub goods_note: String,
    #[serde(default)]
    pub misc_note: String,
    #[serde(default)]
    pub intent: String,
}

fn amount(label: &str, text: &str) -> Result<Money, String> {
    parse_cash_book_amount(text)
        .map_err(|_| format!("{label}: enter an amount in rupees, with up to two decimals."))
}

impl Trial {
    /// The day-close card for the typed (unsaved) entry, for live updates.
    pub(crate) fn cash_live(&self, entry: &Entry) -> Result<String, String> {
        let role = self.require(alm_core::permissions::Capability::CashBook)?;
        let (draft, _) = self.cash_draft(role, entry)?;
        crate::views::cash_system_card(&self.posted, role, &draft).map_err(refusal)
    }

    fn cash_draft(
        &self,
        role: alm_core::Role,
        entry: &Entry,
    ) -> Result<(ManualCashBookDraft, Option<u64>), String> {
        let editing = if entry.id.is_empty() {
            None
        } else {
            Some(
                entry
                    .id
                    .parse::<u64>()
                    .map_err(|_| "Unknown entry.".to_owned())?,
            )
        };
        let date = if entry.date.is_empty() {
            None
        } else {
            Some(entry.date.parse().map_err(|_| "Pick the date".to_owned())?)
        };
        let amounts = CashBookAmounts {
            cash: amount("Cash in Hand", &entry.cash)?,
            paytm: amount("Paytm", &entry.paytm)?,
            phonepe: amount("PhonePe", &entry.phonepe)?,
            debt: amount("Debt / Lent", &entry.debt)?,
            salary: amount("Staff Salary", &entry.salary)?,
            goods: amount("Goods Purchase", &entry.goods)?,
            misc: amount("Misc Expense", &entry.misc)?,
        };
        let mut draft = match editing {
            Some(id) => self
                .posted
                .cashbook()
                .find(role, id)
                .map_err(refusal)?
                .draft(),
            None => ManualCashBookDraft::new(None, amounts),
        };
        draft.date = date;
        draft.amounts = amounts;
        Ok((draft, editing))
    }

    /// "＋ Add Day Entry": an empty form for today.
    pub(crate) fn cash_new(&mut self) -> Result<(), String> {
        self.require(alm_core::permissions::Capability::CashBook)?;
        self.cash_form = Some((
            ManualCashBookDraft::new(Some(self.today()?), CashBookAmounts::ZERO),
            None,
        ));
        self.cash_notes = Default::default();
        Ok(())
    }

    /// The open form has figures or notes that no saved day holds.
    pub(crate) fn cash_unsaved(&self) -> bool {
        let Some((draft, editing)) = &self.cash_form else {
            return false;
        };
        let book = self.posted.cashbook();
        let saved = editing.and_then(|id| book.find(self.role(), id).ok());
        let (was, notes) = saved.map_or_else(
            || {
                let blank = ManualCashBookDraft::new(draft.date, CashBookAmounts::ZERO);
                (blank, Default::default())
            },
            |row| (row.draft(), book.notes(row.id)),
        );
        *draft != was || self.cash_notes != notes
    }

    pub(crate) fn cash_entry(&mut self, entry: Entry) -> Result<(), String> {
        let role = self.require(alm_core::permissions::Capability::CashBook)?;
        if entry.intent == "delete" {
            return self.cash_delete_open(role, &entry);
        }
        let (mut draft, editing) = self.cash_draft(role, &entry)?;
        // The press that saved closed the form: a second one from it is not a second day.
        let open = self.cash_form.as_ref().map(|(_, id)| *id);
        if entry.intent == "save" && open != Some(editing) {
            return Err(FORM_CLOSED.into());
        }
        self.cash_notes = alm_core::confirmation::manual_cashbook::CashDayNotes {
            goods: entry.goods_note.clone(),
            misc: entry.misc_note.clone(),
        };
        // DEC-034: a Manager closes today only; earlier days and closed days are the Owner's.
        if role == alm_core::Role::Manager {
            if editing.is_some() {
                self.require(alm_core::permissions::Capability::EditCashDay)?;
            }
            if draft
                .date
                .is_some_and(|date| Some(date) != self.today().ok())
            {
                return Err(crate::refusals::OWNER_ONLY.into());
            }
        }
        match entry.intent.as_str() {
            "system" => {
                draft
                    .use_system_figures(&self.posted, role)
                    .map_err(refusal)?;
            }
            "save" => {
                if draft.date.is_none() {
                    return Err("Pick the date".into());
                }
                let date = draft.date.ok_or("Pick the date")?;
                let intent = alm_sync::Intent::SaveCashDay {
                    id: editing,
                    date,
                    amounts: draft.amounts,
                    notes: Some(self.cash_notes.trimmed()),
                };
                self.send_saying(&intent, |_| "Cash book updated ✓".into())?;
                self.cash_form = None;
                return Ok(());
            }
            _ => {}
        }
        self.cash_form = Some((draft, editing));
        Ok(())
    }

    /// Delete's question over the form. An amount that cannot be read stops no delete: the form
    /// then comes back with the figures it had.
    fn cash_delete_open(&mut self, role: alm_core::Role, entry: &Entry) -> Result<(), String> {
        self.require(alm_core::permissions::Capability::DeleteCashDay)?;
        let id = entry
            .id
            .parse::<u64>()
            .map_err(|_| "Unknown entry.".to_owned())?;
        self.posted.cashbook().find(role, id).map_err(refusal)?;
        if let Ok(typed) = self.cash_draft(role, entry) {
            self.cash_form = Some(typed);
        }
        self.cash_notes = alm_core::confirmation::manual_cashbook::CashDayNotes {
            goods: entry.goods_note.clone(),
            misc: entry.misc_note.clone(),
        };
        self.cash_delete = Some(id);
        Ok(())
    }

    pub(crate) fn cash_delete(&mut self, id: u64) -> Result<(), String> {
        let role = self.require(alm_core::permissions::Capability::DeleteCashDay)?;
        let intent = alm_sync::Intent::DeleteCashDay { id };
        if !self.unanswered(&intent)? {
            self.posted.cashbook().find(role, id).map_err(refusal)?;
        }
        self.send(&intent)?;
        self.cash_delete = None;
        self.cash_form = None;
        Ok(())
    }
}

#[cfg(test)]
impl Trial {
    /// Opens a saved row in the form, as the ✎ button does.
    pub(crate) fn cash_edit_for_test(&mut self, id: u64) {
        let row = self
            .posted
            .cashbook()
            .find(alm_core::Role::Owner, id)
            .unwrap();
        self.cash_notes = self.posted.cashbook().notes(row.id);
        self.cash_form = Some((row.draft(), Some(id)));
    }
}

#[tauri::command(async)]
pub fn cash_entry(state: State<'_, AppState>, terms: Entry) -> Result<String, String> {
    with(&state, "expenses", |trial| trial.cash_entry(terms))
}

#[tauri::command(async)]
pub fn cash_live(state: State<'_, AppState>, terms: Entry) -> Result<String, String> {
    crate::with_html(&state, |trial| trial.cash_live(&terms))
}

#[tauri::command(async)]
pub fn cash_new(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "expenses", Trial::cash_new)
}

#[tauri::command(async)]
pub fn cash_edit(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    let id = id.value();
    with(&state, "expenses", |trial| {
        let role = trial.require(alm_core::permissions::Capability::EditCashDay)?;
        let row = trial.posted.cashbook().find(role, id).map_err(refusal)?;
        trial.cash_notes = trial.posted.cashbook().notes(row.id);
        trial.cash_form = Some((row.draft(), Some(id)));
        Ok(())
    })
}

#[tauri::command(async)]
pub fn cash_delete(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    with(&state, "expenses", |trial| trial.cash_delete(id.value()))
}

/// Delete's Cancel: back to the form, with what was typed in it.
#[tauri::command(async)]
pub fn cash_delete_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "expenses", |trial| {
        trial.cash_delete = None;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn cash_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "expenses", |trial| {
        trial.cash_form = None;
        Ok(())
    })
}
