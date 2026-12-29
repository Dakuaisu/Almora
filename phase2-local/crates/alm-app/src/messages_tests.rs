//! What a screen tells the shop's staff: messages after an action, what stays on the page, and
//! the words neither uses.
use alm_core::Role;

use crate::dev_authority::RestConfig;
use crate::screen_tests::Root;
use crate::{Trial, billing_tests::day, views};

/// What a person reads or hears of `html`: its text, and the attributes a browser shows.
fn words(html: &str) -> String {
    let mut words = String::new();
    for part in html.split('<') {
        let (tag, text) = part.split_once('>').unwrap_or(("", part));
        for name in [
            "title",
            "aria-label",
            "placeholder",
            "data-title",
            "data-subtitle",
        ] {
            if let Some((_, value)) = tag.split_once(&format!(r#" {name}=""#)) {
                words += value.split('"').next().unwrap();
                words.push(' ');
            }
        }
        words += text;
        words.push(' ');
    }
    words
}

/// The device of a shop whose server is set up, with `role` signed in.
fn hosted(name: &str, role: Role) -> (Root, Trial) {
    let root = Root::new(name);
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.set_owner(role == Role::Owner).unwrap();
    trial.current = None;
    trial.render("bill").unwrap();
    trial.rest_config = Some(RestConfig {
        url: "https://shop.example.test/rest/v1".into(),
        auth: "https://shop.example.test/auth/v1".into(),
        apikey: String::new(),
    });
    trial.session = Some(alm_sync::GoTrueSession::from_stored(
        "https://shop.example.test/auth/v1",
        "",
        "refresh",
        "00000000-0000-4000-8000-000000000001",
        "staff@alm.test",
        role,
    ));
    trial.mark_synced(1);
    (root, trial)
}

const DEVELOPMENT: [&str; 9] = [
    "authority",
    "projection",
    "checkpoint",
    "synthetic",
    "provisional",
    "request id",
    "development",
    "simulation",
    "rehearsal",
];

/// The names of the made-up shop the tests work in.
fn without_made_up_names(text: &str) -> String {
    text.replace("(synthetic)", "")
        .split("Synthetic ")
        .collect::<Vec<_>>()
        .join("")
        .to_lowercase()
}

#[test]
fn no_screen_of_a_shop_with_a_server_speaks_of_development() {
    const TABS: [&str; 20] = [
        "counter",
        "bill",
        "review",
        "sales",
        "customers",
        "expenses",
        "dashboard",
        "reorder",
        "stock",
        "godown",
        "gstsales",
        "gst",
        "products",
        "suppliers",
        "order",
        "purchases",
        "crates",
        "ratelist",
        "reports",
        "settings",
    ];
    for role in [Role::Owner, Role::Manager] {
        let (root, mut trial) = hosted(&format!("staff-words-{role:?}"), role);
        trial
            .outbox
            .record(
                "trial-77",
                &alm_sync::Intent::SetReorderDefault { level: 4 }.canonical(),
            )
            .unwrap();
        for tab in TABS {
            // The Owner review shows the draft with its figures, and the rest of the page.
            let html = trial.draw(tab).unwrap();
            let read = without_made_up_names(&words(&html));
            for word in DEVELOPMENT {
                assert!(!read.contains(word), "{role:?} {tab}: {word} in {read}");
            }
            assert!(!read.contains("trial-77"), "{role:?} {tab}: a request ID");
        }
        // The request that waits is named and offered again, on the screens that show it.
        let sales = trial.draw("sales").unwrap();
        assert!(sales.contains("the default reorder level may or may not be saved"));
        assert!(sales.contains(r#"data-action="outbox_retry" data-q="trial-77""#));
        drop(root);
    }
}

#[test]
fn the_sign_in_and_the_locked_screen_speak_to_staff() {
    let (_root, mut trial) = hosted("staff-words-sign-in", Role::Owner);
    trial.sync.last_answered_ms = Some(1);
    let locked = trial.draw("sales").unwrap();
    trial.session = None;
    "Your session ended: sign in again.".clone_into(&mut trial.message);
    let sign_in = trial.draw("sales").unwrap();
    for html in [&locked, &sign_in] {
        let read = without_made_up_names(&words(html));
        for word in DEVELOPMENT {
            assert!(!read.contains(word), "{word} in {read}");
        }
    }
    // Both stay on the page until something changes.
    assert!(locked.contains("Connection needed"), "{locked}");
    assert!(sign_in.contains(r#"role="status">Your session ended: sign in again.</div>"#));
    // A server on this computer is a developer's, and is named.
    trial.rest_config.as_mut().unwrap().url = "http://127.0.0.1:3000".into();
    let html = trial.draw("sales").unwrap();
    assert!(
        html.contains("Development server <b>http://127.0.0.1:3000</b>"),
        "{html}"
    );
}

#[test]
fn the_development_card_goes_when_a_server_is_set_up() {
    let root = Root::new("development-card");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let html = trial.render("settings").unwrap();
    assert!(html.contains("🧪 Development server"), "{html}");
    let (_root, mut trial) = hosted("hosted-card", Role::Owner);
    trial.not_remembered = true;
    let html = trial.draw("settings").unwrap();
    assert!(!html.contains(r#"data-action="settings_rest"#), "{html}");
    // What concerns this device's sign-in is still said.
    assert!(html.contains("could not store the sign-in securely"));
}

/// The HTML's footer (`setSync`, L2223-2241) tells staff whether the device is up to date.
#[test]
fn the_footer_says_whether_the_device_is_up_to_date_and_only_settings_names_the_server() {
    use crate::device::SyncStatus;
    const AT: u64 = 1_766_951_280_000;
    const STATES: [(SyncStatus, &str); 4] = [
        (SyncStatus::Idle, "Not synced yet"),
        (SyncStatus::Synced { at_ms: AT }, "Synced 29 Dec, 01:18 am"),
        (
            SyncStatus::Offline { since_ms: AT },
            "No connection since 29 Dec, 01:18 am",
        ),
        (
            SyncStatus::Problem { since_ms: AT },
            "Sync problem since 29 Dec, 01:18 am",
        ),
    ];
    const SERVER: &str = "shop.example.test";
    let footer = |html: &str| {
        let (_, said) = html.split_once(r#" data-authority=""#).unwrap();
        said.split('"').next().unwrap().to_owned()
    };
    for role in [Role::Owner, Role::Manager] {
        let (_root, mut trial) = hosted(&format!("footer-{role:?}"), role);
        trial.utc_offset_minutes = 330;
        // The locked page and the others alike.
        for answered in [Some(1), Some(trial.now_ms())] {
            trial.sync.last_answered_ms = answered;
            for (status, said) in STATES {
                trial.sync.status = status;
                let html = trial.draw("counter").unwrap();
                assert_eq!(footer(&html), said, "{role:?}");
                assert_eq!(trial.dropped_reply().authority, said, "{role:?}");
                assert!(!html.contains(SERVER), "{role:?}");
            }
        }
        let settings = trial.draw("settings").unwrap();
        let named = settings.contains("https://shop.example.test/rest/v1");
        assert_eq!(named, role == Role::Owner, "{settings}");
        trial.session = None;
        let sign_in = trial.draw("counter").unwrap();
        assert_eq!(footer(&sign_in), "Not synced yet");
    }

    let root = Root::new("footer-simulation");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.utc_offset_minutes = 330;
    for (status, said) in STATES {
        trial.sync.status = status;
        let expected = match status {
            SyncStatus::Idle => "Built-in simulation".to_owned(),
            _ => format!("Built-in simulation · {said}"),
        };
        assert_eq!(footer(&trial.draw("counter").unwrap()), expected);
    }
}

#[test]
fn a_message_is_a_toast_drawn_once_and_a_warning_says_so() {
    let root = Root::new("message-toast");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    "Saved <b> ✓".clone_into(&mut trial.message);
    let html = trial.draw("stock").unwrap();
    assert!(
        html.contains(
            r#"<template id="screen-toast" data-kind="good">Saved &lt;b&gt; ✓</template>"#
        ),
        "{html}"
    );
    assert!(!trial.draw("stock").unwrap().contains("screen-toast"));
    trial.warn("Not saved.");
    let html = trial.draw("stock").unwrap();
    assert!(html.contains(r#"data-kind="warn">Not saved.</template>"#));
    // The next message is not a warning because this one was.
    "Saved ✓".clone_into(&mut trial.message);
    let html = trial.draw("stock").unwrap();
    assert!(html.contains(r#"data-kind="good">Saved ✓</template>"#));
    assert_eq!(views::toast("", true), "");
}

#[test]
fn only_the_simulation_offers_its_accounts() {
    let root = Root::new("msg-simulation-accounts");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    assert!(trial.draw("review").unwrap().contains("account_switch"));
    trial.rest = Some(alm_sync::RestAuthority::new("http://127.0.0.1:9", ""));
    let page = trial.draw("review").unwrap();
    assert!(
        !page.contains("account_switch") && !page.contains("simulation"),
        "{page}"
    );
}
