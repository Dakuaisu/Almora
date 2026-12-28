//! Background sync tests: pulls and token renewals never hold `State::lock`, stale answers
//! are dropped, losing access wins immediately, refresh tokens are single-flight and stored at
//! once, hung renewals expire by lease, the footer reports truth, and markup carries `data-busy`.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use alm_core::confirmation::owner_billing::CustomerContact;
use alm_core::{ProductId, Role};
use alm_sync::{Intent, RequestId, RestAuthority, SalesAuthority};
use serde_json::json;

use crate::Trial;
use crate::billing_tests::day;
use crate::commands;
use crate::credentials::MemoryStore;
use crate::dev_authority::{LoginForm, RENEWAL_IN_PROGRESS, RestForm};
use crate::ipc::State;
use crate::screen_tests::Root;

const USER: &str = "fake-owner-id";
const EMAIL: &str = "owner@alm.test";
const WAIT: Duration = Duration::from_secs(5);

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn base64url(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0_u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            out.push(char::from(TABLE[(n >> (18 - 6 * i) & 63) as usize]));
        }
    }
    out
}

fn token_json(role: &str, refresh: &str, exp: u64) -> String {
    let claims = format!(
        r#"{{"sub":"{USER}","email":"{EMAIL}","exp":{exp},"app_metadata":{{"role":"{role}"}}}}"#
    );
    let access = format!("e30.{}.c2ln", base64url(claims.as_bytes()));
    format!(r#"{{"access_token":"{access}","refresh_token":"{refresh}","expires_at":{exp}}}"#)
}

fn read_http(stream: &mut std::net::TcpStream) -> (String, String) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let mut length = 0;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).unwrap();
        if header.trim().is_empty() {
            break;
        }
        if let Some(v) = header.to_ascii_lowercase().strip_prefix("content-length:") {
            length = v.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    (line, String::from_utf8_lossy(&body).into_owned())
}

fn write_http(stream: &mut std::net::TcpStream, status: &str, body: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.flush();
}

enum AuthStep {
    Reply(&'static str, String),
    Hold {
        entered: Sender<()>,
        release: Receiver<(&'static str, String)>,
    },
}

struct StubAuth {
    url: String,
    refresh_hits: Arc<AtomicUsize>,
    next_refresh: Arc<Mutex<std::collections::VecDeque<AuthStep>>>,
    logout_hits: Arc<AtomicUsize>,
}

impl StubAuth {
    fn start(role: &'static str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let refresh_hits = Arc::new(AtomicUsize::new(0));
        let next_refresh = Arc::new(Mutex::new(std::collections::VecDeque::new()));
        let logout_hits = Arc::new(AtomicUsize::new(0));
        let issued = Arc::new(AtomicUsize::new(0));

        let rh = refresh_hits.clone();
        let nr = next_refresh.clone();
        let lh = logout_hits.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let rh = rh.clone();
                let nr = nr.clone();
                let lh = lh.clone();
                let issued = issued.clone();
                std::thread::spawn(move || {
                    let (line, _) = read_http(&mut stream);
                    if line.contains("grant_type=password") {
                        let n = issued.fetch_add(1, Ordering::Relaxed) + 1;
                        write_http(
                            &mut stream,
                            "200 OK",
                            &token_json(role, &format!("refresh-{n}"), now_secs() + 3600),
                        );
                    } else if line.contains("grant_type=refresh_token") {
                        rh.fetch_add(1, Ordering::Relaxed);
                        let step = nr.lock().unwrap().pop_front();
                        match step {
                            Some(AuthStep::Reply(status, body)) => {
                                write_http(&mut stream, status, &body);
                            }
                            Some(AuthStep::Hold { entered, release }) => {
                                let _ = entered.send(());
                                if let Ok((status, body)) = release.recv() {
                                    write_http(&mut stream, status, &body);
                                }
                            }
                            None => {
                                let n = issued.fetch_add(1, Ordering::Relaxed) + 1;
                                write_http(
                                    &mut stream,
                                    "200 OK",
                                    &token_json(role, &format!("refresh-{n}"), now_secs() + 3600),
                                );
                            }
                        }
                    } else if line.contains("/logout") {
                        lh.fetch_add(1, Ordering::Relaxed);
                        write_http(&mut stream, "204 No Content", "");
                    } else {
                        write_http(&mut stream, "404 Not Found", "");
                    }
                });
            }
        });
        Self {
            url,
            refresh_hits,
            next_refresh,
            logout_hits,
        }
    }

    fn queue_reply(&self, status: &'static str, body: String) {
        self.next_refresh
            .lock()
            .unwrap()
            .push_back(AuthStep::Reply(status, body));
    }

    fn hold_next_refresh(&self) -> (Receiver<()>, Sender<(&'static str, String)>) {
        let (entered_tx, entered_rx) = channel();
        let (release_tx, release_rx) = channel();
        self.next_refresh.lock().unwrap().push_back(AuthStep::Hold {
            entered: entered_tx,
            release: release_rx,
        });
        (entered_rx, release_tx)
    }
}

enum RestStep {
    Reply(&'static str, String),
    Hold {
        entered: Sender<()>,
        release: Receiver<(&'static str, String)>,
    },
}

struct StubRest {
    url: String,
    steps: Arc<Mutex<std::collections::VecDeque<RestStep>>>,
}

impl StubRest {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let steps = Arc::new(Mutex::new(std::collections::VecDeque::new()));
        let shared = steps.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let shared = shared.clone();
                std::thread::spawn(move || {
                    let _ = read_http(&mut stream);
                    let step = shared.lock().unwrap().pop_front();
                    match step {
                        Some(RestStep::Reply(status, body)) => {
                            write_http(&mut stream, status, &body);
                        }
                        Some(RestStep::Hold { entered, release }) => {
                            let _ = entered.send(());
                            if let Ok((status, body)) = release.recv() {
                                write_http(&mut stream, status, &body);
                            }
                        }
                        None => write_http(&mut stream, "503 Service Unavailable", ""),
                    }
                });
            }
        });
        Self { url, steps }
    }

    fn queue_reply(&self, status: &'static str, body: String) {
        self.steps
            .lock()
            .unwrap()
            .push_back(RestStep::Reply(status, body));
    }

    fn hold_next(&self) -> (Receiver<()>, Sender<(&'static str, String)>) {
        let (entered_tx, entered_rx) = channel();
        let (release_tx, release_rx) = channel();
        self.steps.lock().unwrap().push_back(RestStep::Hold {
            entered: entered_tx,
            release: release_rx,
        });
        (entered_rx, release_tx)
    }
}

fn encoded_batch(
    role: Role,
    checkpoint: u64,
    as_of_ms: u64,
    snapshot: alm_core::projection::ProjectionSnapshot,
) -> String {
    let mut value = alm_sync::wire::encode_batch(&alm_core::projection::ProjectionBatch {
        role,
        checkpoint,
        as_of_ms,
        snapshot: Some(snapshot),
        rows: None,
    });
    if !value["rows"].is_null() {
        value["row_hashes"] = alm_sync::delta::hashes(&value["rows"]);
    }
    value.to_string()
}

fn seed_rest_session(
    root: &std::path::Path,
    auth_url: &str,
    rest_url: &str,
) -> (Trial, MemoryStore) {
    let store = MemoryStore::default();
    let mut trial = Trial::open(root, Some(day())).unwrap();
    trial.credentials = Box::new(store.clone());
    trial
        .settings_rest(&RestForm::new(rest_url, auth_url, "synthetic"))
        .unwrap();
    trial
        .rest_login(&LoginForm::new(EMAIL, "synthetic-password"))
        .unwrap();
    let seed = trial.authority.pull(Role::Owner, None).unwrap();
    trial.store_batch(&seed).unwrap();
    trial.reload_projection().unwrap();
    (trial, store)
}

fn cmd<'a>(state: &'a std::sync::Mutex<Trial>, name: &str) -> State<'a, std::sync::Mutex<Trial>> {
    State::for_test(state, name).unwrap()
}

#[test]
fn held_background_pull_does_not_block_local_commands() {
    let root = Root::new("sync-held-pull");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);

    // Prepare a snapshot containing a second-device customer.
    trial
        .authority
        .submit(
            Role::Owner,
            &RequestId::new("sync-other-dev-cust").unwrap(),
            &Intent::SaveCustomer(CustomerContact {
                name: "Background Arrived".into(),
                ..Default::default()
            }),
        )
        .unwrap();
    let updated = trial.authority.pull(Role::Owner, None).unwrap();
    let updated_reply = encoded_batch(
        Role::Owner,
        updated.checkpoint,
        1_700_000_120_000,
        updated.snapshot.unwrap(),
    );
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic"));
    trial.draw("bill").unwrap();

    let (entered, release) = rest.hold_next();
    let state = Arc::new(Mutex::new(trial));
    let bg_state = state.clone();
    let bg =
        std::thread::spawn(move || commands::sync_pull(cmd(&bg_state, "sync_pull"), "bill".into()));
    entered.recv_timeout(WAIT).expect("pull reached stub");

    // Every device-only command completes while the pull waits on the stub.
    crate::bill_entry::commands::bill_add(
        cmd(&state, "bill_add"),
        serde_json::from_value(json!({"product": "1", "quantity": "2"})).unwrap(),
    )
    .unwrap();
    crate::bill_entry::commands::bill_live(
        cmd(&state, "bill_live"),
        serde_json::from_value(json!({"line": "1", "qty": "3", "_changed": "qty"})).unwrap(),
    )
    .unwrap();
    crate::bill_entry::commands::bill_header(
        cmd(&state, "bill_header"),
        serde_json::from_value(json!({
            "customer": "batch1-customer",
            "date": "2025-04-30",
            "intent": "save"
        }))
        .unwrap(),
    )
    .unwrap();
    crate::bill_entry::commands::bill_item_search(cmd(&state, "bill_item_search"), "lime".into())
        .unwrap();
    crate::customers::customer_edit(cmd(&state, "customer_edit"), "new".into()).unwrap();
    crate::customers::customer_close(cmd(&state, "customer_close")).unwrap();
    let before = commands::screen(cmd(&state, "screen"), "customers".into()).unwrap();
    assert!(!before.contains("Background Arrived"));

    release.send(("200 OK", updated_reply)).unwrap();
    let reply = bg.join().unwrap().unwrap();
    assert!(reply.changed && !reply.force);
    assert_eq!(reply.dot, "syncdot ok");
    let after = commands::screen(cmd(&state, "screen"), "customers".into()).unwrap();
    assert!(after.contains("Background Arrived"), "{after}");
}

