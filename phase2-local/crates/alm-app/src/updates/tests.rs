//! Updates against a release server on 127.0.0.1, with files signed by a key made for each run:
//! what is taken and what is thrown away, what an install waits for, and what the person is told.
use std::collections::HashMap;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use alm_core::Role;
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair as _};

use super::commands::{update_check, update_done, update_now};
use super::install::{Install, hand_over, install_with};
use super::*;
use crate::Trial;
use crate::screen_tests::Root;

/// 2025-04-30, 10:00 UTC.
const NOON: u64 = 1_746_007_200_000;
const MINUTE: u64 = 60 * 1000;
const MINE: Version = Version::new(0, 1, 0);
const FILE: &[u8] = b"the whole new version";

#[derive(Clone)]
enum Answer {
    Whole(Vec<u8>),
    /// Half the file, then nothing: the connection is closed, or held open.
    Half(Vec<u8>, Duration),
    Silence,
}

struct Server {
    url: String,
    answers: Arc<Mutex<HashMap<String, Answer>>>,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = Self {
            url: format!("http://{}", listener.local_addr().unwrap()),
            answers: Arc::default(),
            asked: Arc::default(),
        };
        let (answers, asked) = (server.answers.clone(), server.asked.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                let first = lines.next().unwrap().unwrap();
                while !lines.next().unwrap().unwrap().is_empty() {}
                let path = first.split(' ').nth(1).unwrap().to_owned();
                let answer = answers.lock().unwrap().get(&path).cloned();
                asked.lock().unwrap().push(path);
                std::thread::spawn(move || {
                    let (file, sent, hold) = match answer {
                        Some(Answer::Whole(file)) => (file.clone(), file, Duration::ZERO),
                        Some(Answer::Half(file, hold)) => {
                            (file.clone(), file[..file.len() / 2].to_vec(), hold)
                        }
                        Some(Answer::Silence) => return std::thread::sleep(Duration::from_secs(9)),
                        None => (Vec::new(), Vec::new(), Duration::ZERO),
                    };
                    let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", file.len());
                    stream.write_all(head.as_bytes()).unwrap();
                    stream.write_all(&sent).unwrap();
                    std::thread::sleep(hold);
                });
            }
        });
        server
    }

    fn answer(&self, path: &str, answer: Answer) {
        self.answers.lock().unwrap().insert(path.into(), answer);
    }

    fn asked(&self, path: &str) -> usize {
        let asked = self.asked.lock().unwrap();
        asked.iter().filter(|one| *one == path).count()
    }
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = (chunk.iter().enumerate())
            .fold(0_u32, |n, (i, byte)| n | u32::from(*byte) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= chunk.len() {
                char::from(TABLE[(n >> (18 - 6 * i) & 63) as usize])
            } else {
                '='
            });
        }
    }
    out
}

/// A release's key pair, writing keys and signatures as the Tauri signer does.
struct Signer(Ed25519KeyPair);

impl Signer {
    fn new() -> Self {
        let made = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        Self(Ed25519KeyPair::from_pkcs8(made.as_ref()).unwrap())
    }

    fn text(&self, bytes: &[u8]) -> String {
        base64(&[b"Ed12345678", bytes].concat())
    }

    fn public(&self) -> String {
        let key = self.text(self.0.public_key().as_ref());
        base64(format!("untrusted comment: test key\n{key}\n").as_bytes())
    }

    fn sign(&self, name: &str, file: &[u8]) -> String {
        let signature = self.0.sign(file);
        let comment = format!("timestamp:1746007200\tfile:{name}");
        let whole = self
            .0
            .sign(&[signature.as_ref(), comment.as_bytes()].concat());
        let text = format!(
            "untrusted comment: test signature\n{}\ntrusted comment: {comment}\n{}\n",
            self.text(signature.as_ref()),
            base64(whole.as_ref())
        );
        base64(text.as_bytes())
    }
}

fn name(version: &str) -> String {
    format!("almora-{version}-{}.bin", release::target())
}

struct Device {
    state: AppState,
    clock: Arc<AtomicU64>,
    root: Root,
    server: Server,
    signer: Signer,
}

