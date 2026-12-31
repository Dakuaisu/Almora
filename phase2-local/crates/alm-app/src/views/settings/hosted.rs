//! The Data Safety card and the activity log, read from the authority's rows and this device's
//! own sync entries. DEC-038 removed the HTML's Cloud Sync, Google Sheets and Clear All controls.
use crate::gst_print::esc;

/// The backup folder of this device's Owner.
pub struct FolderView {
    pub folder: Option<String>,
    pub saved_at: Option<String>,
    /// When the last try failed, and why with what to do.
    pub failed: Option<(String, &'static str)>,
}

fn dot(on: bool) -> String {
    let color = if on { "good" } else { "mut2" };
    format!(
        r#"<span style="display:inline-block;width:9px;height:9px;border-radius:50%;margin-right:9px;vertical-align:middle;background:var(--{color})"></span>"#
    )
}

/// `folder` is there for the Owner on a computer; without it the card says nothing of one.
pub fn data_safety_card(folder: Option<&FolderView>) -> String {
    let on = dot(true);
    let (row, below) = folder.map_or_else(Default::default, |view| {
        (folder_row(view), folder_controls(view))
    });
    format!(
        r#"<div class="card" style="margin-bottom:14px"><div class="sectit">🛟 Data Safety — your data is saved in multiple places</div><div style="display:grid;gap:8px;font-size:13px"><div>{on}This device — the app's own database (drafts, waiting actions and the shop's data) <b class="pos">✓ active</b></div><div>{on}Full backups in this app's data folder <b class="pos">✓ available</b></div>{row}</div>{below}</div>"#
    )
}

fn folder_row(view: &FolderView) -> String {
    let (class, text) = match &view.folder {
        Some(folder) if view.failed.is_none() => ("pos", format!("{} ✓", esc(folder))),
        Some(folder) => ("neg", format!("{} (last try failed)", esc(folder))),
        None => ("muted", "not set yet".to_owned()),
    };
    format!(
        r#"<div>{}Auto-save to a folder on disk — <b class="{class}" style="overflow-wrap:anywhere">{text}</b></div>"#,
        dot(class == "pos")
    )
}

fn folder_controls(view: &FolderView) -> String {
    let choose = if view.folder.is_some() {
        "📁 Change Backup Folder"
    } else {
        "📁 Connect Backup Folder"
    };
    let mut html = format!(
        r#"<p class="help" style="margin:10px 0"><b>Strongest protection:</b> connect a backup folder on another disk or a synced drive (OneDrive / Google Drive), so your data also survives the loss of this computer. While the app is open and you are signed in, it writes everything this device holds to a real <code>ALM_data.json</code> file there a few minutes after a change, and a dated copy each day; the newest 30 are kept.</p><p class="help" style="margin:10px 0">The files show your costs and profit to whoever opens the folder, and they stay there after you sign out.</p><div class="row" style="gap:8px"><button class="btn primary" type="button" data-action="file_pick" data-command="folder_choose">{choose}</button>"#
    );
    if view.folder.is_some() {
        html += r#"<button class="btn" type="button" data-once data-action="folder_save">Save to Folder Now</button><button class="btn" type="button" data-once data-action="folder_stop">Stop Folder Backup</button>"#;
    }
    html += "</div>";
    if let Some(at) = &view.saved_at {
        html += &format!(
            r#"<div class="help" style="margin-top:6px">Last folder backup: {}</div>"#,
            esc(at)
        );
    }
    if let Some((at, why)) = &view.failed {
        html += &format!(
            r#"<div class="help neg" role="status" style="margin-top:6px">The last try ({}) failed. {}</div>"#,
            esc(at),
            esc(why)
        );
    }
    html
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

#[cfg(test)]
mod tests {
    use super::{FolderView, data_safety_card};

    #[test]
    fn a_tablet_has_no_button_and_no_promise_of_a_folder() {
        let card = data_safety_card(None);
        assert!(card.contains("🛟 Data Safety"));
        for word in ["<button", "Folder", "folder on disk", "ALM_data.json"] {
            assert!(!card.contains(word), "{word}");
        }
    }

    #[test]
    fn the_folders_name_is_escaped() {
        let card = data_safety_card(Some(&FolderView {
            folder: Some("/shop/<b>A & B".into()),
            saved_at: None,
            failed: None,
        }));
        assert!(card.contains("/shop/&lt;b&gt;A &amp; B ✓"));
        assert!(!card.contains("<b>A"));
    }
}
