//! DEC-037: Owner-only backup bytes must not survive a session ending on the device.
use std::fs;

use alm_core::{Money, Role};
use alm_sync::{Intent, Outcome, PurchaseLineTerms, PurchaseOrderTerms};

use super::{day, files_containing, seed_session};
use crate::screen_tests::Root;

const RATE: i64 = 873_492_761;
const SENTINEL: &[u8] = b"873492761";
const QUEUED_RATE: i64 = 764_381_952;
const QUEUED_SENTINEL: &[u8] = b"764381952";

fn received_backup(trial: &mut crate::Trial) -> String {
    let Outcome::Created(po) = trial
        .send(&Intent::SavePurchaseOrder(PurchaseOrderTerms {
            supplier: Some((None, "Synthetic sentinel supplier".into())),
            date: Some(day()),
            note: String::new(),
            lines: vec![PurchaseLineTerms {
                product: Some(2),
                item: "Synthetic Soda".into(),
                ordered: 2.into(),
                rate: Money::from_minor_units(100),
            }],
        }))
        .unwrap()
    else {
        panic!("expected a purchase order");
    };
    trial
        .send(&Intent::ReceivePurchaseOrder {
            po,
            date: Some(day()),
            today: day(),
            lines: vec![(1.into(), Money::from_minor_units(RATE))],
            remaining: vec![2.into()],
        })
        .unwrap();
    let name = trial.backup_create().unwrap();
    let bytes = fs::read(trial.backup_dir().join(&name)).unwrap();
    assert!(bytes.windows(SENTINEL.len()).any(|part| part == SENTINEL));
    name
}

#[derive(Clone, Copy, Debug)]
enum End {
    SignOut,
    Downgrade,
    Revocation,
    Service,
    Authority,
}

