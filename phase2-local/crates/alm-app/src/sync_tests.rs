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

    /// Answers one pull as a server without any `pull_changes`: the request that names a format
    /// and the one after it that names none both find no function.
    fn queue_no_pull_function(&self) {
        for _ in 0..2 {
            self.queue_reply(
                "404 Not Found",
                r#"{"code":"PGRST202","message":"no such function"}"#.into(),
            );
        }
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
    trial.sync.renewal_lease = Duration::from_millis(60);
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
    let since_first = state.lock().unwrap().sync.status;
    rest.queue_reply("503 Service Unavailable", String::new());
    let off2 = commands::sync_pull(cmd(&state, "sync_pull"), "sales".into()).unwrap();
    assert_eq!(off2.authority, off1.authority);
    assert_eq!(state.lock().unwrap().sync.status, since_first);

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
fn a_post_is_refused_when_the_shown_rates_changed_via_sync_pull_for_both_roles() {
    for owner in [false, true] {
        post_refuses_when_shown_rates_changed(owner);
    }
}

fn post_refuses_when_shown_rates_changed(owner: bool) {
    let root = Root::new(if owner {
        "sync-own-post-stale"
    } else {
        "sync-mgr-post-stale"
    });
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.set_owner(owner).unwrap();
    trial.draw("bill").unwrap();
    trial
        .bill_add(ProductId::new(1), std::num::NonZeroU32::new(1).unwrap())
        .unwrap();
    trial
        .bill_header(
            serde_json::from_value(json!({
                "customer": "batch1-customer",
                "date": "2025-04-30",
                "paid": "120.50",
                "intent": "save"
            }))
            .unwrap(),
        )
        .unwrap();
    let drawn = trial.draw("bill").unwrap();
    assert!(
        drawn.contains(r#"data-set="paid=120.50">Paid Full</button>"#),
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
    let redrawn = t.draw("bill").unwrap();
    assert!(
        redrawn.contains(r#"name="paid" inputmode="decimal" value="120.50""#),
        "the payment typed is kept: {redrawn}"
    );
    assert!(
        redrawn.contains(r#"data-set="paid=900.00">Paid Full</button>"#),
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
fn product_save_checks_reviewed_rates_and_omits_unchanged_costs() {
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
    // The form stays open with the old sell rate.
    let open = state.lock().unwrap().draw("products").unwrap();
    assert!(open.contains(r#"value="120.5""#), "{open}");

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
    assert!(reopened.contains(r#"value="777""#), "{reopened}");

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
                ordered: 5.into(),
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
                    lines: vec![(5.into(), alm_core::Money::from_minor_units(90_000))],
                    remaining: vec![5.into()],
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

    // Save Profile with the tagline edited, on the form drawn while the level was 5.
    let mut t = state.lock().unwrap();
    let form = |reorder: &str, version: &str| -> crate::settings::Profile {
        serde_json::from_value(json!({
            "name": "Shop",
            "tagline": "New tagline",
            "owner": "Owner",
            "mobile": "9000000001",
            "address": "Road",
            "loading": "0",
            "gstin": "",
            "fssai": "",
            "reorder": reorder,
            "version": version
        }))
        .unwrap()
    };
    let error = t.settings_profile(&form("5", "0")).unwrap_err();
    assert!(
        error.contains("changed after this form was opened"),
        "{error}"
    );
    assert_eq!(
        t.reorder_default().unwrap(),
        9,
        "untouched reorder must not overwrite 9 back to 5"
    );

    // The form opened again starts from 9, and a level changed there is saved.
    let html = t.draw("settings").unwrap();
    assert!(html.contains(r#"name="version" value="1""#) && html.contains(r#"value="9""#));
    t.settings_profile(&form("7", "1")).unwrap();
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
    trial.sync.renewing = Some(crate::device::RenewInFlight {
        id: 1,
        started: std::time::Instant::now(),
    });
    trial.sync.next_renew_id = 1;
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

    // Contrast: 503 Unavailable may have executed, so pressing again retries under the same ID
    // (never minting a second entry) and resolves once the server answers.
    let intent2 = Intent::SaveCustomer(CustomerContact {
        name: "Unknown Cust".into(),
        ..Default::default()
    });
    let before = trial.outbox.entries().unwrap().len();
    rest.queue_reply("503 Service Unavailable", String::new());
    let lost = trial.send(&intent2).unwrap_err();
    assert!(
        lost.contains("Press again: it will not be saved twice"),
        "{lost}"
    );
    assert_eq!(trial.outbox.unresolved().unwrap().len(), 1);
    rest.queue_reply(ABSENT_LOOKUP.0, ABSENT_LOOKUP.1.into());
    rest.queue_reply("200 OK", r#"{"done":true}"#.into());
    rest.queue_reply(
        "200 OK",
        format!(r#"{{"role":"owner","checkpoint":{cp},"as_of_ms":1700000060000,"rows":null}}"#),
    );
    trial
        .send(&intent2)
        .expect("pressing again retries same ID");
    assert_eq!(trial.outbox.entries().unwrap().len(), before + 1);
    assert!(trial.outbox.unresolved().unwrap().is_empty());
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
    let mut stored = alm_sync::GoTrueSession::from_stored(
        &auth.url,
        "synthetic",
        "seed-refresh-0",
        USER,
        EMAIL,
        Role::Owner,
    );
    auth.queue_reply(
        "200 OK",
        token_json("owner", "expired-ref", now_secs().saturating_sub(120)),
    );
    let _ = stored.renew_access_token();
    trial.session = Some(stored);
    trial.sync.renewing = Some(crate::device::RenewInFlight {
        id: 7,
        started: std::time::Instant::now(),
    });
    trial.sync.next_renew_id = 7;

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
    trial.sync.last_answered_ms = Some(base_ms);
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
    trial.sync.renewing = Some(crate::device::RenewInFlight {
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
    rest.queue_reply(ABSENT_LOOKUP.0, ABSENT_LOOKUP.1.into());
    rest.queue_reply("200 OK", r#"{"done":true}"#.into());
    assert!(
        trial.send(&payment()).is_ok(),
        "pressing again retries the same request instead of refusing"
    );
    let entries = trial.outbox.entries().unwrap();
    assert_eq!(entries.len(), 1, "must not record a second request");
    assert_eq!(entries[0].request_id, request);
    assert!(trial.outbox.unresolved().unwrap().is_empty());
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
    rest.queue_no_pull_function();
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
    trial.open_saved_session().unwrap();
    let state = Mutex::new(trial);
    commands::sync_pull(cmd(&state, "sync_pull"), "customers".into()).unwrap();
    let mut trial = state.into_inner().unwrap();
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
    let since = trial
        .projection
        .checkpoint()
        .unwrap()
        .map(|(c, t)| alm_sync::PullSince::new(c, t));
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
    rest.queue_no_pull_function();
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
    trial.compare_open("", "suppliers").unwrap();
    let html = trial.draw("suppliers").unwrap();
    assert!(html.contains(r#"<form id="price-1-0-form""#), "{html}");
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

/// The product form's supplier rates are a request of their own after the product's.
#[test]
fn a_saved_product_whose_rates_were_lost_says_so_and_a_second_press_saves_them() {
    let root = Root::new("sync-product-rates");
    let auth = StubAuth::start("owner");
    let names = Arc::new(Mutex::new(Vec::new()));
    let asked = names.clone();
    let url = shop_server(move |line, body| {
        if line.contains("request_lookup") {
            return (ABSENT_LOOKUP.0, ABSENT_LOOKUP.1.to_owned());
        }
        if line.contains("pull_changes") {
            let asked: serde_json::Value = serde_json::from_str(body).unwrap();
            let nothing_new = json!({"role": "owner", "checkpoint": asked["p_checkpoint"],
                "as_of_ms": now_secs() * 1000, "full": false, "rows": null});
            return ("200 OK", nothing_new.to_string());
        }
        for name in ["save_product", "set_supplier_prices"] {
            if line.contains(name) {
                let mut asked = asked.lock().unwrap();
                asked.push(name);
                if asked.len() == 2 {
                    return ("503 Service Unavailable", String::new());
                }
            }
        }
        ("200 OK", r#"{"done":true}"#.to_owned())
    });
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &url);
    let entry = trial
        .posted
        .open_product_entry(Role::Owner, ProductId::new(1))
        .unwrap();
    trial.products.form = Some(entry);
    let form = crate::products::Form {
        item: "Synthetic Lime".into(),
        sell: "120.50".into(),
        rates: [("s0", "68"), ("was_s0", "69")]
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .into(),
        ..Default::default()
    };
    let told = trial.product_save(&form).unwrap_err();
    assert!(
        told.starts_with("The product is saved, its supplier prices are not: "),
        "{told}"
    );
    assert!(trial.products.form.is_some(), "the form stays for them");
    trial.product_save(&form).unwrap();
    assert!(trial.products.form.is_none());
    assert_eq!(
        *names.lock().unwrap(),
        [
            "save_product",
            "set_supplier_prices",
            "save_product",
            "set_supplier_prices"
        ]
    );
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
    const NONE: &str = r#"name="loading" inputmode="decimal" value="0""#;
    assert!(trial.draw("settings").unwrap().contains(NONE));
    let form = serde_json::from_value::<crate::settings::Profile>(json!({
        "name": "Shop", "tagline": "", "owner": "", "mobile": "", "address": "",
        "loading": "5", "gstin": "", "fssai": "", "reorder": "5", "version": "0"
    }))
    .unwrap();
    // The server refuses the token and a renewal is running: "press again in a moment".
    renewal_running(&mut trial);
    rest.queue_reply("401 Unauthorized", EXPIRED.into());
    trial.settings_profile(&form).unwrap_err();
    trial.clear_renewal(1);
    // Settings opened again still shows what the server has.
    let html = trial.draw("settings").unwrap();
    assert!(html.contains(NONE), "the server still has 0");
    assert!(html.contains(r#"name="version" value="0""#));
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
    rest.queue_no_pull_function();
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.credentials = Box::new(store.clone());
    trial.open_saved_session().unwrap();
    let state = Mutex::new(trial);
    commands::sync_pull(cmd(&state, "sync_pull"), "customers".into()).unwrap();
    let trial = state.into_inner().unwrap();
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
    rest.queue_no_pull_function();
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
    trial.open_saved_session().unwrap();
    let state = Arc::new(Mutex::new(trial));
    let s = state.clone();
    let opening =
        std::thread::spawn(move || commands::sync_pull(cmd(&s, "sync_pull"), "customers".into()));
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
    let answer = crate::products::product_delete(cmd(&state, "product_delete"));
    assert!(answer.unwrap().contains(r#"data-action="rest_login""#));
}

#[test]
fn start_does_not_wait_for_sign_in_service_and_shows_device_copy() {
    let root = Root::new("sync-start-offline");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (trial, store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    drop(trial);

    let (entered, release) = auth.hold_next_refresh();
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.credentials = Box::new(store);
    trial.sync.open_saved_pending = true;
    let state = Arc::new(Mutex::new(trial));
    let s = state.clone();
    let (done_tx, done_rx) = channel();
    let handle = std::thread::spawn(move || {
        let out = commands::start(cmd(&s, "start"), "2025-04-30".into(), Some(0));
        let _ = done_tx.send(out);
    });
    let start_result = done_rx.recv_timeout(Duration::from_secs(2));
    let _ = release.send((
        "200 OK",
        token_json("owner", "refresh-after-hold", now_secs() + 3600),
    ));
    let _ = entered.try_recv();
    assert!(
        start_result.is_ok(),
        "start must return while sign-in service is still waiting"
    );
    let _ = start_result.unwrap().unwrap();
    let customers = commands::screen(cmd(&state, "screen"), "customers".into()).unwrap();
    assert!(
        customers.contains("Synthetic Customer"),
        "device customers must be shown offline: {customers}"
    );
    let dashboard = commands::screen(cmd(&state, "screen"), "dashboard".into()).unwrap();
    assert!(
        dashboard.contains("Top debtors"),
        "Owner must open Dashboard offline: {dashboard}"
    );
    handle.join().unwrap();

    // Manager opens offline too, and must NOT be allowed into Dashboard.
    let mroot = Root::new("sync-start-offline-mgr");
    let mauth = StubAuth::start("manager");
    let mrest = StubRest::start();
    let store = MemoryStore::default();
    let mut trial = Trial::open(&mroot.0, Some(day())).unwrap();
    trial.credentials = Box::new(store.clone());
    trial
        .settings_rest(&RestForm::new(&mrest.url, &mauth.url, "synthetic"))
        .unwrap();
    trial
        .rest_login(&LoginForm::new(EMAIL, "synthetic-password"))
        .unwrap();
    let seed = trial.authority.pull(Role::Manager, None).unwrap();
    trial.store_batch(&seed).unwrap();
    trial.reload_projection().unwrap();
    drop(trial);

    let mut trial = Trial::open(&mroot.0, Some(day())).unwrap();
    trial.credentials = Box::new(store);
    trial.sync.open_saved_pending = true;
    let mstate = Mutex::new(trial);
    commands::start(cmd(&mstate, "start"), "2025-04-30".into(), Some(0)).unwrap();
    let mdash = commands::screen(cmd(&mstate, "screen"), "dashboard".into()).unwrap();
    assert!(
        mdash.contains("Dashboard is the owner's"),
        "Manager must NOT open Owner Dashboard offline: {mdash}"
    );
}

#[test]
fn backup_restore_without_connection_leaves_device_unchanged() {
    let root = Root::new("sync-backup-offline");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let backup_name = trial.backup_create().unwrap();
    let cp_before = trial.projection.checkpoint().unwrap().unwrap().0;
    let reorder_before = trial.shop.records(Role::Owner).unwrap().reorder_default;
    let restored_dir = root.0.join("restored");
    let restored_before = restored_dir.exists();
    // Point at a closed loopback port so nothing is reachable.
    let closed = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        drop(l);
        format!("http://{addr}")
    };
    let token = trial
        .session
        .as_ref()
        .unwrap()
        .current_access_token()
        .to_owned();
    trial.rest = Some(RestAuthority::new(&closed, "synthetic").with_token(Role::Owner, &token));

    let err = trial.backup_restore(&backup_name).unwrap_err();
    assert!(
        err.contains("No connection"),
        "expected plain no-connection refusal, got: {err}"
    );
    assert_eq!(
        trial.projection.checkpoint().unwrap().map(|c| c.0),
        Some(cp_before),
        "projection must stay intact without a connection"
    );
    assert_eq!(
        trial.shop.records(Role::Owner).unwrap().reorder_default,
        reorder_before,
        "settings must stay intact without a connection"
    );
    assert_eq!(
        restored_dir.exists(),
        restored_before,
        "restored copies must not be created without a connection"
    );
}

#[test]
fn role_change_to_owner_does_not_say_no_longer_owner() {
    let root = Root::new("sync-role-to-owner");
    let auth = StubAuth::start("manager");
    let rest = StubRest::start();
    let store = MemoryStore::default();
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.credentials = Box::new(store);
    trial
        .settings_rest(&RestForm::new(&rest.url, &auth.url, "synthetic"))
        .unwrap();
    trial
        .rest_login(&LoginForm::new(EMAIL, "synthetic-password"))
        .unwrap();
    let seed = trial.authority.pull(Role::Manager, None).unwrap();
    trial.store_batch(&seed).unwrap();
    trial.reload_projection().unwrap();
    std::fs::create_dir_all(root.0.join("backups")).unwrap();
    std::fs::write(root.0.join("backups/stale.json"), "{}").unwrap();
    std::fs::create_dir_all(root.0.join("restored")).unwrap();
    std::fs::write(root.0.join("restored/copy.json"), "{}").unwrap();
    // Now the server says the account became an Owner.
    trial.downgrade(Role::Owner).unwrap();
    assert!(
        !trial.message.contains("no longer an Owner"),
        "message for Manager->Owner must not say 'no longer an Owner': {}",
        trial.message
    );
    assert!(!root.0.join("backups").exists());
    assert!(!root.0.join("restored").exists());
    assert!(trial.projection.checkpoint().unwrap().is_none());
}

fn closed_url() -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    drop(l);
    format!("http://{addr}")
}

#[test]
fn offline_lock_after_seven_days_clock_back_empty_and_open_app_crossing_limit() {
    use std::sync::atomic::AtomicU64;
    let root = Root::new("sync-offline-lock");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let base_ms = 1_746_000_000_000_u64;
    let clock = Arc::new(AtomicU64::new(base_ms));
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let c = clock.clone();
    trial.clock = Some(Arc::new(move || c.load(Ordering::Relaxed)));
    trial.sync.last_answered_ms = Some(base_ms);
    let cp = trial.projection.checkpoint().unwrap().unwrap().0;
    trial
        .outbox
        .record("wait-1", &payment().canonical())
        .unwrap();
    trial
        .outbox
        .mark("wait-1", alm_store::OutboxStatus::Unknown, None)
        .unwrap();
    // Save a draft with customer and item so we verify it is hidden while locked and kept after unlock.
    trial.draw("bill").unwrap();
    trial
        .bill_add(ProductId::new(1), std::num::NonZeroU32::new(2).unwrap())
        .unwrap();
    trial
        .bill_header(crate::bill_entry::Header::new(
            "batch1-customer",
            "2025-04-30",
            None,
            crate::bill_entry::HeaderIntent::Save,
        ))
        .unwrap();
    let saved_id = trial.current.as_ref().unwrap().0.id();

    // Seven days to the millisecond: still open.
    let limit_ms = base_ms + 7 * 24 * 3_600_000;
    clock.store(limit_ms, Ordering::Relaxed);
    assert!(!trial.offline_locked());
    let open_html = trial.draw("customers").unwrap();
    assert!(open_html.contains("Synthetic Customer"));

    // One more: open app crossing the limit reports changed=true on sync_pull without locking mid-typing.
    clock.store(limit_ms + 1, Ordering::Relaxed);
    assert!(trial.offline_locked());
    let state = Mutex::new(trial);
    rest.queue_reply("503 Service Unavailable", String::new());
    let reply = commands::sync_pull(cmd(&state, "sync_pull"), "customers".into()).unwrap();
    assert!(
        reply.changed,
        "crossing the limit must report changed=true so an idle page draws the locked screen"
    );
    let locked_html = commands::screen(cmd(&state, "screen"), "customers".into()).unwrap();
    let locked_bill = commands::screen(cmd(&state, "screen"), "bill".into()).unwrap();
    assert!(locked_html.contains("Connection needed"));
    assert!(locked_html.contains(r#"data-action="sync_now""#));
    assert!(locked_html.contains(r#"data-action="rest_logout""#));
    assert!(!locked_html.contains(r#"data-action="rest_login""#));
    assert!(!locked_html.contains("Synthetic Customer"));
    assert!(!locked_bill.contains("Synthetic Lime"));
    assert!(!locked_bill.contains("Synthetic Customer"));
    assert!(!locked_html.contains(r#"id="screen-actions""#));
    let locked_body = locked_html
        .split(r#"</template><div class="card""#)
        .nth(1)
        .unwrap_or(&locked_html);
    for forbidden in ["authority", "token", "projection"] {
        assert!(
            !locked_body.to_lowercase().contains(forbidden),
            "locked page must not expose '{forbidden}': {locked_body}"
        );
    }
    let blocked =
        crate::customers::customer_edit(cmd(&state, "customer_edit"), "new".into()).unwrap_err();
    assert_eq!(blocked, crate::session_policy::OFFLINE_LOCKED);
    for forbidden in ["authority", "token", "projection"] {
        assert!(!blocked.to_lowercase().contains(forbidden));
    }

    // Background check still runs while locked and unlocks on the first good answer, keeping drafts and waiting requests.
    rest.queue_reply(
        "200 OK",
        format!(
            r#"{{"role":"owner","checkpoint":{cp},"as_of_ms":{},"rows":null}}"#,
            limit_ms + 1
        ),
    );
    let unlocked_reply = commands::sync_pull(cmd(&state, "sync_pull"), "customers".into()).unwrap();
    assert!(unlocked_reply.changed, "unlocking must trigger redraw");
    let unlocked_html = commands::screen(cmd(&state, "screen"), "customers".into()).unwrap();
    assert!(unlocked_html.contains("Synthetic Customer"));
    assert_eq!(state.lock().unwrap().outbox.unresolved().unwrap().len(), 1);
    assert!(
        state
            .lock()
            .unwrap()
            .saved_ids()
            .unwrap()
            .contains(&saved_id),
        "saved draft must survive locking and unlocking"
    );

    // Clock set back by 1 hour: locked.
    let mut trial = state.into_inner().unwrap();
    trial.sync.last_answered_ms = Some(limit_ms);
    clock.store(limit_ms - 3_600_000, Ordering::Relaxed);
    assert!(trial.offline_locked());

    // Empty projection: locked even when clock matches.
    clock.store(limit_ms, Ordering::Relaxed);
    trial.projection.clear().unwrap();
    assert!(trial.offline_locked());
}

#[test]
fn save_without_connection_records_not_run_and_retries_cleanly() {
    let root = Root::new("sync-save-not-sent");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let token = trial
        .session
        .as_ref()
        .unwrap()
        .current_access_token()
        .to_owned();
    let closed = closed_url();
    trial.rest = Some(RestAuthority::new(&closed, "synthetic").with_token(Role::Owner, &token));

    // Valid token, closed port: NotSent -> plain sentence, nothing unresolved, pressing again saves once.
    let intent = Intent::SaveCustomer(CustomerContact {
        name: "Offline Retry Buyer".into(),
        ..Default::default()
    });
    let err = trial.send(&intent).unwrap_err();
    assert_eq!(err, crate::device::NOT_SENT_MSG);
    assert!(trial.outbox.unresolved().unwrap().is_empty());
    let entry = trial.outbox.entries().unwrap().pop().unwrap();
    assert_eq!(entry.status, alm_store::OutboxStatus::Rejected);
    assert_eq!(
        entry.outcome.as_deref(),
        Some(crate::device::OFFLINE_NOT_RUN)
    );

    // Now the server is reachable: pressing again saves exactly once.
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic").with_token(Role::Owner, &token));
    let cp = trial.projection.checkpoint().unwrap().unwrap().0;
    rest.queue_reply("200 OK", r#"{"done":true}"#.into());
    rest.queue_reply(
        "200 OK",
        format!(r#"{{"role":"owner","checkpoint":{cp},"as_of_ms":1746000000000,"rows":null}}"#),
    );
    trial.send(&intent).unwrap();
    assert_eq!(
        trial
            .outbox
            .entries()
            .unwrap()
            .iter()
            .filter(|e| e.status == alm_store::OutboxStatus::Confirmed)
            .count(),
        1
    );

    // Expired access token with no auth answer: refused BEFORE writing to the outbox.
    let before_entries = trial.outbox.entries().unwrap().len();
    let offline_session = alm_sync::GoTrueSession::from_stored(
        &closed,
        "synthetic",
        "ref-exp",
        USER,
        EMAIL,
        Role::Owner,
    );
    assert!(offline_session.is_expired());
    trial.session = Some(offline_session);
    let err2 = trial
        .send(&Intent::SaveCustomer(CustomerContact {
            name: "Never Queued Buyer".into(),
            ..Default::default()
        }))
        .unwrap_err();
    assert_eq!(err2, crate::device::NOT_SENT_MSG);
    assert_eq!(
        trial.outbox.entries().unwrap().len(),
        before_entries,
        "expired unrenewable token must refuse before writing to the outbox"
    );

    // Server accepts the request and drops the connection: stays Unknown.
    let drop_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let drop_addr = drop_listener.local_addr().unwrap();
    let drop_thread = std::thread::spawn(move || {
        let (mut stream, _) = drop_listener.accept().unwrap();
        let mut buf = [0u8; 512];
        let _ = stream.read(&mut buf);
        drop(stream);
    });
    trial.session = Some(
        alm_sync::GoTrueSession::sign_in(&auth.url, "synthetic", EMAIL, "synthetic-password")
            .unwrap(),
    );
    let fresh_token = trial
        .session
        .as_ref()
        .unwrap()
        .current_access_token()
        .to_owned();
    trial.rest = Some(
        RestAuthority::new(&format!("http://{drop_addr}"), "synthetic")
            .with_token(Role::Owner, &fresh_token),
    );
    trial.send(&payment()).unwrap_err();
    drop_thread.join().unwrap();
    let unknown_req = trial.outbox.unresolved().unwrap()[0].request_id.clone();

    // Retrying an unknown request when nothing is listening returns RETRY_NOT_SENT_MSG and keeps it Unknown.
    trial.rest =
        Some(RestAuthority::new(&closed, "synthetic").with_token(Role::Owner, &fresh_token));
    let retry_err = trial.retry(&unknown_req).unwrap_err();
    assert_eq!(retry_err, crate::device::RETRY_NOT_SENT_MSG);
    assert_eq!(
        trial.outbox.get(&unknown_req).unwrap().unwrap().status,
        alm_store::OutboxStatus::Unknown,
        "retry that failed before sending must stay Unknown"
    );
}

#[test]
fn reconnect_background_stores_token_resolves_unknown_and_keeps_retry_confirmed() {
    let root = Root::new("sync-bg-lookup");
    let auth = StubAuth::start("owner");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let rest_url = format!("http://{}", listener.local_addr().unwrap());
    let (lookup_entered_tx, lookup_entered_rx) = channel();
    let (lookup_release_tx, lookup_release_rx) = channel();
    let lookup_entered = Arc::new(Mutex::new(Some(lookup_entered_tx)));
    let lookup_release = Arc::new(Mutex::new(Some(lookup_release_rx)));
    let saw_pull_after_refresh = Arc::new(AtomicUsize::new(0));
    let cp_shared = Arc::new(Mutex::new(1u64));
    let cp_srv = cp_shared.clone();
    let pull_seen = saw_pull_after_refresh.clone();
    let le = lookup_entered.clone();
    let lr = lookup_release.clone();
    let rest_url_clone = rest_url.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let cp_srv = cp_srv.clone();
            let pull_seen = pull_seen.clone();
            let le = le.clone();
            let lr = lr.clone();
            std::thread::spawn(move || {
                let (line, body) = read_http(&mut stream);
                if line.contains("/rpc/pull_changes") {
                    pull_seen.fetch_add(1, Ordering::Relaxed);
                    let cp = *cp_srv.lock().unwrap();
                    write_http(
                        &mut stream,
                        "200 OK",
                        &format!(
                            r#"{{"role":"owner","checkpoint":{cp},"as_of_ms":1746000000000,"rows":null}}"#
                        ),
                    );
                } else if line.contains("/rpc/request_lookup") {
                    if body.contains("unk-committed") {
                        write_http(
                            &mut stream,
                            "200 OK",
                            r#"{"state":"committed","outcome":{"done":true}}"#,
                        );
                    } else if body.contains("unk-missing") {
                        write_http(&mut stream, "200 OK", r#"{"state":"absent"}"#);
                    } else if body.contains("unk-race") {
                        if let Some(tx) = le.lock().unwrap().take() {
                            let _ = tx.send(());
                        }
                        if let Some(rx) = lr.lock().unwrap().take() {
                            let _ = rx.recv();
                        }
                        write_http(&mut stream, "200 OK", r#"{"state":"absent"}"#);
                    } else {
                        write_http(&mut stream, "200 OK", r#"{"state":"absent"}"#);
                    }
                } else {
                    write_http(&mut stream, "404 Not Found", "{}");
                }
            });
        }
    });

    let store = MemoryStore::default();
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.credentials = Box::new(store.clone());
    trial
        .settings_rest(&RestForm::new(&rest_url_clone, &auth.url, "synthetic"))
        .unwrap();
    trial
        .rest_login(&LoginForm::new(EMAIL, "synthetic-password"))
        .unwrap();
    trial.projection.clear().unwrap();
    let seed = trial.authority.pull(Role::Owner, None).unwrap();
    trial.store_batch(&seed).unwrap();
    trial.reload_projection().unwrap();
    *cp_shared.lock().unwrap() = trial.projection.checkpoint().unwrap().unwrap().0;
    let old_refresh = store.entries()[USER].clone();
    saw_pull_after_refresh.store(0, Ordering::Relaxed);
    let intent = Intent::SaveCustomer(CustomerContact {
        name: "Lookup Buyer".into(),
        ..Default::default()
    });
    for id in ["unk-committed", "unk-missing", "unk-race"] {
        trial.outbox.record(id, &intent.canonical()).unwrap();
        trial
            .outbox
            .mark(id, alm_store::OutboxStatus::Unknown, None)
            .unwrap();
    }
    drop(trial);

    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.credentials = Box::new(store.clone());
    trial.open_saved_session().unwrap();
    let state = Arc::new(Mutex::new(trial));
    let s = state.clone();
    let handle = std::thread::spawn(move || {
        commands::sync_pull(cmd(&s, "sync_pull"), "customers".into()).unwrap()
    });
    lookup_entered_rx.recv_timeout(WAIT).unwrap();
    // By the time lookup runs after pull, the new refresh token is already stored.
    assert_ne!(store.entries().get(USER).cloned(), Some(old_refresh));
    assert_eq!(saw_pull_after_refresh.load(Ordering::Relaxed), 1);
    // Foreground retry confirms `unk-race` while the background lookup for it is held.
    state
        .lock()
        .unwrap()
        .outbox
        .mark(
            "unk-race",
            alm_store::OutboxStatus::Confirmed,
            Some("outcome:done"),
        )
        .unwrap();
    lookup_release_tx.send(()).unwrap();
    let reply = handle.join().unwrap();
    assert!(reply.changed);
    let t = state.lock().unwrap();
    assert_eq!(
        t.outbox.get("unk-committed").unwrap().unwrap().status,
        alm_store::OutboxStatus::Confirmed
    );
    assert_eq!(
        t.outbox.get("unk-missing").unwrap().unwrap().status,
        alm_store::OutboxStatus::Unknown
    );
    assert_eq!(
        t.outbox.get("unk-race").unwrap().unwrap().status,
        alm_store::OutboxStatus::Confirmed,
        "background lookup must not overwrite a retry confirmed meanwhile"
    );
}

#[test]
fn first_check_after_opening_cleans_up_on_refused_token_and_role_change() {
    for mode in ["refused", "owner-to-manager", "manager-to-owner"] {
        let root = Root::new(&format!("sync-first-check-{mode}"));
        let initial_role = if mode == "manager-to-owner" {
            "manager"
        } else {
            "owner"
        };
        let auth = StubAuth::start(initial_role);
        let rest = StubRest::start();
        let store = MemoryStore::default();
        let mut trial = Trial::open(&root.0, Some(day())).unwrap();
        trial.credentials = Box::new(store.clone());
        trial
            .settings_rest(&RestForm::new(&rest.url, &auth.url, "synthetic"))
            .unwrap();
        trial
            .rest_login(&LoginForm::new(EMAIL, "synthetic-password"))
            .unwrap();
        let seed_role = if mode == "manager-to-owner" {
            Role::Manager
        } else {
            Role::Owner
        };
        let seed = trial.authority.pull(seed_role, None).unwrap();
        trial.store_batch(&seed).unwrap();
        trial.reload_projection().unwrap();
        std::fs::create_dir_all(root.0.join("backups")).unwrap();
        std::fs::write(root.0.join("backups/b.json"), "{}").unwrap();
        std::fs::create_dir_all(root.0.join("restored")).unwrap();
        std::fs::write(root.0.join("restored/r.json"), "{}").unwrap();
        let old_role_file = {
            let mut key = String::with_capacity(USER.len() * 2);
            for b in USER.bytes() {
                key.push_str(&format!("{b:02x}"));
            }
            let suffix = match seed_role {
                Role::Owner => "owner",
                Role::Manager => "manager",
            };
            root.0
                .join("projections")
                .join(format!("account-{key}-{suffix}.sqlite3"))
        };
        assert!(
            old_role_file.exists(),
            "old role projection must exist before check: {}",
            old_role_file.display()
        );
        drop(trial);

        match mode {
            "refused" => auth.queue_reply(
                "400 Bad Request",
                r#"{"error_code":"refresh_token_not_found","msg":"Invalid Refresh Token"}"#.into(),
            ),
            "owner-to-manager" => auth.queue_reply(
                "200 OK",
                token_json("manager", "ref-mgr", now_secs() + 3600),
            ),
            "manager-to-owner" => {
                auth.queue_reply("200 OK", token_json("owner", "ref-own", now_secs() + 3600))
            }
            _ => unreachable!(),
        }

        let mut trial = Trial::open(&root.0, Some(day())).unwrap();
        trial.credentials = Box::new(store.clone());
        trial.open_saved_session().unwrap();
        let state = Mutex::new(trial);
        let reply = commands::sync_pull(cmd(&state, "sync_pull"), "customers".into()).unwrap();
        assert!(reply.force, "{mode}");
        assert!(reply.html.unwrap().contains(r#"data-action="rest_login""#));
        let t = state.lock().unwrap();
        assert!(t.signed_out(), "{mode}");
        assert!(t.projection.checkpoint().unwrap().is_none(), "{mode}");
        if mode != "refused" {
            assert!(
                !old_role_file.exists(),
                "old role projection file must be deleted on role change ({mode}): {}",
                old_role_file.display()
            );
        }
        assert!(!root.0.join("backups").exists(), "{mode}");
        assert!(!root.0.join("restored").exists(), "{mode}");
        assert!(store.entries().is_empty(), "{mode}");
        if mode == "manager-to-owner" {
            assert!(!t.message.contains("no longer an Owner"), "{}", t.message);
        }
    }
}

#[test]
fn press_pull_timeout_keeps_save_confirmed() {
    let root = Root::new("sync-press-timeout");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    trial.sync.press_pull_timeout = Duration::from_millis(120);
    let token = trial
        .session
        .as_ref()
        .unwrap()
        .current_access_token()
        .to_owned();
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic").with_token(Role::Owner, &token));
    rest.queue_reply("200 OK", r#"{"done":true}"#.into());
    let (entered, release) = rest.hold_next();
    let intent = Intent::SaveCustomer(CustomerContact {
        name: "Timed Out Pull Buyer".into(),
        ..Default::default()
    });
    let outcome = trial.send(&intent);
    assert!(
        outcome.is_ok(),
        "save must still count as confirmed: {outcome:?}"
    );
    assert!(entered.try_recv().is_ok());
    let _ = release.send(("503 Service Unavailable", String::new()));
    let entry = trial.outbox.entries().unwrap().pop().unwrap();
    assert_eq!(entry.status, alm_store::OutboxStatus::Confirmed);
}

#[test]
fn three_failed_checks_emit_one_toast_and_reset_after_success() {
    let root = Root::new("sync-three-failures");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let cp = trial.projection.checkpoint().unwrap().unwrap().0;
    let token = trial
        .session
        .as_ref()
        .unwrap()
        .current_access_token()
        .to_owned();
    trial.rest = Some(RestAuthority::new(&rest.url, "synthetic").with_token(Role::Owner, &token));
    let state = Mutex::new(trial);

    for i in 1..=4 {
        rest.queue_reply("503 Service Unavailable", String::new());
        let reply = commands::sync_pull(cmd(&state, "sync_pull"), "sales".into()).unwrap();
        let expected = (i == 3).then_some("Sync problem: will retry (no connection)");
        assert_eq!(reply.toast.as_deref(), expected, "failure {i}");
    }

    rest.queue_reply(
        "200 OK",
        format!(r#"{{"role":"owner","checkpoint":{cp},"as_of_ms":1746000000000,"rows":null}}"#),
    );
    let ok = commands::sync_pull(cmd(&state, "sync_pull"), "sales".into()).unwrap();
    assert_eq!(ok.toast, None);

    for i in 1..=3 {
        rest.queue_no_pull_function();
        let reply = commands::sync_pull(cmd(&state, "sync_pull"), "sales".into()).unwrap();
        let expected =
            (i == 3).then_some("Sync problem: will retry (the server's answer could not be used)");
        assert_eq!(reply.toast.as_deref(), expected, "unusable {i}");
    }
}

#[test]
fn manager_unchanged_pull_sends_as_of_ms_and_does_not_rewrite_or_redraw() {
    let root = Root::new("sync-mgr-as-of");
    let auth = StubAuth::start("manager");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let rest_url = format!("http://{}", listener.local_addr().unwrap());
    let seen_body = Arc::new(Mutex::new(String::new()));
    let sb = seen_body.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let (_, body) = read_http(&mut stream);
            *sb.lock().unwrap() = body;
            write_http(
                &mut stream,
                "200 OK",
                r#"{"role":"manager","checkpoint":2,"as_of_ms":1746000060000,"rows":null}"#,
            );
        }
    });
    let store = MemoryStore::default();
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.credentials = Box::new(store);
    trial
        .settings_rest(&RestForm::new(&rest_url, &auth.url, "synthetic"))
        .unwrap();
    trial
        .rest_login(&LoginForm::new(EMAIL, "synthetic-password"))
        .unwrap();
    trial.projection.clear().unwrap();
    let mut seed = trial.authority.pull(Role::Manager, None).unwrap();
    seed.checkpoint = 2;
    seed.as_of_ms = 1_746_000_000_000;
    trial.store_batch(&seed).unwrap();
    trial.reload_projection().unwrap();
    trial.reset_counts();
    let state = Mutex::new(trial);
    let reply = commands::sync_pull(cmd(&state, "sync_pull"), "sales".into()).unwrap();
    assert!(!reply.changed);
    assert_eq!(state.lock().unwrap().rebuilds(), 0);
    let sent: serde_json::Value = serde_json::from_str(&seen_body.lock().unwrap()).unwrap();
    assert_eq!(sent["p_as_of_ms"], 1_746_000_000_000_u64);
}

#[test]
fn marker_file_atomic_and_throttled_and_legacy_file_asks_for_password() {
    use std::sync::atomic::AtomicU64;
    let root = Root::new("sync-marker-throttle");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let base_ms = 1_746_000_000_000_u64;
    let clock = Arc::new(AtomicU64::new(base_ms));
    let (mut trial, store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let c = clock.clone();
    trial.clock = Some(Arc::new(move || c.load(Ordering::Relaxed)));
    trial.sync.last_answered_ms = Some(base_ms);
    trial.sync.marker_written_at_ms = None;
    trial.write_signed_in_record(true).unwrap();
    let path = root.0.join(crate::dev_authority::SIGNED_IN);
    assert!(!root.0.join("signed-in-account.txt.tmp").exists());
    // Within 10 minutes: skipped.
    clock.store(base_ms + 5 * 60_000, Ordering::Relaxed);
    trial.mark_synced(base_ms + 5 * 60_000);
    let last_line = |p: &std::path::Path| -> u64 {
        std::fs::read_to_string(p)
            .unwrap()
            .lines()
            .nth(3)
            .unwrap()
            .parse()
            .unwrap()
    };
    assert_eq!(last_line(&path), base_ms);
    // Past 10 minutes: updated atomically.
    clock.store(base_ms + 11 * 60_000, Ordering::Relaxed);
    trial.mark_synced(base_ms + 11 * 60_000);
    assert_eq!(last_line(&path), base_ms + 11 * 60_000);

    // Earlier-build plain account ID asks for the password once.
    drop(trial);
    std::fs::write(&path, USER).unwrap();
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.credentials = Box::new(store.clone());
    trial.open_saved_session().unwrap();
    assert!(trial.signed_out());
    assert!(!path.exists());
    assert!(store.entries().is_empty());
}

#[test]
fn gst_number_without_connection_returns_not_sent_msg() {
    let closed = closed_url();
    let mut rest = Some(RestAuthority::new(&closed, "synthetic").with_token(Role::Owner, "tok"));
    let mut local = alm_sync::LocalAuthority::new(
        alm_core::confirmation::demo_fixture::fixture().unwrap(),
        alm_core::confirmation::demo_fixture::directory(),
    );
    let err = crate::dev_authority::allocate_gst(&mut rest, &mut local, 42).unwrap_err();
    assert_eq!(err, alm_sync::AuthorityError::NotSent);
}

/// A server that answers by what is asked, each request on its own thread.
fn shop_server(
    answer: impl Fn(&str, &str) -> (&'static str, String) + Send + Sync + 'static,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let answer = Arc::new(answer);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let answer = answer.clone();
            std::thread::spawn(move || {
                let (line, body) = read_http(&mut stream);
                let (status, text) = answer(&line, &body);
                write_http(&mut stream, status, &text);
            });
        }
    });
    url
}

/// The shop's rows as a first pull gives them to the Owner.
fn owner_seed_json(tag: &str) -> String {
    let root = Root::new(tag);
    let trial = Trial::open(&root.0, Some(day())).unwrap();
    let batch = trial.authority.pull(Role::Owner, None).unwrap();
    encoded_batch(
        Role::Owner,
        batch.checkpoint,
        now_secs() * 1000,
        batch.snapshot.unwrap(),
    )
}

/// A shop's server: everything on a first pull (after `slow`), nothing new later, `lookup` for a
/// waiting request, and every command done.
fn shop_stub(seed: String, slow: Duration, lookup: (&'static str, &'static str)) -> String {
    shop_server(move |line, body| {
        if line.contains("request_lookup") {
            return (lookup.0, lookup.1.to_owned());
        }
        if line.contains("pull_changes") {
            let asked: serde_json::Value = serde_json::from_str(body).unwrap();
            return if let Some(cp) = asked["p_checkpoint"].as_u64() {
                let at = now_secs() * 1000;
                (
                    "200 OK",
                    format!(
                        r#"{{"role":"owner","checkpoint":{cp},"as_of_ms":{at},"full":false,"rows":null}}"#
                    ),
                )
            } else {
                std::thread::sleep(slow);
                ("200 OK", seed.clone())
            };
        }
        ("200 OK", r#"{"done":true}"#.to_owned())
    })
}

const COMMITTED_LOOKUP: (&str, &str) =
    ("200 OK", r#"{"state":"committed","outcome":{"done":true}}"#);
const ABSENT_LOOKUP: (&str, &str) = ("200 OK", r#"{"state":"absent"}"#);

fn record_unknown(trial: &mut Trial, id: &str) {
    trial.outbox.record(id, &payment().canonical()).unwrap();
    trial
        .outbox
        .mark(id, alm_store::OutboxStatus::Unknown, None)
        .unwrap();
}

fn outbox_status(trial: &Trial, id: &str) -> Option<alm_store::OutboxStatus> {
    trial.outbox.get(id).unwrap().map(|entry| entry.status)
}

#[test]
fn signing_in_again_looks_up_a_request_left_unknown() {
    let root = Root::new("proof-signin-lookup");
    let auth = StubAuth::start("owner");
    let url = shop_stub(
        owner_seed_json("proof-seed-1"),
        Duration::ZERO,
        COMMITTED_LOOKUP,
    );
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &url);
    record_unknown(&mut trial, "left-unknown");
    trial.rest_logout().unwrap();
    trial
        .rest_login(&LoginForm::new(EMAIL, "synthetic-password"))
        .unwrap();
    let state = Mutex::new(trial);
    commands::sync_pull(cmd(&state, "sync_pull"), "customers".into()).unwrap();
    assert_eq!(
        outbox_status(&state.lock().unwrap(), "left-unknown"),
        Some(alm_store::OutboxStatus::Confirmed),
        "the server has it: neither the sign-in nor the next check asked"
    );
}

#[test]
fn check_status_right_after_opening_asks_the_server() {
    let root = Root::new("proof-check-status");
    let auth = StubAuth::start("owner");
    let url = shop_stub(
        owner_seed_json("proof-seed-2"),
        Duration::ZERO,
        COMMITTED_LOOKUP,
    );
    let (mut trial, store) = seed_rest_session(&root.0, &auth.url, &url);
    record_unknown(&mut trial, "waiting");
    drop(trial);
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.credentials = Box::new(store);
    trial.open_saved_session().unwrap();
    let state = Mutex::new(trial);
    let page = crate::device::account::outbox_check(cmd(&state, "outbox_check")).unwrap();
    assert!(
        !page.contains("Status checked")
            || outbox_status(&state.lock().unwrap(), "waiting")
                == Some(alm_store::OutboxStatus::Confirmed),
        "the page says the status was checked, and the request the server has is still unknown"
    );
}

#[test]
fn check_status_without_a_connection_does_not_say_it_was_checked() {
    let root = Root::new("proof-check-offline");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    record_unknown(&mut trial, "waiting");
    let token = trial
        .session
        .as_ref()
        .unwrap()
        .current_access_token()
        .to_owned();
    trial.rest =
        Some(RestAuthority::new(&closed_url(), "synthetic").with_token(Role::Owner, &token));
    let state = Mutex::new(trial);
    let said = match crate::device::account::outbox_check(cmd(&state, "outbox_check")) {
        Ok(page) => page,
        Err(error) => error,
    };
    assert!(!said.contains("Status checked"), "nothing could be checked");
}

#[test]
fn a_refused_lookup_does_not_end_the_session_or_drop_the_request() {
    let root = Root::new("proof-lookup-denied");
    let auth = StubAuth::start("owner");
    let url = shop_stub(
        owner_seed_json("proof-seed-4"),
        Duration::ZERO,
        ("400 Bad Request", r#"{"code":"ALM06","message":"denied"}"#),
    );
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &url);
    record_unknown(&mut trial, "refused-lookup");
    trial.sync.need_outbox_lookup = true;
    let state = Mutex::new(trial);
    commands::sync_pull(cmd(&state, "sync_pull"), "customers".into()).unwrap();
    let trial = state.lock().unwrap();
    assert!(
        trial.session.is_some() && !trial.revoked,
        "the pull just before had said the account has access"
    );
    assert_eq!(
        outbox_status(&trial, "refused-lookup"),
        Some(alm_store::OutboxStatus::Unknown)
    );
}

#[test]
fn a_retry_without_a_connection_does_not_say_nothing_was_saved() {
    let root = Root::new("proof-retry-words");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    record_unknown(&mut trial, "maybe-saved");
    let token = trial
        .session
        .as_ref()
        .unwrap()
        .current_access_token()
        .to_owned();
    trial.rest =
        Some(RestAuthority::new(&closed_url(), "synthetic").with_token(Role::Owner, &token));
    let error = trial.retry("maybe-saved").unwrap_err();
    assert!(
        !error.contains("nothing was saved"),
        "the first attempt may have been saved: {error}"
    );
}

#[test]
fn the_locked_page_is_drawn_once_and_not_every_minute() {
    use std::sync::atomic::AtomicU64;
    let root = Root::new("proof-locked-redraw");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let base = 1_746_000_000_000_u64;
    let clock = Arc::new(AtomicU64::new(base));
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let c = clock.clone();
    trial.clock = Some(Arc::new(move || c.load(Ordering::Relaxed)));
    trial.sync.last_answered_ms = Some(base);
    trial.draw("customers").unwrap();
    clock.store(base + 8 * 24 * 3_600_000, Ordering::Relaxed);
    let state = Mutex::new(trial);
    let ask = || commands::sync_pull(cmd(&state, "sync_pull"), "customers".into()).unwrap();
    assert!(ask().changed);
    let page = commands::screen(cmd(&state, "screen"), "customers".into()).unwrap();
    assert!(page.contains("Connection needed"));
    assert!(
        !ask().changed,
        "nothing changed since the locked page was drawn"
    );
}

#[test]
fn a_clock_set_back_is_named_on_the_locked_page() {
    use std::sync::atomic::AtomicU64;
    let root = Root::new("proof-locked-clock");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let base = 1_746_000_000_000_u64;
    let clock = Arc::new(AtomicU64::new(base - 48 * 3_600_000));
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let c = clock.clone();
    trial.clock = Some(Arc::new(move || c.load(Ordering::Relaxed)));
    trial.sync.last_answered_ms = Some(base);
    let page = trial.draw("bill").unwrap();
    let words = page.rsplit("Connection needed").next().unwrap();
    assert!(
        words.contains("clock") || words.contains("date"),
        "'no answer since' a day still to come does not tell anyone to put the clock right: {words}"
    );
}

#[test]
fn a_restore_waits_longer_for_the_full_copy_than_a_save() {
    let root = Root::new("proof-restore-slow");
    let auth = StubAuth::start("owner");
    let url = shop_stub(
        owner_seed_json("proof-seed-8"),
        Duration::from_millis(900),
        COMMITTED_LOOKUP,
    );
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &url);
    let name = trial.backup_create().unwrap();
    trial.sync.press_pull_timeout = Duration::from_millis(300);
    let restored = trial.backup_restore(&name);
    assert!(
        restored.is_ok(),
        "everything of a big shop takes longer than the changes after a save: {restored:?}"
    );
}

#[test]
fn a_failed_check_leaves_no_words_about_saving_on_the_next_page() {
    let root = Root::new("proof-refresh-words");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let closed = closed_url();
    trial.session = Some(alm_sync::GoTrueSession::from_stored(
        &closed,
        "synthetic",
        "refresh-1",
        USER,
        EMAIL,
        Role::Owner,
    ));
    trial.rest = Some(RestAuthority::new(&closed, "synthetic"));
    trial.refresh().unwrap();
    let page = trial.draw("customers").unwrap();
    assert!(!page.contains("nothing was saved"), "nobody pressed Save");
}

/// The details this device pulled print on while the server is away, Save Profile is refused in
/// words with the form left as it is, and a session end takes them off the device.
#[test]
fn the_shops_details_stay_without_a_connection_and_go_with_the_session() {
    fn holding(dir: &std::path::Path, text: &str) -> bool {
        std::fs::read_dir(dir).unwrap().flatten().any(|entry| {
            let path = entry.path();
            if path.is_dir() {
                holding(&path, text)
            } else {
                String::from_utf8_lossy(&std::fs::read(path).unwrap()).contains(text)
            }
        })
    }
    let root = Root::new("sync-shop-details");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let mut server = alm_sync::LocalAuthority::new(
        trial.authority.fixture().clone(),
        trial.authority.directory().clone(),
    );
    let details = alm_core::synthetic_read_model::BusinessProfile {
        name: "Pulled Synthetic Drinks".into(),
        ..Default::default()
    };
    server
        .submit(
            Role::Owner,
            &RequestId::new("sync-shop-details").unwrap(),
            &Intent::SaveShopDetails(alm_sync::ShopDetailsTerms::new(&details, 5)),
        )
        .unwrap();
    let pulled = server.pull(Role::Owner, None).unwrap();
    trial.replace_with_pulled_snapshot(&pulled).unwrap();

    let token = trial.session.as_ref().unwrap().current_access_token();
    trial.rest =
        Some(RestAuthority::new(&closed_url(), "synthetic").with_token(Role::Owner, token));
    trial.refresh().unwrap();
    assert_eq!(trial.shop_header().unwrap().0, "Pulled Synthetic Drinks");
    let page = trial.draw("settings").unwrap();
    assert!(page.contains(r#"value="Pulled Synthetic Drinks""#));
    let state = Mutex::new(trial);
    let refused = crate::settings::settings_profile(
        cmd(&state, "settings_profile"),
        crate::shop_details_tests::form("1"),
    );
    // An error leaves the page, and with it the form, as it is.
    assert_eq!(refused, Err(crate::device::NOT_SENT_MSG.into()));
    let mut trial = state.into_inner().unwrap();
    assert_eq!(trial.shop_header().unwrap().0, "Pulled Synthetic Drinks");
    assert!(trial.outbox.unresolved().unwrap().is_empty());

    assert!(holding(&root.0, "Pulled Synthetic Drinks"));
    trial.rest_logout().unwrap();
    assert!(!holding(&root.0, "Pulled Synthetic Drinks"));
}

/// Records the first command it gets and is gone afterwards, as when the connection drops
/// right after a save.
fn gone_after_one_command() -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let kept = seen.clone();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let (line, _) = read_http(&mut stream);
        kept.lock().unwrap().push(line);
        drop(listener);
        write_http(&mut stream, "200 OK", r#"{"done":true}"#);
    });
    (url, seen)
}

#[test]
fn save_profile_is_one_request_so_no_half_of_it_is_saved() {
    let root = Root::new("proof-half-saved");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let token = trial
        .session
        .as_ref()
        .unwrap()
        .current_access_token()
        .to_owned();
    let (url, seen) = gone_after_one_command();
    trial.rest = Some(RestAuthority::new(&url, "synthetic").with_token(Role::Owner, &token));
    let form: crate::settings::Profile = serde_json::from_value(json!({
        "name": "Shop", "tagline": "", "owner": "", "mobile": "", "address": "",
        "loading": "2", "gstin": "", "fssai": "", "reorder": "9", "version": "0"
    }))
    .unwrap();
    trial.settings_profile(&form).unwrap();
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 1, "the whole form is one request: {seen:?}");
    assert!(seen[0].contains("/rpc/save_shop_details"), "{seen:?}");
    assert_eq!(
        trial.message, "Profile saved ✓",
        "also with the server gone after it"
    );
}

#[test]
fn a_payment_found_saved_later_is_not_recorded_twice_by_pressing_again() {
    let root = Root::new("proof-pay-twice");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let token = trial
        .session
        .as_ref()
        .unwrap()
        .current_access_token()
        .to_owned();
    // The server records every payment; the answer to the first one is lost.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let paid = Arc::new(AtomicUsize::new(0));
    let count = paid.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let (line, body) = read_http(&mut stream);
            if line.contains("/rpc/record_receipt") {
                if count.fetch_add(1, Ordering::Relaxed) == 0 {
                    continue;
                }
                write_http(&mut stream, "200 OK", r#"{"done":true}"#);
            } else if line.contains("/rpc/request_lookup") {
                write_http(
                    &mut stream,
                    "200 OK",
                    r#"{"state":"committed","outcome":{"done":true}}"#,
                );
            } else {
                let asked: serde_json::Value = serde_json::from_str(&body).unwrap();
                let (cp, at) = (&asked["p_checkpoint"], now_secs() * 1000);
                write_http(
                    &mut stream,
                    "200 OK",
                    &format!(
                        r#"{{"role":"owner","checkpoint":{cp},"as_of_ms":{at},"full":false,"rows":null}}"#
                    ),
                );
            }
        }
    });
    trial.rest = Some(RestAuthority::new(&url, "synthetic").with_token(Role::Owner, &token));
    trial.send(&payment()).unwrap_err();
    assert_eq!(paid.load(Ordering::Relaxed), 1);
    // The connection is back and the check finds the payment saved. The dialog is still open.
    let state = Mutex::new(trial);
    commands::sync_pull(cmd(&state, "sync_pull"), "customers".into()).unwrap();
    let mut trial = state.into_inner().unwrap();
    trial
        .send_saying(&payment(), |_| "Recorded".into())
        .unwrap();
    assert_eq!(
        paid.load(Ordering::Relaxed),
        1,
        "the press after 'the outcome is unknown' recorded it a second time"
    );
    // It says so, and a payment that really is a second one can still be recorded.
    let said = "The payment was saved the first time ✓ Nothing new was recorded.";
    assert!(trial.message.starts_with(said), "{}", trial.message);
    trial
        .send_saying(&payment(), |_| "Recorded".into())
        .unwrap();
    assert_eq!(paid.load(Ordering::Relaxed), 2);
    assert_eq!(trial.message, "Recorded");
}

/// Makes this account's own database unreadable.
fn break_account_file(root: &std::path::Path) {
    let key: String = USER.bytes().map(|b| format!("{b:02x}")).collect();
    let file = root
        .join("manager-accounts")
        .join(format!("account-{key}.sqlite3"));
    assert!(file.exists());
    for suffix in ["-wal", "-shm"] {
        let mut name = file.clone().into_os_string();
        name.push(suffix);
        let _ = std::fs::remove_file(name);
    }
    std::fs::write(&file, vec![b'x'; 4096]).unwrap();
}

#[test]
fn opening_with_an_unreadable_account_file_does_not_sign_in_over_another_accounts_files() {
    let root = Root::new("proof-half-open");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (trial, store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    drop(trial);
    break_account_file(&root.0);
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.credentials = Box::new(store.clone());
    trial.open_saved_session().unwrap_err();
    assert!(
        trial.signed_out(),
        "signed in, but the drafts, the outbox and the shop's copy are those of '{}'",
        trial.account
    );
    assert_eq!(store.entries().len(), 1, "it may open the next time");
}

#[test]
fn signing_in_with_an_unreadable_account_file_does_not_either() {
    let root = Root::new("proof-half-login");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    trial.rest_logout().unwrap();
    drop(trial);
    break_account_file(&root.0);
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.credentials = Box::new(MemoryStore::default());
    trial
        .rest_login(&LoginForm::new(EMAIL, "synthetic-password"))
        .unwrap_err();
    assert!(
        trial.signed_out(),
        "signed in, but the drafts, the outbox and the shop's copy are those of '{}'",
        trial.account
    );
}

#[test]
fn opened_without_a_connection_the_footer_names_the_last_answer() {
    use std::sync::atomic::AtomicU64;
    let root = Root::new("proof-footer-since");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let base = 1_746_000_000_000_u64;
    let (mut trial, store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let clock = Arc::new(AtomicU64::new(base));
    let c = clock.clone();
    trial.clock = Some(Arc::new(move || c.load(Ordering::Relaxed)));
    trial.sync.last_answered_ms = Some(base);
    trial.write_signed_in_record(true).unwrap();
    drop(trial);
    // Opened 20 hours later; neither service answers.
    auth.queue_reply("503 Service Unavailable", String::new());
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.credentials = Box::new(store);
    trial.clock = Some(Arc::new(move || base + 20 * 3_600_000));
    trial.open_saved_session().unwrap();
    let state = Mutex::new(trial);
    let reply = commands::sync_pull(cmd(&state, "sync_pull"), "customers".into()).unwrap();
    let last = alm_core::projection::activity_time(base, 0);
    assert!(
        reply
            .authority
            .contains(&format!("No connection since {last}")),
        "the figures are from {last}, and the footer says: {}",
        reply.authority
    );
}

#[test]
fn the_locked_page_has_the_devices_theme() {
    let root = Root::new("proof-locked-theme");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    trial.projection.clear().unwrap();
    let page = trial.draw("bill").unwrap();
    assert!(page.contains("Connection needed"));
    assert!(
        page.contains(r#"id="screen-theme""#),
        "a device set to dark opens on a white page"
    );
}

#[test]
fn pressing_again_after_a_lost_answer_sends_the_same_request() {
    let root = Root::new("proof-press-again");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let token = trial
        .session
        .as_ref()
        .unwrap()
        .current_access_token()
        .to_owned();
    let before = trial.outbox.entries().unwrap().len();
    // The answer to the first payment request is lost.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let ids = Arc::new(Mutex::new(Vec::new()));
    let kept = ids.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let (line, body) = read_http(&mut stream);
            if line.contains("/rpc/record_receipt") {
                let asked: serde_json::Value = serde_json::from_str(&body).unwrap();
                let mut ids = kept.lock().unwrap();
                ids.push(asked["p_request_id"].as_str().unwrap().to_owned());
                if ids.len() == 1 {
                    continue;
                }
                write_http(&mut stream, "200 OK", r#"{"done":true}"#);
            } else if line.contains("/rpc/request_lookup") {
                write_http(&mut stream, ABSENT_LOOKUP.0, ABSENT_LOOKUP.1);
            } else {
                write_http(&mut stream, "503 Service Unavailable", "");
            }
        }
    });
    trial.rest = Some(RestAuthority::new(&url, "synthetic").with_token(Role::Owner, &token));
    trial.send(&payment()).unwrap_err();
    trial
        .send(&payment())
        .expect("the same request again can do no harm: the server answers what it did");
    let ids = ids.lock().unwrap();
    assert_eq!(ids.len(), 2);
    assert_eq!(ids[0], ids[1], "a new number could record it twice");
    assert_eq!(trial.outbox.entries().unwrap().len(), before + 1);
    assert!(trial.outbox.unresolved().unwrap().is_empty());
}

#[test]
fn unseen_confirmed_survives_restart_and_background_check_emits_toast() {
    let root = Root::new("sync-unseen-restart");
    let auth = StubAuth::start("owner");
    let url = shop_stub(
        owner_seed_json("sync-unseen-seed"),
        Duration::ZERO,
        COMMITTED_LOOKUP,
    );
    let (mut trial, store) = seed_rest_session(&root.0, &auth.url, &url);
    record_unknown(&mut trial, "waiting-restart");
    trial.sync.need_outbox_lookup = true;
    let state = Mutex::new(trial);
    let reply = commands::sync_pull(cmd(&state, "sync_pull"), "customers".into()).unwrap();
    assert_eq!(
        reply.toast.as_deref(),
        Some("Saved on the server: the payment ✓")
    );
    assert!(reply.toast_good, "it is good news, not a warning");
    let before = state.lock().unwrap().outbox.entries().unwrap().len();
    drop(state);

    // Reopen the app: the unseen confirmed guard must persist in SQLite.
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.credentials = Box::new(store);
    trial.open_saved_session().unwrap();
    trial
        .send_saying(&payment(), |_| "Recorded".into())
        .unwrap();
    let said = "The payment was saved the first time ✓ Nothing new was recorded.";
    assert!(trial.message.starts_with(said), "{}", trial.message);
    assert_eq!(
        trial.outbox.entries().unwrap().len(),
        before,
        "nothing new was sent"
    );
}

#[test]
fn new_product_found_saved_by_background_check_is_not_created_twice() {
    let root = Root::new("sync-product-retry");
    let auth = StubAuth::start("owner");
    let saved = Arc::new(AtomicUsize::new(0));
    let count = saved.clone();
    let seed = owner_seed_json("sync-product-seed");
    let url = shop_server(move |line, body| {
        if line.contains("/rpc/save_product") {
            count.fetch_add(1, Ordering::Relaxed);
            return ("503 Service Unavailable", String::new());
        }
        if line.contains("request_lookup") {
            return (COMMITTED_LOOKUP.0, COMMITTED_LOOKUP.1.to_owned());
        }
        if line.contains("pull_changes") {
            let asked: serde_json::Value = serde_json::from_str(body).unwrap();
            return if let Some(cp) = asked["p_checkpoint"].as_u64() {
                (
                    "200 OK",
                    format!(
                        r#"{{"role":"owner","checkpoint":{cp},"as_of_ms":{},"full":false,"rows":null}}"#,
                        now_secs() * 1000
                    ),
                )
            } else {
                ("200 OK", seed.clone())
            };
        }
        ("200 OK", r#"{"done":true}"#.to_owned())
    });
    let (trial, _store) = seed_rest_session(&root.0, &auth.url, &url);
    let state = Mutex::new(trial);
    crate::products::product_new(cmd(&state, "product_new")).unwrap();
    let form: crate::products::Form = serde_json::from_value(json!({
        "item": "Retry Juice", "brand": "Syn", "buy": "50", "sell": "80", "reorder": "5"
    }))
    .unwrap();
    assert!(state.lock().unwrap().product_save(&form).is_err());
    assert_eq!(saved.load(Ordering::Relaxed), 1);
    let first_id = state.lock().unwrap().products.pending_new_id;
    assert!(first_id.is_some());
    commands::sync_pull(cmd(&state, "sync_pull"), "products".into()).unwrap();
    let mut trial = state.into_inner().unwrap();
    trial.product_save(&form).unwrap();
    assert_eq!(saved.load(Ordering::Relaxed), 1);
    let said = "The product was saved the first time ✓ Nothing new was recorded.";
    assert!(trial.message.starts_with(said), "{}", trial.message);
    assert!(
        trial.products.pending_new_id.is_none(),
        "the form closed: what is typed next is a new product"
    );
}

#[test]
fn gst_bill_lost_answer_retries_same_request_and_does_not_duplicate() {
    let root = Root::new("sync-gst-retry");
    let auth = StubAuth::start("owner");
    let ids = Arc::new(Mutex::new(Vec::new()));
    let kept = ids.clone();
    let seed = owner_seed_json("sync-gst-seed");
    let url = shop_server(move |line, body| {
        if line.contains("/rpc/allocate_gst_bill_number") {
            return ("200 OK", "10".to_owned());
        }
        if line.contains("/rpc/save_gst_bill") {
            let asked: serde_json::Value = serde_json::from_str(body).unwrap();
            let mut list = kept.lock().unwrap();
            list.push(asked["p_request_id"].as_str().unwrap().to_owned());
            if list.len() == 1 {
                return ("503 Service Unavailable", String::new());
            }
            return ("200 OK", r#"{"done":true}"#.to_owned());
        }
        if line.contains("/rpc/request_lookup") {
            return (ABSENT_LOOKUP.0, ABSENT_LOOKUP.1.to_owned());
        }
        if line.contains("pull_changes") {
            let asked: serde_json::Value = serde_json::from_str(body).unwrap();
            return if let Some(cp) = asked["p_checkpoint"].as_u64() {
                (
                    "200 OK",
                    format!(
                        r#"{{"role":"owner","checkpoint":{cp},"as_of_ms":{},"full":false,"rows":null}}"#,
                        now_secs() * 1000
                    ),
                )
            } else {
                ("200 OK", seed.clone())
            };
        }
        ("200 OK", r#"{"done":true}"#.to_owned())
    });
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &url);
    trial.gst_new_form().unwrap();
    assert!(trial.gst_submit(gst_terms(), 1000).is_err());
    assert!(trial.gst_submit(gst_terms(), 2000).is_ok());
    let list = ids.lock().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0], list[1], "GST retry must reuse the same request ID");
}

/// A GST invoice of one line, as the form's Save sends it.
fn gst_terms() -> std::collections::HashMap<String, String> {
    [
        ("customer", "Synthetic Buyer"),
        ("date", "2025-04-30"),
        ("item_0", "Synthetic Lime"),
        ("hsn_0", "22029090"),
        ("unit_0", "Pkt"),
        ("qty_0", "1"),
        ("rate_0", "120"),
        ("gst_0", "12"),
        ("pack_0", "1"),
        ("intent", "save"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect()
}

#[test]
fn backup_restore_partial_save_does_not_say_nothing_was_saved() {
    let root = Root::new("sync-backup-partial");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let backup_name = trial.backup_create().unwrap();
    let seed = owner_seed_json("sync-backup-partial-seed");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let _ = read_http(&mut stream);
        drop(listener);
        write_http(&mut stream, "200 OK", &seed);
    });
    let token = trial
        .session
        .as_ref()
        .unwrap()
        .current_access_token()
        .to_owned();
    trial.rest = Some(RestAuthority::new(&url, "synthetic").with_token(Role::Owner, &token));
    let err = trial.backup_restore(&backup_name).unwrap_err();
    assert!(
        !err.contains("nothing was saved"),
        "backup data was already restored on device: {err}"
    );
}

/// A bill of one packet, saved in New Bill and not posted.
fn saved_bill(trial: &mut Trial) -> alm_core::DraftId {
    trial.draw("bill").unwrap();
    trial
        .bill_add(ProductId::new(1), std::num::NonZeroU32::MIN)
        .unwrap();
    trial
        .bill_header(
            serde_json::from_value(json!({
                "customer": "batch1-customer", "date": "2025-04-30", "intent": "save"
            }))
            .unwrap(),
        )
        .unwrap();
    trial.current.as_ref().unwrap().0.id()
}

/// Bill 1, posted by the Owner in the built-in simulation.
fn posted_bill(trial: &mut Trial) -> alm_core::DraftId {
    saved_bill(trial);
    let terms: crate::billing::Terms =
        serde_json::from_value(json!({"date": "2025-04-30", "paid": "0"})).unwrap();
    trial.sale_prepare(&terms).unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    trial.sale_confirm(serial).unwrap();
    trial.local_draft(1)
}

/// What the server holds, asked again.
fn bill_is_cancelled(trial: &mut Trial, id: alm_core::DraftId) -> bool {
    let stored = trial.projected().unwrap();
    let sale = stored.snapshot.sales.iter().find(|s| s.draft_id == id);
    sale.unwrap().cancelled
}

fn cancel_bill(trial: &mut Trial, id: alm_core::DraftId) -> Result<(), String> {
    trial.sale_cancel(&std::collections::HashMap::from([(
        "id".to_owned(),
        id.to_string(),
    )]))
}

#[test]
fn cancelling_again_after_undo_cancels_the_bill() {
    let root = Root::new("again-cancel-undo-cancel");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = posted_bill(&mut trial);
    trial.authority.lose_next_response();
    cancel_bill(&mut trial, id).unwrap_err();
    assert!(
        bill_is_cancelled(&mut trial, id),
        "the server has the cancel"
    );
    trial.sale_restore(id).unwrap();
    assert!(!bill_is_cancelled(&mut trial, id));
    cancel_bill(&mut trial, id).unwrap();
    let said = trial.message.clone();
    assert!(
        bill_is_cancelled(&mut trial, id),
        "the page says '{said}' and the bill still counts as sold"
    );
}

#[test]
fn a_value_set_back_after_a_lost_answer_is_saved() {
    let root = Root::new("again-godown-back");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let save = |trial: &mut Trial, cases: &str| {
        crate::godown::save(
            trial,
            &crate::godown::Row {
                item: "Synthetic Lime".into(),
                cases: cases.into(),
                note: String::new(),
            },
        )
    };
    trial.authority.lose_next_response();
    save(&mut trial, "5").unwrap_err();
    save(&mut trial, "7").unwrap();
    save(&mut trial, "5").unwrap();
    let said = trial.message.clone();
    let rows = trial.projected().unwrap().snapshot.godown;
    assert_eq!(rows[0].cases, 5, "the page says '{said}'");
}

#[test]
fn a_cancel_found_saved_and_then_undone_can_be_made_again() {
    let root = Root::new("again-cancel-found");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = posted_bill(&mut trial);
    trial.authority.lose_next_response();
    cancel_bill(&mut trial, id).unwrap_err();
    let state = Mutex::new(trial);
    commands::sync_pull(cmd(&state, "sync_pull"), "sales".into()).unwrap();
    let mut trial = state.into_inner().unwrap();
    trial.sale_restore(id).unwrap();
    let again = cancel_bill(&mut trial, id);
    assert!(
        bill_is_cancelled(&mut trial, id),
        "the bill counts as sold, and the press answers {again:?}"
    );
}

#[test]
fn a_bill_found_saved_opens_on_the_next_press() {
    use alm_core::confirmation::PaymentMode::Cash;
    let root = Root::new("again-bill-found");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.set_owner(false).unwrap();
    saved_bill(&mut trial);
    trial.draw("bill").unwrap();
    trial.authority.lose_next_response();
    trial.bill_post_in("0", Cash).unwrap_err();
    let state = Mutex::new(trial);
    commands::sync_pull(cmd(&state, "sync_pull"), "bill".into()).unwrap();
    let mut trial = state.into_inner().unwrap();
    let again = trial.bill_post_in("0", Cash);
    assert_eq!(trial.authority.posted_count(), 1);
    assert!(
        matches!(again, Ok(Some(_))),
        "there can be no second bill from this draft; the press answers {again:?}"
    );
}

#[test]
fn a_double_tap_does_not_record_a_second_payment() {
    let root = Root::new("again-double-tap");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial
        .receipt_open("customers", Some("batch1-customer"))
        .unwrap();
    let customer_q = trial.payment_dialog.as_ref().unwrap().customer_q.clone();
    let save = |trial: &mut Trial| {
        let terms: crate::receipts::DialogTerms = serde_json::from_value(json!({
            "customer": "batch1-customer", "customer_q": customer_q, "amount": "500",
            "mode": "Cash", "date": "2025-04-30", "note": ""
        }))
        .unwrap();
        trial.receipt_dialog_save(terms)
    };
    trial.authority.lose_next_response();
    save(&mut trial).unwrap_err();
    let state = Mutex::new(trial);
    commands::sync_pull(cmd(&state, "sync_pull"), "customers".into()).unwrap();
    let mut trial = state.into_inner().unwrap();
    // The page sends both taps, one right after the other.
    let taps = [save(&mut trial), save(&mut trial)];
    let paid = trial.projected().unwrap().snapshot.receipts.len();
    assert_eq!(paid, 1, "nobody has read the first answer yet: {taps:?}");
}

#[test]
fn a_file_that_cannot_be_opened_is_told_in_plain_words() {
    let root = Root::new("again-file-words");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (trial, store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    drop(trial);
    break_account_file(&root.0);
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.credentials = Box::new(store);
    let said = trial.open_saved_session().unwrap_err();
    assert!(!said.contains("SQLite"), "the sign-in page says: {said}");
}

/// The next background check, which looks up what waits since the lost answer.
fn checked(trial: Trial) -> Trial {
    let state = Mutex::new(trial);
    commands::sync_pull(cmd(&state, "sync_pull"), "sales".into()).unwrap();
    state.into_inner().unwrap()
}

/// The app closed and opened again. Opening the simulation looks up what waits as well.
fn reopened(root: &Root, trial: Trial) -> Trial {
    drop(trial);
    Trial::open(&root.0, Some(day())).unwrap()
}

#[test]
fn a_bill_saved_before_the_app_was_opened_again_opens_on_the_next_press() {
    use alm_core::confirmation::PaymentMode::Cash;
    for review in [false, true] {
        let root = Root::new(&format!("again-once-reopened-{review}"));
        let post = |trial: &mut Trial| {
            if !review {
                trial.draw("bill")?;
                return trial.bill_post_in("0", Cash);
            }
            let terms = json!({"date": "2025-04-30", "paid": "0"});
            trial.sale_prepare(&serde_json::from_value(terms).unwrap())?;
            let serial = trial.posting.pending(Role::Owner).unwrap().serial();
            trial.sale_confirm_in(serial)
        };
        let mut trial = Trial::open(&root.0, Some(day())).unwrap();
        let id = saved_bill(&mut trial);
        trial.authority.lose_next_response();
        post(&mut trial).unwrap_err();

        let mut trial = reopened(&root, trial);
        trial.bill_open(id).unwrap();
        assert_eq!(post(&mut trial), Ok(Some(1)), "from the review: {review}");
        assert!(trial.message.starts_with("Bill #1 "), "{}", trial.message);
        assert_eq!(trial.print_view, Some(id.to_string()), "the bill opens");
        assert_eq!(trial.authority.posted_count(), 1);
    }
}

#[test]
fn a_state_set_before_the_app_was_opened_again_is_set_anew() {
    let root = Root::new("again-state-reopened");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let id = posted_bill(&mut trial);
    trial.authority.lose_next_response();
    cancel_bill(&mut trial, id).unwrap_err();

    let mut trial = reopened(&root, trial);
    assert!(bill_is_cancelled(&mut trial, id));
    trial.sale_restore(id).unwrap();
    let mut trial = reopened(&root, trial);
    cancel_bill(&mut trial, id).unwrap();
    assert!(bill_is_cancelled(&mut trial, id));
}

#[test]
fn a_payment_saved_before_the_app_was_opened_again_is_told_once_and_not_repeated() {
    let root = Root::new("again-another-reopened");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let pay = |trial: &mut Trial| {
        trial
            .receipt_open("customers", Some("batch1-customer"))
            .unwrap();
        let customer_q = trial.payment_dialog.as_ref().unwrap().customer_q.clone();
        let terms = json!({
            "customer": "batch1-customer", "customer_q": customer_q, "amount": "500",
            "mode": "Cash", "date": "2025-04-30", "note": ""
        });
        trial.receipt_dialog_save(serde_json::from_value(terms).unwrap())
    };
    let paid = |trial: &mut Trial| trial.projected().unwrap().snapshot.receipts.len();
    trial.authority.lose_next_response();
    pay(&mut trial).unwrap_err();

    let mut trial = reopened(&root, trial);
    pay(&mut trial).unwrap();
    assert_eq!(paid(&mut trial), 1);
    assert_eq!(
        trial.message,
        "The payment was saved the first time ✓ Nothing new was recorded. To add a second one, enter it again."
    );
    assert!(trial.payment_dialog.is_none(), "it closes as after a save");
    // Entered afresh it is a second one, also after the app was closed.
    let mut trial = reopened(&root, trial);
    pay(&mut trial).unwrap();
    assert_eq!(paid(&mut trial), 2);
    assert!(!trial.message.contains("first time"), "{}", trial.message);
}

/// A new purchase order of one line, five cases.
fn order() -> Intent {
    Intent::SavePurchaseOrder(alm_sync::PurchaseOrderTerms {
        supplier: Some((None, "Synthetic Supplier".into())),
        date: Some(day()),
        note: String::new(),
        lines: vec![alm_sync::PurchaseLineTerms {
            item: "Synthetic Lime".into(),
            product: Some(1),
            ordered: 5.into(),
            rate: alm_core::Money::from_minor_units(10_000),
        }],
    })
}

#[test]
fn goods_received_and_an_order_deleted_by_the_first_press_are_done_on_the_next_one() {
    let root = Root::new("again-order-buttons");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let alm_sync::Outcome::Created(po) = trial.send(&order()).unwrap() else {
        panic!("expected a new order");
    };
    let receive = |trial: &mut Trial| {
        trial.po_receive_save(std::collections::HashMap::from([(
            "po".to_owned(),
            po.to_string(),
        )]))
    };
    trial.po_receive_open(po).unwrap();
    trial.authority.lose_next_response();
    receive(&mut trial).unwrap_err();
    let received = trial.authority.checkpoint();
    let mut trial = checked(trial);
    receive(&mut trial).unwrap();
    assert_eq!(trial.authority.checkpoint(), received, "received once");
    assert!(
        trial.message.starts_with("Goods received ✓"),
        "{}",
        trial.message
    );
    assert!(trial.receiving.is_none(), "the dialog closed");

    trial.po_delete_open(po).unwrap();
    trial.authority.lose_next_response();
    trial.po_delete().unwrap_err();
    let deleted = trial.authority.checkpoint();
    let mut trial = checked(trial);
    trial.po_delete().unwrap();
    assert_eq!(trial.authority.checkpoint(), deleted);
    assert!(trial.po_delete.is_none(), "the question closed");
}

#[test]
fn a_default_that_may_be_saved_is_not_called_unsaved_when_the_connection_goes() {
    let root = Root::new("again-settings-offline");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    let mut form: crate::settings::Profile = serde_json::from_value(json!({
        "name": "Shop", "loading": "2", "gstin": "", "fssai": "", "reorder": "5", "version": "0"
    }))
    .unwrap();
    // The stub answers 503: the default may have been saved.
    trial.settings_profile(&form).unwrap_err();
    // Pressed again once the token has run out, with nothing listening.
    let closed = closed_url();
    trial.session = Some(alm_sync::GoTrueSession::from_stored(
        &closed,
        "synthetic",
        "refresh-1",
        USER,
        EMAIL,
        Role::Owner,
    ));
    trial.rest = Some(RestAuthority::new(&closed, "synthetic"));
    assert_eq!(
        trial.settings_profile(&form),
        Err(crate::device::RETRY_NOT_SENT_MSG.into())
    );
    form.loading = "3".into();
    assert_eq!(
        trial.settings_profile(&form),
        Err(crate::device::NOT_SENT_MSG.into()),
        "₹3 was never sent"
    );
}

#[test]
fn what_adds_one_more_each_time_is_added_once_after_a_lost_answer() {
    let root = Root::new("again-another-kinds");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let adds = [
        (
            "Cash Book day",
            Intent::SaveCashDay {
                id: None,
                date: day(),
                amounts: alm_core::confirmation::manual_cashbook::CashBookAmounts::ZERO,
                notes: None,
            },
        ),
        ("purchase order", order()),
        (
            "crate template",
            Intent::SaveCrate(alm_sync::CrateTerms {
                id: None,
                name: "Twice Crate".into(),
                price: alm_core::Money::from_minor_units(10_000),
                components: vec![(1, 1.into(), false)],
            }),
        ),
    ];
    for (name, intent) in adds {
        let press = |trial: &mut Trial| trial.send_saying(&intent, |_| "Saved".into());
        trial.authority.lose_next_response();
        press(&mut trial).unwrap_err();
        let sent = trial.authority.checkpoint();
        // Nothing has asked since: the press itself finds it saved.
        press(&mut trial).unwrap();
        assert_eq!(trial.authority.checkpoint(), sent, "{name}");
        let said = format!("The {name} was saved the first time ✓");
        assert!(trial.message.starts_with(&said), "{}", trial.message);
        press(&mut trial).unwrap();
        assert!(trial.authority.checkpoint() > sent, "{name}");
        assert_eq!(trial.message, "Saved");
    }
}

#[test]
fn pressing_again_sends_nothing_while_the_server_does_not_say_what_it_holds() {
    use crate::device::NOT_CHECKED_MSG;
    let auth = StubAuth::start("owner");
    let answers = [
        (
            "refused",
            ("400 Bad Request", r#"{"code":"ALM06","message":"denied"}"#),
            NOT_CHECKED_MSG,
        ),
        ("unusable", ("200 OK", r#"{"state":"?"}"#), NOT_CHECKED_MSG),
        (
            "none",
            ("503 Service Unavailable", ""),
            "No answer from the server: it may or may not have been saved. Press again: it will not be saved twice.",
        ),
    ];
    for (name, lookup, words) in answers {
        let root = Root::new(&format!("again-lookup-{name}"));
        let sent = Arc::new(AtomicUsize::new(0));
        let count = sent.clone();
        let url = shop_server(move |line, _| {
            if line.contains("/rpc/request_lookup") {
                return (lookup.0, lookup.1.to_owned());
            }
            if line.contains("/rpc/record_receipt") {
                count.fetch_add(1, Ordering::Relaxed);
            }
            ("503 Service Unavailable", String::new())
        });
        let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &url);
        record_unknown(&mut trial, "waiting");
        assert_eq!(trial.send(&payment()), Err(words.into()));
        assert_eq!(sent.load(Ordering::Relaxed), 0, "{name}");
        assert_eq!(
            outbox_status(&trial, "waiting"),
            Some(alm_store::OutboxStatus::Unknown)
        );
        assert_eq!(trial.outbox.entries().unwrap().len(), 1);
        assert!(trial.session.is_some() && !trial.revoked, "{name}");
    }
}

#[test]
fn pressing_again_without_a_connection_leaves_the_request_unknown() {
    let root = Root::new("again-lookup-offline");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    record_unknown(&mut trial, "waiting");
    let token = trial
        .session
        .as_ref()
        .unwrap()
        .current_access_token()
        .to_owned();
    trial.rest =
        Some(RestAuthority::new(&closed_url(), "synthetic").with_token(Role::Owner, &token));
    assert_eq!(
        trial.send(&payment()),
        Err(crate::device::RETRY_NOT_SENT_MSG.into())
    );
    assert_eq!(
        outbox_status(&trial, "waiting"),
        Some(alm_store::OutboxStatus::Unknown)
    );
    assert_eq!(trial.outbox.entries().unwrap().len(), 1);
}

#[test]
fn a_request_the_server_does_not_hold_goes_out_under_its_own_id_after_opening_again() {
    let root = Root::new("again-absent-reopened");
    let auth = StubAuth::start("owner");
    let ids = Arc::new(Mutex::new(Vec::new()));
    let kept = ids.clone();
    let url = shop_server(move |line, body| {
        if line.contains("/rpc/request_lookup") {
            return (ABSENT_LOOKUP.0, ABSENT_LOOKUP.1.to_owned());
        }
        if line.contains("/rpc/record_receipt") {
            let asked: serde_json::Value = serde_json::from_str(body).unwrap();
            let id = asked["p_request_id"].as_str().unwrap().to_owned();
            kept.lock().unwrap().push(id);
            return ("200 OK", r#"{"done":true}"#.to_owned());
        }
        ("503 Service Unavailable", String::new())
    });
    let (mut trial, store) = seed_rest_session(&root.0, &auth.url, &url);
    record_unknown(&mut trial, "left-waiting");
    drop(trial);
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.credentials = Box::new(store);
    trial.open_saved_session().unwrap();
    trial
        .send_saying(&payment(), |_| "Recorded".into())
        .unwrap();
    assert_eq!(*ids.lock().unwrap(), ["left-waiting"]);
    assert_eq!(trial.message, "Recorded", "this press recorded it");
    assert_eq!(
        outbox_status(&trial, "left-waiting"),
        Some(alm_store::OutboxStatus::Confirmed)
    );
}

#[test]
fn an_id_the_server_holds_for_something_else_is_refused_and_the_next_press_is_new() {
    let root = Root::new("again-lookup-conflict");
    let auth = StubAuth::start("owner");
    let url = shop_stub(
        owner_seed_json("again-conflict-seed"),
        Duration::ZERO,
        ("200 OK", r#"{"state":"conflict"}"#),
    );
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &url);
    record_unknown(&mut trial, "taken");
    let said = crate::device::refused(&alm_sync::AuthorityError::Conflict);
    assert_eq!(trial.send(&payment()), Err(said));
    assert_eq!(
        outbox_status(&trial, "taken"),
        Some(alm_store::OutboxStatus::Rejected)
    );
    trial.send(&payment()).unwrap();
    assert_eq!(trial.outbox.entries().unwrap().len(), 2);
}

#[test]
fn a_lookup_whose_token_expired_renews_it_and_goes_on() {
    let root = Root::new("again-lookup-token");
    let auth = StubAuth::start("owner");
    let rest = StubRest::start();
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &rest.url);
    record_unknown(&mut trial, "waiting");
    // While another renewal runs the press cannot ask, and says so.
    renewal_running(&mut trial);
    rest.queue_reply("401 Unauthorized", EXPIRED.into());
    assert_eq!(trial.send(&payment()), Err(RENEWAL_IN_PROGRESS.into()));
    assert_eq!(
        outbox_status(&trial, "waiting"),
        Some(alm_store::OutboxStatus::Unknown)
    );
    trial.clear_renewal(1);
    rest.queue_reply("401 Unauthorized", EXPIRED.into());
    rest.queue_reply(COMMITTED_LOOKUP.0, COMMITTED_LOOKUP.1.into());
    trial
        .send_saying(&payment(), |_| "Recorded".into())
        .unwrap();
    assert!(
        trial.message.contains("saved the first time"),
        "{}",
        trial.message
    );
    assert!(trial.session.is_some() && !trial.revoked);
}

#[test]
fn a_name_the_first_press_saved_is_not_refused_as_taken() {
    let root = Root::new("again-own-name");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let supplier = |trial: &mut Trial| {
        let form = json!({"id": "new", "name": "Retry Traders", "mobile": "", "note": ""});
        trial.supplier_save(serde_json::from_value(form).unwrap())
    };
    trial.supplier_edit("new").unwrap();
    trial.authority.lose_next_response();
    supplier(&mut trial).unwrap_err();
    let mut trial = checked(trial);
    supplier(&mut trial).unwrap();
    let said = "The supplier was saved the first time ✓";
    assert!(trial.message.starts_with(said), "{}", trial.message);
    assert!(trial.suppliers.form.is_none());

    let customer = |trial: &mut Trial| {
        trial.customer_save(crate::customers::Contact {
            name: "Retry Stores".into(),
            intent: "save".into(),
            ..Default::default()
        })
    };
    trial.customer_edit("new").unwrap();
    trial.authority.lose_next_response();
    customer(&mut trial).unwrap_err();
    let mut trial = checked(trial);
    customer(&mut trial).unwrap();
    let said = "The customer was saved the first time ✓";
    assert!(trial.message.starts_with(said), "{}", trial.message);
    assert!(trial.customers.form.is_none());
    let named = |trial: &Trial| {
        let customers = trial.directory.customers(&trial.posted);
        customers.filter(|c| c.name == "Retry Stores").count()
    };
    assert_eq!(named(&trial), 1);
}

#[test]
fn a_delete_the_first_press_made_is_done_on_the_next_one() {
    let root = Root::new("again-deleted");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let lime = ProductId::new(1);
    let entry = trial.posted.open_product_entry(Role::Owner, lime).unwrap();
    trial.products.form = Some(entry);
    trial.authority.lose_next_response();
    trial.product_delete().unwrap_err();
    let mut trial = checked(trial);
    trial.product_delete().unwrap();
    assert!(trial.products.form.is_none());
    assert!(trial.posted.open_product_entry(Role::Owner, lime).is_err());

    trial.supplier_delete_open("0").unwrap();
    trial.authority.lose_next_response();
    trial.supplier_delete("0").unwrap_err();
    let mut trial = checked(trial);
    trial.supplier_delete("0").unwrap();
    assert!(trial.suppliers.delete.is_none(), "the question closed");
    assert!(trial.outbox.unresolved().unwrap().is_empty());
}

#[test]
fn a_product_that_took_the_id_of_a_deleted_one_can_be_deleted_too() {
    let root = Root::new("again-id-back");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let add = |trial: Trial, item: &str| {
        let state = Mutex::new(trial);
        crate::products::product_new(cmd(&state, "product_new")).unwrap();
        let mut trial = state.into_inner().unwrap();
        let form = json!({"item": item, "brand": "Syn", "buy": "50", "sell": "80", "reorder": "5"});
        trial
            .product_save(&serde_json::from_value(form).unwrap())
            .unwrap();
        trial
    };
    let id = trial.posted.next_product_id(Role::Owner).unwrap();
    trial = add(trial, "Short Lived");
    let delete = Intent::DeleteProduct { id: id.value() };
    trial.authority.lose_next_response();
    trial.send(&delete).unwrap_err();
    trial = add(checked(trial), "Second One");
    let held = trial.posted.open_product_entry(Role::Owner, id).unwrap();
    assert_eq!(held.item, "Second One", "the ID was free again");
    trial.send(&delete).unwrap();
    assert!(trial.posted.open_product_entry(Role::Owner, id).is_err());
}

#[test]
fn prices_the_first_press_saved_are_not_called_another_devices_change() {
    let root = Root::new("again-own-price");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let lime = ProductId::new(1);
    let entry = trial.posted.open_product_entry(Role::Owner, lime).unwrap();
    trial.products.opened_reviewed = Some((entry.pricing().buy(), entry.pricing().sell()));
    trial.products.form = Some(entry.clone());
    let form = crate::products::Form {
        item: entry.item.clone(),
        brand: entry.brand.clone(),
        buy: entry.pricing().buy().to_rupee_text(),
        sell: "130".into(),
        reorder: "5".into(),
        pack: entry.packet_quantity.map_or(1, |p| p.get()).to_string(),
        ..Default::default()
    };
    trial.authority.lose_next_response();
    trial.product_save(&form).unwrap_err();
    let mut trial = checked(trial);
    trial.product_save(&form).unwrap();
    assert_eq!(trial.message, "Product saved ✓");
    assert!(trial.products.form.is_none());
    let held = trial.posted.open_product_entry(Role::Owner, lime).unwrap();
    assert_eq!(held.pricing().sell().minor_units(), 13_000);
}

#[test]
fn a_count_the_first_press_saved_is_not_called_stale() {
    let root = Root::new("again-own-count");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let soda = ProductId::new(2);
    let shown = trial.posted.open_physical_count(Role::Owner, soda).unwrap();
    let counted = shown.on_hand - 1;
    let count = crate::stock::Count {
        product: "2".into(),
        on_hand: shown.on_hand.to_string(),
        on_hand_pieces: shown.on_hand_pieces.to_string(),
        pack: shown.pack.to_string(),
        counted: counted.to_string(),
        loose: "0".into(),
        fridge: String::new(),
        reason: "damage".into(),
        note: String::new(),
    };
    trial.authority.lose_next_response();
    trial.stock_count(&count).unwrap_err();
    let mut trial = checked(trial);
    trial.stock_count(&count).unwrap();
    assert_eq!(trial.message, "Stock adjusted ✓");
    let held = trial.posted.open_physical_count(Role::Owner, soda).unwrap();
    assert_eq!(held.on_hand, counted);
    // A count from a page drawn before that is still refused.
    assert_eq!(
        trial.stock_count(&count),
        Err(crate::device::refused(
            &alm_sync::AuthorityError::StaleReview
        ))
    );
}

#[test]
fn the_retry_button_says_what_was_saved_and_that_a_later_change_stays() {
    let root = Root::new("again-retry-words");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let godown = |cases: &str| Intent::SaveGodown {
        item: "Synthetic Lime".into(),
        cases: cases.into(),
        note: String::new(),
    };
    trial.authority.lose_next_response();
    trial.send(&godown("5")).unwrap_err();
    trial.send(&godown("7")).unwrap();
    let request = trial.outbox.unresolved().unwrap()[0].request_id.clone();
    let state = Mutex::new(trial);
    let page =
        crate::device::account::outbox_retry(cmd(&state, "outbox_retry"), request.clone()).unwrap();
    let said = "Confirmed: the godown row was saved. A change made after it stays.";
    assert!(page.contains(said), "{page}");
    let mut trial = state.into_inner().unwrap();
    assert_eq!(trial.projected().unwrap().snapshot.godown[0].cases, 7);
    assert_eq!(
        outbox_status(&trial, &request),
        Some(alm_store::OutboxStatus::Confirmed)
    );
}

#[test]
fn a_gst_invoice_that_may_be_saved_is_not_called_unsaved_when_the_connection_goes() {
    let root = Root::new("again-gst-offline");
    let auth = StubAuth::start("owner");
    let url = shop_server(move |line, _| {
        if line.contains("/rpc/allocate_gst_bill_number") {
            return ("200 OK", "10".to_owned());
        }
        ("503 Service Unavailable", String::new())
    });
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &url);
    let token = trial
        .session
        .as_ref()
        .unwrap()
        .current_access_token()
        .to_owned();
    trial.gst_new_form().unwrap();
    trial.gst_submit(gst_terms(), 1000).unwrap_err();
    trial.rest =
        Some(RestAuthority::new(&closed_url(), "synthetic").with_token(Role::Owner, &token));
    assert_eq!(
        trial.gst_submit(gst_terms(), 2000),
        Err(crate::device::RETRY_NOT_SENT_MSG.into())
    );
    assert!(trial.gst_form.is_some(), "the form stays open");
    // Nothing of another invoice was ever sent.
    trial.gst_new_form().unwrap();
    assert_eq!(
        trial.gst_submit(gst_terms(), 3000),
        Err(crate::device::NOT_SENT_MSG.into())
    );
}

#[test]
fn the_toast_names_each_request_found_saved() {
    let root = Root::new("again-toast-names");
    let auth = StubAuth::start("owner");
    let url = shop_stub(
        owner_seed_json("again-toast-seed"),
        Duration::ZERO,
        COMMITTED_LOOKUP,
    );
    let (mut trial, _store) = seed_rest_session(&root.0, &auth.url, &url);
    record_unknown(&mut trial, "waiting-1");
    let cancel = Intent::CancelSale {
        draft: alm_core::DraftId::new(1),
        reason: None,
    };
    trial
        .outbox
        .record("waiting-2", &cancel.canonical())
        .unwrap();
    trial.sync.need_outbox_lookup = true;
    let state = Mutex::new(trial);
    let reply = commands::sync_pull(cmd(&state, "sync_pull"), "customers".into()).unwrap();
    assert_eq!(
        reply.toast.as_deref(),
        Some("Saved on the server: the payment, the cancellation of the bill ✓")
    );
    assert!(reply.toast_good);
}

/// A shop's server that takes bills and numbers each one 7; `asked` holds every command it got.
/// `first_lost`: the first of them fails on its way and leaves nothing.
fn billing_shop(seed: String, asked: Arc<Mutex<Vec<String>>>, first_lost: bool) -> String {
    shop_server(move |line, body| {
        if line.contains("request_lookup") {
            return (ABSENT_LOOKUP.0, ABSENT_LOOKUP.1.to_owned());
        }
        let sent: serde_json::Value = serde_json::from_str(body).unwrap();
        if line.contains("pull_changes") {
            let at = now_secs() * 1000;
            return match sent["p_checkpoint"].as_u64() {
                Some(cp) => (
                    "200 OK",
                    json!({
                        "role": "owner", "checkpoint": cp, "as_of_ms": at, "full": false,
                        "rows": null
                    })
                    .to_string(),
                ),
                None => ("200 OK", seed.clone()),
            };
        }
        let mut asked = asked.lock().unwrap();
        asked.push(body.to_owned());
        if first_lost && asked.len() == 1 {
            return ("503 Service Unavailable", String::new());
        }
        let draft = body.split(r#""draft_id":""#).nth(1).unwrap_or_default();
        let draft = draft.split('"').next().unwrap_or_default();
        (
            "200 OK",
            json!({ "draft_id": draft, "invoice": 7, "quantity": 1, "total_minor": 12_050 })
                .to_string(),
        )
    })
}

/// A signed-in Owner's New Bill with one packet at ₹120.50, on the server at `url`.
fn open_bill(root: &Root, auth: &StubAuth, url: &str) -> (Mutex<Trial>, String, MemoryStore) {
    let (mut trial, store) = seed_rest_session(&root.0, &auth.url, url);
    let session = trial.session.as_ref().unwrap();
    let token = session.current_access_token().to_owned();
    trial.draw("bill").unwrap();
    trial
        .bill_add(ProductId::new(1), std::num::NonZeroU32::MIN)
        .unwrap();
    trial.draw("bill").unwrap();
    (Mutex::new(trial), token, store)
}

fn press_save(state: &Mutex<Trial>) -> String {
    crate::bill_entry::commands::bill_header(
        cmd(state, "bill_header"),
        serde_json::from_value(json!({
            "customer": "batch1-customer", "customer_q": "Synthetic Customer",
            "date": "2025-04-30", "paid": "50", "mode": "Online", "intent": "save"
        }))
        .unwrap(),
    )
    .unwrap()
}

#[test]
fn a_bill_saved_without_the_server_is_a_draft_that_only_a_press_posts() {
    let root = Root::new("press-offline");
    let auth = StubAuth::start("owner");
    let asked = Arc::new(Mutex::new(Vec::new()));
    let url = billing_shop(owner_seed_json("press-offline-seed"), asked.clone(), false);
    let (state, token, _store) = open_bill(&root, &auth, &url);
    let at = |url: &str| Some(RestAuthority::new(url, "synthetic").with_token(Role::Owner, &token));
    state.lock().unwrap().rest = at(&closed_url());
    let page = press_save(&state);
    for part in [
        r#"data-tab="bill""#,
        r#"data-kind="warn""#,
        "the bill is not posted",
        "draft #1",
        "Not posted yet",
        r#"<option value="Online" selected>"#,
        r#"name="paid" inputmode="decimal" value="50""#,
    ] {
        assert!(page.contains(part), "{part}: {page}");
    }
    assert!(!page.contains("Estimate #"), "{page}");
    let waiting = state.lock().unwrap().outbox.unresolved().unwrap();
    assert!(waiting.is_empty(), "nothing waits to be sent");

    // The connection is back: the checks ask for news and post nothing (DEC-034).
    state.lock().unwrap().rest = at(&url);
    for tab in ["bill", "sales"] {
        commands::sync_pull(cmd(&state, "sync_pull"), tab.into()).unwrap();
    }
    state.lock().unwrap().reconnect().unwrap();
    assert!(
        asked.lock().unwrap().is_empty(),
        "a reconnect posts no bill"
    );

    // The draft is opened later, with its payment, and one press posts it once.
    {
        let mut trial = state.lock().unwrap();
        let id = trial.local_draft(1);
        trial.current = None;
        trial.bill_open(id).unwrap();
        let page = trial.draw("bill").unwrap();
        let paid = r#"name="paid" inputmode="decimal" value="50.00""#;
        assert!(page.contains(paid), "{page}");
    }
    let page = press_save(&state);
    assert!(page.contains("Bill #7 posted ✓"), "{page}");
    let asked = asked.lock().unwrap();
    assert_eq!(asked.len(), 1);
    assert!(asked[0].contains(r#""paid_minor":5000"#), "{}", asked[0]);
}

/// The request was sent and never arrived: no check sends it again, and the next press sends the
/// same request, so that it can count once whatever became of the first.
#[test]
fn a_bill_whose_request_never_arrived_goes_out_again_under_its_own_id_on_a_press() {
    for reopened in [false, true] {
        let root = Root::new(&format!("press-absent-{reopened}"));
        let auth = StubAuth::start("owner");
        let asked = Arc::new(Mutex::new(Vec::new()));
        let url = billing_shop(owner_seed_json("press-absent-seed"), asked.clone(), true);
        let (mut state, _token, store) = open_bill(&root, &auth, &url);
        let page = press_save(&state);
        assert!(page.contains("It is not known yet"), "{page}");
        assert!(!page.contains("Not posted yet"), "{page}");
        let id = state.lock().unwrap().local_draft(1);
        if reopened {
            drop(state.into_inner().unwrap());
            let mut trial = Trial::open(&root.0, Some(day())).unwrap();
            trial.credentials = Box::new(store);
            trial.open_saved_session().unwrap();
            trial.bill_open(id).unwrap();
            trial.draw("bill").unwrap();
            state = Mutex::new(trial);
        }
        commands::sync_pull(cmd(&state, "sync_pull"), "bill".into()).unwrap();
        assert_eq!(asked.lock().unwrap().len(), 1, "a check sends no bill");

        let page = press_save(&state);
        assert!(page.contains("Bill #7 posted ✓"), "{page}");
        let asked = asked.lock().unwrap();
        assert_eq!(asked.len(), 2);
        assert_eq!(asked[0], asked[1], "the same request, word for word");
    }
}

/// The first request may have arrived, and the next press cannot reach the server: the page goes
/// on saying that it is not known, and never that nothing was posted.
#[test]
fn a_bill_that_may_be_posted_is_not_called_unposted_when_the_connection_goes() {
    let root = Root::new("press-unknown-offline");
    let auth = StubAuth::start("owner");
    // The stub answers 503 to all it is asked.
    let rest = StubRest::start();
    let (state, token, _store) = open_bill(&root, &auth, &rest.url);
    press_save(&state);
    state.lock().unwrap().rest =
        Some(RestAuthority::new(&closed_url(), "synthetic").with_token(Role::Owner, &token));
    for changed in [false, true] {
        if changed {
            let mut trial = state.lock().unwrap();
            trial
                .bill_add(ProductId::new(2), std::num::NonZeroU32::MIN)
                .unwrap();
            trial.draw("bill").unwrap();
        }
        let page = press_save(&state);
        assert!(page.contains("still not known"), "{changed}: {page}");
        for wrong in ["not posted", "Not posted yet", "nothing was saved"] {
            assert!(!page.contains(wrong), "{changed} {wrong}: {page}");
        }
    }
}
