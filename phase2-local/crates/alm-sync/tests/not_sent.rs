//! Proof that requests failing in DNS lookup, connect or TLS handshake return `NotSent`,
//! while a connection that accepted the request and closed returns `Unavailable`, that a server
//! without the format of changes is asked without it, what a backup's rows are sent and looked up
//! as, and that a Manager holding today's rows at the current checkpoint receives "nothing new".
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicU64, Ordering};

use alm_core::Role;
use alm_core::confirmation::demo_fixture::{directory, fixture};
use alm_sync::{
    AuthorityError, Intent, LocalAuthority, Lookup, Outcome, PullSince, RequestId, RestAuthority,
    SalesAuthority, ShopFill,
};
use serde_json::{Value, json};

#[test]
fn resolver_connect_and_tls_failures_are_not_sent_while_mid_request_drop_is_unavailable() {
    // Unresolvable host (.invalid is reserved by RFC 2606).
    let bad_dns = RestAuthority::new("http://definitely-not-a-real-host.invalid:9", "synthetic")
        .with_token(Role::Owner, "tok");
    assert_eq!(
        bad_dns.rpc(Role::Owner, "ping", &json!({})),
        Err(AuthorityError::NotSent),
        "failed DNS lookup must be NotSent"
    );

    // Closed loopback port.
    let closed_port = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        port
    };
    let closed = RestAuthority::new(&format!("http://127.0.0.1:{closed_port}"), "synthetic")
        .with_token(Role::Owner, "tok");
    assert_eq!(
        closed.rpc(Role::Owner, "ping", &json!({})),
        Err(AuthorityError::NotSent),
        "refused TCP connect must be NotSent"
    );

    // Plain TCP listener speaking HTTP/not TLS on an https:// URL.
    let plain_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let plain_addr = plain_listener.local_addr().unwrap();
    let plain_thread = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = plain_listener.accept() {
            let mut buf = [0u8; 64];
            let _ = stream.read(&mut buf);
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
            let _ = stream.flush();
        }
    });
    let bad_tls = RestAuthority::new(&format!("https://{plain_addr}"), "synthetic")
        .with_token(Role::Owner, "tok");
    assert_eq!(
        bad_tls.rpc(Role::Owner, "ping", &json!({})),
        Err(AuthorityError::NotSent),
        "TLS handshake failure must be NotSent"
    );
    let _ = plain_thread.join();

    // Server accepts TCP, reads the HTTP request bytes, and drops the connection without replying.
    let drop_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let drop_addr = drop_listener.local_addr().unwrap();
    let drop_thread = std::thread::spawn(move || {
        let (mut stream, _) = drop_listener.accept().unwrap();
        let mut buf = [0u8; 256];
        let n = stream.read(&mut buf).unwrap();
        assert!(n > 0, "server must have received request bytes");
        drop(stream);
    });
    let dropped = RestAuthority::new(&format!("http://{drop_addr}"), "synthetic")
        .with_token(Role::Owner, "tok");
    assert_eq!(
        dropped.rpc(Role::Owner, "ping", &json!({})),
        Err(AuthorityError::Unavailable),
        "dropped connection after request bytes left must be Unavailable"
    );
    drop_thread.join().unwrap();
}

/// Answers `replies` in turn, one connection each, and returns the bodies that were asked.
fn answer(
    listener: TcpListener,
    replies: Vec<(&'static str, String)>,
) -> std::thread::JoinHandle<Vec<Value>> {
    std::thread::spawn(move || {
        replies
            .into_iter()
            .map(|(status, body)| {
                let (stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream);
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap();
                    }
                    if line.trim().is_empty() {
                        break;
                    }
                }
                let mut asked = vec![0; length];
                reader.read_exact(&mut asked).unwrap();
                write!(
                    reader.get_mut(),
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
                serde_json::from_slice(&asked).unwrap()
            })
            .collect()
    })
}

