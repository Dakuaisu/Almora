//! Shared markup pieces: KPI cards, modals, search options, notices, rupee amounts.
use std::fmt::Write as _;

use crate::gst_print::{esc, indian_digits};
use alm_core::Money;

/// KPI card markup from the HTML's kpi() (L2986–3001); ₹ values get the privacy class.
pub fn kpi(class: &str, label: &str, value: &str, sub: &str, icon: &str) -> String {
    let (class, lines) = kpi_lines(class, label, value, sub, icon);
    format!(r#"<div class="{class}">{lines}</div>"#)
}

/// A [`kpi`] card that opens the list behind its number: `title`, and the attributes of the
/// command it presses.
pub fn kpi_tap(
    class: &str,
    (label, value, sub, icon): (&str, &str, &str, &str),
    title: &str,
    opens: &str,
) -> String {
    let (class, lines) = kpi_lines(class, label, value, sub, icon);
    format!(
        r#"<button class="{class} tap" type="button" title="{}" {opens}>{lines}</button>"#,
        esc(title)
    )
}

fn kpi_lines(class: &str, label: &str, value: &str, sub: &str, icon: &str) -> (String, String) {
    let private = if value.starts_with('₹') {
        " privcard"
    } else {
        ""
    };
    (
        format!("kpi {class}{private}"),
        format!(
            r#"<div class="ic">{icon}</div><div class="label">{label}</div><div class="val">{value}</div><div class="sub">{}</div>"#,
            esc(sub)
        ),
    )
}

/// The search row over a list, sent as it is typed: `<name>_filter_live` answers with the list
/// (`<name>-list`) alone, so the box keeps its focus, its caret and a word being composed. As the
/// HTML's boxes stand in no form, Enter does nothing. The row stays open for its other controls:
/// the caller ends it with `</form>`.
pub(super) fn live_search(
    name: &str,
    [row, search]: [&str; 2],
    placeholder: &str,
    label: &str,
    query: &str,
) -> String {
    format!(
        r#"<form class="row"{row} data-action="{name}_filter" data-payload="terms" data-live="{name}_filter_live" data-target="{name}-list" data-flush><button type="submit" disabled hidden aria-hidden="true" tabindex="-1"></button><div class="search" style="{search}"><span class="si">🔍</span><input id="{name}-search" class="inp" name="q" placeholder="{placeholder}" aria-label="{label}" value="{}" autocomplete="off"></div>"#,
        esc(query)
    )
}

/// A modal as the HTML's modal() builds it (L1519–1560), delivered as `<template id="screen-modal">`
/// for the glue to show; the × button carries the Rust command that closes it.
pub fn modal(icon: &str, title: &str, close: &str, large: bool, body: &str) -> String {
    dialog(icon, title, close, large, body, "", false)
}

/// The HTML's `confirmDialog` (L7069): `title`, `message`, Cancel (the `close` command) and
/// "Yes, continue", whose button carries the attributes `yes` (its command and id). It answers
/// once: `data-once` marks every control that saves, for the glue to drop a second press while
/// the first is on its way.
pub fn confirm_dialog(title: &str, message: &str, close: &str, yes: &str) -> String {
    modal(
        "⚠️",
        title,
        close,
        false,
        &format!(
            r#"<p class="help" style="line-height:1.6">{}</p><div class="row" style="justify-content:flex-end;gap:10px"><button class="btn" type="button" data-drop data-action="{close}" data-dismiss>Cancel</button><button class="btn danger" type="button" data-once {yes}>Yes, continue</button></div>"#,
            esc(message)
        ),
    )
}

const DISCARD_QUESTION: &str = r#"<template data-discard><div class="modal" role="dialog" aria-modal="true" aria-label="Discard changes?" data-discard-question><h3>⚠️ Discard changes?</h3><div class="body"><p class="help" style="line-height:1.6">This form has changes that are not saved yet.</p><div class="row" style="justify-content:flex-end;gap:10px;margin-top:12px"><button class="btn" type="button" data-discard="no">Keep editing</button><button class="btn danger" type="button" data-discard="yes">Discard changes</button></div></div></div></template>"#;

/// A form as the HTML's `modal(..., {guard: true})` (L1536, L1573-1593): once something is
/// typed or pressed in it, Esc or the backdrop asks "Discard changes?" (glue `data-guard`).
/// `key` names the dialog, so it keeps its mark when drawn again.
pub fn guarded_modal(
    icon: &str,
    title: &str,
    close: &str,
    large: bool,
    body: &str,
    key: &str,
) -> String {
    dialog(icon, title, close, large, body, key, false)
}

/// As [`guarded_modal`], starting marked unsaved when Rust already holds changes (`data-dirty`).
pub fn guarded_modal_dirty(
    icon: &str,
    title: &str,
    close: &str,
    large: bool,
    body: &str,
    key: &str,
    dirty: bool,
) -> String {
    dialog(icon, title, close, large, body, key, dirty)
}

fn dialog(
    icon: &str,
    title: &str,
    close: &str,
    large: bool,
    body: &str,
    guard: &str,
    dirty: bool,
) -> String {
    let size = if large { " lg" } else { "" };
    let title = esc(title);
    let (guard, question) = if guard.is_empty() {
        (String::new(), "")
    } else {
        (
            format!(
                r#" data-guard="{}"{}"#,
                esc(guard),
                if dirty { " data-dirty" } else { "" }
            ),
            DISCARD_QUESTION,
        )
    };
    format!(
        r#"<template id="screen-modal"><div class="modal{size}" role="dialog" aria-modal="true" aria-label="{title}"{guard}><h3>{icon} {title}<button class="x" type="button" aria-label="Close" data-action="{close}" data-drop style="margin-left:auto">×</button></h3><div class="body">{body}</div>{question}</div></template>"#
    )
}

pub(super) fn search_popup(id: &str, subject: &str) -> String {
    let id = esc(id);
    let subject = esc(subject);
    format!(
        r#"<button class="btn sm" type="button" data-search-open aria-label="Browse {subject} suggestions" aria-controls="{id}" aria-expanded="false" aria-haspopup="listbox">Browse</button><div class="autolist" id="{id}" role="listbox" aria-label="{subject} suggestions"></div>"#
    )
}

/// A bill line's Pcs/Pkt, "—" for a product without one (L3698): the authority stores a packet
/// of one piece as no figure.
pub(super) fn pack_label(pack: u32) -> String {
    if pack > 1 {
        crate::quantity_display::indian_digits(pack.into())
    } else {
        "—".to_owned()
    }
}

/// One autocomplete option (`.autolist` row): picking it fills the named form fields and, with
/// `submit`, submits the form with that intent.
pub struct SearchOption<'a> {
    pub fill: &'a [(&'a str, &'a str)],
    pub label: &'a str,
    pub sub: &'a str,
    pub submit: Option<&'a str>,
}

