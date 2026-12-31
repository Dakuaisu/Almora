//! Backup & Restore section of Settings: ALM_Business_Manager.html L9273–9330.
use std::fmt::Write as _;

use alm_core::Money;
use alm_core::confirmation::filled::ShopTotals;
use alm_core::projection::book::indian_number;

use super::money_r;
use crate::gst_print::{esc, indian_digits};

/// What the Owner types before a server is filled.
pub const FILL_WORD: &str = "FILL";

/// The card of an empty server; the HTML kept the shop on the device and had none.
pub enum FillView<'a> {
    /// The backups it can be filled from: what the button sends, and what the file is called.
    Offer(Vec<(String, String)>),
    Review(FillReview<'a>),
}

pub struct FillReview<'a> {
    pub name: &'a str,
    /// When the device last had the shop's data as the file holds it.
    pub made: Option<&'a str>,
    pub other_server: bool,
    pub file: &'a ShopTotals,
    pub stage: FillStage<'a>,
}

pub enum FillStage<'a> {
    Asked,
    /// The server took it, and this device waits for its rows.
    Taken,
    /// The server's figures, and the first place where its rows are not the file's.
    Compared(&'a ShopTotals, Option<&'a str>),
}

/// Counts read back from a restored archive (no amounts).
pub struct RestoredSummary {
    pub products: usize,
    pub customers: usize,
    pub sales: usize,
    pub receipts: usize,
    pub gst_bills: usize,
    pub reorder_default: u32,
    pub profile_version: u64,
    pub gstin: String,
}

pub fn backup_section(
    backups: &[(String, u64)],
    restored: Option<(&str, &RestoredSummary)>,
) -> String {
    let mut html = String::from(
        r#"<div class="card" style="margin-bottom:14px"><div class="sectit">💾 Backup &amp; Restore</div><div class="help">A full backup holds every record, standalone GST bill and shared setting. Backups stay on this device only until sign-out; use Save a copy to keep one and Choose a backup file… to bring a saved copy back. Restoring checks the backup at a fresh place first, so a bad file cannot damage your data; a good one replaces the shop settings only, and the shop's data is loaded again from the server, which keeps its bills, payments and stock. Only an empty server can be filled from a full backup, in the app on a computer.</div><div class="row" style="margin:10px 0;gap:8px"><button class="btn primary" type="button" data-once data-action="backup_create">⬇ Full Backup (.json)</button><button class="btn" type="button" data-action="file_pick" data-q="backup">📂 Choose a backup file…</button></div><div class="tbl-wrap"><table><thead><tr><th>Backup</th><th class="num">Size</th><th class="num">Actions</th></tr></thead><tbody>"#,
    );
    if backups.is_empty() {
        html += r#"<tr><td colspan="3"><div class="empty">No backups yet</div></td></tr>"#;
    }
    for (name, size) in backups {
        let _ = write!(
            html,
            r#"<tr><td>{0}</td><td class="num">{1} bytes</td><td class="num"><button class="btn sm" type="button" data-action="share_file" data-command="backup_share" data-q="{0}" data-save="1" aria-label="Share or save {0}">📤 Save a copy</button> <details style="display:inline-block"><summary class="btn sm">⬆ Restore</summary><button class="btn sm danger" type="button" data-once data-action="backup_restore" data-q="{0}" aria-label="Restore {0}">Restore this backup</button></details></td></tr>"#,
            esc(name),
            indian_digits(*size)
        );
    }
    html += "</tbody></table></div>";
    if let Some((name, s)) = restored {
        let _ = write!(
            html,
            r#"<div class="card" style="margin-top:10px;border-left:3px solid var(--good)"><b>Restored archive: {}</b><div class="help">{} products · {} customers · {} sales · {} receipts · {} GST bills · default reorder {} · profile v{} {}</div><div class="help">Settings replaced from this backup; the shop's data loaded again from the server.</div></div>"#,
            esc(name),
            s.products,
            s.customers,
            s.sales,
            s.receipts,
            s.gst_bills,
            s.reorder_default,
            s.profile_version,
            esc(&s.gstin)
        );
    }
    html + r#"<div class="row" style="margin-top:12px;gap:8px"><button class="btn" type="button" data-action="share_file" data-command="export_file" data-q="xls" data-saved="Excel exported ✓">📊 Export Excel (.xls)</button><button class="btn" type="button" data-action="share_file" data-command="export_file" data-q="csv" data-saved="Sales CSV downloaded ✓">⬇ Sales CSV</button></div></div>"#
}

pub fn fill_card(view: &FillView<'_>) -> String {
    let body = match view {
        FillView::Offer(files) => offer(files),
        FillView::Review(review) => reviewed(review),
    };
    format!(
        r#"<div class="card" style="margin-bottom:14px;border-left:3px solid var(--warn)">{body}</div>"#
    )
}

