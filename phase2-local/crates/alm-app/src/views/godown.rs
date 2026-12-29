//! Godown: ALM_Business_Manager.html L10927–11110 (VIEWS.godown manual list). The list, filter
//! and case total come from `manual_godown_list`; it never reads or changes billing stock.
use std::fmt::Write as _;

use alm_core::Role;
use alm_core::confirmation::{ConfirmationFixture, ManualGodownError, ManualGodownRow};
use alm_core::permissions::{Capability, allows};

use super::denied;
use super::widgets::{confirm_dialog, field_values, live_search, search_popup};
use crate::godown::Row;
use crate::gst_print::{esc, indian_digits};

/// What stays between two presses: the text above the list, and the row a ✕ asks about.
#[derive(Default)]
pub struct GodownState {
    pub typed: Row,
    pub delete: Option<String>,
}

pub fn godown_screen(
    fixture: &ConfirmationFixture,
    role: Role,
    query: &str,
    state: &GodownState,
) -> Result<String, ManualGodownError> {
    let list = match godown_list(fixture, role, query) {
        Ok(list) => list,
        Err(ManualGodownError::AccessDenied) => return Ok(denied("Godown")),
        Err(error) => return Err(error),
    };
    let Row { item, cases, note } = &state.typed;
    // Text only Rust holds is not drawn over by a check in the background.
    let busy = if [item, cases, note].iter().all(|text| text.is_empty()) {
        ""
    } else {
        " data-busy"
    };
    let mut html = format!(
        r#"<div class="card" style="margin-bottom:14px"><div class="sectit">Add / update item</div><div class="help" style="margin-bottom:10px">Manual list — just so you always know what's lying in the godown. It is NOT connected to billing stock; update it whenever goods move in or out.</div><form id="godown-form" data-action="godown_save" data-payload="terms"{busy} style="display:grid;grid-template-columns:2fr .8fr 1.4fr auto;gap:8px;align-items:end"><div class="autobox"><label>Item <input class="inp" role="combobox" aria-autocomplete="list" aria-expanded="false" aria-controls="godown-item-list" name="item" data-search="godown_item_search" autocomplete="off" placeholder="Item…" value="{}" required></label>{}</div><div><label>Qty (cases) <input class="inp num" name="cases" placeholder="cases" inputmode="numeric" value="{}" required></label></div><div><label>Note <input class="inp" name="note" placeholder="note (optional, e.g. back rack)" value="{}"></label></div><button class="btn primary" data-once type="submit">＋ Save</button></form></div>"#,
        esc(item),
        search_popup("godown-item-list", "Item"),
        esc(cases),
        esc(note)
    );
    html += &live_search(
        "godown",
        [r#" style="margin-bottom:12px""#, "flex:1"],
        "Search godown…",
        "Search godown",
        query,
    );
    html += "</form>";
    html += &list;
    if let Some(item) = &state.delete
        && let Ok(row) = fixture.manual_godown_row(role, item)
    {
        html += &confirm_dialog(
            &format!("Remove {} from the godown list?", row.item),
            "Only removes it from this list — billing stock is not affected.",
            "godown_delete_close",
            &format!(r#"data-action="godown_delete" data-q="{}""#, esc(item)),
        );
    }
    Ok(html)
}

/// The list and its totals alone, drawn again as the search is typed.
pub fn godown_list(
    fixture: &ConfirmationFixture,
    role: Role,
    query: &str,
) -> Result<String, ManualGodownError> {
    let list = fixture.manual_godown_list(role, query)?;
    let mut html = format!(
        r#"<div class="card" id="godown-list"><div class="row" style="justify-content:space-between"><div class="sectit" style="margin:0">In the godown</div><span class="muted">{} items · {} cases</span></div><div class="tbl-wrap" data-list="{}"><table><thead><tr><th>Item</th><th class="num">Qty (cases)</th><th>Note</th><th class="num">Actions</th></tr></thead><tbody>"#,
        list.rows.len(),
        indian_digits(list.total_cases),
        esc(query)
    );
    if list.rows.is_empty() {
        html += r#"<tr><td colspan="4"><div class="empty"><div class="big">🏪</div>Nothing recorded yet — add items above</div></td></tr>"#;
    }
    for row in &list.rows {
        let _ = write!(
            html,
            r#"<tr><td><b>{}</b></td><td class="num" style="font-weight:800">{}</td><td class="muted">{}</td><td class="num">{}</td></tr>"#,
            esc(&row.item),
            indian_digits(u64::from(row.cases.get())),
            esc(row.note.as_deref().unwrap_or("")),
            actions(row, role)
        );
    }
    Ok(html + "</tbody></table></div></div>")
}

/// ✎ puts the row in the form above to be saved again; ✕, the Owner's alone, asks and removes it.
fn actions(row: &ManualGodownRow, role: Role) -> String {
    let item = esc(&row.item);
    let cases = row.cases.get().to_string();
    let mut html = format!(
        r#"<button class="btn sm" type="button" form="godown-form" data-set="{}" data-enter="cases" title="Edit" aria-label="Edit {item}">✎</button>"#,
        esc(&field_values(&[
            ("item", &row.item),
            ("cases", &cases),
            ("note", row.note.as_deref().unwrap_or("")),
        ]))
    );
    if allows(role, Capability::DeleteGodown) {
        let _ = write!(
            html,
            r#" <button class="btn sm danger" type="submit" form="godown-form" formnovalidate name="remove" value="{item}" title="Remove" aria-label="Remove {item}">✕</button>"#
        );
    }
    html
}