impl Device {
    fn new(label: &str) -> Self {
        let root = Root::new(label);
        let mut device = Self {
            state: Mutex::new(Trial::open(&root.0, None).unwrap()),
            clock: Arc::new(AtomicU64::new(NOON)),
            root,
            server: Server::new(),
            signer: Signer::new(),
        };
        device.reopen(MINE, false);
        device
    }

    /// The app opened again, as `version`.
    fn reopen(&mut self, version: Version, updated: bool) {
        let mut trial = Trial::open(&self.root.0, None).unwrap();
        let clock = self.clock.clone();
        trial.clock = Some(Arc::new(move || clock.load(Ordering::Relaxed)));
        trial.refresh().unwrap();
        let settings = serde_json::json!({
            "pubkey": self.signer.public(),
            "endpoints": [format!("{}/latest.json", self.server.url)],
        });
        let now = trial.now_ms();
        trial.updates = Updates::open(&self.root.0, Some(&settings), version, updated, now);
        let source = trial.updates.source.as_mut().unwrap();
        assert!(source.https_only, "only a test asks without it");
        source.https_only = false;
        source.answer = Duration::from_millis(300);
        source.whole = Duration::from_millis(600);
        self.state = Mutex::new(trial);
    }

    fn trial(&self) -> std::sync::MutexGuard<'_, Trial> {
        self.state.lock().unwrap()
    }

    fn command(&self, name: &str) -> State<'_, AppState> {
        State::for_test(&self.state, name).unwrap()
    }

    fn look(&self) {
        look(&State::for_updates(&self.state)).unwrap();
    }

    fn check(&self) -> String {
        said(&update_check(self.command("update_check")).unwrap())
    }

    fn later(&self, ms: u64) {
        self.clock.fetch_add(ms, Ordering::Relaxed);
    }

    fn settings(&self) -> String {
        self.trial().draw("settings").unwrap()
    }

    fn waits(&self) -> bool {
        self.trial().updates.ready().is_some()
    }

    fn kept(&self) -> bool {
        let shelf = self.root.0.join(FOLDER);
        ["new-version.bin", "new-version.json", "new-version.tmp"]
            .iter()
            .any(|name| shelf.join(name).exists())
    }

    /// Publishes `version`, whose file is named, signed and served as given.
    fn publish_as(&self, version: &str, signature: String, file: Answer) {
        let latest = serde_json::json!({
            "version": version,
            "notes": "Faster <b>bills</b>",
            "pub_date": "2025-04-30T10:00:00Z",
            "platforms": {
                "other-device": { "url": "https://127.0.0.1:9/no", "signature": "" },
                release::target(): {
                    "url": format!("{}/{version}", self.server.url),
                    "signature": signature,
                },
            },
        });
        self.server.answer(&format!("/{version}"), file);
        let latest = serde_json::to_vec(&latest).unwrap();
        self.server.answer("/latest.json", Answer::Whole(latest));
    }

    fn publish(&self, version: &str) {
        let signature = self.signer.sign(&name(version), FILE);
        self.publish_as(version, signature, Answer::Whole(FILE.to_vec()));
    }

    /// A device on which version 0.2.0 waits.
    fn ready(label: &str) -> Self {
        let device = Self::new(label);
        device.publish("0.2.0");
        device.look();
        assert!(device.waits());
        device
    }

    fn update_now(&self, typed: bool) -> Result<String, String> {
        update_now(self.command("update_now"), typed)
    }

    fn open(&self, install: impl FnOnce(Vec<u8>) -> Result<(), Trouble> + 'static) -> String {
        let install: Install = Box::new(install);
        install_with(&self.command("update_open"), |_| Ok(install)).unwrap()
    }

    fn started(&self) -> String {
        let state = self.command("start");
        crate::commands::start(state, "2025-04-30".into(), Some(330)).unwrap()
    }
}

