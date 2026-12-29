//! The Data Safety card and the activity log, read from the authority's rows and this device's
//! own sync entries. DEC-038 removed the HTML's Cloud Sync, Google Sheets, backup folder and
//! Clear All controls.
use crate::gst_print::esc;

pub fn data_safety_card() -> String {
    let dot = r#"<span style="display:inline-block;width:9px;height:9px;border-radius:50%;margin-right:9px;vertical-align:middle;background:var(--good)"></span>"#;
    format!(
        r#"<div class="card" style="margin-bottom:14px"><div class="sectit">🛟 Data Safety — your data is saved in multiple places</div><div style="display:grid;gap:8px;font-size:13px"><div>{dot}This device — the app's own database (drafts, waiting actions and the shop's data) <b class="pos">✓ active</b></div><div>{dot}Full backups in this app's data folder <b class="pos">✓ available</b></div></div></div>"#
    )
}

/// The action log (`logAct`): the authority's rows and this device's sync entries, newest first, the last 200 (Owner only, OPEN-004).
pub fn activity_card(
    role: alm_core::Role,
    rows: &[alm_core::projection::book::ActivityRow],
    utc_offset_minutes: i32,
) -> String {
    use std::fmt::Write as _;
    if role != alm_core::Role::Owner {
        return r#"<div class="card" style="margin-bottom:14px"><div class="sectit">🕒 Activity Log</div><div class="help">Only the owner can do this.</div></div>"#.into();
    }
    let shown: Vec<_> = rows.iter().rev().take(200).collect();
    let mut html = format!(
        r#"<div class="card" style="margin-bottom:14px"><div class="sectit">🕒 Activity Log</div><div class="help" style="margin-bottom:8px">Last {} recorded actions (bills, payments, goods received, adjustments, sync…). Newest first — this log is permanent; the server records each action with the device and account it came from, and sync entries come from this device.</div><div class="tbl-wrap" style="max-height:40vh"><table aria-label="Activity log"><thead><tr><th>When</th><th>Device</th><th>Action</th><th>Details</th></tr></thead><tbody>"#,
        shown.len()
    );
    if shown.is_empty() {
        html += r#"<tr><td colspan="4"><div class="empty">No actions logged yet</div></td></tr>"#;
    }
    for row in shown {
        let when = alm_core::projection::activity_time(row.at_ms, utc_offset_minutes);
        let _ = write!(
            html,
            r#"<tr><td class="muted">{}</td><td class="muted" title="account {}">{}</td><td>{}</td><td>{}</td></tr>"#,
            esc(&when),
            esc(&row.account),
            esc(&row.device),
            esc(&row.kind),
            esc(&row.message())
        );
    }
    html + "</tbody></table></div></div>"
}