fn assert_session_end_removes_owner_bytes(end: End) {
    // Given: a signed-in Owner and genuine backup bytes in every device-copy location.
    let root = Root::new("session-end-sentinel");
    let (mut trial, _, auth) = seed_session(&root.0);
    trial
        .outbox
        .mark(
            "synthetic-pending",
            alm_store::OutboxStatus::Confirmed,
            Some("done"),
        )
        .unwrap();
    let rest = trial.rest.take();
    let remote_fixture = alm_sync::LocalAuthority::new(
        trial.authority.fixture().clone(),
        trial.authority.directory().clone(),
    );
    let simulation = std::mem::replace(&mut trial.authority, remote_fixture);
    trial.projection.clear().unwrap();
    trial.refresh().unwrap();
    let name = received_backup(&mut trial);
    let backup = fs::read(trial.backup_dir().join(&name)).unwrap();
    trial.backup_restore(&name).unwrap();
    let shop_path = root.0.join("shop.json");
    fs::write(&shop_path, &backup).unwrap();
    trial.shop = alm_store::synthetic_read_model::Store::open(&shop_path, Role::Owner).unwrap();
    let settings = trial.shop.settings_archive(Role::Owner).unwrap();
    let external = Root::new("session-end-kept-backup");
    let external_backup = external.0.join("kept.json");
    fs::write(&external_backup, &backup).unwrap();
    let chosen = trial.file_copy_in("backup", &external_backup).unwrap();
    trial.authority = simulation;
    trial.rest = rest;
    assert!(trial.outbox.unresolved().unwrap().is_empty());
    let intent = Intent::SavePurchaseOrder(PurchaseOrderTerms {
        supplier: Some((None, "Synthetic queued supplier".into())),
        date: Some(day()),
        note: String::new(),
        lines: vec![PurchaseLineTerms {
            product: Some(2),
            item: "Synthetic Soda".into(),
            ordered: 1.into(),
            rate: Money::from_minor_units(QUEUED_RATE),
        }],
    })
    .canonical();
    trial.outbox.record("priced-pending", &intent).unwrap();
    trial.outbox.record("priced-unknown", &intent).unwrap();
    trial
        .outbox
        .mark("priced-unknown", alm_store::OutboxStatus::Unknown, None)
        .unwrap();
    let account = trial.account.clone();
    let entries = trial.outbox.entries().unwrap();
    assert!(
        entries
            .iter()
            .any(|entry| entry.intent.contains("873492761"))
    );
    assert!(intent.contains("764381952"));
    let unresolved = trial.outbox.unresolved().unwrap();
    assert_eq!(unresolved.len(), 2);
    assert_eq!(unresolved[0].status, alm_store::OutboxStatus::Pending);
    assert_eq!(unresolved[1].status, alm_store::OutboxStatus::Unknown);
    let key: String = account.bytes().map(|byte| format!("{byte:02x}")).collect();
    let database = root
        .0
        .join("manager-accounts")
        .join(format!("account-{key}.sqlite3"));
    let database_files: Vec<_> = ["", "-wal", "-shm", "-journal"]
        .into_iter()
        .map(|suffix| {
            root.0
                .join("manager-accounts")
                .join(format!("account-{key}.sqlite3{suffix}"))
        })
        .collect();
    let paths = [
        root.0.join("backups/ALM-backup-older.json"),
        root.0.join("legacy-import/picked-legacy-1.json"),
        root.0.join("shop.json.restoring"),
        root.0.join("shop.json.stage-123-0"),
        root.0.join("shop.setting-stage"),
        root.0
            .join("backups/account-6f727068616e/picked-backup-2.json"),
        trial.outputs.join("sentinel.json"),
    ];
    for path in &paths {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, &backup).unwrap();
    }
    let mut before = Vec::new();
    files_containing(&root.0, SENTINEL, &mut before);
    assert!(before.contains(&shop_path));
    assert!(before.iter().any(|path| database_files.contains(path)));
    let mut queued_before = Vec::new();
    files_containing(&root.0, QUEUED_SENTINEL, &mut queued_before);
    assert!(
        queued_before
            .iter()
            .any(|path| database_files.contains(path))
    );
    assert!(before.contains(&trial.backup_dir().join(&name)));
    assert!(before.contains(&trial.backup_dir().join(chosen)));
    assert!(
        before
            .iter()
            .any(|path| path.starts_with(root.0.join("restored")))
    );
    for path in &paths {
        assert!(before.contains(path), "{end:?}: fixture missing {path:?}");
    }

    // When: each distinct route ends the account's session.
    match end {
        End::SignOut => trial.rest_logout().unwrap(),
        End::Downgrade => trial.downgrade(Role::Manager).unwrap(),
        End::Revocation => trial.revoke().unwrap(),
        End::Service => {
            auth.lock().unwrap().revoked = true;
            assert!(trial.renew_session_token().is_err());
        }
        End::Authority => trial.settings_rest_off().unwrap(),
    }

    // Then: the delivered rate is gone; only unresolved payloads may retain the queued rate.
    let keep_queue = matches!(end, End::SignOut | End::Service | End::Authority);
    let mut found = Vec::new();
    files_containing(&root.0, SENTINEL, &mut found);
    assert!(
        found.is_empty(),
        "{end:?}: delivered sentinel remains in {found:?}"
    );
    let mut queued_found = Vec::new();
    files_containing(&root.0, QUEUED_SENTINEL, &mut queued_found);
    assert!(
        queued_found
            .iter()
            .all(|path| keep_queue && database_files.contains(path)),
        "{end:?}: queued rate remains outside the retained outbox in {queued_found:?}"
    );
    if keep_queue {
        assert!(!queued_found.is_empty());
    }
    assert_eq!(fs::read(&shop_path).unwrap(), settings);
    assert_eq!(trial.shop.settings_archive(Role::Owner).unwrap(), settings);
    let reopened = alm_store::synthetic_read_model::Store::open(&shop_path, Role::Owner).unwrap();
    assert_eq!(reopened.settings_archive(Role::Owner).unwrap(), settings);
    if !matches!(end, End::Authority) {
        assert_eq!(
            trial.outbox.unresolved().unwrap(),
            if keep_queue { unresolved } else { Vec::new() },
            "{end:?}: active unresolved requests"
        );
    }
    // Reopen the exiting account, not the newly selected simulation account. Reopening turns
    // an in-flight pending request into unknown, without changing its payload or outcome.
    let outbox = alm_store::Outbox::open_scoped(&root.0, &account).unwrap();
    let mut expected = if keep_queue { entries } else { Vec::new() };
    for entry in &mut expected {
        use alm_store::OutboxStatus::{Confirmed, Pending, Rejected, Unknown};
        match entry.status {
            Pending => entry.status = Unknown,
            Unknown => (),
            Confirmed | Rejected => {
                entry.intent = "-".into();
                entry.outcome = None;
            }
        }
    }
    assert_eq!(outbox.entries().unwrap(), expected, "{end:?}: {database:?}");
    assert!(!root.0.join("backups").exists());
    assert!(!root.0.join("legacy-import").exists());
    assert_eq!(fs::read(external_backup).unwrap(), backup);
    assert!(
        trial
            .message
            .contains("backups were removed from this device"),
        "{end:?}: {}",
        trial.message
    );
    assert!(!trial.message.contains("Cleanup incomplete"));
}

#[test]
fn sign_out_removes_owner_backup_bytes() {
    assert_session_end_removes_owner_bytes(End::SignOut);
}

#[test]
fn downgrade_removes_owner_backup_bytes() {
    assert_session_end_removes_owner_bytes(End::Downgrade);
}

#[test]
fn revocation_removes_owner_backup_bytes() {
    assert_session_end_removes_owner_bytes(End::Revocation);
}

#[test]
fn service_session_end_removes_owner_backup_bytes() {
    assert_session_end_removes_owner_bytes(End::Service);
}

#[test]
fn authority_change_removes_owner_backup_bytes() {
    assert_session_end_removes_owner_bytes(End::Authority);
}