/// What a page says as a toast.
fn said(html: &str) -> String {
    let toast = html.split(r#"<template id="screen-toast""#).nth(1);
    let toast = toast.and_then(|rest| rest.split_once('>')).unwrap().1;
    toast.split("</template>").next().unwrap().to_owned()
}

const INSTALLING: &str = r#"<template id="screen-next" data-action="install""#;

#[test]
fn the_same_or_an_older_release_is_no_update() {
    let device = Device::new("update-none");
    for version in ["0.1.0", "0.0.9"] {
        device.publish(version);
        assert_eq!(device.check(), "This is the newest version ✓");
        device.later(DAILY_MS);
        device.look();
        assert!(!device.waits() && !device.kept());
        assert_eq!(device.server.asked(&format!("/{version}")), 0);
    }
    let settings = device.settings();
    assert!(settings.contains("This is version <b>0.1.0</b>"));
    assert!(settings.contains("Last check: ") && !settings.contains("not yet"));
    assert!(!settings.contains("Update now</button>") && !settings.contains("is ready"));
}

#[test]
fn a_newer_release_is_downloaded_told_and_installed_when_the_app_is_next_opened() {
    let mut device = Device::new("update-newer");
    device.publish("0.2.0");
    assert!(device.check().starts_with("Version 0.2.0 found"));
    assert!(!device.settings().contains("Update now</button>"));
    device.look();
    assert!(device.waits());
    assert!(
        device.trial().updates.take_changed(),
        "the page is drawn again"
    );
    let settings = device.settings();
    assert!(
        settings.contains("Version 0.2.0 is ready</span>"),
        "the sidebar's line"
    );
    assert!(settings.contains("Faster &lt;b&gt;bills&lt;/b&gt;"));
    assert!(settings.contains("Update now</button>"));
    assert_eq!(
        device.check(),
        "Version 0.2.0 is ready: press Update now to install it ✓"
    );
    assert!(device.waits(), "a second check keeps what is here");

    device.reopen(MINE, false);
    let page = device.started();
    assert!(page.contains("Installing version 0.2.0") && page.contains(INSTALLING));
    assert!(!page.contains("navitem") && !page.contains("data-sync"));
    assert!(device.trial().draw("sales").unwrap().contains(INSTALLING));
    let installed = Arc::new(Mutex::new(Vec::new()));
    let into = installed.clone();
    let done = device.open(move |file| {
        *into.lock().unwrap() = file;
        Ok(())
    });
    assert!(done.is_empty());
    assert_eq!(*installed.lock().unwrap(), FILE);
    assert!(device.open(|_| panic!("installed twice")).is_empty());

    device.reopen(Version::new(0, 2, 0), true);
    let page = device.started();
    assert_eq!(said(&page), "Updated to version 0.2.0 ✓");
    assert!(page.contains("navitem") && !page.contains(INSTALLING));
    assert!(
        !device.started().contains("Updated to version"),
        "told once"
    );
    assert!(!device.kept(), "its file is not needed any more");
}

#[test]
fn the_app_asks_when_it_opens_and_once_a_day_and_sooner_after_a_failure() {
    let mut device = Device::new("update-daily");
    device.publish("0.1.0");
    let asked = |device: &Device| device.server.asked("/latest.json");
    device.look();
    assert_eq!(asked(&device), 1);
    device.later(DAILY_MS - 1);
    device.look();
    assert_eq!(asked(&device), 1);
    device.later(1);
    device.look();
    assert_eq!(asked(&device), 2);
    device.reopen(MINE, false);
    device.look();
    assert_eq!(asked(&device), 3);
    device
        .server
        .answer("/latest.json", Answer::Whole(b"not a release".to_vec()));
    device.later(DAILY_MS);
    device.look();
    device.publish("0.1.0");
    device.later(AGAIN_MS);
    device.look();
    assert_eq!(asked(&device), 5);
    device.clock.store(NOON - 40 * DAILY_MS, Ordering::Relaxed);
    device.look();
    assert_eq!(
        asked(&device),
        6,
        "a clock set back does not stop the checks"
    );
}

#[test]
fn a_file_without_the_right_signature_is_thrown_away() {
    let device = Device::new("update-forged");
    let version = "0.2.0";
    let right = |file: &[u8]| device.signer.sign(&name(version), file);
    let whole = || Answer::Whole(FILE.to_vec());
    let cases = [
        (
            "another key",
            Signer::new().sign(&name(version), FILE),
            whole(),
        ),
        ("a changed file", right(b"the whole other version"), whole()),
        ("one byte more", right(&FILE[1..]), whole()),
        (
            "an older file",
            device.signer.sign(&name("0.1.5"), FILE),
            whole(),
        ),
        (
            "another device",
            device.signer.sign("almora-0.2.0-other.bin", FILE),
            whole(),
        ),
        ("no signature", String::new(), whole()),
        ("not a signature", base64(b"signature"), whole()),
    ];
    for (tries, (case, signature, file)) in cases.into_iter().enumerate() {
        device.publish_as(version, signature, file);
        device.later(AGAIN_MS);
        device.look();
        assert!(!device.waits() && !device.kept(), "{case}");
        assert!(
            device.settings().contains("is not signed as this app's"),
            "{case}"
        );
        device.later(AGAIN_MS);
        device.look();
        assert_eq!(
            device.server.asked("/0.2.0"),
            tries + 1,
            "{case}: once a release"
        );
        assert!(
            device.check().contains("is not signed as this app's"),
            "{case}"
        );
    }
    device.publish(version);
    device.look();
    assert!(!device.waits(), "not before its time");
    device.later(AGAIN_MS);
    device.look();
    assert!(device.waits(), "a release put right is taken");
    assert!(!device.settings().contains("The last try"));
}

#[test]
fn a_comment_changed_after_signing_is_refused() {
    let device = Device::new("update-comment");
    let signature = device.signer.sign(&name("0.1.5"), FILE);
    let text = String::from_utf8(alm_sync::base64url_decode(&signature).unwrap()).unwrap();
    let renamed = base64(text.replace("0.1.5", "0.2.0").as_bytes());
    device.publish_as("0.2.0", renamed, Answer::Whole(FILE.to_vec()));
    device.look();
    assert!(!device.waits() && !device.kept());
}

#[test]
fn a_cut_download_keeps_nothing_and_is_tried_again() {
    let device = Device::new("update-cut");
    let signature = device.signer.sign(&name("0.2.0"), FILE);
    for hold in [Duration::ZERO, Duration::from_secs(9)] {
        let half = Answer::Half(FILE.to_vec(), hold);
        device.publish_as("0.2.0", signature.clone(), half);
        device.later(AGAIN_MS);
        let begun = Instant::now();
        device.look();
        assert!(begun.elapsed() < Duration::from_secs(5));
        assert!(!device.waits() && !device.kept());
        assert!(device.settings().contains("The download broke off"));
    }
    device.publish("0.2.0");
    device.later(AGAIN_MS);
    device.look();
    assert!(device.waits());
}

#[test]
fn a_silent_server_holds_nothing_up_and_is_told_only_in_settings() {
    let device = Device::new("update-silent");
    device.server.answer("/latest.json", Answer::Silence);
    let begun = Instant::now();
    std::thread::scope(|scope| {
        let looking = scope.spawn(|| device.look());
        while device.server.asked("/latest.json") == 0 {
            std::thread::yield_now();
        }
        let page = device.trial().draw("sales").unwrap();
        assert!(page.contains("navitem") && !looking.is_finished());
    });
    assert!(begun.elapsed() < Duration::from_secs(5));
    assert!(!device.started().contains("There was no answer"));
    assert!(device.settings().contains("There was no answer"));
    assert!(device.check().contains("There was no answer"));
}

#[test]
fn only_https_is_asked() {
    let device = Device::new("update-https");
    device.publish("0.2.0");
    let asks_https = |on| {
        let mut trial = device.trial();
        trial.updates.source.as_mut().unwrap().https_only = on;
    };
    asks_https(true);
    device.look();
    assert_eq!(device.server.asked("/latest.json"), 0);
    assert!(!device.waits());
    // `latest.json` was had, and names a file that is not on HTTPS.
    asks_https(false);
    let mut source = device.trial().updates.source.clone().unwrap();
    let offer = source.newest().unwrap().unwrap();
    source.https_only = true;
    assert_eq!(source.download(&offer), Err(Trouble::Unusable));
    assert_eq!(device.server.asked("/0.2.0"), 0);
}

#[test]
fn a_release_that_cannot_be_read_is_not_taken() {
    let device = Device::new("update-unusable");
    let mine = format!(r#"{{"url":"{}/0.2.0","signature":""}}"#, device.server.url);
    for latest in [
        "<html>".to_owned(),
        r#"{"version":"0.2.0"}"#.to_owned(),
        r#"{"version":"0.2.0","platforms":{"other-device":{"url":"","signature":""}}}"#.to_owned(),
        format!(
            r#"{{"version":"0.2","platforms":{{"{}":{mine}}}}}"#,
            release::target()
        ),
        " ".repeat(300 * 1024),
    ] {
        let answer = Answer::Whole(latest.into_bytes());
        device.server.answer("/latest.json", answer);
        device.later(AGAIN_MS);
        device.look();
        assert!(!device.waits());
        assert!(device.settings().contains("The last try ("));
    }
    assert_eq!(device.server.asked("/0.2.0"), 0);
}

#[test]
fn a_withdrawn_or_replaced_release_is_not_installed() {
    let device = Device::ready("update-withdrawn");
    device.publish("0.1.0");
    device.later(DAILY_MS);
    device.look();
    assert!(!device.waits() && !device.kept());

    device.publish("0.2.0");
    device.later(DAILY_MS);
    device.look();
    device.publish("0.3.0");
    device.later(DAILY_MS);
    device.look();
    assert_eq!(device.trial().updates.ready(), Some(Version::new(0, 3, 0)));

    device.update_now(false).unwrap();
    let state = device.command("update_open");
    let page = install_with(&state, |_| Err(Trouble::Changed)).unwrap();
    assert!(said(&page).contains("The release was changed"));
    assert!(!device.waits() && !device.kept());
    device.look();
    assert!(device.waits(), "it is asked for again at once");
}

#[test]
fn a_file_changed_on_the_device_is_not_installed() {
    let device = Device::ready("update-lost");
    let file = device.root.0.join(FOLDER).join("new-version.bin");
    std::fs::write(&file, b"the whole bad version").unwrap();
    assert!(device.update_now(false).unwrap().contains(INSTALLING));
    let page = device.open(|_| panic!("installed"));
    assert!(said(&page).contains("no longer whole"));
    assert!(!device.waits() && !device.kept());
    device.look();
    assert!(device.waits());
    std::fs::remove_file(file).unwrap();
    device.update_now(false).unwrap();
    assert!(said(&device.open(|_| panic!("installed"))).contains("no longer whole"));
}

/// Each thing an update waits for, begun and ended.
#[test]
fn update_now_waits_for_unfinished_work_and_says_which() {
    let device = Device::ready("update-waits");
    let refused = |words: &str| {
        let error = device.update_now(false).unwrap_err();
        assert!(error.contains(words), "{words}: {error}");
        assert!(
            !device
                .trial()
                .draw("settings")
                .unwrap()
                .contains(INSTALLING)
        );
    };
    let error = device.update_now(true).unwrap_err();
    assert!(error.contains("typed on this page"));

    device.trial().start_bill(None).unwrap();
    device.trial().bill_payment.paid = "50".into();
    refused("open bill");
    device.trial().bill_payment = Default::default();

    device.trial().cash_new().unwrap();
    assert!(
        device.trial().update_waits(false).unwrap().is_none(),
        "an empty form"
    );
    device.trial().cash_notes.goods = "Onions".into();
    refused("Cash Book");
    device.trial().cash_form = None;

    let id = alm_core::DraftId::new(1);
    device.trial().sale_cancel = Some(sale_cancel(id, "Wrong shop"));
    refused("Cancel Bill");
    device.trial().sale_cancel = None;

    let intent = alm_sync::Intent::RecordRestore.canonical();
    device.trial().outbox.record("waiting", &intent).unwrap();
    refused("waits for the server's answer");
    device.trial().outbox.purge().unwrap();

    let renewal = device.trial().claim_renewal();
    refused("talking to the server");
    device.trial().clear_renewal(renewal);

    let writing = device.trial().folder.writing();
    let backup = writing.lock().unwrap();
    refused("backup is being written");
    drop(backup);

    let now = device.trial().now_ms();
    device.trial().updates.handed_out(now);
    refused("printed or shared");
    device.later(2 * MINUTE);
    assert!(device.update_now(false).unwrap().contains(INSTALLING));
}

fn sale_cancel(id: alm_core::DraftId, reason: &str) -> crate::sale_edit::CancelDialog {
    crate::sale_edit::CancelDialog {
        id,
        reason: reason.into(),
    }
}

#[test]
fn printing_and_sharing_are_noted() {
    let device = Device::ready("update-handed");
    let trial = device.trial();
    assert_eq!(trial.update_waits(false), Ok(None));
    let file = crate::outputs::platform::ShareFile {
        name: "Bill-1.png".into(),
        mime: "image/png",
        bytes: vec![1],
        title: None,
        text: None,
    };
    crate::outputs::platform::handoff(&trial, file, Some(true)).unwrap();
    assert!(
        trial
            .update_waits(false)
            .unwrap()
            .unwrap()
            .contains("shared")
    );
    let print = include_str!("../commands.rs");
    let print = print.split("pub fn print_page(").nth(1).unwrap();
    assert!(
        print
            .split("window.print()")
            .next()
            .unwrap()
            .contains("handed_out(")
    );
}

#[test]
fn an_opening_app_with_a_waiting_request_opens_as_it_is() {
    let mut device = Device::ready("update-opening-waits");
    let intent = alm_sync::Intent::RecordRestore.canonical();
    device.trial().outbox.record("waiting", &intent).unwrap();
    device.reopen(MINE, false);
    let page = device.started();
    assert!(!page.contains(INSTALLING) && page.contains("Version 0.2.0 is ready"));
    device.trial().outbox.purge().unwrap();
    assert!(
        !device.started().contains(INSTALLING),
        "decided once, when it opens"
    );
    assert!(device.update_now(false).unwrap().contains(INSTALLING));
}

#[test]
fn work_begun_while_the_release_is_asked_for_stops_the_install() {
    let device = Device::ready("update-busy");
    device.update_now(false).unwrap();
    let state = device.command("update_open");
    let page = install_with(&state, |_| {
        device.trial().claim_renewal();
        let install: Install = Box::new(|_| panic!("installed"));
        Ok(install)
    });
    assert!(said(&page.unwrap()).contains("was not finished yet"));
    assert!(device.waits());
}

#[test]
fn a_backup_being_written_is_finished_before_the_install() {
    let device = Device::ready("update-backup");
    device.update_now(false).unwrap();
    let writing = device.trial().folder.writing();
    let backup = writing.lock().unwrap();
    std::thread::scope(|scope| {
        let installing = scope.spawn(|| device.open(|_| Err(Trouble::NotInstalled)));
        std::thread::sleep(Duration::from_millis(100));
        assert!(!installing.is_finished());
        assert!(
            device.state.try_lock().is_ok(),
            "a backup asks the app while it is written"
        );
        drop(backup);
        assert!(said(&installing.join().unwrap()).contains("could not be installed"));
    });
}

#[test]
fn a_failed_install_says_so_and_is_not_begun_again_by_itself() {
    let mut device = Device::ready("update-failed");
    device.reopen(MINE, false);
    assert!(device.started().contains(INSTALLING));
    let page = device.open(|_| panic!("the installer stopped"));
    assert!(said(&page).contains("the app is as it was"));
    assert!(page.contains("navitem") && device.waits());
    assert!(device.settings().contains("The last try ("));
    device.reopen(MINE, false);
    let page = device.started();
    assert!(
        !page.contains(INSTALLING) && !page.contains("as it was"),
        "told once"
    );
    assert!(device.settings().contains("the app is as it was"));
    assert!(device.update_now(false).unwrap().contains(INSTALLING));
}

#[test]
fn an_app_closed_for_an_install_that_did_not_happen_says_so_once() {
    let mut device = Device::ready("update-unfinished");
    device.reopen(MINE, false);
    device.started();
    // The installer took over, and the version is still the old one afterwards.
    assert!(device.open(|_| Ok(())).is_empty());
    device.reopen(MINE, false);
    let page = device.started();
    assert!(!page.contains(INSTALLING));
    assert!(said(&page).contains("could not be installed"));
    device.reopen(MINE, false);
    assert!(!device.started().contains("could not be installed"));
}

#[test]
fn an_app_opened_without_a_connection_is_not_held_up_and_tries_the_next_time() {
    let mut device = Device::ready("update-offline");
    device.reopen(MINE, false);
    device.started();
    let state = device.command("update_open");
    let page = install_with(&state, |_| Err(Trouble::NoConnection)).unwrap();
    assert!(page.contains("navitem") && !page.contains("only with a connection"));
    assert!(device.settings().contains("only with a connection"));
    device.reopen(MINE, false);
    assert!(device.started().contains(INSTALLING));
    let page = update_done(device.command("update_done"), "later".into()).unwrap();
    assert!(page.contains("navitem") && device.waits());
    let install = install_with(&device.command("update_open"), |_| panic!("asked"));
    assert!(install.unwrap().is_empty(), "the person went on without it");
}

#[test]
fn a_tablet_gives_androids_installer_a_checked_file_and_says_what_it_answered() {
    let mut device = Device::ready("update-tablet");
    device.reopen(MINE, false);
    device.started();
    let hand = |device: &Device| hand_over(&device.command("update_open")).unwrap();
    assert_eq!(hand(&device), "INSTALL\t", "nothing is opened by itself");
    assert_eq!(hand(&device), "", "once");
    let answer =
        |device: &Device, q: &str| update_done(device.command("update_done"), q.into()).unwrap();
    assert!(said(&answer(&device, "not-allowed")).contains("does not let this app install"));
    assert!(
        answer(&device, "declined").is_empty(),
        "an answer that comes late"
    );

    device.reopen(MINE, false);
    assert!(
        device.started().contains(INSTALLING),
        "it may be allowed by now"
    );
    hand(&device);
    assert!(said(&answer(&device, "declined")).contains("was not answered with yes"));
    device.reopen(MINE, false);
    assert!(
        !device.started().contains(INSTALLING),
        "not asked at each opening"
    );

    device.update_now(false).unwrap();
    assert_eq!(hand(&device), "INSTALL\task");
    assert!(device.update_now(false).unwrap().contains(INSTALLING));
    assert_eq!(hand(&device), "", "a second press begins no second install");
    let page = answer(&device, "something new");
    assert!(said(&page).contains("could not be installed"));
    assert!(page.contains("App version"), "back in Settings");

    let file = device.root.0.join(FOLDER).join("new-version.bin");
    std::fs::write(file, b"another file").unwrap();
    device.update_now(false).unwrap();
    assert!(said(&hand(&device)).contains("no longer whole"));
}

/// The bridge takes no path and no words from the page: it knows the one file, and Rust knows
/// each of its answers.
#[test]
fn the_android_bridge_and_the_app_agree() {
    let kotlin =
        include_str!("../../gen/android/app/src/main/java/in/alm/trial/UpdateInstaller.kt");
    assert!(kotlin.contains(r#"File(activity.dataDir, "updates/new-version.bin")"#));
    let mut answers = 0;
    for answer in kotlin.split("answer(\"").skip(1) {
        let word = answer.split('"').next().unwrap();
        assert!(Trouble::named(word).is_some(), "{word}");
        answers += 1;
    }
    assert!(answers >= 5);
    let manifest = include_str!("../../gen/android/app/src/main/AndroidManifest.xml");
    for permission in [
        "REQUEST_INSTALL_PACKAGES",
        "UPDATE_PACKAGES_WITHOUT_USER_ACTION",
    ] {
        assert!(manifest.contains(&format!("android.permission.{permission}")));
    }
}

#[test]
fn a_version_that_waits_is_installed_before_anyone_signs_in() {
    let mut device = Device::ready("update-signed-out");
    device.reopen(MINE, false);
    device.trial().rest_config = Some(crate::dev_authority::RestConfig {
        url: String::new(),
        auth: String::new(),
        apikey: String::new(),
    });
    let page = device.started();
    assert!(page.contains(INSTALLING) && page.contains("Not signed in"));
    let page = update_done(device.command("update_done"), "later".into()).unwrap();
    assert!(page.contains(r#"data-action="rest_login""#) && !page.contains(INSTALLING));
    assert!(
        update_check(device.command("update_check")).is_err(),
        "Settings is for a session"
    );
}

#[test]
fn both_roles_see_the_version_and_may_update() {
    let device = Device::ready("update-roles");
    device.trial().set_owner(false).unwrap();
    assert_eq!(device.trial().role(), Role::Manager);
    let settings = device.settings();
    assert!(settings.contains("App version") && settings.contains("Update now</button>"));
    assert!(settings.contains("Version 0.2.0 is ready"));
    assert!(device.check().contains("is ready"));
    assert!(device.update_now(false).unwrap().contains(INSTALLING));
}

#[test]
fn a_build_without_a_key_has_no_updater_and_says_so() {
    let device = Device::new("update-no-key");
    let key = device.signer.public();
    for settings in [
        None,
        Some(serde_json::json!({ "pubkey": "", "endpoints": ["https://x/latest.json"] })),
        Some(serde_json::json!({ "pubkey": "not a key", "endpoints": ["https://x/latest.json"] })),
        Some(serde_json::json!({ "pubkey": key, "endpoints": [] })),
    ] {
        let updates = Updates::open(&device.root.0, settings.as_ref(), MINE, false, NOON);
        assert!(!updates.on());
        device.trial().updates = updates;
        device.look();
        assert!(device.settings().contains("does not update itself"));
        let refused = update_check(device.command("update_check")).unwrap_err();
        assert!(refused.contains("does not update itself"));
        device.update_now(false).unwrap_err();
        assert!(!device.started().contains(INSTALLING));
    }
    assert_eq!(device.server.asked("/latest.json"), 0);
}

/// What `tauri.conf.json` asks for, once the key is written there.
#[test]
fn the_builds_settings_name_this_repositorys_newest_release() {
    let conf: serde_json::Value =
        serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
    let mut updater = conf["plugins"]["updater"].clone();
    assert_eq!(
        updater["endpoints"],
        serde_json::json!([
            "https://github.com/Dakuaisu/Almora/releases/latest/download/latest.json"
        ])
    );
    assert!(updater["dangerousInsecureTransportProtocol"].is_null());
    updater["pubkey"] = Signer::new().public().into();
    let root = Root::new("update-conf");
    assert!(Source::configured(&updater, MINE, root.0.clone()).is_some());
}

/// The release workflow names each file as a device expects its signature to, gives the secrets
/// to the two steps that sign, and publishes nothing by itself.
#[test]
fn the_release_workflow_keeps_its_secrets_and_names_files_as_a_device_checks_them() {
    let workflow = include_str!("../../../../../.github/workflows/release.yml");
    for file in [
        "almora-$env:VERSION-windows-x86_64.exe",
        "almora-$VERSION-darwin-aarch64.app.tar.gz",
        "almora-$VERSION-android-aarch64.apk",
        "almora-{version}-{target}.{kind}",
    ] {
        assert!(workflow.contains(file), "{file}");
    }
    let steps: Vec<_> = workflow.split("\n      - ").collect();
    let holders: Vec<_> = steps.iter().filter(|s| s.contains("secrets.")).collect();
    let names = |step: &str| -> Vec<String> {
        let uses = step.split("${{ secrets.").skip(1);
        uses.map(|rest| rest.split(' ').next().unwrap().to_owned())
            .collect()
    };
    assert_eq!(holders.len(), 2);
    assert!(holders[0].starts_with("name: Sign the APK"));
    assert_eq!(
        names(holders[0]),
        [
            "ANDROID_KEYSTORE_B64",
            "ANDROID_KEYSTORE_PASSWORD",
            "ANDROID_KEY_ALIAS"
        ]
    );
    assert!(holders[1].starts_with("name: Sign each file"));
    assert_eq!(
        names(holders[1]),
        [
            "TAURI_SIGNING_PRIVATE_KEY",
            "TAURI_SIGNING_PRIVATE_KEY_PASSWORD"
        ]
    );
    for step in steps.iter().filter_map(|step| step.strip_prefix("uses: ")) {
        let commit = step.split('@').nth(1).unwrap().split(' ').next().unwrap();
        assert!(commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit()));
    }
    // What is typed at the start reaches a script as a variable, never as part of it.
    for line in workflow.lines().filter(|line| line.contains("${{ inputs.")) {
        assert!(["VERSION:", "NOTES:"].contains(&line.split_whitespace().next().unwrap()));
    }
    assert_eq!(workflow.matches("contents: write").count(), 1);
    assert!(workflow.contains("--draft") && workflow.contains("refs/heads/main"));
    assert!(!workflow.contains("push:") && !workflow.contains("schedule:"));
}