fn offer(files: &[(String, String)]) -> String {
    let mut html = String::from(
        r#"<div class="sectit">🛟 The server holds no shop data</div><div class="help">If the shop's data was lost, a full backup brings it back with its numbers: bills, payments, stock, customers, purchases, GST invoices and the rest. Take the newest one. You see what it holds before anything is sent.</div>"#,
    );
    if files.is_empty() {
        html += r#"<div class="empty">No backup is on this device: press Choose a backup file… above</div>"#;
        return html;
    }
    html += r#"<div class="tbl-wrap" style="margin-top:10px"><table><tbody>"#;
    for (sent, name) in files {
        let _ = write!(
            html,
            r#"<tr><td>{1}</td><td class="num"><button class="btn sm" type="button" data-action="backup_fill_open" data-q="{0}" aria-label="Fill the empty server from {1}">Fill the empty server from this file</button></td></tr>"#,
            esc(sent),
            esc(name)
        );
    }
    html + "</tbody></table></div>"
}

fn reviewed(review: &FillReview<'_>) -> String {
    let (title, server) = match &review.stage {
        FillStage::Asked => ("Fill the empty server from", None),
        FillStage::Taken => ("The server took", None),
        FillStage::Compared(server, _) => ("The server took", Some(*server)),
    };
    let mut html = format!(
        r#"<div class="sectit">🛟 {title} {}</div>"#,
        esc(review.name)
    );
    if let Some(made) = review.made {
        let _ = write!(
            html,
            r#"<div>The shop as it was on <b>{}</b>.</div>"#,
            esc(made)
        );
    }
    if review.other_server {
        html += r#"<div class="help">The file was made with another server address than this one.</div>"#;
    }
    html += &totals_table(review.file, server);
    html += &match &review.stage {
        FillStage::Asked => format!(
            r#"<div class="help">Everything in the file goes on the server in one step; what was saved after that time is not in it. It can take some minutes: keep the app open. Every device then loads the shop again.</div><form data-action="backup_fill" data-payload="terms" style="margin-top:10px"><div class="field"><label>Type {FILL_WORD} to confirm <input class="inp" id="fill-word" name="word"{} autocomplete="off"></label></div><div class="row" style="gap:8px"><button class="btn danger" data-once type="submit">Fill the empty server</button><button class="btn" type="button" data-drop data-action="backup_fill_close">Cancel</button></div></form>"#,
            super::CODE_INPUT
        ),
        FillStage::Taken => r#"<div class="help" role="status">This device compares the server with the file once it has loaded the shop. It is tried again by itself.</div>"#.to_owned(),
        FillStage::Compared(_, place) => {
            let said = match place {
                None => r#"<div class="help pos" role="status">Every row of the server is the file's ✓</div>"#.to_owned(),
                Some(place) => format!(
                    r#"<div class="help neg" role="status">The server's rows are not the file's at {}. If something was saved since, that is why; if not, have it checked before the shop goes on.</div>"#,
                    esc(place)
                ),
            };
            said + r#"<div class="row" style="margin-top:10px"><button class="btn" type="button" data-drop data-action="backup_fill_close">Close</button></div>"#
        }
    };
    html
}

/// The file's figures, with the server's beside them once they are known.
fn totals_table(file: &ShopTotals, server: Option<&ShopTotals>) -> String {
    let count = |n: usize| esc(&indian_digits(n as u64));
    let rupees = |money: Money| format!(r#"<span class="priv">{}</span>"#, money_r(money));
    let figures = |t: &ShopTotals| {
        [
            ("Bills", count(t.bills)),
            ("Cancelled bills", count(t.cancelled)),
            ("Sales", rupees(t.sales)),
            ("Receivables", rupees(t.receivable)),
            ("Products", count(t.products)),
            ("Customers", count(t.customers)),
            ("Pieces in stock", indian_number(t.stock_pieces)),
            (
                "Stock value",
                t.stock_value.map_or_else(|| "not known".into(), rupees),
            ),
        ]
    };
    let held = server.map(figures);
    let mut html = String::from(
        r#"<div class="tbl-wrap" style="margin:10px 0"><table aria-label="What the file holds"><thead><tr><th></th><th class="num">File</th>"#,
    );
    if held.is_some() {
        html += r#"<th class="num">Server</th>"#;
    }
    html += "</tr></thead><tbody>";
    for (index, (label, figure)) in figures(file).into_iter().enumerate() {
        let _ = write!(html, r#"<tr><td>{label}</td><td class="num">{figure}</td>"#);
        if let Some(held) = &held {
            let _ = write!(html, r#"<td class="num">{}</td>"#, held[index].1);
        }
        html += "</tr>";
    }
    html + "</tbody></table></div>"
}
