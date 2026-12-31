//! Platform handoff: generated files, desktop reveal, and WhatsApp links.
use crate::ipc::State;

use crate::{
    AppState, Trial,
    ipc::{IpcDraft, IpcId},
};

#[cfg(test)]
mod tests;

#[derive(Debug, serde::Serialize)]
#[serde(untagged)]
pub enum ShareOutput {
    Saved(String),
    File(ShareFile),
}

#[derive(Debug, serde::Serialize)]
pub struct ShareFile {
    pub name: String,
    pub mime: &'static str,
    pub bytes: Vec<u8>,
    /// What `navigator.share` is given beside the file (`waInvoice` L4776-4780), when any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

pub(crate) fn handoff(
    trial: &Trial,
    file: ShareFile,
    web_share: Option<bool>,
) -> Result<ShareOutput, String> {
    trial.updates.handed_out(trial.now_ms());
    if web_share.unwrap_or(false) && trial.rehearsal.is_none() {
        return Ok(ShareOutput::File(file));
    }
    let path = trial.save_output(&file.name, &file.bytes)?;
    // Tests check the saved file; they do not open Finder or Explorer.
    #[cfg(all(desktop, not(test)))]
    reveal(&path);
    Ok(ShareOutput::Saved(path.display().to_string()))
}

#[cfg(all(desktop, not(test)))]
pub(super) fn reveal(path: &std::path::Path) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open")
        .arg("-R")
        .arg(path)
        .spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer")
        .arg(format!("/select,{}", path.display()))
        .spawn();
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let _ = path;
}

/// Generates the bill image for sharing, or saves and reveals it on desktop.
#[tauri::command(async)]
pub fn bill_image_share(
    state: State<'_, AppState>,
    id: IpcDraft,
    web_share: Option<bool>,
) -> Result<ShareOutput, String> {
    let trial = state.lock()?;
    let id = id.value();
    let (name, bytes) = trial.bill_image_png(id)?;
    let (title, text) = trial.bill_share_words(id)?;
    handoff(
        &trial,
        ShareFile {
            name,
            mime: "image/png",
            bytes,
            title: Some(title),
            text: Some(text),
        },
        web_share,
    )
}

/// A purchase order's picture for its supplier, shared or saved as a bill's is.
#[tauri::command(async)]
pub fn po_image_share(
    state: State<'_, AppState>,
    id: IpcId,
    web_share: Option<bool>,
) -> Result<ShareOutput, String> {
    let trial = state.lock()?;
    handoff(&trial, trial.po_image_file(id.value())?, web_share)
}

/// A link too long to open whole here: its chat, and the message for the page to copy before
/// the chat opens (a browser taking the focus makes the clipboard refuse the write).
#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct LinkPaste {
    pub chat: String,
    pub text: String,
}

fn checked_link(trial: &crate::Trial, url: &str) -> Result<(), String> {
    if trial.rehearsal.is_some() {
        return Err("External links are disabled during the offline shop day.".into());
    }
    if !whatsapp_link(url) {
        return Err("Only WhatsApp links can be opened.".into());
    }
    Ok(())
}

/// On Windows a link too long for `url.dll` is split into its chat and its message; opens
/// nothing.
#[tauri::command(async)]
pub fn link_paste(state: State<'_, AppState>, url: String) -> Result<Option<LinkPaste>, String> {
    let trial = state.lock()?;
    checked_link(&trial, &url)?;
    Ok(paste_instead(&url, cfg!(target_os = "windows"))
        .map(|(chat, text)| LinkPaste { chat, text }))
}

/// Opens a WhatsApp link in the desktop browser; only wa.me links are accepted.
#[tauri::command(async)]
pub fn open_url(state: State<'_, AppState>, url: String) -> Result<(), String> {
    let trial = state.lock()?;
    checked_link(&trial, &url)?;
    #[cfg(target_os = "macos")]
    std::process::Command::new("open")
        .arg(&url)
        .spawn()
        .map_err(|e| e.to_string())?;
    #[cfg(target_os = "windows")]
    std::process::Command::new("rundll32.exe")
        .args(["url.dll,FileProtocolHandler", &url])
        .spawn()
        .map_err(|e| e.to_string())?;
    let _ = &url;
    Ok(())
}

/// The longest link opened whole on Windows: `url.dll` takes links of up to 2,083 characters
/// (Microsoft's documented limit), less a margin.
const WINDOWS_LINK_LIMIT: usize = 2_000;

/// On Windows, a `wa.me` link longer than [`WINDOWS_LINK_LIMIT`] becomes its chat alone and the
/// message to paste; `None` opens the link as it is.
pub(crate) fn paste_instead(url: &str, windows: bool) -> Option<(String, String)> {
    if !windows || url.len() <= WINDOWS_LINK_LIMIT {
        return None;
    }
    let (chat, text) = url.split_once("?text=")?;
    Some((chat.to_owned(), percent_decode(text)?))
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = text.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// A `wa.me` link whose text is `encodeURIComponent`d, as the HTML builds every one: besides
/// `%`-escapes, only the characters that function leaves as they are.
fn whatsapp_link(url: &str) -> bool {
    url.starts_with("https://wa.me/")
        && url
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b":/-._~%?=!*'()".contains(&b))
}
