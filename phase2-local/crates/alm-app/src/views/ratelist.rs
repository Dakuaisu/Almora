//! Rate List: ALM_Business_Manager.html L11295–11420 (VIEWS.ratelist, waRateList). Rows, order,
//! ticks, group toggles and the WhatsApp text come from `confirmation::rate_list`.
use std::collections::BTreeSet;
use std::fmt::Write as _;

use alm_core::confirmation::rate_list::RateListSelection;
use alm_core::confirmation::{ConfirmationFixture, ProductEntryError};
use alm_core::{BillDate, Role};

use super::{denied, money_r};
use crate::gst_print::esc;

pub fn ratelist_screen(
    fixture: &ConfirmationFixture,
    role: Role,
    selection: &mut RateListSelection,
    header: (&str, &str, &str),
    today: BillDate,
) -> Result<String, ProductEntryError> {
    let rows = match fixture.rate_list_rows(role, selection) {
        Ok(rows) => rows,
        Err(ProductEntryError::AccessDenied) => return Ok(denied("Rate List")),
        Err(error) => return Err(error),
    };
    let (ticked, total) = fixture.rate_list_count(role, selection)?;
    if total == 0 {
        return Ok(empty("No products yet — add some in Products first."));
    }
    let mut html = String::from(
        r#"<div class="card" style="margin-bottom:14px"><div class="sectit">Brands</div><div class="row" style="margin-bottom:12px;flex-wrap:wrap">"#,
    );
    let mut brands = BTreeSet::new();
    let mut probe = RateListSelection::default();
    for row in fixture.rate_list_rows(role, &mut probe)? {
        brands.insert(row.brand);
    }
    let _ = write!(
        html,
        r#"<button class="{}" type="button" data-action="rate_brand" data-q="">All Brands</button>"#,
        if selection.brands.is_empty() {
            "pill on"
        } else {
            "pill"
        }
    );
    for brand in &brands {
        let on = if selection.brands.contains(brand) {
            "pill on"
        } else {
            "pill"
        };
        let _ = write!(
            html,
            r#"<button class="{on}" type="button" data-action="rate_brand" data-q="{0}" aria-label="Filter {0}">{0}</button>"#,
            esc(brand)
        );
    }
    let _ = write!(
        html,
        r#"</div><div class="row" style="margin-bottom:10px"><form class="search" style="flex:1;min-width:180px" data-action="rate_search" data-payload="terms" data-live="rate_search_live" data-target="rate-picker" data-flush><span class="si">🔍</span><input id="rate-search" class="inp" name="q" placeholder="Search item or brand…" aria-label="Search rate list" value="{}" autocomplete="off"></form><button class="btn sm" type="button" data-action="rate_shown" data-q="on">✓ Select shown</button><button class="btn sm" type="button" data-action="rate_shown" data-q="off">✕ Clear shown</button><span style="font-weight:700;white-space:nowrap"><span class="{}">{ticked}</span> of {total} selected</span></div>"#,
        esc(&selection.query),
        if ticked > 0 { "pos" } else { "neg" },
    );
    html += &picker(&rows, &selection.query);
    html += "</div>";
    // `renderPreview` (L11475): the list as it is printed, by the ticks alone.
    html += &match fixture.rate_list_html(role, selection, header, today)? {
        Some(list) => format!(r#"<div class="card" id="rlmount">{list}</div>"#),
        None => empty("Nothing selected — tick some items above to build the rate list."),
    };
    Ok(html)
}

fn empty(text: &str) -> String {
    format!(r#"<div class="card"><div class="empty"><div class="big">🏷️</div>{text}</div></div>"#)
}

/// The ticks list (`renderPicker`), replaced alone as the search is typed.
pub fn rate_picker(
    fixture: &ConfirmationFixture,
    role: Role,
    selection: &mut RateListSelection,
) -> Result<String, ProductEntryError> {
    let rows = fixture.rate_list_rows(role, selection)?;
    Ok(picker(&rows, &selection.query))
}

/// Named by its search alone (`data-list`), so ticking an item or a brand keeps its place.
fn picker(rows: &[alm_core::confirmation::rate_list::RateListRow], query: &str) -> String {
    let mut html = format!(
        r#"<div id="rate-picker" style="max-height:330px;overflow:auto;border:1px solid var(--line);border-radius:var(--radius)" data-list="{}">"#,
        esc(query)
    );
    if rows.is_empty() {
        html += r#"<div class="empty" style="padding:26px">No items match</div>"#;
    }
    let mut groups: Vec<(&str, Vec<&alm_core::confirmation::rate_list::RateListRow>)> = Vec::new();
    for row in rows {
        match groups.iter_mut().find(|(brand, _)| *brand == row.brand) {
            Some((_, members)) => members.push(row),
            None => groups.push((&row.brand, vec![row])),
        }
    }
    for (brand, members) in &groups {
        let on = members.iter().filter(|row| row.selected).count();
        let _ = write!(
            html,
            r#"<div class="row" style="justify-content:space-between;padding:7px 10px;background:var(--bg2);border-bottom:1px solid var(--line);position:sticky;top:0"><b>{0}</b><span class="row" style="gap:8px"><span class="muted" style="font-size:12px">{on} / {1}</span><button class="btn sm" type="button" data-action="rate_group" data-q="{0}">{2}</button></span></div>"#,
            esc(brand),
            members.len(),
            if on == members.len() {
                "Clear all"
            } else {
                "Select all"
            }
        );
        for row in members {
            let _ = write!(
                html,
                r#"<div class="row" style="display:flex;align-items:center;gap:10px;padding:6px 11px;border-bottom:1px solid var(--line2){}"><button class="btn sm" type="button" data-action="rate_toggle" data-id="{}" aria-pressed="{}" aria-label="Tick {}">{}</button><span style="flex:1">{}</span><span class="muted" style="font-size:12px;min-width:82px;text-align:right">{}</span><b style="min-width:74px;text-align:right">{}</b></div>"#,
                if row.selected {
                    ";background:var(--good-bg)"
                } else {
                    ""
                },
                row.product,
                row.selected,
                esc(&row.item),
                if row.selected { "☑" } else { "☐" },
                esc(&row.item),
                // `((p.packSize || "") + " " + (p.uom || "")).trim() || "—"`.
                esc(if row.pack.is_empty() {
                    "—"
                } else {
                    &row.pack
                }),
                money_r(row.rate)
            );
        }
    }
    html += "</div>";
    html
}
