//! Godown: ALM_Business_Manager.html L10927–11110 (VIEWS.godown manual list). The list, filter
//! and case total come from `manual_godown_list`; it never reads or changes billing stock.
use std::fmt::Write as _;

use alm_core::Role;
use alm_core::confirmation::{ConfirmationFixture, ManualGodownError};

use super::denied;
use super::widgets::{live_search, search_popup};
use crate::gst_print::{esc, indian_digits};

pub fn godown_screen(
    fixture: &ConfirmationFixture,
    role: Role,
    query: &str,
) -> Result<String, ManualGodownError> {
    let list = match godown_list(fixture, role, query) {
        Ok(list) => list,
        Err(ManualGodownError::AccessDenied) => return Ok(denied("Godown")),
        Err(error) => return Err(error),
    };
    let html = format!(
        r#"<div class="card" style="margin-bottom:14px"><div class="sectit">Add / update item</div><div class="help" style="margin-bottom:10px">Manual list — just so you always know what's lying in the godown. It is NOT connected to billing stock; update it whenever goods move in or out.</div><form data-action="godown_save" data-payload="terms" style="display:grid;grid-template-columns:2fr .8fr 1.4fr auto;gap:8px;align-items:end"><div class="autobox"><label>Item <input class="inp" role="combobox" aria-autocomplete="list" aria-expanded="false" aria-controls="godown-item-list" name="item" data-search="godown_item_search" autocomplete="off" placeholder="Item…" required></label>{}</div><div><label>Qty (cases) <input class="inp num" name="cases" placeholder="cases" inputmode="numeric" required></label></div><div><label>Note <input class="inp" name="note" placeholder="note (optional, e.g. back rack)"></label></div><button class="btn primary" data-once type="submit">＋ Save</button></form></div>"#,
        search_popup("godown-item-list", "Item")
    );
    let search = live_search(
        "godown",
        [r#" style="margin-bottom:12px""#, "flex:1"],
        "Search godown…",
        "Search godown",
        query,
    );
    Ok(html + &search + "</form>" + &list)
}

/// The list and its totals alone, drawn again as the search is typed.
pub fn godown_list(
    fixture: &ConfirmationFixture,
    role: Role,
    query: &str,
) -> Result<String, ManualGodownError> {
    let list = fixture.manual_godown_list(role, query)?;
    let mut html = format!(
        r#"<div class="card" id="godown-list"><div class="row" style="justify-content:space-between"><div class="sectit" style="margin:0">In the godown</div><span class="muted">{} items · {} cases</span></div><div class="tbl-wrap" data-list="{}"><table><thead><tr><th>Item</th><th class="num">Qty (cases)</th><th>Note</th></tr></thead><tbody>"#,
        list.rows.len(),
        indian_digits(list.total_cases),
        esc(query)
    );
    if list.rows.is_empty() {
        html += r#"<tr><td colspan="3"><div class="empty">🏪<br>Nothing in the godown list yet</div></td></tr>"#;
    }
    for row in &list.rows {
        let _ = write!(
            html,
            r#"<tr><td><b>{}</b></td><td class="num" style="font-weight:800">{}</td><td class="muted">{}</td></tr>"#,
            esc(&row.item),
            indian_digits(u64::from(row.cases.get())),
            esc(row.note.as_deref().unwrap_or(""))
        );
    }
    Ok(html + "</tbody></table></div></div>")
}
