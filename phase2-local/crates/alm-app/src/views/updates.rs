//! The app's own version in Settings (DEC-045), and the page while a new one is installed. The
//! HTML app has neither: it was a page of a website.
use std::fmt::Write as _;

use crate::gst_print::esc;

pub struct UpdateView {
    pub version: String,
    /// Missing in a build that does not update itself.
    pub state: Option<UpdateState>,
}

pub struct UpdateState {
    /// When the newest release was last read.
    pub checked: Option<String>,
    /// When the last try failed, and why with what to do.
    pub failed: Option<(String, &'static str)>,
    pub offer: Option<UpdateOffer>,
}

pub struct UpdateOffer {
    pub version: String,
    /// The release's notes, as they were written.
    pub notes: String,
    /// Its file is on this device, whole and signed.
    pub ready: bool,
}

/// The version, the last check and the version that waits; for both roles.
pub fn update_card(view: &UpdateView) -> String {
    let mut html = format!(
        r#"<div class="card" style="margin-bottom:14px"><div class="sectit">⬆️ App version</div><div>This is version <b>{}</b>.</div>"#,
        esc(&view.version)
    );
    let Some(state) = &view.state else {
        return html
            + r#"<div class="help">This copy of the app does not update itself: it has no key to check a new version with. A new version is installed by hand.</div></div>"#;
    };
    let _ = write!(
        html,
        r#"<div class="help">New versions are looked for when the app opens and once a day. Last check: {}.</div>"#,
        esc(state.checked.as_deref().unwrap_or("not yet"))
    );
    if let Some((at, why)) = &state.failed {
        let _ = write!(
            html,
            r#"<div class="help neg" role="status">The last try ({}) failed. {}</div>"#,
            esc(at),
            esc(why)
        );
    }
    if let Some(offer) = &state.offer {
        let _ = write!(
            html,
            r#"<div class="sectit" style="margin-top:10px">Version {}</div><div style="white-space:pre-wrap;overflow-wrap:anywhere;font-size:13px">{}</div><div class="help">{}</div>"#,
            esc(&offer.version),
            esc(&offer.notes),
            if offer.ready {
                "It is on this device, and is installed when the app is next opened, or on Update now."
            } else {
                "It is not on this device yet: it is downloaded in the background."
            }
        );
    }
    html += r#"<div class="row" style="gap:8px;margin-top:10px"><button class="btn" type="button" data-action="update_check">Check now</button>"#;
    if state.offer.as_ref().is_some_and(|offer| offer.ready) {
        html += r#"<button class="btn primary" type="button" data-typed data-action="update_now">Update now</button>"#;
    }
    html + "</div></div>"
}

/// The sidebar's line about the version that waits, which leads to its notes.
pub fn update_line(version: &str) -> String {
    format!(
        r#"<button type="button" class="navitem" data-drop data-action="screen" data-tab="settings" style="font-size:12px"><span class="ic">⬆️</span><span>Version {} is ready</span></button>"#,
        esc(version)
    )
}

/// The page while `version` is installed, which begins once the page shows it. It has no way to
/// a screen, so no work is begun that the install would end. On a computer the release is asked
/// for first, and a person who cannot wait goes on without it.
pub fn installing_screen(version: &str, tablet: bool) -> String {
    let (what, skip) = if tablet {
        (
            "Android closes the app for it: open the app again after a moment. If Android asks, choose to update. If nothing happens, close the app and open it again.",
            "",
        )
    } else {
        (
            "The app closes and opens again by itself.",
            r#"<div class="row" style="margin-top:10px"><button class="btn" type="button" data-action="install" data-command="update_done" data-q="later">Go on without updating</button></div>"#,
        )
    };
    format!(
        r#"<template id="screen-nav" data-title="Update" data-subtitle="" data-tab=""></template><div class="card" role="status" data-busy><div class="sectit">⬆️ Installing version {}…</div><div class="help">{what}</div>{skip}</div><template id="screen-next" data-action="install" data-command="update_open"></template>"#,
        esc(version)
    )
}

#[cfg(test)]
mod tests {
    use super::{UpdateOffer, UpdateState, UpdateView, update_card};

    fn card(state: Option<UpdateState>) -> String {
        update_card(&UpdateView {
            version: "0.1.0".into(),
            state,
        })
    }

    #[test]
    fn a_build_without_a_key_says_so_and_offers_nothing() {
        let card = card(None);
        assert!(card.contains("version <b>0.1.0</b>") && card.contains("does not update itself"));
        assert!(!card.contains("<button"));
    }

    #[test]
    fn notes_are_plain_text_and_only_a_downloaded_version_can_be_installed() {
        let state = |ready| {
            Some(UpdateState {
                checked: None,
                failed: Some(("30/04, 3:30 pm".into(), "Why.")),
                offer: Some(UpdateOffer {
                    version: "0.2.0".into(),
                    notes: "New: <b>bold</b>\n<script>x</script> & more".into(),
                    ready,
                }),
            })
        };
        let waiting = card(state(false));
        assert!(waiting.contains("New: &lt;b&gt;bold&lt;/b&gt;\n&lt;script&gt;x"));
        assert!(!waiting.contains("<script") && !waiting.contains("Update now</button>"));
        assert!(waiting.contains("The last try (30/04, 3:30 pm) failed. Why."));
        assert!(waiting.contains("Last check: not yet."));
        assert!(card(state(true)).contains(r#"data-typed data-action="update_now">Update now<"#));
    }
}