fn query_escape(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// Form fields with their values as a query string, for `data-fill` and `data-set`.
pub(super) fn field_values(fields: &[(&str, &str)]) -> String {
    fields
        .iter()
        .map(|(name, value)| format!("{}={}", query_escape(name), query_escape(value)))
        .collect::<Vec<_>>()
        .join("&")
}

pub fn search_options(options: &[SearchOption<'_>]) -> String {
    let mut html = String::new();
    for option in options {
        let fill = field_values(option.fill);
        let submit = option.submit.map_or_else(String::new, |intent| {
            format!(r#" data-submit="{}""#, esc(intent))
        });
        let sub = if option.sub.is_empty() {
            String::new()
        } else {
            format!("<small>{}</small>", esc(option.sub))
        };
        let name = if option.sub.is_empty() {
            option.label.to_owned()
        } else {
            format!("{}, {}", option.label, option.sub)
        };
        let _ = write!(
            html,
            r#"<div role="option" aria-selected="false"><button type="button" tabindex="-1" aria-label="{}" data-fill="{}"{submit}><span>{}</span>{sub}</button></div>"#,
            esc(&name),
            esc(&fill),
            esc(option.label)
        );
    }
    html
}

/// Typed text that must stay exactly as entered (URLs, emails, passwords, codes): mobile
/// keyboards must not capitalise, correct or spell-check it.
macro_rules! verbatim {
    ($kind:literal) => {
        concat!(
            $kind,
            r#" autocapitalize="off" autocorrect="off" spellcheck="false""#
        )
    };
}
pub const URL_INPUT: &str = verbatim!(r#" type="url" inputmode="url""#);
pub const EMAIL_INPUT: &str = verbatim!(r#" type="email" inputmode="email""#);
pub const PASSWORD_INPUT: &str = verbatim!(r#" type="password""#);
pub const CODE_INPUT: &str = verbatim!(r#" type="text""#);
pub const DIGITS_CODE_INPUT: &str = verbatim!(r#" type="text" inputmode="numeric""#);

/// A screen the role may not open (DEC-034 wording).
pub fn denied(screen: &str) -> String {
    format!(
        r#"<div class="card" role="alert"><h3>{}</h3><p>{} is the owner's.</p></div>"#,
        crate::refusals::OWNER_ONLY,
        esc(screen)
    )
}

/// `tableWrap`'s row for a table with nothing in it (L2287).
pub fn empty_row(columns: usize, text: &str) -> String {
    format!(
        r#"<tr><td colspan="{columns}"><div class="empty"><div class="big">📭</div>{text}</div></td></tr>"#
    )
}

pub fn money_r(money: Money) -> String {
    let rounded = money.rounded_rupees();
    let sign = if rounded < 0 { "-" } else { "" };
    format!("₹{sign}{}", indian_digits(rounded.unsigned_abs()))
}

/// What an action did, for the glue to show over the page as the HTML's `toast` (L1407), in amber
/// when it `warns`.
pub fn toast(message: &str, warns: bool) -> String {
    if message.is_empty() {
        return String::new();
    }
    format!(
        r#"<template id="screen-toast" data-kind="{}">{}</template>"#,
        if warns { "warn" } else { "good" },
        esc(message)
    )
}

/// What a person must still see later: it stays at the top of every page.
pub fn notice(message: &str) -> String {
    if message.is_empty() {
        return String::new();
    }
    format!(
        r#"<div class="card no-print" role="status" style="margin-bottom:10px;border-left:3px solid var(--warn)">{}</div>"#,
        esc(message)
    )
}
