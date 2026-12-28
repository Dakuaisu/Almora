//! Proof that requests failing in DNS lookup, connect or TLS handshake return `NotSent`,
//! while a connection that accepted the request and closed returns `Unavailable`, and that a
//! Manager holding today's rows at the current checkpoint receives "nothing new".
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicU64, Ordering};

use alm_core::Role;
use alm_core::confirmation::demo_fixture::{directory, fixture};
use alm_sync::{AuthorityError, LocalAuthority, PullSince, RestAuthority, SalesAuthority};
use serde_json::json;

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
