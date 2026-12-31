use super::{Outbox, OutboxStatus, Root};

#[test]
fn scrub_resolved_removes_payloads_from_database_and_sidecars_but_preserves_active_requests() {
    let root = Root::new("outbox-scrub");
    let mut outbox = Outbox::open_scoped(&root.0, "trial").unwrap();
    let confirmed_intent = "confirmed-intent-unique-sensitive-83d71";
    let confirmed_outcome = "confirmed-outcome-unique-sensitive-4e2b8";
    let rejected_intent = "rejected-intent-unique-sensitive-15ad2";
    let rejected_outcome = "server-rejection-unique-sensitive-9f630";
    outbox.record("trial-1", confirmed_intent).unwrap();
    outbox
        .mark("trial-1", OutboxStatus::Confirmed, Some(confirmed_outcome))
        .unwrap();
    let database = root.0.join("manager-accounts/account-747269616c.sqlite3");
    let conn = rusqlite::Connection::open(&database).unwrap();
    let busy: i64 = conn
        .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| row.get(0))
        .unwrap();
    assert_eq!(busy, 0);
    drop(conn);
    let main_before = std::fs::read(&database).unwrap();
    for sentinel in [confirmed_intent, confirmed_outcome] {
        assert!(
            main_before
                .windows(sentinel.len())
                .any(|bytes| bytes == sentinel.as_bytes())
        );
    }
    outbox.record("trial-2", rejected_intent).unwrap();
    outbox
        .mark("trial-2", OutboxStatus::Rejected, Some(rejected_outcome))
        .unwrap();
    let pending = outbox
        .record("trial-3", "pending-sensitive-retained")
        .unwrap();
    outbox
        .record("trial-4", "unknown-sensitive-retained")
        .unwrap();
    outbox
        .mark(
            "trial-4",
            OutboxStatus::Unknown,
            Some("unknown-outcome-retained"),
        )
        .unwrap();
    let unknown = outbox.get("trial-4").unwrap().unwrap();

    let wal = database.with_file_name("account-747269616c.sqlite3-wal");
    let before = std::fs::read(&wal).unwrap();
    for sentinel in [rejected_intent, rejected_outcome] {
        assert!(
            before
                .windows(sentinel.len())
                .any(|bytes| bytes == sentinel.as_bytes())
        );
    }

    outbox.scrub_resolved().unwrap();

    let entries = outbox.entries().unwrap();
    assert_eq!(entries.len(), 4);
    for (entry, (id, status)) in entries[..2].iter().zip([
        ("trial-1", OutboxStatus::Confirmed),
        ("trial-2", OutboxStatus::Rejected),
    ]) {
        assert_eq!(entry.request_id, id);
        assert_eq!(entry.status, status);
        assert_eq!(entry.intent, "-");
        assert_eq!(entry.outcome, None);
        assert_eq!(outbox.get(id).unwrap().as_ref(), Some(entry));
    }
    assert_eq!(entries[2], pending);
    assert_eq!(entries[3], unknown);
    assert_eq!(outbox.next_request_id("trial").unwrap(), "trial-5");
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let path = database.with_file_name(format!("account-747269616c.sqlite3{suffix}"));
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => panic!("cannot read {}: {error}", path.display()),
        };
        for sentinel in [
            confirmed_intent,
            confirmed_outcome,
            rejected_intent,
            rejected_outcome,
        ] {
            assert!(
                !bytes
                    .windows(sentinel.len())
                    .any(|window| window == sentinel.as_bytes()),
                "sentinel remains in {}",
                path.display()
            );
        }
    }
    outbox.record("trial-5", "next-intent").unwrap();
    assert_eq!(outbox.next_request_id("trial").unwrap(), "trial-6");
}

#[test]
fn the_text_of_one_kind_goes_once_it_was_answered() {
    let root = Root::new("outbox-scrub-kind");
    let mut outbox = Outbox::open_scoped(&root.0, "trial").unwrap();
    let requests = [
        ("trial-1", "fill rows=1", OutboxStatus::Confirmed, "-"),
        ("trial-2", "fill rows=2", OutboxStatus::Rejected, "-"),
        (
            "trial-3",
            "fill rows=3",
            OutboxStatus::Unknown,
            "fill rows=3",
        ),
        (
            "trial-4",
            "fill rows=4",
            OutboxStatus::Pending,
            "fill rows=4",
        ),
        ("trial-5", "sale fill", OutboxStatus::Confirmed, "sale fill"),
    ];
    for (id, intent, status, _) in requests {
        outbox.record(id, intent).unwrap();
        if status != OutboxStatus::Pending {
            outbox.mark(id, status, Some("answer")).unwrap();
        }
    }
    outbox.scrub_resolved_of("fill").unwrap();
    for (id, _, status, kept) in requests {
        let entry = outbox.get(id).unwrap().unwrap();
        assert_eq!((entry.intent.as_str(), entry.status), (kept, status));
        let answered = (status != OutboxStatus::Pending).then_some("answer");
        assert_eq!(entry.outcome.as_deref(), answered, "{id}");
    }
}

#[test]
fn scrub_reports_busy_checkpoint_and_can_finish_after_reader_releases_snapshot() {
    let root = Root::new("outbox-scrub-busy");
    let mut outbox = Outbox::open_scoped(&root.0, "trial").unwrap();
    outbox.record("trial-1", "sensitive-intent").unwrap();
    outbox
        .mark("trial-1", OutboxStatus::Rejected, Some("sensitive-reason"))
        .unwrap();
    let database = root.0.join("manager-accounts/account-747269616c.sqlite3");
    let reader = rusqlite::Connection::open(database).unwrap();
    reader.execute_batch("BEGIN").unwrap();
    let count: i64 = reader
        .query_row("SELECT count(*) FROM confirmation_outbox", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(count, 1);

    let error = outbox.scrub_resolved().unwrap_err();
    assert!(matches!(
        error,
        alm_store::DraftStorageError::Sqlite(rusqlite::Error::SqliteFailure(code, _))
            if code.code == rusqlite::ErrorCode::DatabaseBusy
    ));
    drop(reader);
    outbox.scrub_resolved().unwrap();
    let entry = outbox.get("trial-1").unwrap().unwrap();
    assert_eq!(entry.intent, "-");
    assert_eq!(entry.outcome, None);
}