/// A server from before the format has no function for a request that names it. It is asked
/// again without, and from then on only without; one that has it is asked once each time.
#[test]
fn a_server_that_knows_no_format_is_asked_without_one() {
    let missing = (
        "404 Not Found",
        r#"{"code":"PGRST202","message":"Could not find the function"}"#.to_owned(),
    );
    let nothing_new = json!({"role": "owner", "checkpoint": 7, "as_of_ms": 9, "full": false,
        "rows": null, "removed": []});
    let done = ("200 OK", nothing_new.to_string());
    for (replies, formats) in [
        (
            vec![missing, done.clone(), done.clone()],
            vec![json!(2), json!(null), json!(null)],
        ),
        (vec![done.clone(), done], vec![json!(2), json!(2)]),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let server = answer(listener, replies);
        let authority = RestAuthority::new(&url, "synthetic").with_token(Role::Owner, "tok");
        // A copy made for a pull in the background learns for the others too.
        for authority in [authority.clone(), authority] {
            let batch = authority
                .pull(Role::Owner, Some(PullSince::new(7, 8)))
                .unwrap();
            assert_eq!((batch.checkpoint, batch.as_of_ms, batch.rows), (7, 9, None));
        }
        let asked = server.join().unwrap();
        let named: Vec<Value> = asked.iter().map(|body| body["p_format"].clone()).collect();
        assert_eq!(named, formats);
        for body in asked {
            assert_eq!(
                body.get("p_format").is_some(),
                body["p_format"] == 2,
                "{body}"
            );
            assert_eq!(body["p_checkpoint"], 7);
            assert_eq!(body["p_role"], "owner");
            assert_eq!(body["p_as_of_ms"], 8);
        }
    }
}

/// The rows of a backup go up once, as text under their digest; a lookup names the digest only. A
/// server that ran out of time took nothing or all, so what it did is asked for.
#[test]
fn a_backup_goes_up_as_text_and_is_looked_up_by_its_digest() {
    let fill = Intent::FillFromBackup(Box::new(ShopFill {
        checkpoint: 40,
        rows: "abc".into(),
    }));
    let sentence = "The file's next bill number is already used. Nothing was changed.".to_owned();
    let replies = vec![
        ("200 OK", json!({"done": true}).to_string()),
        (
            "400 Bad Request",
            json!({"code": "ALM05", "message": format!("invalid_terms: {sentence}")}).to_string(),
        ),
        (
            "500 Internal Server Error",
            json!({"code": "57014", "message": "canceling statement due to statement timeout"})
                .to_string(),
        ),
        (
            "200 OK",
            json!({"state": "absent", "filled": true}).to_string(),
        ),
        ("200 OK", json!({"state": "absent"}).to_string()),
    ];
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let server = answer(listener, replies);
    let mut authority = RestAuthority::new(&url, "synthetic").with_token(Role::Owner, "tok");
    let request = RequestId::new("fill-1").unwrap();
    let mut send = || authority.submit(Role::Owner, &request, &fill);
    assert_eq!(send(), Ok(Outcome::Done));
    assert!(matches!(send(), Err(AuthorityError::Rejected(why)) if why.contains(&sentence)));
    assert_eq!(send(), Err(AuthorityError::Unavailable));
    let ask = || authority.lookup(Role::Owner, &request, &fill);
    assert_eq!(ask(), Ok(Lookup::Filled));
    assert_eq!(ask(), Ok(Lookup::NotCommitted));

    let asked = server.join().unwrap();
    // The SHA-256 of "abc" as FIPS 180-2 gives it.
    let kept = json!({"checkpoint": 40,
        "digest": "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"});
    let mut sent = kept.clone();
    sent["rows"] = json!("abc");
    for body in &asked[..3] {
        assert_eq!(body["p_terms"], sent);
        assert_eq!(body["p_request_id"], "fill-1");
    }
    for body in &asked[3..] {
        assert_eq!(body["p_command"], "fill_from_backup");
        assert_eq!(body["p_terms"], kept);
    }
}

#[test]
fn manager_unchanged_pull_returns_nothing_same_day_and_full_next_day() {
    // 2025-04-30 12:00 IST (UTC+05:30) = 2025-04-30 06:30:00 UTC.
    const DAY1_MS: u64 = 1_745_994_600_000;
    const DAY2_MS: u64 = DAY1_MS + 86_400_000;
    static CLOCK: AtomicU64 = AtomicU64::new(DAY1_MS);
    CLOCK.store(DAY1_MS, Ordering::Relaxed);

    let authority = LocalAuthority::new(fixture().unwrap(), directory())
        .with_clock(|| CLOCK.load(Ordering::Relaxed));
    let first = authority.pull(Role::Manager, None).unwrap();
    assert!(first.snapshot.is_some());
    let since = PullSince::new(first.checkpoint, first.as_of_ms);

    let same_day = authority.pull(Role::Manager, Some(since)).unwrap();
    assert_eq!(same_day.snapshot, None);
    assert_eq!(same_day.rows, None);

    CLOCK.store(DAY2_MS, Ordering::Relaxed);
    let next_day = authority.pull(Role::Manager, Some(since)).unwrap();
    assert!(
        next_day.snapshot.is_some(),
        "next day must return a full Manager snapshot"
    );
}
