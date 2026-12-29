use std::sync::Mutex;

use tauri::ipc::{InvokeResponseBody, IpcResponse};

use super::{ShareFile, ShareOutput, bill_image_share, po_image_share};
use crate::{
    Trial,
    billing_tests::{day, posted},
    ipc::{IpcDraft, IpcId, State},
    outputs::export::export_file,
    screen_tests::Root,
};

fn draft() -> IpcDraft {
    InvokeResponseBody::Json(r#""1""#.into())
        .deserialize()
        .unwrap()
}

fn owner(root: &Root) -> Mutex<Trial> {
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    crate::second_audit_tests::synthetic_shop(&mut trial);
    posted(&mut trial.authority);
    trial.refresh().unwrap();
    Mutex::new(trial)
}

#[test]
fn image_command_returns_owner_generated_png_bytes_without_saving() {
    let root = Root::new("share-owner-image");
    let state = owner(&root);
    let output = bill_image_share(
        State::for_test(&state, "bill_image_share").unwrap(),
        draft(),
        Some(true),
    )
    .unwrap();
    #[derive(serde::Deserialize)]
    struct ReceivedFile {
        name: String,
        mime: String,
        bytes: Vec<u8>,
        title: String,
        text: String,
    }
    let file: ReceivedFile = output.body().unwrap().deserialize().unwrap();
    assert_eq!(
        (file.name.as_str(), file.mime.as_str()),
        ("Estimate-1.png", "image/png")
    );
    // waInvoice's navigator.share title and text (L4776-4780).
    assert_eq!(
        (file.title.as_str(), file.text.as_str()),
        ("Estimate #1", "ALM Enterprises (synthetic) — Estimate #1")
    );
    assert_eq!(&file.bytes[..8], b"\x89PNG\r\n\x1a\n");
    assert!(!state.lock().unwrap().outputs.join(file.name).exists());
}

#[test]
fn export_command_returns_each_generated_file_with_its_mime() {
    let root = Root::new("share-owner-export");
    let state = owner(&root);
    for (kind, suffix, expected_mime) in [
        ("csv", ".csv", "text/csv"),
        ("xls", ".xls", "application/vnd.ms-excel"),
    ] {
        let output = export_file(
            State::for_test(&state, "export_file").unwrap(),
            kind.into(),
            Some(true),
        )
        .unwrap();
        let ShareOutput::File(ShareFile {
            name, mime, bytes, ..
        }) = output
        else {
            panic!("expected generated file")
        };
        assert!(name.ends_with(suffix));
        assert_eq!(mime, expected_mime);
        assert!(!bytes.is_empty());
        assert!(!state.lock().unwrap().outputs.join(name).exists());
    }
}

/// DEC-034: a Manager shares bill images; exports stay the Owner's even after Owner access.
#[test]
fn generated_file_commands_deny_a_manager_exports_even_after_owner_access() {
    let root = Root::new("share-manager");
    let state = owner(&root);
    assert!(
        bill_image_share(
            State::for_test(&state, "bill_image_share").unwrap(),
            draft(),
            Some(true),
        )
        .is_ok()
    );
    state.lock().unwrap().set_owner(false).unwrap();
    assert!(
        bill_image_share(
            State::for_test(&state, "bill_image_share").unwrap(),
            draft(),
            Some(true),
        )
        .is_ok()
    );
    for mode in [Some(true), Some(false), None] {
        assert!(
            export_file(
                State::for_test(&state, "export_file").unwrap(),
                "csv".into(),
                mode,
            )
            .is_err()
        );
    }
}

/// The desktop save path (Windows without Web Share; also macOS): the PNG is written to the
/// app's output folder under its data folder and the saved path is returned.
#[test]
fn image_command_without_web_share_saves_the_png_in_the_output_folder_and_returns_its_path() {
    let root = Root::new("share-owner-save");
    let state = owner(&root);
    for web_share in [Some(false), None] {
        let output = bill_image_share(
            State::for_test(&state, "bill_image_share").unwrap(),
            draft(),
            web_share,
        )
        .unwrap();
        let ShareOutput::Saved(saved) = output else {
            panic!("expected a saved file")
        };
        let path = std::path::PathBuf::from(&saved);
        let outputs = state.lock().unwrap().outputs.clone();
        assert!(path.is_absolute(), "{saved}");
        assert_eq!(path.parent(), Some(outputs.as_path()));
        assert!(outputs.starts_with(&root.0));
        assert_eq!(path.file_name().unwrap(), "Estimate-1.png");
        assert_eq!(&std::fs::read(&path).unwrap()[..8], b"\x89PNG\r\n\x1a\n");
        #[cfg(target_os = "windows")]
        {
            assert!(saved.contains('\\') && !saved.contains('/'), "{saved}");
            assert!(
                saved.as_bytes()[1] == b':' || saved.starts_with(r"\\"),
                "{saved}"
            );
        }
    }
}

/// E6: the order's picture is handed to the page to share, or saved, as a bill's is; the
/// Owner's alone (DEC-034).
#[test]
fn an_orders_picture_is_shared_or_saved_for_the_owner_alone() {
    let root = Root::new("share-order");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.po_new("purchases").unwrap();
    let line = [("item_0", "Synthetic Soda"), ("ordered_0", "10")];
    let line = (line.iter()).map(|(name, text)| ((*name).to_owned(), (*text).to_owned()));
    trial.po_form_submit(line.collect()).unwrap();
    trial
        .po_form_save_as("Synthetic Depot", "2025-04-30", "")
        .unwrap();
    let state = Mutex::new(trial);
    let share = |web_share| {
        let id: IpcId = InvokeResponseBody::Json(r#""1""#.into())
            .deserialize()
            .unwrap();
        let state = State::for_test(&state, "po_image_share").unwrap();
        po_image_share(state, id, web_share)
    };
    let Ok(ShareOutput::File(file)) = share(Some(true)) else {
        panic!("expected the file")
    };
    assert_eq!(
        (file.name.as_str(), file.mime),
        ("Order-PO-001.png", "image/png")
    );
    let saved = state.lock().unwrap().outputs.join("Order-PO-001.png");
    assert!(!saved.exists());
    for web_share in [Some(false), None] {
        let Ok(ShareOutput::Saved(path)) = share(web_share) else {
            panic!("expected a saved file")
        };
        assert_eq!(std::path::Path::new(&path), saved);
        assert_eq!(std::fs::read(&saved).unwrap(), file.bytes);
        std::fs::remove_file(&saved).unwrap();
    }
    state.lock().unwrap().set_owner(false).unwrap();
    for web_share in [Some(true), Some(false), None] {
        assert!(share(web_share).is_err());
    }
    assert!(!saved.exists());
}

#[test]
fn whatsapp_handoff_accepts_an_encoded_link() {
    assert!(super::whatsapp_link(
        "https://wa.me/?text=Order%20request%20%26%20thanks"
    ));
    assert!(!super::whatsapp_link("https://wa.me/?text=Order request"));
    // encodeURIComponent leaves `*`, `!`, `'`, `(` and `)` as they are; the Rate List and
    // reminder texts start with `*` (bold).
    assert!(super::whatsapp_link(
        "https://wa.me/919876543210?text=*Rate%20List*%20(1)!'"
    ));
    assert!(!super::whatsapp_link("https://wa.me/?text=a\"b"));
    assert!(!super::whatsapp_link("https://wa.me/?text=a&b"));
    assert!(!super::whatsapp_link("https://wa.me.example.test/"));
    assert!(!super::whatsapp_link("http://wa.me/"));
    assert!(!super::whatsapp_link("https://example.test/"));
}

#[test]
fn a_link_too_long_for_windows_opens_the_chat_and_hands_back_the_message() {
    use super::paste_instead;
    let short = "https://wa.me/919876543210?text=Dear%20A%20%26%20B";
    assert_eq!(paste_instead(short, true), None);
    let text = format!("*Rate List*\n{}", "Synthetic Lime — ₹120.5\n".repeat(60));
    let mut long = String::from("https://wa.me/?text=");
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            long.push(char::from(byte));
        } else {
            long.push_str(&format!("%{byte:02X}"));
        }
    }
    assert!(long.len() > 2_083);
    assert_eq!(
        paste_instead(&long, true),
        Some(("https://wa.me/".to_owned(), text.clone()))
    );
    let to_chat = long.replacen("wa.me/?", "wa.me/919876543210?", 1);
    assert_eq!(
        paste_instead(&to_chat, true),
        Some(("https://wa.me/919876543210".to_owned(), text))
    );
    // Elsewhere the link opens whole; a long link with no text is opened as it is.
    assert_eq!(paste_instead(&long, false), None);
    assert_eq!(
        paste_instead(&format!("https://wa.me/{}", "9".repeat(2_100)), true),
        None
    );
}

/// `link_paste` opens nothing and accepts only the wa.me links `open_url` would open.
#[test]
fn link_paste_checks_the_link_and_opens_nothing() {
    let root = Root::new("link-paste");
    let state = owner(&root);
    let paste = |url: &str| {
        super::link_paste(
            State::for_test(&state, "link_paste").unwrap(),
            url.to_owned(),
        )
    };
    assert_eq!(paste("https://wa.me/919876543210?text=Dear%20A"), Ok(None));
    assert_eq!(
        paste("https://example.com/?text=a"),
        Err("Only WhatsApp links can be opened.".to_owned())
    );
}