#[test]
fn held_early_renewal_does_not_block_local_commands_or_foreground_send() {
    let root = Root::new("sync-held-renew");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let cp = trial.projection.checkpoint().unwrap().unwrap().0;
    // Rotate to a token that is inside the 75s refresh margin but not yet expired.
    auth.queue_reply(
        "200 OK",
        token_json("owner", "refresh-early", now_secs() + 45),
    );
    trial.renew_session_token().unwrap();
    let hits_before = auth.refresh_hits.load(Ordering::Relaxed);
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic"));
    trial.draw("bill").unwrap();

    let (auth_entered, auth_release) = auth.hold_next_refresh();
    let (rest_entered, rest_release) = rest.hold_next();
    let state = Arc::new(Mutex::new(trial));
    let bg_state = state.clone();
    let bg =
        std::thread::spawn(move || commands::sync_pull(cmd(&bg_state, "sync_pull"), "bill".into()));
    auth_entered
        .recv_timeout(WAIT)
        .expect("refresh reached stub");

    // Local commands proceed immediately while refresh waits.
    crate::bill_entry::commands::bill_add(
        cmd(&state, "bill_add"),
        serde_json::from_value(json!({"product": "1", "quantity": "1"})).unwrap(),
    )
    .unwrap();
    commands::screen(cmd(&state, "screen"), "customers".into()).unwrap();

    // A second sync_pull must not trigger a second refresh token exchange.
    let second = commands::sync_pull(cmd(&state, "sync_pull"), "customers".into()).unwrap();
    assert!(!second.changed && !second.force);
    assert_eq!(auth.refresh_hits.load(Ordering::Relaxed), hits_before + 1);

    // Foreground send uses the present non-expired access token without starting a second refresh.
    let ok_rest = StubRest::start();
    ok_rest.queue_reply("200 OK", json!({"done": true}).to_string());
    ok_rest.queue_reply(
        "200 OK",
        format!(r#"{{"role":"owner","checkpoint":{cp},"as_of_ms":1700000000000,"rows":null}}"#),
    );
    {
        let mut t = state.lock().unwrap();
        let old_rest = t.rest.take();
        t.rest = Some(
            RestAuthority::new(&ok_rest.url, "synthetic").with_token(Role::Owner, "still-valid"),
        );
        let sent = t.send(&Intent::RecordRestore);
        assert!(sent.is_ok(), "{sent:?}");
        t.rest = old_rest;
    }
    assert_eq!(auth.refresh_hits.load(Ordering::Relaxed), hits_before + 1);

    // Releasing auth stores the new refresh token at once — even while the pull is still held.
    auth_release
        .send((
            "200 OK",
            token_json("owner", "refresh-2", now_secs() + 3600),
        ))
        .unwrap();
    rest_entered
        .recv_timeout(WAIT)
        .expect("pull reached stub after refresh");
    assert_eq!(store.entries()[USER], "refresh-2");

    rest_release
        .send((
            "200 OK",
            format!(r#"{{"role":"owner","checkpoint":{cp},"as_of_ms":1700000005000,"rows":null}}"#),
        ))
        .unwrap();
    let reply = bg.join().unwrap().unwrap();
    assert!(!reply.changed && !reply.force);
    assert_eq!(reply.dot, "syncdot ok");
}

#[test]
fn expired_token_during_renewal_refuses_send_plainly_without_outbox_change() {
    let root = Root::new("sync-expired-renew");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let cp = trial.projection.checkpoint().unwrap().unwrap().0;
    // Rotate to an already-expired access token.
    auth.queue_reply(
        "200 OK",
        token_json("owner", "refresh-expired", now_secs().saturating_sub(10)),
    );
    trial.renew_session_token().unwrap();
    let hits_before = auth.refresh_hits.load(Ordering::Relaxed);
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic"));

    let (auth_entered, auth_release) = auth.hold_next_refresh();
    let state = Arc::new(Mutex::new(trial));
    let bg_state = state.clone();
    let bg =
        std::thread::spawn(move || commands::sync_pull(cmd(&bg_state, "sync_pull"), "bill".into()));
    auth_entered
        .recv_timeout(WAIT)
        .expect("refresh reached stub");

    let err = state
        .lock()
        .unwrap()
        .send(&Intent::RecordRestore)
        .unwrap_err();
    assert_eq!(err, RENEWAL_IN_PROGRESS);
    assert!(
        state
            .lock()
            .unwrap()
            .outbox
            .unresolved()
            .unwrap()
            .is_empty()
    );
    assert_eq!(auth.refresh_hits.load(Ordering::Relaxed), hits_before + 1);

    rest.queue_reply(
        "200 OK",
        format!(r#"{{"role":"owner","checkpoint":{cp},"as_of_ms":1700000005000,"rows":null}}"#),
    );
    auth_release
        .send((
            "200 OK",
            token_json("owner", "refresh-2", now_secs() + 3600),
        ))
        .unwrap();
    let _ = bg.join().unwrap().unwrap();
}

#[test]
fn hung_renewal_expires_by_lease_and_late_refusal_is_dropped() {
    let root = Root::new("sync-hung-lease");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    trial.renewal_lease = Duration::from_millis(60);
    let cp = trial.projection.checkpoint().unwrap().unwrap().0;
    // Rotate to a token inside the refresh margin so the next sync_pull refreshes immediately.
    auth.queue_reply(
        "200 OK",
        token_json("owner", "refresh-soon", now_secs() + 30),
    );
    trial.renew_session_token().unwrap();
    let hits_before = auth.refresh_hits.load(Ordering::Relaxed);
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic"));

    let (hung_entered, hung_release) = auth.hold_next_refresh();
    auth.queue_reply(
        "200 OK",
        token_json("owner", "refresh-2", now_secs() + 3600),
    );
    rest.queue_reply(
        "200 OK",
        format!(r#"{{"role":"owner","checkpoint":{cp},"as_of_ms":1700000005000,"rows":null}}"#),
    );

    let state = Arc::new(Mutex::new(trial));
    let bg_state = state.clone();
    let hung =
        std::thread::spawn(move || commands::sync_pull(cmd(&bg_state, "sync_pull"), "bill".into()));
    hung_entered
        .recv_timeout(WAIT)
        .expect("hung refresh entered");

    // Wait for the lease to expire (condition check, not a blind action).
    let deadline = std::time::Instant::now() + WAIT;
    while state.lock().unwrap().renewal_active() {
        assert!(std::time::Instant::now() < deadline, "lease did not expire");
        std::thread::yield_now();
    }

    // A second sync_pull takes over, renews, and stores refresh-2.
    let ok = commands::sync_pull(cmd(&state, "sync_pull"), "bill".into()).unwrap();
    assert!(!ok.force);
    assert_eq!(store.entries()[USER], "refresh-2");
    assert_eq!(auth.refresh_hits.load(Ordering::Relaxed), hits_before + 2);

    // Releasing the hung renewal with a refusal must be dropped.
    hung_release
        .send((
            "400 Bad Request",
            r#"{"error_code":"refresh_token_not_found","msg":"Invalid Refresh Token"}"#.into(),
        ))
        .unwrap();
    let late = hung.join().unwrap().unwrap();
    assert!(!late.force);
    assert!(state.lock().unwrap().session.is_some());
    assert_eq!(store.entries()[USER], "refresh-2");
}

#[test]
fn stale_background_pull_is_dropped_on_checkpoint_signout_and_connection_change() {
    // 1. Checkpoint moved meanwhile.
    let root = Root::new("sync-drop-cp");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let old_snap = trial.authority.pull(Role::Owner, None).unwrap();
    trial
        .authority
        .submit(
            Role::Owner,
            &RequestId::new("sync-newer-cust").unwrap(),
            &Intent::SaveCustomer(CustomerContact {
                name: "Newer Customer".into(),
                ..Default::default()
            }),
        )
        .unwrap();
    let newer_snap = trial.authority.pull(Role::Owner, None).unwrap();
    let old_reply = encoded_batch(
        Role::Owner,
        old_snap.checkpoint + 1,
        1_700_000_000_000,
        old_snap.snapshot.unwrap(),
    );
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic"));

    let (entered, release) = rest.hold_next();
    let state = Arc::new(Mutex::new(trial));
    let bg_state = state.clone();
    let bg = std::thread::spawn(move || {
        commands::sync_pull(cmd(&bg_state, "sync_pull"), "customers".into())
    });
    entered.recv_timeout(WAIT).unwrap();

    // A command stores a newer checkpoint while the pull waits.
    {
        let mut t = state.lock().unwrap();
        t.store_batch(&newer_snap).unwrap();
        t.reload_projection().unwrap();
    }
    release.send(("200 OK", old_reply)).unwrap();
    let reply = bg.join().unwrap().unwrap();
    assert!(!reply.changed && !reply.force);
    let html = commands::screen(cmd(&state, "screen"), "customers".into()).unwrap();
    assert!(html.contains("Newer Customer"), "{html}");

    // 2. Signed out meanwhile (even if server answers Denied, it must be dropped).
    let root = Root::new("sync-drop-logout");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic"));
    let (entered, release) = rest.hold_next();
    let state = Arc::new(Mutex::new(trial));
    let bg_state = state.clone();
    let bg = std::thread::spawn(move || {
        commands::sync_pull(cmd(&bg_state, "sync_pull"), "customers".into())
    });
    entered.recv_timeout(WAIT).unwrap();
    crate::dev_authority::rest_logout(cmd(&state, "rest_logout")).unwrap();
    release
        .send(("403 Forbidden", r#"{"code":"ALM06"}"#.into()))
        .unwrap();
    let reply = bg.join().unwrap().unwrap();
    assert!(!reply.force);
    assert!(!state.lock().unwrap().revoked);

    // 3. Old session's Denied arriving after signing back in must not kill the new session.
    let root = Root::new("sync-drop-relogin");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic"));
    let (entered, release) = rest.hold_next();
    let state = Arc::new(Mutex::new(trial));
    let bg_state = state.clone();
    let bg = std::thread::spawn(move || {
        commands::sync_pull(cmd(&bg_state, "sync_pull"), "customers".into())
    });
    entered.recv_timeout(WAIT).unwrap();
    crate::dev_authority::rest_logout(cmd(&state, "rest_logout")).unwrap();
    crate::dev_authority::rest_login(
        cmd(&state, "rest_login"),
        serde_json::from_value(json!({"email": EMAIL, "password": "pw"})).unwrap(),
    )
    .unwrap();
    release
        .send(("403 Forbidden", r#"{"code":"ALM06"}"#.into()))
        .unwrap();
    let reply = bg.join().unwrap().unwrap();
    assert!(!reply.force);
    assert!(state.lock().unwrap().session.is_some());
    assert!(!state.lock().unwrap().revoked);

    // 4. Connection changed meanwhile.
    let root = Root::new("sync-drop-conn");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let snap = trial.authority.pull(Role::Owner, None).unwrap();
    let reply_body = encoded_batch(
        Role::Owner,
        snap.checkpoint + 5,
        1_700_000_000_000,
        snap.snapshot.unwrap(),
    );
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic"));
    let (entered, release) = rest.hold_next();
    let state = Arc::new(Mutex::new(trial));
    let bg_state = state.clone();
    let bg = std::thread::spawn(move || {
        commands::sync_pull(cmd(&bg_state, "sync_pull"), "customers".into())
    });
    entered.recv_timeout(WAIT).unwrap();
    crate::dev_authority::settings_rest_off(cmd(&state, "settings_rest_off")).unwrap();
    release.send(("200 OK", reply_body)).unwrap();
    let reply = bg.join().unwrap().unwrap();
    assert!(!reply.changed && !reply.force);
    assert!(state.lock().unwrap().rest_config.is_none());

    // 5. Switched account and role meanwhile (even a valid Owner batch for the old session is dropped).
    let root = Root::new("sync-drop-account-role");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let owner_snap = trial.authority.pull(Role::Owner, None).unwrap();
    let owner_reply = encoded_batch(
        Role::Owner,
        owner_snap.checkpoint + 10,
        1_700_000_000_000,
        owner_snap.snapshot.unwrap(),
    );
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic"));
    let (entered, release) = rest.hold_next();
    let state = Arc::new(Mutex::new(trial));
    let bg_state = state.clone();
    let bg = std::thread::spawn(move || {
        commands::sync_pull(cmd(&bg_state, "sync_pull"), "customers".into())
    });
    entered.recv_timeout(WAIT).unwrap();
    {
        let mut t = state.lock().unwrap();
        t.account = "other-manager-id".into();
        t.owner = false;
        t.projection =
            alm_store::ProjectionStore::open_scoped(&t.device_root, &t.account, Role::Manager)
                .unwrap();
        t.posted = crate::device::Posted::empty().unwrap();
    }
    release.send(("200 OK", owner_reply)).unwrap();
    let reply = bg.join().unwrap().unwrap();
    assert!(!reply.changed && !reply.force);
    let t = state.lock().unwrap();
    assert_eq!(t.account, "other-manager-id");
    assert_eq!(t.role(), Role::Manager);
    assert!(t.projection.checkpoint().unwrap().is_none());
}

#[test]
fn background_losing_access_forces_cleanup_and_login_screen() {
    for (name, auth_refused, status, body, expect_revoked) in [
        ("alm06", false, "403 Forbidden", r#"{"code":"ALM06"}"#, true),
        (
            "sql42501",
            false,
            "403 Forbidden",
            r#"{"code":"42501"}"#,
            true,
        ),
        (
            "wrong-role",
            false,
            "200 OK",
            r#"{"role":"manager","checkpoint":99,"as_of_ms":1000,"rows":null}"#,
            false,
        ),
        (
            "refused-refresh",
            true,
            "401 Unauthorized",
            r#"{"code":"PGRST303","message":"JWT expired"}"#,
            false,
        ),
    ] {
        let root = Root::new(name);
        let auth = StubAuth::start("owner");
        let rest = StubRest::start();
        let (mut trial, store) = seed_rest_session(&root.0, &auth.url, &rest.url);
        trial.rest = Some(RestAuthority::new(&rest.url, "synthetic"));
        trial
            .outbox
            .record("pending-1", &Intent::RecordRestore.canonical())
            .unwrap();
        let backups = root.0.join("backups");
        std::fs::create_dir_all(&backups).unwrap();
        std::fs::write(backups.join("sample.json"), "{}").unwrap();
        if auth_refused {
            auth.queue_reply(
                "400 Bad Request",
                r#"{"error_code":"refresh_token_not_found","msg":"Invalid Refresh Token"}"#.into(),
            );
        }
        rest.queue_reply(status, body.into());

        let state = Mutex::new(trial);
        let reply = commands::sync_pull(cmd(&state, "sync_pull"), "sales".into()).unwrap();
        assert!(reply.force, "{name}");
        let html = reply.html.expect("force reply must carry html");
        assert!(
            html.contains(r#"data-action="rest_login""#),
            "{name}: {html}"
        );
        let t = state.lock().unwrap();
        assert_eq!(t.revoked, expect_revoked, "{name}");
        assert!(t.session.is_none() && t.rest.is_none(), "{name}");
        assert!(t.projection.checkpoint().unwrap().is_none(), "{name}");
        assert!(store.entries().is_empty(), "{name}");
        assert_eq!(auth.logout_hits.load(Ordering::Relaxed), 1, "{name}");
        assert!(!backups.exists(), "{name}: backups removed (DEC-037)");
        assert_eq!(
            t.outbox.unresolved().unwrap().len(),
            usize::from(auth_refused),
            "{name}"
        );
    }
}

#[test]
fn footer_reports_synced_offline_since_and_recovery() {
    let root = Root::new("sync-footer");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let cp = trial.projection.checkpoint().unwrap().unwrap().0;
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic"));

    let state = Mutex::new(trial);
    rest.queue_reply(
        "200 OK",
        format!(r#"{{"role":"owner","checkpoint":{cp},"as_of_ms":1700000000000,"rows":null}}"#),
    );
    let ok = commands::sync_pull(cmd(&state, "sync_pull"), "sales".into()).unwrap();
    assert_eq!(ok.dot, "syncdot ok");
    assert!(ok.authority.contains("Synced "), "{}", ok.authority);

    // Offline keeps the original "No connection since" timestamp across retries.
    rest.queue_reply("503 Service Unavailable", String::new());
    let off1 = commands::sync_pull(cmd(&state, "sync_pull"), "sales".into()).unwrap();
    assert_eq!(off1.dot, "syncdot off");
    assert!(
        off1.authority.contains("No connection since "),
        "{}",
        off1.authority
    );
    let since_first = state.lock().unwrap().sync_status;
    rest.queue_reply("503 Service Unavailable", String::new());
    let off2 = commands::sync_pull(cmd(&state, "sync_pull"), "sales".into()).unwrap();
    assert_eq!(off2.authority, off1.authority);
    assert_eq!(state.lock().unwrap().sync_status, since_first);

    // Recovery returns to Synced + ok dot.
    rest.queue_reply(
        "200 OK",
        format!(r#"{{"role":"owner","checkpoint":{cp},"as_of_ms":1700000060000,"rows":null}}"#),
    );
    let back = commands::sync_pull(cmd(&state, "sync_pull"), "sales".into()).unwrap();
    assert_eq!(back.dot, "syncdot ok");
    assert!(back.authority.contains("Synced "), "{}", back.authority);
}

#[test]
fn data_busy_marks_new_bill_with_work_and_open_gst_form() {
    let root = Root::new("sync-data-busy");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();

    // Fresh empty bill is not busy.
    let empty_bill = trial.render("bill").unwrap();
    assert!(!empty_bill.contains("data-busy"), "{empty_bill}");

    // Adding an item marks it busy; clearing removes the mark.
    trial
        .bill_add(ProductId::new(1), std::num::NonZeroU32::new(1).unwrap())
        .unwrap();
    let with_item = trial.render("bill").unwrap();
    assert!(with_item.contains("data-busy"), "{with_item}");
    let body = trial.bill_body().unwrap();
    assert!(body.contains("data-busy"), "{body}");

    trial.fresh_bill(&[]).unwrap();
    let cleared = trial.render("bill").unwrap();
    assert!(!cleared.contains("data-busy"), "{cleared}");

    // GST Sales list is not busy; open GST form is busy.
    let gst_list = trial.render("gstsales").unwrap();
    assert!(!gst_list.contains("data-busy"), "{gst_list}");
    trial.gst_new_form().unwrap();
    let gst_form = trial.render("gstsales").unwrap();
    assert!(gst_form.contains("data-busy"), "{gst_form}");
}

// Stale-save guards, unchanged pulls, midnight rollover, and outbox retry rules.

fn other_device_set_price(trial: &mut Trial, req: &str, product_id: u64, sell_minor: i64) {
    let mut entry = trial
        .authority
        .fixture()
        .open_product_entry(Role::Owner, ProductId::new(product_id))
        .unwrap();
    let (id, new) = entry.target();
    let buy = entry.pricing().buy();
    let reviewed_sell = entry.pricing().sell();
    let tax = entry.tax.clone();
    let label = entry.label.clone();
    let pack = entry.packet_quantity;
    let reorder = entry.reorder_level;
    let item = entry.item.clone();
    let brand = entry.brand.clone();
    entry
        .apply_text(&alm_core::confirmation::ProductText {
            item: &item,
            brand: &brand,
            buy: &buy.to_rupee_text(),
            sell: &alm_core::Money::from_minor_units(sell_minor).to_rupee_text(),
            reorder_level: &reorder.map(|r| r.to_string()).unwrap_or_default(),
        })
        .unwrap();
    trial
        .authority
        .submit(
            Role::Owner,
            &RequestId::new(req).unwrap(),
            &Intent::SaveProduct(alm_sync::ProductTerms {
                id: id.value(),
                new,
                item: entry.item,
                brand: entry.brand,
                buy,
                sell: alm_core::Money::from_minor_units(sell_minor),
                reorder,
                reviewed: Some((buy, reviewed_sell)),
                pack,
                label,
                tax: Some(tax),
                costs: None,
            }),
        )
        .unwrap();
}

#[test]
fn manager_post_refuses_when_shown_rates_changed_via_sync_pull() {
    let root = Root::new("sync-mgr-post-stale");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.set_owner(false).unwrap();
    trial.draw("bill").unwrap();
    trial
        .bill_add(ProductId::new(1), std::num::NonZeroU32::new(1).unwrap())
        .unwrap();
    trial
        .bill_header(
            serde_json::from_value(json!({
                "customer": "batch1-customer",
                "date": "2025-04-30",
                "intent": "save"
            }))
            .unwrap(),
        )
        .unwrap();
    let drawn = trial.draw("bill").unwrap();
    assert!(
        drawn.contains("Posts at today's rates: <b>₹120.50</b>"),
        "{drawn}"
    );

    // Another device raises lime to ₹900; background pull updates held data without redrawing.
    other_device_set_price(&mut trial, "other-mgr-price", 1, 90_000);
    let state = Mutex::new(trial);
    let reply = commands::sync_pull(cmd(&state, "sync_pull"), "bill".into()).unwrap();
    assert!(reply.changed);

    let mut t = state.lock().unwrap();
    let posted_before = t.authority.posted_count();
    let res = t.bill_post_in("120.50", alm_core::confirmation::PaymentMode::Cash);
    assert_eq!(res, Ok(None), "must not post ₹900 when page showed ₹120.50");
    assert_eq!(t.authority.posted_count(), posted_before);
    assert!(
        t.entered
            .as_ref()
            .is_some_and(|e| e.paid.minor_units() == 12_050),
        "entered payment preserved for review"
    );
    let redrawn = t.draw("bill").unwrap();
    assert!(
        redrawn.contains("Posts at today's rates: <b>₹900.00</b>"),
        "{redrawn}"
    );
    // Pressing Post again after seeing ₹900 succeeds at ₹900.
    let invoice = t
        .bill_post_in("120.50", alm_core::confirmation::PaymentMode::Cash)
        .unwrap();
    assert!(invoice.is_some());
}

#[test]
fn edit_bill_untyped_new_line_is_refused_stale_when_price_changed_via_sync_pull() {
    let root = Root::new("sync-edit-bill-stale");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.draw("bill").unwrap();
    trial
        .bill_add(ProductId::new(1), std::num::NonZeroU32::new(1).unwrap())
        .unwrap();
    trial
        .bill_header(
            serde_json::from_value(json!({
                "customer": "batch1-customer",
                "date": "2025-04-30",
                "intent": "save"
            }))
            .unwrap(),
        )
        .unwrap();
    let terms: crate::billing::Terms = serde_json::from_value(json!({
        "date": "2025-04-30",
        "paid": "0"
    }))
    .unwrap();
    trial.sale_prepare(&terms).unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    trial.sale_confirm(serial).unwrap();
    let id = trial.local_draft(1);
    trial.sale_edit_open(id).unwrap();

    // Add Soda (product 2) at its default rate (₹62.50), untyped.
    let mut add = std::collections::HashMap::new();
    add.insert("intent".into(), "add".into());
    add.insert("add_product".into(), "2".into());
    add.insert("add_qty".into(), "1".into());
    trial.sale_edit_save(add).unwrap();
    let modal_before = trial.sales_modal().unwrap();
    assert!(
        modal_before
            .contains(r#"id="edit-rate-1" name="rate_1" inputmode="decimal" value="62.50""#),
        "{modal_before}"
    );

    // Another device changes Soda to ₹555; background pull arrives without redrawing dialog.
    other_device_set_price(&mut trial, "other-edit-price", 2, 55_500);
    let state = Mutex::new(trial);
    let reply = commands::sync_pull(cmd(&state, "sync_pull"), "sales".into()).unwrap();
    assert!(reply.changed);

    let mut t = state.lock().unwrap();
    let mut save = std::collections::HashMap::new();
    save.insert("intent".into(), "save".into());
    save.insert("rate_1".into(), "62.50".into());
    save.insert("qty_1".into(), "1".into());
    let err = t.sale_edit_save(save).unwrap_err();
    assert_eq!(err, crate::sale_edit::STALE_EDIT);

    // Redrawing the dialog now shows ₹555.00 from the current book.
    let modal_after = t.sales_modal().unwrap();
    assert!(
        modal_after
            .contains(r#"id="edit-rate-1" name="rate_1" inputmode="decimal" value="555.00""#),
        "{modal_after}"
    );
}

#[test]
fn crate_builder_keeps_shown_price_on_save_and_refreshes_on_contents_or_draw() {
    let root = Root::new("sync-crate-price");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.draw("bill").unwrap();
    trial.bill_crate_build(None).unwrap();

    // Pick product 1 (Lime, Case sell = ₹120.50, qty 6 => suggested ₹723).
    let mut pick = std::collections::HashMap::new();
    pick.insert("intent".into(), "pick".into());
    pick.insert("product_0".into(), "1".into());
    pick.insert("product_q_0".into(), "Synthetic Lime".into());
    pick.insert("qty_0".into(), "6".into());
    pick.insert("unit_0".into(), "Case".into());
    pick.insert("_changed".into(), "product_0 unit_0".into());
    trial.bill_crate_builder(pick).unwrap();
    assert_eq!(trial.crate_builder.as_ref().unwrap().price, "723");

    // Another device raises Lime to ₹777; sync_pull updates held data without redrawing dialog.
    other_device_set_price(&mut trial, "other-crate-price", 1, 77_700);
    let state = Mutex::new(trial);
    let reply = commands::sync_pull(cmd(&state, "sync_pull"), "bill".into()).unwrap();
    assert!(reply.changed);

    // Submit "Add to Bill" with the shown price 723: the row gets ₹723, NOT 4662.
    let mut save = std::collections::HashMap::new();
    save.insert("intent".into(), "save".into());
    save.insert("name".into(), "Mixed Crate".into());
    save.insert("product_0".into(), "1".into());
    save.insert("product_q_0".into(), "Synthetic Lime".into());
    save.insert("qty_0".into(), "6".into());
    save.insert("unit_0".into(), "Case".into());
    save.insert("price".into(), "723".into());
    let mut t = state.lock().unwrap();
    t.bill_crate_builder(save).unwrap();
    let (draft, _) = t.current.as_ref().unwrap();
    assert_eq!(
        draft.crate_rows()[0].rate(),
        Some(alm_core::Money::from_minor_units(72_300)),
        "crate row must use the price shown in the box"
    );

    // Drawing the modal untouched reflects the current book suggestion.
    t.bill_crate_build(None).unwrap();
    let mut pick2 = std::collections::HashMap::new();
    pick2.insert("intent".into(), "pick".into());
    pick2.insert("product_0".into(), "1".into());
    pick2.insert("product_q_0".into(), "Synthetic Lime".into());
    pick2.insert("qty_0".into(), "6".into());
    pick2.insert("unit_0".into(), "Case".into());
    pick2.insert("_changed".into(), "product_0 unit_0".into());
    t.bill_crate_builder(pick2).unwrap();
    assert_eq!(t.crate_builder.as_ref().unwrap().price, "4662");
    other_device_set_price(&mut t, "other-crate-price-2", 1, 10_000);
    drop(t);
    commands::sync_pull(cmd(&state, "sync_pull"), "bill".into()).unwrap();
    let mut t = state.lock().unwrap();
    let modal = t.crate_builder_modal(false).unwrap();
    assert!(modal.contains(r#"value="600""#), "{modal}");
}

#[test]
fn product_save_checks_reviewed_rates_after_nav_and_omits_unchanged_costs() {
    let root = Root::new("sync-product-stale");
    let trial = Trial::open(&root.0, Some(day())).unwrap();
    let state = Mutex::new(trial);
    let pid = || serde_json::from_value(json!("1")).unwrap();
    crate::products::product_edit(cmd(&state, "product_edit"), pid()).unwrap();
    {
        let mut t = state.lock().unwrap();
        let opened = t.products.form.as_ref().unwrap();
        assert_eq!(opened.pricing().sell().minor_units(), 12_050);
        other_device_set_price(&mut t, "other-prod-price", 1, 77_700);
    }
    commands::sync_pull(cmd(&state, "sync_pull"), "products".into()).unwrap();
    // Navigate away and back: form stays open with old sell rate.
    commands::screen(cmd(&state, "screen"), "stock".into()).unwrap();
    let back = commands::screen(cmd(&state, "screen"), "products".into()).unwrap();
    assert!(back.contains(r#"value="120.50""#), "{back}");

    let err = {
        let mut t = state.lock().unwrap();
        let extra = t.products.extra.clone();
        let entry = t.products.form.clone().unwrap();
        t.product_save(&crate::products::Form {
            item: entry.item.clone(),
            brand: entry.brand.clone(),
            buy: entry.pricing().buy().to_rupee_text(),
            sell: entry.pricing().sell().to_rupee_text(),
            reorder: entry
                .reorder_level
                .map(|r| r.to_string())
                .unwrap_or_default(),
            pack: entry.packet_quantity.map_or(1, |p| p.get()).to_string(),
            avg: Some(extra.avg),
            opening: Some(extra.opening),
            ..Default::default()
        })
        .unwrap_err()
    };
    assert_eq!(
        err,
        "This product changed on another device — open it again."
    );
    let t = state.lock().unwrap();
    let on_server = t
        .authority
        .fixture()
        .open_product_entry(Role::Owner, ProductId::new(1))
        .unwrap();
    assert_eq!(on_server.pricing().sell().minor_units(), 77_700);
    drop(t);

    // Reopening product 1 now shows ₹777.00.
    let reopened = crate::products::product_edit(cmd(&state, "product_edit"), pid()).unwrap();
    assert!(reopened.contains(r#"value="777.00""#), "{reopened}");

    // Seed product 1 with buy=900 and avg=500, then open it. Receiving more at buy=900
    // moves the weighted-average cost while keeping (buy, sell) unchanged.
    {
        let mut t = state.lock().unwrap();
        let entry = t
            .authority
            .fixture()
            .open_product_entry(Role::Owner, ProductId::new(1))
            .unwrap();
        let (id, new) = entry.target();
        let sell = entry.pricing().sell();
        t.authority
            .submit(
                Role::Owner,
                &RequestId::new("seed-buy-avg").unwrap(),
                &Intent::SaveProduct(alm_sync::ProductTerms {
                    id: id.value(),
                    new,
                    item: entry.item.clone(),
                    brand: entry.brand.clone(),
                    buy: alm_core::Money::from_minor_units(90_000),
                    sell,
                    reorder: entry.reorder_level,
                    reviewed: Some((entry.pricing().buy(), sell)),
                    pack: entry.packet_quantity,
                    label: entry.label.clone(),
                    tax: Some(entry.tax.clone()),
                    costs: Some(alm_core::confirmation::ProductCosts {
                        average: Some(alm_core::Money::from_minor_units(50_000)),
                        opening: None,
                    }),
                }),
            )
            .unwrap();
    }
    commands::sync_pull(cmd(&state, "sync_pull"), "products".into()).unwrap();
    crate::products::product_edit(cmd(&state, "product_edit"), pid()).unwrap();

    // Changing avg cost on another device (via receiving goods at the same buy price) is NOT
    // overwritten when Save edits only brand without touching avg or opening cost boxes.
    let before_avg = {
        let mut t = state.lock().unwrap();
        let before = t
            .authority
            .fixture()
            .product_costs(Role::Owner, ProductId::new(1))
            .unwrap()
            .0;
        let po = alm_sync::Intent::SavePurchaseOrder(alm_sync::PurchaseOrderTerms {
            supplier: Some((None, "Synthetic Supplier".into())),
            date: Some(day()),
            note: String::new(),
            lines: vec![alm_sync::PurchaseLineTerms {
                item: "Synthetic Lime".into(),
                product: Some(1),
                ordered: 5,
                rate: alm_core::Money::from_minor_units(90_000),
            }],
        });
        let created = t
            .authority
            .submit(Role::Owner, &RequestId::new("other-po-cost").unwrap(), &po)
            .unwrap();
        let alm_sync::Outcome::Created(po_id) = created else {
            panic!("expected created PO");
        };
        t.authority
            .submit(
                Role::Owner,
                &RequestId::new("other-recv-cost").unwrap(),
                &Intent::ReceivePurchaseOrder {
                    po: po_id,
                    date: Some(day()),
                    today: day(),
                    lines: vec![(5, alm_core::Money::from_minor_units(90_000))],
                    remaining: vec![5],
                },
            )
            .unwrap();
        before
    };
    commands::sync_pull(cmd(&state, "sync_pull"), "products".into()).unwrap();
    let mut t = state.lock().unwrap();
    let server_avg = t
        .authority
        .fixture()
        .product_costs(Role::Owner, ProductId::new(1))
        .unwrap()
        .0;
    assert_ne!(server_avg, before_avg, "receiving should move avg cost");
    let extra = t.products.extra.clone();
    let entry = t.products.form.clone().unwrap();
    t.product_save(&crate::products::Form {
        item: entry.item.clone(),
        brand: "UpdatedBrand".into(),
        buy: entry.pricing().buy().to_rupee_text(),
        sell: entry.pricing().sell().to_rupee_text(),
        reorder: entry
            .reorder_level
            .map(|r| r.to_string())
            .unwrap_or_default(),
        pack: entry.packet_quantity.map_or(1, |p| p.get()).to_string(),
        avg: Some(extra.avg),
        opening: Some(extra.opening),
        ..Default::default()
    })
    .unwrap();
    let after_avg = t
        .authority
        .fixture()
        .product_costs(Role::Owner, ProductId::new(1))
        .unwrap()
        .0;
    assert_eq!(
        after_avg, server_avg,
        "untouched avg/opening must not overwrite server avg cost"
    );
}

#[test]
fn settings_profile_does_not_overwrite_reorder_changed_on_another_device() {
    let root = Root::new("sync-settings-reorder");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let html = trial.draw("settings").unwrap();
    assert!(html.contains(r#"name="reorder""#));

    // Another device sets reorder default to 9; sync_pull updates held data.
    trial
        .authority
        .submit(
            Role::Owner,
            &RequestId::new("other-reorder-9").unwrap(),
            &Intent::SetReorderDefault { level: 9 },
        )
        .unwrap();
    let state = Mutex::new(trial);
    commands::sync_pull(cmd(&state, "sync_pull"), "settings".into()).unwrap();

    // Save Profile with tagline edited, reorder untouched ("5" == reorder_was "5").
    let mut t = state.lock().unwrap();
    let form: crate::settings::Profile = serde_json::from_value(json!({
        "name": "Shop",
        "tagline": "New tagline",
        "owner": "Owner",
        "mobile": "9000000001",
        "address": "Road",
        "loading": "0",
        "loading_was": "0",
        "gstin": "",
        "fssai": "",
        "reorder": "5",
        "reorder_was": "5"
    }))
    .unwrap();
    t.settings_profile(&form, 100).unwrap();
    assert_eq!(
        t.reorder_default().unwrap(),
        9,
        "untouched reorder must not overwrite 9 back to 5"
    );

    // Changing reorder explicitly ("7" != "5") updates the authority.
    let changed: crate::settings::Profile = serde_json::from_value(json!({
        "name": "Shop",
        "tagline": "New tagline",
        "owner": "Owner",
        "mobile": "9000000001",
        "address": "Road",
        "loading": "0",
        "loading_was": "0",
        "gstin": "",
        "fssai": "",
        "reorder": "7",
        "reorder_was": "5"
    }))
    .unwrap();
    t.settings_profile(&changed, 101).unwrap();
    assert_eq!(t.reorder_default().unwrap(), 7);
}

#[test]
fn manager_unchanged_full_pull_does_not_rebuild_even_when_checkpoint_moves() {
    let root = Root::new("sync-mgr-unchanged");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.set_owner(false).unwrap();
    trial.draw("customers").unwrap();
    let state = Mutex::new(trial);

    // First pull is already cached; a second pull with nothing new must not rebuild.
    let r0 = commands::sync_pull(cmd(&state, "sync_pull"), "customers".into()).unwrap();
    assert!(
        !r0.changed,
        "unchanged Manager pull must return changed=false"
    );
    let rebuilds_before = state.lock().unwrap().rebuilds();

    // Owner records a backup restore (Owner-only activity row): checkpoint advances, Manager rows match.
    state
        .lock()
        .unwrap()
        .authority
        .submit(
            Role::Owner,
            &RequestId::new("owner-only-restore").unwrap(),
            &Intent::RecordRestore,
        )
        .unwrap();
    let cp_before = state
        .lock()
        .unwrap()
        .projection
        .checkpoint()
        .unwrap()
        .unwrap()
        .0;
    let r1 = commands::sync_pull(cmd(&state, "sync_pull"), "customers".into()).unwrap();
    assert!(
        !r1.changed,
        "checkpoint-only move with identical Manager rows must return changed=false"
    );
    let t = state.lock().unwrap();
    assert_eq!(t.rebuilds(), rebuilds_before, "must not rebuild book");
    let cp_after = t.projection.checkpoint().unwrap().unwrap().0;
    assert!(cp_after > cp_before, "checkpoint must advance");
}

#[test]
fn expired_token_failure_allows_pressing_again_without_unknown_outcome() {
    let root = Root::new("sync-press-again");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic"));

    // Mark a renewal active so token renewal returns RENEWAL_IN_PROGRESS when server returns 401.
    trial.renewing = Some(crate::device::RenewInFlight {
        id: 1,
        started: std::time::Instant::now(),
    });
    trial.next_renew_id = 1;
    let intent = Intent::SaveCustomer(CustomerContact {
        name: "Press Again Cust".into(),
        ..Default::default()
    });
    rest.queue_reply(
        "401 Unauthorized",
        r#"{"code":"PGRST301","message":"JWT expired"}"#.into(),
    );
    let err = trial.send(&intent).unwrap_err();
    assert_eq!(err, RENEWAL_IN_PROGRESS);
    assert!(
        trial.outbox.unresolved().unwrap().is_empty(),
        "401 before execution must not leave an unknown outbox entry"
    );

    // Clear the active renewal and retry the same user action: sends a new request and succeeds.
    trial.clear_renewal(1);
    rest.queue_reply("200 OK", r#"{"done":true}"#.into());
    let cp = trial.projection.checkpoint().unwrap().unwrap().0;
    rest.queue_reply(
        "200 OK",
        format!(r#"{{"role":"owner","checkpoint":{cp},"as_of_ms":1700000060000,"rows":null}}"#),
    );
    trial.send(&intent).expect("pressing again must succeed");

    // Contrast: 503 Unavailable may have executed, so it stays unknown and blocks resend.
    let intent2 = Intent::SaveCustomer(CustomerContact {
        name: "Unknown Cust".into(),
        ..Default::default()
    });
    rest.queue_reply("503 Service Unavailable", String::new());
    let _ = trial.send(&intent2).unwrap_err();
    assert_eq!(trial.outbox.unresolved().unwrap().len(), 1);
    let blocked = trial.send(&intent2).unwrap_err();
    assert!(
        blocked.starts_with("Outcome unknown for request "),
        "{blocked}"
    );
}

#[test]
fn backup_restore_checks_token_before_changing_settings_or_projection() {
    let root = Root::new("sync-backup-token");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic"));
    let backup_name = trial.backup_create().unwrap();
    let cp_before = trial.projection.checkpoint().unwrap().unwrap().0;
    let reorder_before = trial.shop.records(Role::Owner).unwrap().reorder_default;

    // Expire the session and mark a renewal active so session_token() fails immediately.
    trial.session =
        Some(alm_sync::GoTrueSession::resume(&auth.url, "synthetic", "seed-refresh-0").unwrap());
    auth.queue_reply(
        "200 OK",
        token_json("owner", "expired-ref", now_secs().saturating_sub(120)),
    );
    let _ = trial.session.as_mut().unwrap().renew_access_token();
    trial.renewing = Some(crate::device::RenewInFlight {
        id: 7,
        started: std::time::Instant::now(),
    });
    trial.next_renew_id = 7;

    let err = trial.backup_restore(&backup_name).unwrap_err();
    assert_eq!(err, RENEWAL_IN_PROGRESS);
    assert_eq!(
        trial.projection.checkpoint().unwrap().unwrap().0,
        cp_before,
        "projection must not be cleared when token check fails"
    );
    assert_eq!(
        trial.shop.records(Role::Owner).unwrap().reorder_default,
        reorder_before,
        "settings must not change when token check fails"
    );
}

#[test]
fn midnight_rollover_updates_today_cashbook_triggers_offline_redraw_and_empty_bill_date() {
    use std::sync::atomic::AtomicU64;
    let root = Root::new("sync-midnight");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic"));
    // 2025-04-30 23:59 IST (UTC+05:30) = 2025-04-30 18:29:00 UTC.
    let base_ms = 1_746_037_740_000_u64;
    let clock_ms = Arc::new(AtomicU64::new(base_ms));
    let c = clock_ms.clone();
    trial.clock = Some(Arc::new(move || c.load(Ordering::Relaxed)));
    trial.utc_offset_minutes = 330;

    let d1 = alm_core::BillDate::new(2025, 4, 30).unwrap();
    let d2 = alm_core::BillDate::new(2025, 5, 1).unwrap();
    assert_eq!(trial.today().unwrap(), d1);
    let bill1 = trial.draw("bill").unwrap();
    assert!(bill1.contains(r#"value="2025-04-30""#), "{bill1}");

    // Cross midnight by 2 minutes (2025-05-01 00:01 IST).
    clock_ms.store(base_ms + 120_000, Ordering::Relaxed);
    assert_eq!(trial.today().unwrap(), d2);

    // Even with no connection, background check reports changed=true because the day turned.
    rest.queue_reply("503 Service Unavailable", String::new());
    let state = Mutex::new(trial);
    let reply = commands::sync_pull(cmd(&state, "sync_pull"), "bill".into()).unwrap();
    assert!(
        reply.changed,
        "midnight rollover must trigger redraw even offline"
    );

    // Empty New Bill with auto date updates to the new day.
    let mut t = state.lock().unwrap();
    let bill2 = t.draw("bill").unwrap();
    assert!(bill2.contains(r#"value="2025-05-01""#), "{bill2}");

    // User-chosen date on an empty bill stays when midnight crosses again.
    t.bill_header(
        serde_json::from_value(json!({
            "customer": "",
            "date": "2025-04-29",
            "intent": "select"
        }))
        .unwrap(),
    )
    .ok();
    // Explicitly test choosing a date via bill_header_live (works without customer).
    t.bill_header_live(
        &serde_json::from_value(json!({
            "customer": "",
            "date": "2025-04-29"
        }))
        .unwrap(),
    )
    .unwrap();
    clock_ms.store(base_ms + 86_400_000 + 120_000, Ordering::Relaxed);
    let bill3 = t.draw("bill").unwrap();
    assert!(
        bill3.contains(r#"value="2025-04-29""#),
        "user-chosen date must stay across midnight: {bill3}"
    );

    // Manager cashbook accepts the new live today() date after midnight.
    t.owner = false;
    let new_day = t.today().unwrap();
    let res = t.cash_entry(crate::cashbook::Entry {
        id: String::new(),
        date: new_day.to_string(),
        cash: "0".into(),
        paytm: "0".into(),
        phonepe: "0".into(),
        debt: "0".into(),
        salary: "0".into(),
        goods: "0".into(),
        misc: "0".into(),
        goods_note: String::new(),
        misc_note: String::new(),
        intent: "system".into(),
    });
    assert!(res.is_ok(), "cashbook must accept live today(): {res:?}");
}

fn payment() -> Intent {
    Intent::RecordReceipt {
        customer: "batch1-customer".into(),
        date: day(),
        amount: alm_core::Money::from_minor_units(50_000),
        online: false,
        note: String::new(),
    }
}

const EXPIRED: &str = r#"{"code":"PGRST303","message":"JWT expired"}"#;

fn renewal_running(trial: &mut Trial) {
    trial.renewing = Some(crate::device::RenewInFlight {
        id: 1,
        started: std::time::Instant::now(),
    });
}

#[test]
fn retry_whose_token_expired_stays_unknown() {
    let root = Root::new("sync-retry-expired");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic"));
    // The first answer is lost: the payment may have been recorded.
    rest.queue_reply("503 Service Unavailable", String::new());
    trial.send(&payment()).unwrap_err();
    let request = trial.outbox.unresolved().unwrap()[0].request_id.clone();
    // The same request again: the token has expired, and a renewal is running.
    renewal_running(&mut trial);
    rest.queue_reply("401 Unauthorized", EXPIRED.into());
    trial.retry(&request).unwrap_err();
    assert_eq!(
        trial.outbox.unresolved().unwrap().len(),
        1,
        "it may have been recorded: it stays unknown"
    );
    trial.clear_renewal(1);
    rest.queue_reply("200 OK", r#"{"done":true}"#.into());
    assert!(
        trial.send(&payment()).is_err(),
        "pressing again must not record the payment a second time"
    );
}

#[test]
fn saved_payment_whose_pull_fails_is_not_shown_as_failed() {
    let root = Root::new("sync-saved-pull-fail");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic"));
    // The server records the payment; the pull after it gets an answer the device cannot use.
    rest.queue_reply("200 OK", r#"{"done":true}"#.into());
    rest.queue_reply(
        "404 Not Found",
        r#"{"code":"PGRST202","message":"no such function"}"#.into(),
    );
    let first = trial.send(&payment());
    assert!(
        first.is_ok(),
        "the payment is recorded, the press answers {first:?}, and the next press records it again"
    );
}

#[test]
fn gst_bill_waiting_to_be_moved_is_sent_again_after_an_expired_token() {
    let root = Root::new("sync-gst-once");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic"));
    let intent = Intent::RecordRestore;
    trial
        .outbox
        .record("gstimport:once:1", &intent.canonical())
        .unwrap();
    renewal_running(&mut trial);
    rest.queue_reply("401 Unauthorized", EXPIRED.into());
    trial
        .deliver(Role::Owner, "gstimport:once:1", &intent)
        .unwrap_err();
    // `send_once` never sends a rejected request again.
    let status = trial
        .outbox
        .get("gstimport:once:1")
        .unwrap()
        .map(|entry| entry.status);
    assert_ne!(status, Some(alm_store::OutboxStatus::Rejected));
}

#[test]
fn opening_with_a_failed_pull_shows_what_the_device_holds() {
    let root = Root::new("sync-open-offline");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (trial, store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    drop(trial);
    // The sign-in service answers, the pull does not (the stub answers 503).
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.credentials = Box::new(store.clone());
    trial.resume_session().unwrap();
    assert!(trial.session.is_some() && trial.projection.checkpoint().unwrap().is_some());
    let html = trial.draw("customers").unwrap();
    assert!(
        html.contains("Synthetic Customer"),
        "the copy on disk must be shown"
    );
}

#[test]
fn stored_copy_the_view_was_not_built_from_is_shown_after_the_next_check() {
    let root = Root::new("sync-view-rebuild");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.draw("customers").unwrap();
    // The stored copy moves on and the view does not, as when building it fails.
    trial
        .authority
        .submit(
            Role::Owner,
            &RequestId::new("view-rebuild-1").unwrap(),
            &Intent::SaveCustomer(CustomerContact {
                name: "Newer Customer".into(),
                ..Default::default()
            }),
        )
        .unwrap();
    let since = trial.projection.checkpoint().unwrap().map(|c| c.0);
    let batch = trial.authority.pull(Role::Owner, since).unwrap();
    trial.store_batch(&batch).unwrap();
    let state = Mutex::new(trial);
    commands::sync_pull(cmd(&state, "sync_pull"), "customers".into()).unwrap();
    let html = commands::screen(cmd(&state, "screen"), "customers".into()).unwrap();
    assert!(html.contains("Newer Customer"));
}

#[test]
fn answer_that_cannot_be_used_is_not_called_synced() {
    let root = Root::new("sync-footer-problem");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let cp = trial.projection.checkpoint().unwrap().unwrap().0;
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic"));
    let state = Mutex::new(trial);
    rest.queue_reply(
        "200 OK",
        format!(r#"{{"role":"owner","checkpoint":{cp},"as_of_ms":1700000000000,"rows":null}}"#),
    );
    commands::sync_pull(cmd(&state, "sync_pull"), "sales".into()).unwrap();
    rest.queue_reply(
        "404 Not Found",
        r#"{"code":"PGRST202","message":"no such function"}"#.into(),
    );
    let reply = commands::sync_pull(cmd(&state, "sync_pull"), "sales".into()).unwrap();
    assert!(
        reply.authority.contains("Sync problem since ") && reply.dot == "syncdot off",
        "{reply:?}"
    );
    let html = commands::screen(cmd(&state, "screen"), "sales".into()).unwrap();
    assert!(!html.contains(r#"data-dot="syncdot ok""#));
}

#[test]
fn changing_only_the_opening_cost_leaves_a_newer_average() {
    let root = Root::new("sync-costs-opening-only");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let set = |trial: &mut Trial, req: &str, avg: i64| {
        let entry = trial
            .authority
            .fixture()
            .open_product_entry(Role::Owner, ProductId::new(1))
            .unwrap();
        let pricing = entry.pricing();
        trial
            .authority
            .submit(
                Role::Owner,
                &RequestId::new(req).unwrap(),
                &Intent::SaveProduct(alm_sync::ProductTerms {
                    id: 1,
                    new: false,
                    item: entry.item.clone(),
                    brand: entry.brand.clone(),
                    buy: pricing.buy(),
                    sell: pricing.sell(),
                    reorder: entry.reorder_level,
                    reviewed: Some((pricing.buy(), pricing.sell())),
                    pack: None,
                    label: None,
                    tax: None,
                    costs: Some(alm_core::confirmation::ProductCosts {
                        average: Some(alm_core::Money::from_minor_units(avg)),
                        opening: None,
                    }),
                }),
            )
            .unwrap();
    };
    set(&mut trial, "avg-cost-1", 50_000);
    let state = Mutex::new(trial);
    commands::sync_pull(cmd(&state, "sync_pull"), "products".into()).unwrap();
    crate::products::product_edit(
        cmd(&state, "product_edit"),
        serde_json::from_value(json!("1")).unwrap(),
    )
    .unwrap();
    // Goods received elsewhere move the average; here only Opening Stock Cost is typed.
    set(&mut state.lock().unwrap(), "avg-cost-2", 70_000);
    commands::sync_pull(cmd(&state, "sync_pull"), "products".into()).unwrap();
    let mut t = state.lock().unwrap();
    let (entry, extra) = (t.products.form.clone().unwrap(), t.products.extra.clone());
    t.product_save(&crate::products::Form {
        item: entry.item.clone(),
        brand: entry.brand.clone(),
        buy: entry.pricing().buy().to_rupee_text(),
        sell: entry.pricing().sell().to_rupee_text(),
        reorder: entry
            .reorder_level
            .map(|r| r.to_string())
            .unwrap_or_default(),
        pack: "1".into(),
        avg: Some(extra.avg.clone()),
        opening: Some("10".into()),
        ..Default::default()
    })
    .unwrap();
    let average = t
        .authority
        .fixture()
        .product_costs(Role::Owner, ProductId::new(1))
        .unwrap()
        .0;
    assert_eq!(average.minor_units(), 70_000);
}

#[test]
fn crate_quantity_typed_and_added_at_once_is_priced_for_it() {
    let root = Root::new("sync-crate-qty-at-once");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.draw("bill").unwrap();
    trial.bill_crate_build(None).unwrap();
    let form = |qty: &str, intent: &str, changed: &str, price: &str| {
        [
            ("intent", intent),
            ("name", "Mixed Crate"),
            ("product_0", "1"),
            ("product_q_0", "Synthetic Lime"),
            ("qty_0", qty),
            ("unit_0", "Case"),
            ("_changed", changed),
            ("price", price),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect::<std::collections::HashMap<_, _>>()
    };
    trial
        .bill_crate_builder(form("6", "pick", "product_0 unit_0", "0"))
        .unwrap();
    let shown = trial.crate_builder.as_ref().unwrap().price.clone();
    assert_eq!(shown, "723");
    // 12 typed over 6, and Add to Bill pressed before the pause that sends the typing.
    trial
        .bill_crate_builder(form("12", "save", "qty_0", &shown))
        .unwrap();
    let rate = trial.current.as_ref().unwrap().0.crate_rows()[0]
        .rate()
        .unwrap();
    assert_eq!(rate.minor_units(), 144_600);
}

#[test]
fn quote_saved_beside_one_changed_on_another_device_leaves_it() {
    let root = Root::new("sync-quote-sibling");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let html = trial.draw("suppliers").unwrap();
    assert!(html.contains(r#"form="quote-1""#));
    let quotes = |trial: &Trial| {
        let all = trial
            .authority
            .fixture()
            .compare_supplier_prices(Role::Owner, None)
            .unwrap();
        let row = all
            .rows
            .iter()
            .find(|r| r.product == ProductId::new(1))
            .unwrap();
        row.prices
            .iter()
            .map(|p| p.map(|m| m.to_rupee_text()).unwrap_or_default())
            .collect::<Vec<_>>()
    };
    assert_eq!(quotes(&trial), ["69.00", "72.00"]);
    trial
        .authority
        .submit(
            Role::Owner,
            &RequestId::new("other-quote-1").unwrap(),
            &Intent::SetSupplierPrices {
                product: 1,
                rates: vec![(1, Some(alm_core::Money::from_minor_units(9_900)))],
            },
        )
        .unwrap();
    let state = Mutex::new(trial);
    commands::sync_pull(cmd(&state, "sync_pull"), "suppliers".into()).unwrap();
    // Here only the first box is typed in; was_s* carry the drawn values.
    let terms = [
        ("product", "1"),
        ("s0", "43.10"),
        ("s1", "72.00"),
        ("was_s0", "69.00"),
        ("was_s1", "72.00"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect::<std::collections::HashMap<_, _>>();
    let mut t = state.lock().unwrap();
    t.supplier_quotes(terms).unwrap();
    assert_eq!(quotes(&t), ["43.10", "99.00"]);
}

#[test]
fn session_that_ended_in_a_press_takes_the_page_away() {
    let root = Root::new("sync-session-ended");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    // The access token has expired and the sign-in service refuses to renew it.
    auth.queue_reply(
        "200 OK",
        token_json("owner", "refresh-expired", now_secs().saturating_sub(10)),
    );
    trial.renew_session_token().unwrap();
    auth.queue_reply(
        "400 Bad Request",
        r#"{"error_code":"refresh_token_not_found","msg":"Invalid Refresh Token"}"#.into(),
    );
    let state = Mutex::new(trial);
    // The foreground press itself answers with the sign-in page.
    let pressed = crate::with(&cmd(&state, "outbox_check"), "sales", |trial| {
        trial.send(&Intent::RecordRestore)
    })
    .unwrap();
    assert!(
        pressed.contains(r#"data-action="rest_login""#) && state.lock().unwrap().signed_out(),
        "{pressed}"
    );
    // And any subsequent background check also forces the sign-in page.
    let reply = commands::sync_pull(cmd(&state, "sync_pull"), "sales".into()).unwrap();
    assert!(reply.force && reply.html.unwrap().contains(r#"data-action="rest_login""#));
}

#[test]
fn product_added_while_another_device_added_one_is_saved() {
    let root = Root::new("sync-new-product-id");
    let state = Mutex::new(Trial::open(&root.0, Some(day())).unwrap());
    crate::products::product_new(cmd(&state, "product_new")).unwrap();
    let mut t = state.lock().unwrap();
    let id = t.products.form.as_ref().unwrap().target().0;
    let elsewhere = Intent::SaveProduct(alm_sync::ProductTerms {
        id: id.value(),
        new: true,
        item: "Added Elsewhere".into(),
        brand: String::new(),
        buy: alm_core::Money::from_minor_units(100),
        sell: alm_core::Money::from_minor_units(200),
        reorder: None,
        reviewed: None,
        pack: None,
        label: None,
        tax: None,
        costs: None,
    });
    t.authority
        .submit(
            Role::Owner,
            &RequestId::new("other-new-prod").unwrap(),
            &elsewhere,
        )
        .unwrap();
    let here = crate::products::Form {
        item: "Added Here".into(),
        buy: "1".into(),
        sell: "2".into(),
        pack: "1".into(),
        ..Default::default()
    };
    t.product_save(&here).unwrap();
    let list = t
        .authority
        .fixture()
        .product_list(Role::Owner, "", None)
        .unwrap();
    let names: Vec<_> = list.rows.into_iter().map(|row| row.item).collect();
    for name in ["Added Here", "Added Elsewhere"] {
        assert!(names.iter().any(|n| n == name), "{name}: {names:?}");
    }
}

#[test]
fn loading_charge_the_server_did_not_take_is_not_kept_as_saved() {
    let root = Root::new("sync-loading-unsaved");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic"));
    assert!(
        trial
            .draw("settings")
            .unwrap()
            .contains(r#"name="loading_was" value="0""#)
    );
    let form = serde_json::from_value::<crate::settings::Profile>(json!({
        "name": "Shop", "tagline": "", "owner": "", "mobile": "", "address": "",
        "loading": "5", "loading_was": "0", "gstin": "", "fssai": "",
        "reorder": "5", "reorder_was": "5"
    }))
    .unwrap();
    // The server refuses the token and a renewal is running: "press again in a moment".
    renewal_running(&mut trial);
    rest.queue_reply("401 Unauthorized", EXPIRED.into());
    trial.settings_profile(&form, 100).unwrap_err();
    trial.clear_renewal(1);
    // Settings opened again still shows 0 as the saved charge so Save sends 5 next time.
    let html = trial.draw("settings").unwrap();
    assert!(
        html.contains(r#"name="loading_was" value="0""#),
        "the server still has 0"
    );
}

#[test]
fn request_refused_as_the_session_ended_leaves_no_figures_behind() {
    let root = Root::new("sync-scrub-token-end");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic"));
    // The server refuses the token, and the sign-in service refuses to renew it.
    rest.queue_reply("401 Unauthorized", EXPIRED.into());
    auth.queue_reply(
        "400 Bad Request",
        r#"{"error_code":"refresh_token_not_found","msg":"Invalid Refresh Token"}"#.into(),
    );
    trial.send(&payment()).unwrap_err();
    assert!(trial.signed_out());
    // Nothing ran, so it is a resolved request: its text goes with the session, as the others'.
    let entry = trial.outbox.entries().unwrap().pop().unwrap();
    assert_eq!(
        (entry.status, entry.intent.as_str()),
        (alm_store::OutboxStatus::Rejected, "-")
    );
}

#[test]
fn refused_last_ignores_token_refusals_and_ended_sessions() {
    let root = Root::new("sync-refused-last-token");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic"));
    let intent = payment();
    renewal_running(&mut trial);
    rest.queue_reply("401 Unauthorized", EXPIRED.into());
    trial.send(&intent).unwrap_err();
    assert!(
        !trial.refused_last(&intent).unwrap(),
        "a refused token is not the server refusing the intent by name"
    );
    trial.clear_renewal(1);
    rest.queue_reply("401 Unauthorized", EXPIRED.into());
    auth.queue_reply(
        "400 Bad Request",
        r#"{"error_code":"refresh_token_not_found","msg":"Invalid Refresh Token"}"#.into(),
    );
    trial.send(&intent).unwrap_err();
    assert!(trial.signed_out());
    assert!(!trial.refused_last(&intent).unwrap());
}

/// A sign-in service that refuses the password "wrong" and gives no answer to any other.
fn refusing_auth() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let (_, body) = read_http(&mut stream);
            if body.contains("wrong") {
                write_http(
                    &mut stream,
                    "400 Bad Request",
                    r#"{"error_code":"invalid_credentials","msg":"Invalid login credentials"}"#,
                );
            } else {
                write_http(&mut stream, "503 Service Unavailable", "");
            }
        }
    });
    url
}

#[test]
fn refused_sign_in_says_why() {
    let root = Root::new("sync-login-refused");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial
        .settings_rest(&RestForm::new(
            "http://127.0.0.1:9",
            &refusing_auth(),
            "synthetic",
        ))
        .unwrap();
    let state = Mutex::new(trial);
    let sign_in = |password: &str| {
        crate::dev_authority::rest_login(
            cmd(&state, "rest_login"),
            serde_json::from_value(json!({"email": EMAIL, "password": password})).unwrap(),
        )
    };
    let said = |answer: &Result<String, String>, words: &str| match answer {
        Ok(html) => html.contains(words),
        Err(error) => error.contains(words),
    };
    let (first, second) = (sign_in("wrong"), sign_in("other"));
    assert!(said(&first, "Invalid login credentials"), "{first:?}");
    assert!(
        said(&second, "No answer from the sign-in service"),
        "{second:?}"
    );
}

#[test]
fn opening_with_an_answer_that_cannot_be_used_keeps_the_stored_sign_in() {
    let root = Root::new("sync-resume-bad-pull");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (trial, store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    drop(trial);
    rest.queue_reply(
        "404 Not Found",
        r#"{"code":"PGRST202","message":"no such function"}"#.into(),
    );
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.credentials = Box::new(store.clone());
    trial.resume_session().unwrap();
    assert!(trial.session.is_some());
    assert_eq!(
        store.entries().len(),
        1,
        "the next launch must not ask for the password"
    );
}

#[test]
fn signing_in_with_an_answer_that_cannot_be_used_opens_the_app() {
    let root = Root::new("sync-signin-bad-pull");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.credentials = Box::new(MemoryStore::default());
    trial
        .settings_rest(&RestForm::new(&rest.url, &auth.url, "synthetic"))
        .unwrap();
    rest.queue_reply(
        "404 Not Found",
        r#"{"code":"PGRST202","message":"no such function"}"#.into(),
    );
    let state = Mutex::new(trial);
    let answer = crate::dev_authority::rest_login(
        cmd(&state, "rest_login"),
        serde_json::from_value(json!({"email": EMAIL, "password": "synthetic"})).unwrap(),
    );
    assert!(state.lock().unwrap().session.is_some());
    assert!(
        !answer.unwrap().contains(r#"data-action="rest_login""#),
        "signed in, but the sign-in page stays"
    );
}

#[test]
fn new_sign_in_is_stored_before_the_first_pull() {
    let root = Root::new("sync-store-before-pull");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (trial, store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let old = store.entries()[USER].clone();
    drop(trial);
    // Opening the app uses the stored sign-in up and gets a new one; the pull after it may take minutes.
    let (entered, release) = rest.hold_next();
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.credentials = Box::new(store.clone());
    let opening =
        std::thread::spawn(move || trial.resume_session().map(|()| trial.session.is_some()));
    entered
        .recv_timeout(WAIT)
        .expect("the pull reached the stub");
    let kept = store.entries().get(USER).cloned();
    release
        .send(("503 Service Unavailable", String::new()))
        .unwrap();
    let _ = opening.join().unwrap();
    assert_ne!(
        kept,
        Some(old),
        "closing the app now would leave a used-up sign-in behind"
    );
}

#[test]
fn deleting_a_product_as_the_session_ends_takes_the_page_away() {
    let root = Root::new("sync-delete-product-ended");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let entry = trial
        .posted
        .open_product_entry(Role::Owner, ProductId::new(1))
        .unwrap();
    trial.products.form = Some(entry);
    auth.queue_reply(
        "200 OK",
        token_json("owner", "refresh-expired", now_secs().saturating_sub(10)),
    );
    trial.renew_session_token().unwrap();
    auth.queue_reply(
        "400 Bad Request",
        r#"{"error_code":"refresh_token_not_found","msg":"Invalid Refresh Token"}"#.into(),
    );
    let state = Mutex::new(trial);
    let answer = crate::products::product_delete(cmd(&state, "product_delete"), "confirm".into());
    assert!(answer.unwrap().contains(r#"data-action="rest_login""#));
}
