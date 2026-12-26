//! New Bill commands.
use std::num::NonZeroUsize;

use crate::ipc::State;

use super::{Header, HeaderTyped, Line, LineTerms};
use crate::{
    AppState,
    ipc::{IpcDraft, IpcId},
    with,
};

#[tauri::command(async)]
pub fn bill_live(state: State<'_, AppState>, terms: LineTerms) -> Result<String, String> {
    let mut trial = state.lock()?;
    trial.bill_live(&terms)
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

#[tauri::command(async)]
pub fn bill_fresh(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "bill", |trial| {
        trial.fresh_bill(&trial.saved_ids()?)
    })
}

#[tauri::command(async)]
pub fn bill_header(state: State<'_, AppState>, header: Header) -> Result<String, String> {
    with(&state, "bill", |trial| trial.bill_header(header))
}

#[tauri::command(async)]
pub fn bill_header_live(state: State<'_, AppState>, header: HeaderTyped) -> Result<String, String> {
    let mut trial = state.lock()?;
    trial.bill_header_live(&header)
}

#[tauri::command(async)]
pub fn bill_add(state: State<'_, AppState>, line: Line) -> Result<String, String> {
    with(&state, "bill", |trial| {
        let (product, quantity) = line.picked()?;
        trial.bill_add(product, quantity)
    })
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
    with(&state, "bill", |trial| trial.bill_open(id.value()))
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

/// The question's "Discard it & start new".
#[tauri::command(async)]
pub fn bill_new_discard(state: State<'_, AppState>) -> Result<String, String> {
    crate::with_screen(&state, |trial| {
        let question = trial.bill_question.take().ok_or("No bill is open.")?;
        trial.start_bill(question.customer.as_deref())?;
        Ok("bill")
    })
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
