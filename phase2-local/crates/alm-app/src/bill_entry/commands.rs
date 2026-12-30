//! New Bill commands.
use std::num::NonZeroUsize;

use crate::ipc::State;

use super::question::Next;
use super::{Header, HeaderTyped, Line, LineTerms};
use crate::{
    AppState,
    ipc::{IpcDraft, IpcId},
    with,
};

#[tauri::command(async)]
pub fn bill_live(state: State<'_, AppState>, terms: LineTerms) -> Result<String, String> {
    crate::with_html(&state, |trial| trial.bill_live(&terms))
}

#[tauri::command(async)]
pub fn bill_customer_search(state: State<'_, AppState>, q: String) -> Result<String, String> {
    let trial = state.lock()?;
    Ok(trial.bill_customer_search(&q))
}

#[tauri::command(async)]
pub fn bill_item_search(state: State<'_, AppState>, q: String) -> Result<String, String> {
    let trial = state.lock()?;
    Ok(trial.bill_item_search(&q))
}

/// "＋ Fresh Bill" and Clear on New Bill, and Next Bill on a bill just posted.
#[tauri::command(async)]
pub fn bill_fresh(state: State<'_, AppState>) -> Result<String, String> {
    crate::with_screen(&state, |trial| trial.bill_leave("bill", Next::Fresh(None)))
}

/// The header's button sets what it holds; Save Bill posts the bill, which opens after it (L3978).
#[tauri::command(async)]
pub fn bill_header(state: State<'_, AppState>, header: Header) -> Result<String, String> {
    if header.saves() {
        return crate::with_post(&state, |trial| {
            trial.bill_save(header)?;
            Ok("bill")
        });
    }
    with(&state, "bill", |trial| trial.bill_header(header))
}

#[tauri::command(async)]
pub fn bill_header_live(state: State<'_, AppState>, header: HeaderTyped) -> Result<String, String> {
    crate::with_html(&state, |trial| trial.bill_header_live(&header))
}

#[tauri::command(async)]
pub fn bill_add(state: State<'_, AppState>, line: Line) -> Result<String, String> {
    with(&state, "bill", |trial| trial.bill_row_pick(&line))
}

#[tauri::command(async)]
pub fn bill_quantity(state: State<'_, AppState>, terms: LineTerms) -> Result<String, String> {
    with(&state, "bill", |trial| trial.bill_line(&terms))
}

#[tauri::command(async)]
pub fn bill_remove(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    let line = usize::try_from(id.value())
        .ok()
        .and_then(NonZeroUsize::new)
        .ok_or("Unknown line.")?;
    with(&state, "bill", |trial| {
        trial.edit_bill(|draft| {
            draft.remove_line(line).ok_or("Unknown line.")?;
            Ok(true)
        })
    })
}

#[tauri::command(async)]
pub fn bill_open(state: State<'_, AppState>, id: IpcDraft) -> Result<String, String> {
    crate::with_screen(&state, |trial| {
        trial.bill_leave("bill", Next::Open(id.value()))
    })
}

/// "New Bill" on the Counter, Dashboard, Sales or a ledger, and Alt+N (`openNewBill`,
/// L3369-3410): a fresh bill, for the ledger's customer; a draft with unsaved work asks first.
#[tauri::command(async)]
pub fn bill_new(
    state: State<'_, AppState>,
    from: Option<String>,
    id: Option<String>,
) -> Result<String, String> {
    crate::with_screen(&state, |trial| {
        trial.bill_new(from.as_deref().unwrap_or("bill"), id.as_deref())
    })
}

/// The question's "Discard it": what was pressed goes on.
#[tauri::command(async)]
pub fn bill_new_discard(state: State<'_, AppState>) -> Result<String, String> {
    crate::with_screen(&state, crate::Trial::bill_discard)
}

/// The question's "Continue that bill".
#[tauri::command(async)]
pub fn bill_new_continue(state: State<'_, AppState>) -> Result<String, String> {
    crate::with_screen(&state, |trial| {
        trial.bill_question = None;
        Ok("bill")
    })
}

/// The question's Cancel: the screen it was asked over.
#[tauri::command(async)]
pub fn bill_new_close(state: State<'_, AppState>) -> Result<String, String> {
    crate::with_screen(&state, |trial| {
        let from = trial
            .bill_question
            .take()
            .map_or("bill", |question| question.from);
        Ok(from)
    })
}
