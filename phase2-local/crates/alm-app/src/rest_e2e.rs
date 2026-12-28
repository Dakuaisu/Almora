//! Opt-in end to end through REST (development evidence, synthetic data): the app's command layer
//! against a PostgREST over the migrated schema. Set `ALM_REST_URL` (the PostgREST root) and
//! `ALM_JWT_OWNER` / `ALM_JWT_MANAGER` (tokens for the same account, Owner and Manager role) on
//! a freshly seeded database (`alm-sync` test `reset_and_seed_for_the_app` with `ALM_RESET_ONLY`);
//! without them the test returns early. A local proxy drops one `post_sale` response to give a
//! lost response. Such tokens name no GoTrue user: their role claim counts only on a database
//! with `alm.allow_claim_roles` on (the plain-Postgres test bootstrap sets it).
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use alm_core::{BillDate, DraftId, Money, Role};
use alm_store::{OutboxStatus, ProjectionStore};
use alm_sync::{Outcome, RestAuthority};

use crate::Trial;
use crate::screen_tests::{Root, entry};

fn env(name: &str) -> Option<String> {
    let value = std::env::var(name).ok().filter(|v| !v.is_empty());
    assert!(
        value.is_some(),
        "missing {name} for the local app REST suite"
    );
    value
}

fn day() -> BillDate {
    BillDate::new(2025, 4, 30).unwrap()
}

fn map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

/// Reads one HTTP request (headers and a `Content-Length` body); `None` at end of stream.
fn request(reader: &mut BufReader<TcpStream>) -> Option<(String, Vec<u8>)> {
    let mut head = String::new();
    let mut length = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 {
            return None;
        }
        if line == "\r\n" {
            break;
        }
        let lower = line.to_ascii_lowercase();
        if let Some(value) = lower.strip_prefix("content-length:") {
            length = value.trim().parse().ok()?;
        }
        if !lower.starts_with("connection:") {
            head.push_str(&line);
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    Some((head, body))
}

/// Forwards each request to `upstream`; while `lose` is set, the next `post_sale` is delivered
/// but its response is dropped and the connection closed.
fn proxy(upstream: &str, lose: Arc<AtomicBool>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let local = format!("http://{}", listener.local_addr().unwrap());
    let upstream = upstream.trim_start_matches("http://").to_owned();
    std::thread::spawn(move || {
        for client in listener.incoming().flatten() {
            let (upstream, lose) = (upstream.clone(), lose.clone());
            std::thread::spawn(move || {
                let mut reader = BufReader::new(client.try_clone().unwrap());
                let mut client = client;
                while let Some((head, body)) = request(&mut reader) {
                    let mut server = TcpStream::connect(&upstream).unwrap();
                    server
                        .write_all(format!("{head}Connection: close\r\n\r\n").as_bytes())
                        .unwrap();
                    server.write_all(&body).unwrap();
                    let mut response = Vec::new();
                    server.read_to_end(&mut response).unwrap();
                    if head.contains("/rpc/post_sale ") && lose.swap(false, Ordering::SeqCst) {
                        return;
                    }
                    if client.write_all(&response).is_err() {
                        return;
                    }
                }
            });
        }
    });
    local
}

fn rest(url: &str, owner: &str, manager: &str) -> RestAuthority {
    RestAuthority::new(url, "")
        .with_token(Role::Owner, owner)
        .with_token(Role::Manager, manager)
}

/// The `sub` claim of a JWT (its payload decoded from base64url).
fn jwt_subject(token: &str) -> String {
    let payload = token.split('.').nth(1).unwrap();
    let mut bits = 0u32;
    let mut count = 0;
    let mut bytes = Vec::new();
    for c in payload.bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => continue,
        };
        bits = (bits << 6) | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push(u8::try_from((bits >> count) & 0xff).unwrap());
        }
    }
    let claims = String::from_utf8(bytes).unwrap();
    let start = claims.find(r#""sub":""#).unwrap() + 7;
    let end = start + claims[start..].find('"').unwrap();
    claims[start..end].to_owned()
}

fn use_rest(trial: &mut Trial, authority: RestAuthority) {
    trial.rest = Some(authority);
    trial.projection.clear().unwrap();
    trial.refresh().unwrap();
}

#[test]
#[ignore = "requires disposable local PostgREST and synthetic tokens"]
#[allow(clippy::too_many_lines)]
fn two_devices_through_rest_see_the_same_posted_rows() {
    let (Some(url), Some(owner), Some(manager)) = (
        env("ALM_REST_URL"),
        env("ALM_JWT_OWNER"),
        env("ALM_JWT_MANAGER"),
    ) else {
        return;
    };
    let lose = Arc::new(AtomicBool::new(false));
    let lossy = proxy(&url, lose.clone());
    let device_a = Root::new("rest-e2e-a");
    let mut trial = Trial::open(&device_a.0, Some(day())).unwrap();
    let device = trial.device_id.clone();
    use_rest(
        &mut trial,
        rest(&lossy, &owner, &manager).with_device(&device),
    );

    // Manager: the Owner review is denied (DEC-034: it drafts from the cost-free book it
    // pulled from REST and opens Sales without profit).
    trial.set_owner(false).unwrap();
    assert!(trial.manager_book());
    assert_eq!(trial.manager_catalog(), None);
    assert!(trial.bill_item_search("lime").contains("Synthetic Lime"));
    let draft = crate::billing_tests::draft().with_bill_date(Some(day()));
    trial.drafts.save_draft(draft).unwrap();
    let sales = trial.render("sales").unwrap();
    assert!(!sales.contains("role=\"alert\"") && !sales.contains("Profit"));
    let terms = |paid: &str| crate::billing::Terms {
        date: "2025-04-30".into(),
        paid: paid.into(),
        mode: String::new(),
    };
    assert!(trial.sale_prepare(&terms("20")).is_err());

    // Owner review priced from the REST book rows; the confirm's response is lost.
    trial.set_owner(true).unwrap();
    trial.current = Some((
        trial.drafts.reopen_draft(DraftId::new(1)).unwrap().unwrap(),
        true,
    ));
    trial.sale_prepare(&terms("20")).unwrap();
    let review = trial.render("review").unwrap();
    assert!(
        review.contains("<td>Synthetic Lime</td>") && !review.contains("Product 1"),
        "{review}"
    );
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    lose.store(true, Ordering::SeqCst);
    assert!(trial.sale_confirm(serial).is_err());
    let unknown = trial.outbox.unresolved().unwrap();
    assert_eq!(unknown.len(), 1);
    assert_eq!(unknown[0].status, OutboxStatus::Unknown);
    let Ok(Outcome::Sale(receipt)) = trial.retry(&unknown[0].request_id) else {
        panic!("the retry returns the committed sale")
    };
    assert_eq!(
        (receipt.invoice, receipt.total),
        (1, Money::from_minor_units(12_050))
    );
    assert_eq!(
        trial.outbox.entries().unwrap().len(),
        1,
        "no second request"
    );

    // Receipt, Cash Book close, edit and cancel of the bill.
    trial
        .receipt_save(crate::receipts::Terms {
            customer: "batch1-customer".into(),
            date: "2025-04-30".into(),
            amount: "10".into(),
            mode: crate::receipts::Mode::Cash,
        })
        .unwrap();
    assert_eq!(trial.message, "Payment of ₹10 recorded ✓");
    trial.cash_new().unwrap();
    trial
        .cash_entry(entry("", "2025-04-30", "30", "save"))
        .unwrap();
    trial
        .sale_edit_save(map(&[("id", "1"), ("qty_0", "3"), ("rate_0", "120.50")]))
        .unwrap();
    let customer = |trial: &mut Trial| {
        trial
            .projected()
            .unwrap()
            .snapshot
            .customers
            .iter()
            .find(|c| c.id == "batch1-customer")
            .unwrap()
            .balance
    };
    assert_eq!(
        customer(&mut trial),
        Money::from_minor_units(36_150 - 2_000 - 1_000)
    );
    trial
        .send(&alm_sync::Intent::CancelSale {
            draft: alm_core::DraftId::new(1),
            reason: None,
        })
        .unwrap();
    assert_eq!(customer(&mut trial), Money::from_minor_units(-1_000));

    // A purchase order received in two parts at different rates.
    trial
        .order_add_line(&crate::order::Line {
            product: "1".into(),
            qty: "10".into(),
        })
        .unwrap();
    trial.order_checkout().unwrap();
    trial
        .po_form_save_as("Synthetic Wholesale", "2025-04-30", "rest")
        .unwrap();
    for (qty, rate) in [("4", "69"), ("3", "71.50")] {
        trial.po_receive_open(0).unwrap();
        trial
            .po_receive_save(map(&[
                ("po", "0"),
                ("date", "2025-04-30"),
                ("qty_0", qty),
                ("rate_0", rate),
            ]))
            .unwrap();
    }
    let owner_rows = trial.projected().unwrap().snapshot;
    let po = &owner_rows.owner.as_ref().unwrap().purchase_orders[0];
    assert_eq!(
        (
            po.status.as_str(),
            po.lines[0].received,
            po.lines[0].remaining
        ),
        ("PartiallyReceived", 7, 3)
    );

    // A crate sale, a stock count and a GST bill.
    trial.crate_form = Some(crate::views::CrateForm {
        rows: vec![
            ("1".into(), "2".into(), "Case".into()),
            ("2".into(), "3".into(), "Case".into()),
        ],
        ..Default::default()
    });
    trial
        .crate_submit(map(&[
            ("name", "Party Crate"),
            ("price", "400"),
            ("product_0", "1"),
            ("qty_0", "2"),
            ("unit_0", "Case"),
            ("product_1", "2"),
            ("qty_1", "3"),
            ("unit_1", "Case"),
            ("intent", "save"),
        ]))
        .unwrap();
    let template = trial.projected().unwrap().snapshot.crates[0].id;
    crate::bill_entry::crate_row::sell_on_new_bill(
        &mut trial,
        template,
        "batch1-market",
        2,
        "2025-04-30",
        "300",
    )
    .unwrap();
    let count = trial
        .posted
        .open_physical_count(Role::Owner, alm_core::ProductId::new(2))
        .unwrap();
    let (on_hand, on_hand_pieces, pack) = (count.on_hand, count.on_hand_pieces, count.pack);
    trial
        .stock_count(&crate::stock::Count {
            product: "2".into(),
            on_hand: on_hand.to_string(),
            on_hand_pieces: on_hand_pieces.to_string(),
            pack: pack.to_string(),
            counted: (on_hand - 1).to_string(),
            loose: "0".into(),
            fridge: "2".into(),
            reason: "damage".into(),
            note: "dropped".into(),
        })
        .unwrap();
    trial.gst_form = Some(
        trial
            .posted
            .new_gst_bill_fields(Role::Owner, day())
            .unwrap(),
    );
    trial
        .gst_submit(
            map(&[
                ("customer", "Synthetic GST Buyer REST"),
                ("date", "2025-04-30"),
                ("item_0", "Synthetic Soda"),
                ("unit_0", "Case"),
                ("qty_0", "2"),
                ("rate_0", "62.50"),
                ("gst_0", "18"),
                ("pack_0", ""),
                ("intent", "save"),
            ]),
            50,
        )
        .unwrap();
    assert!(
        trial
            .outbox
            .entries()
            .unwrap()
            .iter()
            .all(|e| e.status == OutboxStatus::Confirmed)
    );

    // Exact paise on device A.
    let a = trial.projected().unwrap().snapshot;
    let stock = |p: u64| a.stock.iter().find(|s| s.product == p).unwrap().on_hand;
    // Lime: 50 + 7 received - 4 (crate) with the bill cancelled; Soda: 40 - 6 (crate) - 1.
    assert_eq!((stock(1), stock(2)), (53, 33));
    let market = a
        .customers
        .iter()
        .find(|c| c.id == "batch1-market")
        .unwrap();
    assert_eq!(market.balance, Money::from_minor_units(80_000 - 30_000));
    assert_eq!(
        a.sales_unsupported, None,
        "the crate bill is listed in Sales"
    );
    assert_eq!(a.sales.len(), 2);
    assert_eq!(a.cash_days[0].amounts.cash, Money::from_minor_units(3_000));
    assert_eq!(a.gst_bills.len(), 1);
    let book = &a.owner.as_ref().unwrap().book;
    assert_eq!(book.sales.len(), 2);
    assert_eq!(book.sales[0].total, Money::from_minor_units(36_150));
    assert!(book.sales[0].cancelled);
    assert_eq!(book.sales[1].total, Money::from_minor_units(80_000));
    assert_eq!(
        book.purchasing.orders[0].lines[0]
            .receipts
            .iter()
            .map(|r| (r.quantity, r.rate.minor_units()))
            .collect::<Vec<_>>(),
        [(4, 6_900), (3, 7_150)]
    );

    // The authority recorded each action with this device.
    let log: Vec<String> = book
        .activity
        .iter()
        .map(|a| format!("{} {}", a.kind, a.message()))
        .collect();
    assert_eq!(
        log,
        [
            "bill-save #1 Synthetic Customer ₹121",
            "payment Synthetic Customer ₹10 (Cash)",
            "bill-edit #1 Synthetic Customer ₹362",
            "bill-cancel #1 Synthetic Customer ₹362",
            "grn PO-001 Synthetic Wholesale — goods received",
            "grn PO-001 Synthetic Wholesale — goods received",
            "crate-save Party Crate",
            "bill-save #2 Synthetic Market ₹800",
            "adjust Synthetic Soda: 34 → 33 (Damage / leakage)",
            "gst-save GST 1 Synthetic GST Buyer REST",
        ]
    );
    assert!(book.activity.iter().all(|a| a.device == device));

    // A second device of the same account pulls the same rows.
    let device_b = Root::new("rest-e2e-b");
    let mut other = Trial::open(&device_b.0, Some(day())).unwrap();
    let device_b_id = other.device_id.clone();
    use_rest(
        &mut other,
        rest(&url, &owner, &manager).with_device(&device_b_id),
    );
    let b = other.projected().unwrap().snapshot;
    assert_eq!(a, b, "identical projections on both devices");
    for screen in [
        "products",
        "purchases",
        "crates",
        "customers",
        "stock",
        "reports",
    ] {
        // Everything but the freshness line (its pull time differs) and the session line (each
        // device names its own account; checked on its own below).
        let strip = |html: String| {
            let html = match html.find("data-freshness") {
                Some(i) => {
                    let end = html[i..].find("</div>").map_or(html.len(), |e| i + e);
                    format!("{}{}", &html[..i], &html[end..])
                }
                None => html,
            };
            match html.find(r#"<template id="screen-session""#) {
                Some(i) => {
                    let end = html[i..].find("</template>").map_or(html.len(), |e| i + e);
                    assert!(html[i..end].contains("data-authority=\"REST · "), "{html}");
                    format!("{}{}", &html[..i], &html[end..])
                }
                None => html,
            }
        };
        trial.message.clear();
        other.message.clear();
        assert_eq!(
            strip(trial.render(screen).unwrap()),
            strip(other.render(screen).unwrap()),
            "{screen}"
        );
    }

    // Both devices of the account send a command at the same moment: device B's first request
    // does not collide with device A's, and an identical retry returns B's original outcome.
    let pay = |amount: &str| crate::receipts::Terms {
        customer: "batch1-customer".into(),
        date: "2025-04-30".into(),
        amount: amount.into(),
        mode: crate::receipts::Mode::Online,
    };
    let (paid_a, paid_b) = std::thread::scope(|scope| {
        let a = scope.spawn(|| trial.receipt_save(pay("7")));
        let b = scope.spawn(|| other.receipt_save(pay("8")));
        (a.join().unwrap(), b.join().unwrap())
    });
    paid_a.unwrap();
    paid_b.unwrap();
    let sent = other.outbox.entries().unwrap();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].status, OutboxStatus::Confirmed);
    assert_eq!(
        sent[0].request_id,
        format!("trial:{}-1", other.device_id),
        "device B's first request"
    );
    assert_ne!(other.device_id, device);
    let request = alm_sync::RequestId::new(&sent[0].request_id).unwrap();
    let intent = alm_sync::Intent::parse(&sent[0].intent).unwrap();
    assert_eq!(
        alm_sync::SalesAuthority::submit(other.sales_authority(), Role::Owner, &request, &intent)
            .map(|o| o.canonical()),
        Ok(sent[0].outcome.clone().unwrap())
    );
    other.refresh().unwrap();
    let log = other
        .projected()
        .unwrap()
        .snapshot
        .owner
        .unwrap()
        .book
        .activity;
    let payments: Vec<_> = log
        .iter()
        .filter(|row| row.kind == "payment")
        .map(|row| (row.device.as_str(), row.message()))
        .collect();
    assert!(payments.contains(&(device.as_str(), "Synthetic Customer ₹7 (Online)".into())));
    assert!(payments.contains(&(
        other.device_id.as_str(),
        "Synthetic Customer ₹8 (Online)".into()
    )));
    // The account is the token's subject, never the account named in a request ID.
    let subject = jwt_subject(&owner);
    assert!(log.iter().all(|row| row.account == subject), "{log:?}");
    assert_ne!(subject, "trial");

    // Device B's first draft is numbered 1, like device A's posted bill #1, but carries device
    // B's origin: the authority posts it under its own invoice instead of refusing it as
    // already posted (the defect the Android smoke found).
    let first = other.local_draft(1);
    let base = crate::billing_tests::draft();
    let draft = alm_core::ProvisionalDraft::new(first, base.lines().to_vec())
        .with_customer(base.customer().clone())
        .with_bill_date(Some(day()));
    other.drafts.save_draft(draft.clone()).unwrap();
    other.current = Some((other.drafts.reopen_draft(first).unwrap().unwrap(), true));
    other.sale_prepare(&terms("20")).unwrap();
    let serial = other.posting.pending(Role::Owner).unwrap().serial();
    let invoice = other.sale_confirm(serial).unwrap();
    assert!(invoice > 1, "a new invoice, not #1");
    let posted = other.projected().unwrap().snapshot.sales;
    assert!(
        posted
            .iter()
            .any(|s| s.draft_id == first && s.invoice == invoice)
    );
    assert!(
        posted
            .iter()
            .any(|s| s.draft_id == DraftId::new(1) && s.invoice == 1)
    );

    // The Manager (DEC-034: it records payments) and its projection file, which holds no cost
    // field or value.
    trial.set_owner(false).unwrap();
    trial
        .receipt_save(crate::receipts::Terms {
            customer: "batch1-customer".into(),
            date: "2025-04-30".into(),
            amount: "10".into(),
            mode: crate::receipts::Mode::Cash,
        })
        .unwrap();
    assert!(
        trial
            .send(&alm_sync::Intent::SetReorderDefault { level: 2 })
            .is_err(),
        "Owner settings stay denied"
    );
    let manager_rows = trial.projected().unwrap().snapshot;
    assert!(manager_rows.owner.is_none() && manager_rows.sales.is_empty());
    let dir = device_a.0.canonicalize().unwrap().join("projections");
    let mut bytes = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.to_string_lossy().contains("-manager.sqlite3") {
            bytes.extend(std::fs::read(&path).unwrap());
        }
    }
    let text = without_row_names(&String::from_utf8_lossy(&bytes).to_lowercase());
    assert!(text.contains("synthetic lime"));
    for word in [
        "cost", "margin", "fifo", "profit", "owner_", "buy", "6900", "7150", "legacy", "buyrate",
        "avgcost",
    ] {
        assert_eq!(
            around(&text, word),
            None,
            "{word} in the Manager projection"
        );
    }
}

#[test]
#[ignore = "requires disposable local PostgREST and synthetic tokens"]
fn legacy_review_a_through_rest() {
    legacy_review_through_rest(
        include_bytes!("../../alm-core/tests/legacy/rehearsal-a.json"),
        4,
        Some("amount 10.005 is below a paisa"),
    );
}

#[test]
#[ignore = "requires disposable local PostgREST and synthetic tokens"]
fn legacy_review_b_through_rest() {
    legacy_review_through_rest(
        include_bytes!("../../alm-core/tests/legacy/rehearsal-b.json"),
        2,
        None,
    );
}

fn legacy_review_through_rest(bytes: &[u8], quarantined: usize, sub_paisa: Option<&str>) {
    let (Some(url), Some(owner), Some(manager)) = (
        env("ALM_REST_URL"),
        env("ALM_JWT_OWNER"),
        env("ALM_JWT_MANAGER"),
    ) else {
        return;
    };
    let device_a = Root::new("rest-legacy-review");
    let mut trial = Trial::open(&device_a.0, Some(day())).unwrap();
    let device = trial.device_id.clone();
    use_rest(
        &mut trial,
        rest(&url, &owner, &manager).with_device(&device),
    );
    trial.set_owner(true).unwrap();
    std::fs::create_dir_all(device_a.0.join("legacy-import")).unwrap();
    std::fs::write(
        device_a.0.join("legacy-import/ALM_backup_rehearsal.json"),
        bytes,
    )
    .unwrap();
    let book = |trial: &mut Trial| trial.projected().unwrap().snapshot.owner.unwrap().book;
    let before = book(&mut trial);
    let (_, mut altered) = alm_core::legacy::import::plan_file(bytes).unwrap();
    altered.quarantine[0].source = "/wrong".into();
    assert!(
        trial
            .send(&alm_sync::Intent::ImportLegacy(Box::new(altered)))
            .is_err()
    );
    assert_eq!(book(&mut trial).legacy, before.legacy);
    trial.legacy_dry_run("ALM_backup_rehearsal.json").unwrap();
    let dry = match &trial.legacy.as_ref().unwrap().stage {
        crate::legacy_import::Stage::DryRun(r) => r.clone(),
        crate::legacy_import::Stage::Imported { .. } => panic!("a dry run"),
    };
    trial.legacy_import_confirm().unwrap();
    assert!(
        trial.message.contains("by the REST authority"),
        "{}",
        trial.message
    );
    let crate::legacy_import::Stage::Imported {
        manifest, report, ..
    } = &trial.legacy.as_ref().unwrap().stage
    else {
        panic!("imported")
    };
    assert_eq!((manifest.id, report), (1, &dry));
    assert_eq!(report.quarantined.len(), quarantined);
    if let Some(reason) = sub_paisa {
        assert!(manifest.entries.iter().any(|entry| {
            entry.legacy_id == "pay_4" && entry.reason == reason && entry.source == "/payments/0"
        }));
    } else {
        assert!(manifest.entries.iter().any(|entry| {
            entry.kind == "product"
                && entry.legacy_id.starts_with("p_mig")
                && entry.authority_id.is_some()
        }));
        for id in ["stockLog[0]", "godown[0]"] {
            assert!(
                manifest
                    .entries
                    .iter()
                    .any(|entry| { entry.legacy_id == id && entry.reason == "no legacy ID" })
            );
        }
    }
    let after = book(&mut trial);
    trial.legacy_dry_run("ALM_backup_rehearsal.json").unwrap();
    trial.legacy_import_confirm().unwrap();
    assert_eq!(book(&mut trial).legacy, after.legacy, "no duplicates");
    assert_eq!(after.sales, before.sales, "the import posts nothing");
    trial.legacy_close();
}

/// Owner review in REST mode names each item line from the catalog the device pulled from
/// the REST authority, as Sales and the bill do (OPEN-013); it reads only, so it can run beside
/// the other REST tests on the same database.
#[test]
#[ignore = "requires disposable local PostgREST and synthetic tokens"]
fn owner_review_in_rest_mode_names_item_lines_from_the_pulled_catalog() {
    let (Some(url), Some(owner), Some(manager)) = (
        env("ALM_REST_URL"),
        env("ALM_JWT_OWNER"),
        env("ALM_JWT_MANAGER"),
    ) else {
        return;
    };
    let root = Root::new("rest-review-names");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let device = trial.device_id.clone();
    use_rest(
        &mut trial,
        rest(&url, &owner, &manager).with_device(&device),
    );
    trial.set_owner(true).unwrap();
    let catalog = trial.projected().unwrap().snapshot.catalog;
    let draft = crate::billing_tests::draft().with_bill_date(Some(day()));
    trial.current = Some((draft.clone(), false));
    let review = trial.render("review").unwrap();
    assert!(review.contains("<b>Owner total"), "{review}");
    assert!(
        review.contains("to be posted by the REST authority (development);")
            && !review.contains("Local Owner simulation"),
        "{review}"
    );
    for line in draft.lines() {
        let name = &catalog
            .iter()
            .find(|p| p.id == line.product_id().value())
            .expect("the draft's product is in the pulled catalog")
            .name;
        assert!(review.contains(&format!("<td>{name}</td>")), "{review}");
        assert!(
            !review.contains(&format!("<td>Product {}</td>", line.product_id())),
            "{review}"
        );
    }
}

/// Pcs/Packet through REST: a pack of six from Products sells loose pieces with no SQL insert.
#[test]
#[ignore = "requires disposable local PostgREST and synthetic tokens"]
fn a_pack_of_six_created_in_products_sells_loose_pieces_through_rest() {
    let (Some(url), Some(owner), Some(manager)) = (
        env("ALM_REST_URL"),
        env("ALM_JWT_OWNER"),
        env("ALM_JWT_MANAGER"),
    ) else {
        return;
    };
    let root = Root::new("rest-pack");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let device = trial.device_id.clone();
    use_rest(
        &mut trial,
        rest(&url, &owner, &manager).with_device(&device),
    );
    trial.set_owner(true).unwrap();

    let id = crate::products_pack_tests::sell_four_pieces_of_a_new_pack(&mut trial, "6");

    let stock = trial.render("stock").unwrap();
    assert!(stock.contains("4 + 2pc"), "{stock}");
    let book = trial.projected().unwrap().snapshot.owner.unwrap().book;
    let product = book.products.iter().find(|p| p.id == id.value()).unwrap();
    assert_eq!((product.piece_qty, product.pack_size), (26, 6));
    assert!(
        book.checkout_terms
            .iter()
            .any(|t| (t.0, t.1) == (id.value(), 6)),
        "{:?}",
        book.checkout_terms
    );
    trial.products.form = Some(trial.posted.open_product_entry(Role::Owner, id).unwrap());
    assert_eq!(
        trial.product_save(&crate::products_pack_tests::form("12")),
        Err(alm_core::confirmation::PACKET_QUANTITY_WITH_STOCK.to_owned())
    );
}

/// DEC-039 through REST (opt-in, on a freshly seeded database): Products saves Pack Size, Unit
/// and MRP; the Owner posts 4 loose pieces of a pack of six from the review at the MRP; a
/// Manager posts a typed Piece rate; stock, cost and loading are exact; a Manager's pull holds
/// the piece lines and MRP but no cost; the bill image shows the line's Pack and MRP.
#[test]
#[ignore = "requires the disposable local PostgREST stack"]
fn loose_pieces_and_typed_rates_post_through_rest() {
    use crate::dec039_tests::{apply, bill, pieces, row, six_pack};
    let (Some(url), Some(owner), Some(manager)) = (
        env("ALM_REST_URL"),
        env("ALM_JWT_OWNER"),
        env("ALM_JWT_MANAGER"),
    ) else {
        return;
    };
    let root = Root::new("rest-loose");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let device = trial.device_id.clone();
    use_rest(
        &mut trial,
        rest(&url, &owner, &manager).with_device(&device),
    );
    trial.set_owner(true).unwrap();
    let id = six_pack(&mut trial);
    assert_eq!(pieces(&mut trial, id), 30);
    let label = trial.posted.product_label(id).cloned().unwrap();
    assert_eq!(
        (label.pack_size.as_str(), label.uom.as_str(), label.mrp),
        ("500 ml", "Bottle", Some(Money::from_minor_units(1_250)))
    );

    let draft = bill(
        &mut trial,
        id,
        "batch1-customer",
        &row("1", "4", "Piece", "", "unit"),
    );
    trial
        .sale_prepare(&crate::billing::Terms {
            date: "2025-04-30".into(),
            paid: "10".into(),
            mode: String::new(),
        })
        .unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    trial.sale_confirm(serial).unwrap();
    assert_eq!(pieces(&mut trial, id), 26);
    let book = trial.projected().unwrap().snapshot.owner.unwrap();
    let sale = book.book.sales.iter().find(|s| s.draft == draft).unwrap();
    assert_eq!(sale.total, Money::from_minor_units(5_099));
    assert!(sale.lines[0].piece);
    assert_eq!(sale.cost, Some(Money::from_minor_units(2_000)));
    let (_, image) = trial.bill_image(draft).unwrap();
    assert!(image.ops.iter().any(|op| matches!(op,
        alm_core::confirmation::bill_image::DrawOp::Text { text, .. } if text == "500 ml Bottle")));

    trial.set_owner(false).unwrap();
    trial.current = None;
    trial.render("bill").unwrap();
    trial.bill_add(id, std::num::NonZeroU32::MIN).unwrap();
    apply(&mut trial, &row("1", "2", "Piece", "10", "rate"));
    trial
        .bill_header(crate::bill_entry::Header::new(
            "batch1-customer",
            "2025-04-30",
            Some("1.49"),
            crate::bill_entry::HeaderIntent::Save,
        ))
        .unwrap();
    let typed = trial.current.as_ref().unwrap().0.id();
    trial.bill_post("5").unwrap();
    assert_eq!(pieces(&mut trial, id), 24);
    let manager = trial.projected().unwrap().snapshot;
    assert!(manager.owner.is_none(), "a Manager pulls no Owner costs");
    let book = manager.manager.unwrap().book;
    let posted = book.sales.iter().find(|s| s.draft == typed).unwrap();
    // 2 × ₹10 typed; loading 2/6 × ₹1.49 = ₹0.50.
    assert_eq!(posted.total, Money::from_minor_units(2_050));
    assert!(posted.lines[0].piece && posted.cost.is_none() && posted.allocations.is_empty());
    assert_eq!(
        manager
            .catalog
            .iter()
            .find(|p| p.id == id.value())
            .map(|p| (p.label.mrp, p.pack)),
        Some((Some(Money::from_minor_units(1_250)), 6))
    );
}

/// Real accounts on the device (opt-in): `ALM_REST_URL`, `ALM_GOTRUE_URL` and two GoTrue users
/// on a freshly seeded database, `ALM_OWNER_EMAIL` and `ALM_MANAGER_EMAIL` (role in
/// `app_metadata`), with the password in `ALM_TEST_PASSWORD`. The sign-in screen replaces the
/// synthetic role switch; the role comes from the token; signing out removes the account's
/// posted data from the device; after a restart the person signs in again.
#[test]
#[ignore = "requires the disposable local GoTrue and PostgREST stack"]
fn people_sign_in_with_their_own_accounts_and_the_role_comes_from_the_token() {
    use crate::dev_authority::{LoginForm, RestForm};
    let (Some(url), Some(auth), Some(owner), Some(manager), Some(password)) = (
        env("ALM_REST_URL"),
        env("ALM_GOTRUE_URL"),
        env("ALM_OWNER_EMAIL"),
        env("ALM_MANAGER_EMAIL"),
        env("ALM_TEST_PASSWORD"),
    ) else {
        return;
    };
    let device = Root::new("rest-login");
    let mut trial = Trial::open(&device.0, Some(day())).unwrap();
    trial
        .settings_rest(&RestForm::new(&url, &auth, ""))
        .unwrap();
    assert!(trial.signed_out());
    let page = trial.render("review").unwrap();
    assert!(page.contains(r#"data-action="rest_login""#) && !page.contains("review_role"));
    let host = url.split_once("://").map_or(url.as_str(), |(_, h)| h);
    let host = host.split('/').next().unwrap();
    let header = |account: &str| {
        format!(
            r#"<template id="screen-session" data-account="{account}" data-authority="REST · {host} · Synced "#
        )
    };
    assert!(
        page.contains(&format!(
            r#"<template id="screen-session" data-account="Not signed in" data-authority="REST · {host}""#
        )),
        "{page}"
    );
    assert!(
        trial
            .rest_login(&LoginForm::new(&manager, "wrong"))
            .unwrap_err()
            .starts_with("Sign-in refused")
    );

    // The Manager: Manager projection only, no Owner screens or commands, no role switch.
    trial
        .rest_login(&LoginForm::new(&manager, &password))
        .unwrap();
    assert_eq!(trial.role(), Role::Manager);
    let review = trial.render("review").unwrap();
    assert!(
        review.contains("Signed in as") && !review.contains("review_role"),
        "{review}"
    );
    assert!(
        review.contains(&header(&format!("{manager} · Manager"))),
        "{review}"
    );
    assert!(trial.projected().unwrap().snapshot.owner.is_none());
    // DEC-034: a Manager opens Sales, without profit; Owner screens stay denied.
    let sales = trial.render("sales").unwrap();
    assert!(!sales.contains("role=\"alert\"") && !sales.contains("Profit"));
    assert!(
        trial
            .render("dashboard")
            .unwrap()
            .contains("role=\"alert\"")
    );
    let manager_account = trial.account.clone();
    trial.rest_logout().unwrap();
    assert!(trial.signed_out());

    // The Owner, on the same device: its own account tables; a sale through Owner review.
    trial
        .rest_login(&LoginForm::new(&owner, &password))
        .unwrap();
    assert_eq!(trial.role(), Role::Owner);
    assert_ne!(trial.account, manager_account);
    let sales = trial.render("sales").unwrap();
    assert!(
        sales.contains(&header(&format!("{owner} · Owner"))),
        "{sales}"
    );
    assert!(!sales.contains("Built-in simulation"));
    let draft = crate::billing_tests::draft().with_bill_date(Some(day()));
    trial.drafts.save_draft(draft.clone()).unwrap();
    trial.current = Some((draft, true));
    trial
        .sale_prepare(&crate::billing::Terms {
            date: "2025-04-30".into(),
            paid: "20".into(),
            mode: String::new(),
        })
        .unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    let invoice = trial.sale_confirm(serial).unwrap();
    let owner_account = trial.account.clone();
    assert!(
        ProjectionStore::open_scoped(&device.0, &owner_account, Role::Owner)
            .unwrap()
            .load()
            .unwrap()
            .is_some()
    );
    trial.rest_logout().unwrap();
    assert!(
        ProjectionStore::open_scoped(&device.0, &owner_account, Role::Owner)
            .unwrap()
            .load()
            .unwrap()
            .is_none(),
        "signing out removes the account's posted data from the device"
    );

    // Tokens are in memory only: after a restart the Owner signs in again and finds the bill.
    drop(trial);
    let mut trial = Trial::open(&device.0, Some(day())).unwrap();
    assert!(trial.signed_out());
    trial
        .rest_login(&LoginForm::new(&owner, &password))
        .unwrap();
    let sales = trial.projected().unwrap().snapshot.sales;
    assert!(sales.iter().any(|s| s.invoice == invoice));
    trial.rest_logout().unwrap();
}

/// The shop's calendar day now (Asia/Kolkata), which a Manager's Cash Book closes.
fn shop_today() -> BillDate {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis();
    alm_core::projection::shop_today(u64::try_from(now).unwrap()).unwrap()
}

/// `text` without the rows' names and the lists' checksums: 16 hex digits of a hash hold any four
/// figures by chance, and no amount is that long.
fn without_row_names(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut run = String::new();
    for c in text.chars().chain(['\n']) {
        if c.is_ascii_hexdigit() {
            run.push(c);
            continue;
        }
        if run.len() < 16 {
            kept.push_str(&run);
        }
        run.clear();
        kept.push(c);
    }
    kept
}

/// The first place of `word` in `text`, with what stands beside it.
fn around<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let at = text.find(word)?;
    let start = text.floor_char_boundary(at.saturating_sub(60));
    Some(&text[start..text.floor_char_boundary(at + 60)])
}

#[test]
fn only_row_names_are_left_out_of_the_search_for_costs() {
    let row = "\u{1}50f2589736105364\u{1}{\"unit\":3610,\"n\":[6900,7200]}c361036103610361.2";
    let text = without_row_names(row);
    assert!(!text.contains("50f2") && !text.contains("c361"));
    assert!(text.contains("\"unit\":3610") && text.contains("[6900,7200]"));
}

/// DEC-034 smoke through local GoTrue and PostgREST: a signed-in Manager posts a mixed bill,
/// records a payment, edits and cancels bills, receives goods on a PO by quantity, adjusts
/// stock and closes today's Cash Book; no screen or device file shows a cost or profit; the
/// Owner then sees each of these in the activity log under the Manager's login email.
#[test]
#[ignore = "requires the disposable local GoTrue and PostgREST stack"]
fn a_signed_in_manager_works_the_shop_through_rest_without_costs() {
    use crate::dev_authority::{LoginForm, RestForm};
    use alm_sync::Intent;
    let (Some(url), Some(auth), Some(owner), Some(manager), Some(password)) = (
        env("ALM_REST_URL"),
        env("ALM_GOTRUE_URL"),
        env("ALM_OWNER_EMAIL"),
        env("ALM_MANAGER_EMAIL"),
        env("ALM_TEST_PASSWORD"),
    ) else {
        return;
    };
    let today = shop_today();
    let device = Root::new("rest-manager-smoke");
    let mut trial = Trial::open(&device.0, Some(today)).unwrap();
    trial
        .settings_rest(&RestForm::new(&url, &auth, ""))
        .unwrap();

    // The Owner: the shop's loading charge, a crate template and a purchase order.
    trial
        .rest_login(&LoginForm::new(&owner, &password))
        .unwrap();
    trial
        .send(&Intent::SetLoadingDefault {
            rate: Money::from_minor_units(150),
        })
        .unwrap();
    trial
        .send(&Intent::SaveCrate(alm_sync::CrateTerms {
            id: None,
            name: "Smoke Crate".into(),
            price: Money::from_minor_units(40_000),
            components: vec![(1, 2, false)],
        }))
        .unwrap();
    trial
        .send(&Intent::SavePurchaseOrder(alm_sync::PurchaseOrderTerms {
            supplier: Some((None, "Synthetic Depot".into())),
            date: Some(today),
            note: String::new(),
            lines: vec![alm_sync::PurchaseLineTerms {
                item: "Synthetic Soda".into(),
                product: Some(2),
                ordered: 10,
                rate: Money::from_minor_units(3_610),
            }],
        }))
        .unwrap();
    trial.rest_logout().unwrap();

    // The Manager.
    trial
        .rest_login(&LoginForm::new(&manager, &password))
        .unwrap();
    assert_eq!(trial.role(), Role::Manager);
    let bill = |trial: &mut Trial, product: u64, quantity: u32, crate_row: bool| {
        trial.current = None;
        trial.render("bill").unwrap();
        trial
            .bill_add(
                alm_core::ProductId::new(product),
                std::num::NonZeroU32::new(quantity).unwrap(),
            )
            .unwrap();
        if crate_row {
            let (template, _) = trial
                .bill_crates()
                .into_iter()
                .find(|(_, name)| name == "Smoke Crate")
                .unwrap();
            trial
                .bill_crate_add(template, std::num::NonZeroU32::MIN)
                .unwrap();
        }
        trial
            .bill_header(crate::bill_entry::Header::new(
                "batch1-customer",
                &today.to_string(),
                None,
                crate::bill_entry::HeaderIntent::Save,
            ))
            .unwrap();
        assert_eq!(
            trial.current.as_ref().unwrap().0.loading_rate(),
            Money::from_minor_units(150)
        );
    };
    bill(&mut trial, 1, 2, true);
    let mixed = trial.bill_post("50").unwrap();
    bill(&mut trial, 2, 1, false);
    let second = trial.bill_post("20").unwrap();
    let sales = |trial: &mut Trial| {
        let stored = trial.projected().unwrap();
        trial.screen_rows(&stored).sales.clone()
    };
    let posted = sales(&mut trial);
    let mixed = posted.iter().find(|s| s.invoice == mixed).unwrap().clone();
    let second = posted.iter().find(|s| s.invoice == second).unwrap().clone();
    assert_eq!(mixed.items.len(), 2, "the item and the crate");
    trial
        .receipt_save(crate::receipts::Terms {
            customer: "batch1-customer".into(),
            date: today.to_string(),
            amount: "30".into(),
            mode: crate::receipts::Mode::Cash,
        })
        .unwrap();
    trial
        .send(&Intent::CancelSale {
            draft: second.draft_id,
            reason: None,
        })
        .unwrap();
    trial
        .sale_edit_save(map(&[
            ("id", &mixed.draft_id.to_string()),
            ("qty_0", "1"),
            ("rate_0", "120.50"),
            ("qty_1", "1"),
            ("rate_1", "400"),
        ]))
        .unwrap();
    let after = sales(&mut trial);
    assert!(
        after
            .iter()
            .any(|s| s.draft_id == second.draft_id && s.cancelled)
    );
    assert!(
        after
            .iter()
            .any(|s| s.draft_id == mixed.draft_id
                && s.total.minor_units() < mixed.total.minor_units())
    );
    let po = trial
        .posted
        .purchase_order_list(Role::Manager)
        .unwrap()
        .rows
        .first()
        .unwrap()
        .id
        .index();
    trial.render("purchases").unwrap();
    trial.po_receive_open(u64::try_from(po).unwrap()).unwrap();
    trial
        .po_receive_save(map(&[
            ("po", &po.to_string()),
            ("date", &today.to_string()),
            ("qty_0", "4"),
        ]))
        .unwrap();
    let stored = trial.projected().unwrap();
    let soda = trial
        .screen_rows(&stored)
        .stock
        .iter()
        .find(|r| r.product == 2)
        .unwrap()
        .on_hand;
    let count = trial
        .posted
        .open_physical_count(Role::Manager, alm_core::ProductId::new(2))
        .unwrap();
    let (on_hand_pieces, pack) = (count.on_hand_pieces, count.pack);
    trial
        .stock_count(&crate::stock::Count {
            product: "2".into(),
            on_hand: soda.to_string(),
            on_hand_pieces: on_hand_pieces.to_string(),
            pack: pack.to_string(),
            counted: (soda - 1).to_string(),
            loose: "0".into(),
            fridge: String::new(),
            reason: "damage".into(),
            note: String::new(),
        })
        .unwrap();
    trial.cash_new().unwrap();
    trial
        .cash_entry(entry("", &today.to_string(), "100", "save"))
        .unwrap();
    assert!(trial.render("expenses").unwrap().contains("closed"));
    // Owner-only commands stay refused at the authority.
    assert!(
        trial
            .send(&Intent::ClosePurchaseOrder {
                po: u64::try_from(po).unwrap(),
                remaining: vec![6],
            })
            .is_err()
    );

    // No cost or profit on any Manager screen or in its device files.
    for tab in crate::screen_tests::MANAGER_SCREENS.iter().chain(&["bill"]) {
        let html = trial.render(tab).unwrap();
        assert!(!html.contains("role=\"alert\""), "{tab}");
        for hidden in [
            "Profit",
            "Stock Value",
            "Est. Cost",
            "Best Supplier",
            "70.00",
            "38.00",
            "69.00",
            "72.00",
            "36.10",
            "₹70",
            "₹38",
            "₹36",
        ] {
            assert!(!html.contains(hidden), "{tab} shows {hidden}");
        }
    }
    let mut bytes = Vec::new();
    for entry in std::fs::read_dir(device.0.join("projections")).unwrap() {
        let path = entry.unwrap().path();
        if path.to_string_lossy().contains("-manager.sqlite3") {
            bytes.extend(std::fs::read(&path).unwrap());
        }
    }
    let text = without_row_names(&String::from_utf8_lossy(&bytes).to_lowercase());
    assert!(text.contains("synthetic lime"));
    for word in [
        "unit_cost",
        "margin",
        "fifo",
        "profit",
        "\"buy\"",
        "3610",
        "6900",
        "7200",
    ] {
        assert_eq!(
            around(&text, word),
            None,
            "{word} in the Manager projection"
        );
    }
    trial.rest_logout().unwrap();

    // The Owner sees the Manager's actions under its login email.
    trial
        .rest_login(&LoginForm::new(&owner, &password))
        .unwrap();
    let activity = trial
        .projected()
        .unwrap()
        .snapshot
        .owner
        .unwrap()
        .book
        .activity;
    for kind in [
        "bill-save",
        "payment",
        "bill-edit",
        "bill-cancel",
        "grn",
        "adjust",
    ] {
        assert!(
            activity
                .iter()
                .any(|row| row.kind == kind && row.account == manager),
            "{kind}: {activity:?}"
        );
    }
    let log = trial.render("settings").unwrap();
    assert!(
        log.contains(&manager),
        "the Owner's activity log names the Manager"
    );
    trial.rest_logout().unwrap();
}

/// Walk-in cash sales through REST: the Owner's review refuses a part payment and posts the
/// full amount; a Manager's part-paid post is refused by the authority in the same words and
/// its full post commits; neither moves a customer balance, and the Manager pulls no costs.
#[test]
#[ignore = "requires disposable local PostgREST and synthetic tokens"]
fn walk_in_cash_sales_post_paid_in_full_through_rest() {
    use alm_core::confirmation::{WALK_IN, WALK_IN_PAID_IN_FULL};
    let (Some(url), Some(owner), Some(manager)) = (
        env("ALM_REST_URL"),
        env("ALM_JWT_OWNER"),
        env("ALM_JWT_MANAGER"),
    ) else {
        return;
    };
    let root = Root::new("rest-walk-in");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let device = trial.device_id.clone();
    use_rest(
        &mut trial,
        rest(&url, &owner, &manager).with_device(&device),
    );
    trial.set_owner(true).unwrap();
    let balances = |trial: &mut Trial| {
        trial
            .projected()
            .unwrap()
            .snapshot
            .customers
            .iter()
            .map(|c| (c.id.clone(), c.balance))
            .collect::<Vec<_>>()
    };
    let before = balances(&mut trial);
    let terms = |paid: &str| crate::billing::Terms {
        date: "2025-04-30".into(),
        paid: paid.into(),
        mode: String::new(),
    };

    crate::walk_in_tests::walk_in_bill(&mut trial, 1);
    let total = trial.walk_in_total().unwrap();
    assert_eq!(
        trial.sale_prepare(&terms("0")),
        Err(WALK_IN_PAID_IN_FULL.to_owned())
    );
    trial.sale_prepare(&terms(&total.to_rupee_text())).unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    let owner_invoice = trial.sale_confirm(serial).unwrap();

    trial.set_owner(false).unwrap();
    crate::walk_in_tests::walk_in_bill(&mut trial, 1);
    let total = trial.walk_in_total().unwrap();
    assert_eq!(
        trial.bill_post("0"),
        Err(WALK_IN_PAID_IN_FULL.to_owned()),
        "the authority refuses a part-paid walk-in in the app's words"
    );
    let manager_invoice = trial.bill_post(&total.to_rupee_text()).unwrap();
    let stored = trial.projected().unwrap();
    assert!(
        stored.snapshot.owner.is_none(),
        "a Manager pulls no Owner book"
    );

    trial.set_owner(true).unwrap();
    assert_eq!(balances(&mut trial), before, "no customer balance moved");
    let stored = trial.projected().unwrap();
    for invoice in [owner_invoice, manager_invoice] {
        let sale = stored
            .snapshot
            .sales
            .iter()
            .find(|s| s.invoice == invoice)
            .unwrap();
        assert_eq!(sale.customer, WALK_IN);
        assert_eq!(sale.balance, Money::from_minor_units(0));
        assert_eq!(sale.paid, sale.total);
        let html = trial.render("sales").unwrap();
        let start = html.find(&format!("<b>#{invoice}</b>")).unwrap();
        let row = &html[start..start + html[start..].find("</tr>").unwrap()];
        assert!(
            !row.contains("sale_edit_open") && row.contains("sale_cancel"),
            "{row}"
        );
        assert_eq!(
            trial.sale_edit_open(sale.draft_id),
            Err(alm_core::confirmation::WALK_IN_NOT_EDITABLE.to_owned()),
            "the same words over REST"
        );
    }
}

/// DEC-040 through REST: the Owner reviews "Full + Old" online, a Manager posts above the bill
/// online (an advance) and a walk-in online, Credit and part-paid walk-ins are refused in the
/// app's words, the online walk-in is cancelled and restored, and the Cash Book, Sales, Counter,
/// the Sales CSV and both roles' pulls carry the mode, a Manager's with no cost.
#[test]
#[ignore = "requires disposable local PostgREST and synthetic tokens"]
fn payment_on_a_bill_through_rest() {
    use alm_core::confirmation::{PaymentMode, WALK_IN_CASH_OR_ONLINE, WALK_IN_PAID_IN_FULL};
    let (Some(url), Some(owner), Some(manager)) = (
        env("ALM_REST_URL"),
        env("ALM_JWT_OWNER"),
        env("ALM_JWT_MANAGER"),
    ) else {
        return;
    };
    let root = Root::new("rest-payment-mode");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let device = trial.device_id.clone();
    use_rest(
        &mut trial,
        rest(&url, &owner, &manager).with_device(&device),
    );
    trial.set_owner(true).unwrap();
    let bill = |trial: &mut Trial, packets: u32| {
        trial.current = None;
        trial.render("bill").unwrap();
        trial
            .bill_add(
                alm_core::ProductId::new(1),
                std::num::NonZeroU32::new(packets).unwrap(),
            )
            .unwrap();
        trial
            .bill_header(crate::bill_entry::Header::new(
                "batch1-customer",
                "2025-04-30",
                None,
                crate::bill_entry::HeaderIntent::Save,
            ))
            .unwrap();
    };
    let confirm = |trial: &mut Trial, paid: &str, mode: &str| {
        trial
            .sale_prepare(&crate::billing::Terms {
                date: "2025-04-30".into(),
                paid: paid.into(),
                mode: mode.into(),
            })
            .unwrap();
        let serial = trial.posting.pending(Role::Owner).unwrap().serial();
        trial.sale_confirm(serial).unwrap()
    };
    let owed = |trial: &mut Trial| {
        trial
            .projected()
            .unwrap()
            .snapshot
            .customers
            .iter()
            .find(|c| c.id == "batch1-customer")
            .unwrap()
            .balance
            .minor_units()
    };
    let system = |trial: &mut Trial| {
        trial
            .cash_entry(entry("", "2025-04-30", "0", "check"))
            .unwrap();
        let html = trial.render("expenses").unwrap();
        trial.cash_form = None;
        let start = html.find("System total for").unwrap();
        html[start..].split(" — ").next().unwrap().to_owned()
    };
    let start = owed(&mut trial);

    bill(&mut trial, 1);
    let cash = confirm(&mut trial, "20", "Cash");
    let old = owed(&mut trial);
    assert_eq!(old, start + 10_050);
    bill(&mut trial, 2);
    let full = Money::from_minor_units(24_100 + old).to_rupee_text();
    assert!(
        trial
            .render("review")
            .unwrap()
            .contains(&format!(r#"data-set="paid={full}">Full + Old</button>"#)),
        "the Owner's Full + Old from the pulled balance"
    );
    let online = confirm(&mut trial, &full, "Online");
    assert_eq!(owed(&mut trial), 0, "Full + Old cleared the old balance");

    trial.set_owner(false).unwrap();
    bill(&mut trial, 1);
    trial.bill_post_in("200", PaymentMode::Online).unwrap();
    crate::walk_in_tests::walk_in_bill(&mut trial, 1);
    let total = trial.payment_view().unwrap().total.to_rupee_text();
    assert_eq!(
        trial.bill_post_in(&total, PaymentMode::Credit),
        Err(WALK_IN_CASH_OR_ONLINE.to_owned()),
        "the authority refuses a walk-in on Credit in the app's words"
    );
    assert_eq!(
        trial.bill_post_in("1", PaymentMode::Online),
        Err(WALK_IN_PAID_IN_FULL.to_owned())
    );
    trial.bill_post_in(&total, PaymentMode::Online).unwrap();
    let stored = trial.projected().unwrap().snapshot;
    assert!(stored.owner.is_none(), "a Manager pulls no Owner book");
    let book = stored.manager.unwrap().book;
    assert!(
        book.sales
            .iter()
            .all(|s| s.cost.is_none() && s.allocations.is_empty())
    );
    let modes: Vec<_> = book.sales.iter().map(|s| s.mode).collect();
    assert_eq!(
        modes[modes.len() - 4..],
        [
            PaymentMode::Cash,
            PaymentMode::Online,
            PaymentMode::Online,
            PaymentMode::Online
        ]
    );

    trial.set_owner(true).unwrap();
    assert_eq!(
        owed(&mut trial),
        -7_950,
        "the Manager's 200 on 120.50 is an advance"
    );
    let expected = format!(
        "System total for 30-Apr-2025: Cash ₹20 · Online {}",
        crate::views::money_r(Money::from_minor_units(24_100 + old + 20_000 + 12_050))
    );
    assert_eq!(system(&mut trial), expected);
    let sales = trial.render("sales").unwrap();
    for invoice in [cash, online] {
        assert!(sales.contains(&format!("<b>#{invoice}</b>")), "{sales}");
    }
    assert!(
        sales.contains(r#"<span class="tag cash">Online</span>"#),
        "{sales}"
    );
    assert!(trial.render("counter").unwrap().contains(">Online</span>"));
    let (_, csv) = trial.export(crate::outputs::Export::SalesCsv).unwrap();
    assert!(
        csv.contains(&format!("\n2025-04-30,{online},Synthetic Customer,Online,")),
        "{csv}"
    );

    // The online walk-in, posted last, moves out of and back into the online drawer.
    let walk_in = trial
        .projected()
        .unwrap()
        .snapshot
        .sales
        .iter()
        .find(|s| s.customer == alm_core::confirmation::WALK_IN)
        .map(|s| s.draft_id)
        .unwrap();
    trial
        .send(&alm_sync::Intent::CancelSale {
            draft: walk_in,
            reason: None,
        })
        .unwrap();
    assert_eq!(
        system(&mut trial),
        format!(
            "System total for 30-Apr-2025: Cash ₹20 · Online {}",
            crate::views::money_r(Money::from_minor_units(24_100 + old + 20_000))
        )
    );
    trial
        .send(&alm_sync::Intent::RestoreSale { draft: walk_in })
        .unwrap();
    assert_eq!(system(&mut trial), expected);
}

/// Cancel with a Reason, Undo and Edit Bill on the whole bill through REST: the Reason is stored
/// and pulled with the bill, Undo without the stock it needs takes stock below zero (DEC-041), a
/// save from a copy older than another device's edit is refused, and a Manager edits and cancels
/// but does not undo.
#[test]
#[ignore = "requires disposable local PostgREST and synthetic tokens"]
#[allow(clippy::too_many_lines)]
fn cancel_restore_and_edit_any_bill_through_rest() {
    use alm_sync::Intent;
    let (Some(url), Some(owner), Some(manager)) = (
        env("ALM_REST_URL"),
        env("ALM_JWT_OWNER"),
        env("ALM_JWT_MANAGER"),
    ) else {
        return;
    };
    let device_a = Root::new("rest-any-bill-a");
    let mut trial = Trial::open(&device_a.0, Some(day())).unwrap();
    let device = trial.device_id.clone();
    use_rest(
        &mut trial,
        rest(&url, &owner, &manager).with_device(&device),
    );
    trial.set_owner(true).unwrap();
    let post = |trial: &mut Trial, packets: u32| {
        trial.current = None;
        trial.render("bill").unwrap();
        trial
            .bill_add(
                alm_core::ProductId::new(1),
                std::num::NonZeroU32::new(packets).unwrap(),
            )
            .unwrap();
        trial
            .bill_header(crate::bill_entry::Header::new(
                "batch1-customer",
                "2025-04-30",
                None,
                crate::bill_entry::HeaderIntent::Save,
            ))
            .unwrap();
        trial
            .sale_prepare(&crate::billing::Terms {
                date: "2025-04-30".into(),
                paid: "0".into(),
                mode: String::new(),
            })
            .unwrap();
        let serial = trial.posting.pending(Role::Owner).unwrap().serial();
        let invoice = trial.sale_confirm(serial).unwrap();
        let stored = trial.projected().unwrap();
        let sale = stored.snapshot.sales.iter().find(|s| s.invoice == invoice);
        (invoice, sale.unwrap().draft_id)
    };
    let sale = |trial: &mut Trial, id: DraftId| {
        let stored = trial.projected().unwrap();
        stored
            .snapshot
            .sales
            .into_iter()
            .find(|s| s.draft_id == id)
            .unwrap()
    };
    let on_hand = |trial: &mut Trial, product: u64| {
        let stored = trial.projected().unwrap();
        let row = stored.snapshot.stock.iter().find(|r| r.product == product);
        row.unwrap().on_hand
    };
    let balance = |trial: &mut Trial, id: &str| {
        let stored = trial.projected().unwrap();
        let row = stored.snapshot.customers.iter().find(|c| c.id == id);
        row.unwrap().balance.minor_units()
    };
    let row = |trial: &mut Trial, invoice: u64| {
        let html = trial.render("sales").unwrap();
        let start = html.find(&format!("<b>#{invoice}</b>")).unwrap();
        html[start..start + html[start..].find("</tr>").unwrap()].to_owned()
    };
    let lime = on_hand(&mut trial, 1);
    let (first, a) = post(&mut trial, 2);
    let bill = a.to_string();
    assert_eq!(on_hand(&mut trial, 1), lime - 2);

    // An unpaid bill is cancelled with its Reason, stored and pulled with the bill.
    trial.sale_cancel_open(a).unwrap();
    trial
        .sale_cancel(&map(&[
            ("id", &bill),
            ("intent", "cancel"),
            ("reason", "  order returned "),
        ]))
        .unwrap();
    let cancelled = sale(&mut trial, a);
    assert_eq!(
        (cancelled.cancelled, cancelled.cancel_reason.as_deref()),
        (true, Some("order returned"))
    );
    assert_eq!(on_hand(&mut trial, 1), lime);
    let listed = row(&mut trial, first);
    assert!(listed.contains(r#"title="order returned""#), "{listed}");

    // DEC-041: Undo is never refused for stock. With another bill holding all but one packet,
    // the bill takes that one and the other short; cancelling the other bill covers it.
    let (_, b) = post(&mut trial, u32::try_from(lime - 1).unwrap());
    trial.sale_restore_open(a).unwrap();
    trial.sale_restore(a).unwrap();
    let restored = sale(&mut trial, a);
    assert_eq!((restored.cancelled, restored.cancel_reason), (false, None));
    assert_eq!(on_hand(&mut trial, 1), -1);
    trial
        .send(&Intent::CancelSale {
            draft: b,
            reason: None,
        })
        .unwrap();
    assert_eq!(on_hand(&mut trial, 1), lime - 2);

    // The whole bill: another customer, date, Payment Mode and Paid Now, a changed rate and a
    // new line at its current price.
    let soda = on_hand(&mut trial, 2);
    let customer = balance(&mut trial, "batch1-customer");
    let market = balance(&mut trial, "batch1-market");
    trial.sale_edit_open(a).unwrap();
    trial
        .sale_edit_save(map(&[
            ("id", &bill),
            ("intent", "add"),
            ("add_product", "2"),
            ("add_qty", "2"),
        ]))
        .unwrap();
    trial
        .sale_edit_save(map(&[
            ("id", &bill),
            ("intent", "save"),
            ("customer", "batch1-market"),
            ("customer_q", "Synthetic Market"),
            ("date", "2025-04-29"),
            ("mode", "Online"),
            ("loading", "0.00"),
            ("paid", "100"),
            ("qty_0", "3"),
            ("rate_0", "118"),
            ("qty_1", "2"),
            ("rate_1", "62.50"),
        ]))
        .unwrap();
    let edited = sale(&mut trial, a);
    assert_eq!(edited.customer, "Synthetic Market");
    assert_eq!(edited.date, BillDate::new(2025, 4, 29).unwrap());
    assert_eq!(edited.mode, alm_core::confirmation::PaymentMode::Online);
    assert_eq!(
        (edited.total, edited.paid),
        (
            Money::from_minor_units(47_900),
            Money::from_minor_units(10_000)
        )
    );
    assert_eq!(
        (on_hand(&mut trial, 1), on_hand(&mut trial, 2)),
        (lime - 3, soda - 2)
    );
    assert_eq!(balance(&mut trial, "batch1-customer"), customer - 24_100);
    assert_eq!(balance(&mut trial, "batch1-market"), market + 37_900);

    // A save from a copy older than another device's edit is refused; opened again, it lands.
    let device_b = Root::new("rest-any-bill-b");
    let mut other = Trial::open(&device_b.0, Some(day())).unwrap();
    let device = other.device_id.clone();
    use_rest(
        &mut other,
        rest(&url, &owner, &manager).with_device(&device),
    );
    other.set_owner(true).unwrap();
    let packets = |qty: &str| {
        map(&[
            ("id", &bill),
            ("intent", "save"),
            ("qty_0", qty),
            ("rate_0", "118.00"),
            ("paid", "100.00"),
        ])
    };
    trial.sale_edit_open(a).unwrap();
    other.sale_edit_open(a).unwrap();
    other.sale_edit_save(packets("4")).unwrap();
    assert_eq!(
        trial.sale_edit_save(packets("5")),
        Err(crate::sale_edit::STALE_EDIT.to_owned())
    );
    assert_eq!(sale(&mut trial, a).total, Money::from_minor_units(59_700));
    trial.sale_edit_close();
    trial.sale_edit_open(a).unwrap();
    trial.sale_edit_save(packets("5")).unwrap();
    assert_eq!(sale(&mut trial, a).total, Money::from_minor_units(71_500));

    // A Manager edits and cancels any bill; Undo stays the Owner's.
    trial.set_owner(false).unwrap();
    let listed = row(&mut trial, first);
    assert!(
        listed.contains("sale_edit_open") && listed.contains("sale_cancel_open"),
        "{listed}"
    );
    trial.sale_edit_open(a).unwrap();
    trial.sale_edit_save(packets("6")).unwrap();
    trial.sale_cancel_open(a).unwrap();
    trial
        .sale_cancel(&map(&[
            ("id", &bill),
            ("intent", "cancel"),
            ("reason", "wrong customer"),
        ]))
        .unwrap();
    let listed = row(&mut trial, first);
    assert!(
        listed.contains(r#"title="wrong customer""#) && !listed.contains("sale_restore"),
        "{listed}"
    );
    assert_eq!(
        trial.sale_restore_open(a),
        Err(crate::refusals::OWNER_ONLY.to_owned())
    );

    trial.set_owner(true).unwrap();
    let subject = format!("#{first} ");
    let log: Vec<String> = trial
        .projected()
        .unwrap()
        .snapshot
        .owner
        .unwrap()
        .book
        .activity
        .iter()
        .filter(|a| a.subject.starts_with(&subject))
        .map(|a| format!("{} {}", a.kind, a.message()))
        .collect();
    assert_eq!(
        log,
        [
            format!("bill-save #{first} Synthetic Customer ₹241"),
            format!("bill-cancel #{first} Synthetic Customer ₹241 — order returned"),
            format!("bill-restore #{first} Synthetic Customer"),
            format!("bill-edit #{first} Synthetic Market ₹479"),
            format!("bill-edit #{first} Synthetic Market ₹597"),
            format!("bill-edit #{first} Synthetic Market ₹715"),
            format!("bill-edit #{first} Synthetic Market ₹833"),
            format!("bill-cancel #{first} Synthetic Market ₹833 — wrong customer"),
        ]
    );
}

/// DEC-041 through REST: the Owner's review, a Manager's Post, a crate bill, a walk-in, Edit
/// Bill and a count all go below the stock; both roles' Stock shows it, and a Manager's pull
/// holds no cost or shortage.
#[test]
#[ignore = "requires disposable local PostgREST and synthetic tokens"]
fn bills_beyond_the_stock_post_through_rest() {
    use crate::dec041_tests::{confirm, on_hand, saved};
    let (Some(url), Some(owner), Some(manager)) = (
        env("ALM_REST_URL"),
        env("ALM_JWT_OWNER"),
        env("ALM_JWT_MANAGER"),
    ) else {
        return;
    };
    let root = Root::new("rest-beyond-stock");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let device = trial.device_id.clone();
    use_rest(
        &mut trial,
        rest(&url, &owner, &manager).with_device(&device),
    );
    trial.set_owner(true).unwrap();
    let (lime, soda) = (on_hand(&mut trial, 1), on_hand(&mut trial, 2));
    let first = saved(&mut trial, 1, u32::try_from(lime + 3).unwrap());
    confirm(&mut trial);
    assert_eq!(on_hand(&mut trial, 1), -3, "the Owner's review");
    trial
        .send(&alm_sync::Intent::SaveCrate(alm_sync::CrateTerms {
            id: None,
            name: "Soda Pair".into(),
            price: Money::from_minor_units(12_000),
            components: vec![(2, 2, false)],
        }))
        .unwrap();

    trial.set_owner(false).unwrap();
    saved(&mut trial, 1, 2);
    trial.bill_post("0").unwrap();
    assert_eq!(on_hand(&mut trial, 1), -5, "a Manager's Post");
    let template = trial
        .bill_crates()
        .into_iter()
        .find(|(_, name)| name == "Soda Pair")
        .unwrap()
        .0;
    let crates = u32::try_from(soda / 2 + 10).unwrap();
    trial.current = None;
    trial.render("bill").unwrap();
    trial
        .bill_crate_add(template, std::num::NonZeroU32::new(crates).unwrap())
        .unwrap();
    trial
        .bill_header(crate::bill_entry::Header::new(
            "batch1-customer",
            "2025-04-30",
            None,
            crate::bill_entry::HeaderIntent::Save,
        ))
        .unwrap();
    trial.bill_crate_post("0").unwrap();
    let below = soda - 2 * i64::from(crates);
    assert!(below < 0);
    assert_eq!(on_hand(&mut trial, 2), below, "a crate bill");
    crate::walk_in_tests::walk_in_bill(&mut trial, 10);
    let total = trial.walk_in_total().unwrap();
    trial.bill_post(&total.to_rupee_text()).unwrap();
    assert_eq!(on_hand(&mut trial, 1), -15, "a walk-in");
    let bill = first.to_string();
    trial.sale_edit_open(first).unwrap();
    trial
        .sale_edit_save(map(&[
            ("id", &bill),
            ("intent", "save"),
            ("qty_0", &(lime + 10).to_string()),
            ("rate_0", "120.50"),
            ("paid", "0.00"),
        ]))
        .unwrap();
    assert_eq!(on_hand(&mut trial, 1), -22, "Edit Bill");
    let count = trial
        .posted
        .open_physical_count(Role::Manager, alm_core::ProductId::new(2))
        .unwrap();
    trial
        .stock_count(&crate::stock::Count {
            product: "2".into(),
            on_hand: below.to_string(),
            on_hand_pieces: count.on_hand_pieces.to_string(),
            pack: count.pack.to_string(),
            counted: (below - 5).to_string(),
            loose: String::new(),
            fridge: String::new(),
            reason: "count".into(),
            note: String::new(),
        })
        .unwrap();
    assert_eq!(on_hand(&mut trial, 2), below - 5, "a count below zero");
    let statuses: Vec<_> = trial
        .outbox
        .entries()
        .unwrap()
        .into_iter()
        .map(|entry| entry.status)
        .collect();
    assert!(
        statuses.iter().all(|s| *s == OutboxStatus::Confirmed),
        "{statuses:?}"
    );
    let stock = trial.render("stock").unwrap();
    for part in [">-22</td>".to_owned(), format!(">{}</td>", below - 5)] {
        assert!(stock.contains(&part), "{part}: {stock}");
    }
    let stored = trial.projected().unwrap();
    assert!(
        stored.snapshot.owner.is_none(),
        "a Manager pulls no Owner book"
    );
    let book = &stored.snapshot.manager.as_ref().unwrap().book;
    assert!(
        book.sales
            .iter()
            .all(|s| s.shorts.is_empty() && s.cost.is_none() && s.allocations.is_empty()),
        "a Manager pulls no cost or shortage"
    );

    trial.set_owner(true).unwrap();
    let stock = trial.render("stock").unwrap();
    assert!(
        stock.contains(">-22</td>") && stock.contains(r#"<span class="tag out">OUT</span>"#),
        "{stock}"
    );
    let book = trial.projected().unwrap().snapshot.owner.unwrap().book;
    let product = |id: u64| book.products.iter().find(|p| p.id == id).unwrap();
    assert_eq!((product(1).piece_qty, product(2).count_short), (-22, 5));
    assert!(book.sales.iter().any(|s| !s.shorts.is_empty()));
}

/// Suppliers through REST: the Owner adds one with a Mobile and Note / Area, renames it with an
/// order under its name, deletes it, and the pulled rows, the screen and the WA link follow;
/// a Manager is refused and pulls no supplier.
#[test]
#[ignore = "requires disposable local PostgREST and synthetic tokens"]
fn suppliers_are_added_renamed_and_deleted_through_rest() {
    let (Some(url), Some(owner), Some(manager)) = (
        env("ALM_REST_URL"),
        env("ALM_JWT_OWNER"),
        env("ALM_JWT_MANAGER"),
    ) else {
        return;
    };
    let root = Root::new("rest-suppliers");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let device = trial.device_id.clone();
    use_rest(
        &mut trial,
        rest(&url, &owner, &manager).with_device(&device),
    );
    trial.set_owner(true).unwrap();
    let form = |id: &str, name: &str, mobile: &str, note: &str| {
        serde_json::from_value::<crate::suppliers::SupplierForm>(serde_json::json!({
            "id": id, "name": name, "mobile": mobile, "note": note
        }))
        .unwrap()
    };
    trial
        .supplier_save(form("new", "REST Agencies", "98765 43210", "Sadar"))
        .unwrap();
    let stored = trial.projected().unwrap();
    let row = stored
        .snapshot
        .suppliers
        .iter()
        .find(|s| s.name == "REST Agencies")
        .unwrap()
        .clone();
    assert_eq!(
        (row.mobile.as_str(), row.note.as_str()),
        ("98765 43210", "Sadar")
    );
    let id = row.id.to_string();
    assert_eq!(
        trial.supplier_whatsapp_url(&id).unwrap(),
        "https://wa.me/919876543210"
    );
    trial
        .send(&alm_sync::Intent::SavePurchaseOrder(
            alm_sync::PurchaseOrderTerms {
                supplier: Some((None, "REST Agencies".into())),
                date: Some(day()),
                note: String::new(),
                lines: vec![alm_sync::PurchaseLineTerms {
                    product: None,
                    item: "REST item".into(),
                    ordered: 1,
                    rate: Money::from_minor_units(100),
                }],
            },
        ))
        .unwrap();
    trial
        .supplier_save(form(&id, "REST & Sons", "", "Gate 2"))
        .unwrap();
    let html = trial.render("suppliers").unwrap();
    assert!(
        html.contains(r#"<td><b>REST &amp; Sons</b></td><td class="muted">—</td><td class="muted">Gate 2</td>"#),
        "{html}"
    );
    assert!(
        trial
            .render("purchases")
            .unwrap()
            .contains("REST &amp; Sons")
    );
    trial.supplier_delete_open(&id).unwrap();
    trial.supplier_delete(&id).unwrap();
    assert!(
        !trial
            .render("suppliers")
            .unwrap()
            .contains("REST &amp; Sons</b>")
    );
    let stored = trial.projected().unwrap();
    assert!(
        stored
            .snapshot
            .suppliers
            .iter()
            .any(|s| s.name == "REST & Sons" && s.deleted)
    );

    trial.set_owner(false).unwrap();
    assert!(
        trial
            .supplier_save(form("new", "Manager Traders", "", ""))
            .is_err()
    );
    assert!(
        trial
            .send(&alm_sync::Intent::DeleteSupplier { id: 0 })
            .is_err()
    );
    assert!(trial.projected().unwrap().snapshot.suppliers.is_empty());
}

/// DEC-035 on a device that pulls the bill from SQL: a Piece line sold with ₹2 loading a packet
/// before the product's first Pcs/Packet keeps its pack, so after the declaration the bill opens
/// at ₹24.00 with the same image and WhatsApp text, its stock and cost stay, and an edit of only
/// the date moves nothing.
#[test]
#[ignore = "requires disposable local PostgREST and synthetic tokens"]
fn a_bill_sold_before_the_first_pcs_per_packet_keeps_its_pack_through_rest() {
    let (Some(url), Some(owner), Some(manager)) = (
        env("ALM_REST_URL"),
        env("ALM_JWT_OWNER"),
        env("ALM_JWT_MANAGER"),
    ) else {
        return;
    };
    let root = Root::new("rest-as-sold");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let device = trial.device_id.clone();
    use_rest(
        &mut trial,
        rest(&url, &owner, &manager).with_device(&device),
    );
    a_bill_sold_before_the_first_pcs_per_packet(&mut trial);
}

/// The scenario above, on whichever authority `trial` posts to.
pub(crate) fn a_bill_sold_before_the_first_pcs_per_packet(trial: &mut Trial) {
    use crate::dec039_tests::{apply, pieces, row};
    use alm_core::confirmation::BalanceMode;
    trial.set_owner(true).unwrap();
    // A product with no Pcs/Packet declared: a piece is a packet.
    let id = trial.posted.next_product_id(Role::Owner).unwrap();
    trial.products.form = Some(trial.posted.begin_product_entry(Role::Owner, id).unwrap());
    trial
        .product_save(&crate::products_pack_tests::form(""))
        .unwrap();
    trial.current = None;
    trial.render("bill").unwrap();
    trial.bill_add(id, std::num::NonZeroU32::MIN).unwrap();
    apply(trial, &row("1", "2", "Piece", "10", "rate"));
    trial
        .bill_header(crate::bill_entry::Header::new(
            "batch1-customer",
            "2025-04-30",
            Some("2"),
            crate::bill_entry::HeaderIntent::Save,
        ))
        .unwrap();
    let draft = trial.current.as_ref().unwrap().0.id();
    trial.bill_post("0").unwrap();
    let held = pieces(trial, id);
    let shown = |trial: &mut Trial| {
        trial.refresh().unwrap();
        let preview = trial
            .posted
            .bill_preview(Role::Owner, draft, BalanceMode::AsOnBillDate)
            .unwrap();
        let book = trial.projected().unwrap().snapshot.owner.unwrap().book;
        let sale = book.sales.into_iter().find(|s| s.draft == draft).unwrap();
        (
            preview,
            trial.bill_whatsapp_url(draft).unwrap(),
            trial.bill_image(draft).unwrap().1,
            (sale.total, sale.cost, sale.line_packs),
        )
    };
    let before = shown(trial);
    assert_eq!(before.0.total, Money::from_minor_units(2_400));

    trial.products.form = Some(trial.posted.open_product_entry(Role::Owner, id).unwrap());
    trial
        .product_save(&crate::products_pack_tests::form("6"))
        .unwrap();
    assert_eq!(
        pieces(trial, id),
        held * 6,
        "the same stock in pieces of six"
    );
    let after = shown(trial);
    assert_eq!(after, before, "the bill as it was sold, from SQL");
    assert_eq!(
        after.3.2,
        Some(vec![1]),
        "SQL reports the pack it was sold with"
    );

    trial.sale_edit_open(draft).unwrap();
    trial
        .sale_edit_save(map(&[("id", &draft.to_string()), ("date", "2025-05-01")]))
        .unwrap();
    assert_eq!(
        pieces(trial, id),
        held * 6,
        "a date-only edit moves nothing"
    );
    let edited = shown(trial);
    assert_eq!(edited.0.total, Money::from_minor_units(2_400));
    assert_eq!(edited.3, before.3);
}

/// DEC-042 through REST: Edit Customer renames with a GSTIN and an opening in one request and
/// the customer's bill follows the name; Receive Payment's note reaches the ledger; Delete is
/// refused by the authority while something is owed, then deletes the customer, who leaves the
/// Customers list.
#[test]
#[ignore = "requires disposable local PostgREST and synthetic tokens"]
fn customers_are_renamed_paid_and_deleted_through_rest() {
    let (Some(url), Some(owner), Some(manager)) = (
        env("ALM_REST_URL"),
        env("ALM_JWT_OWNER"),
        env("ALM_JWT_MANAGER"),
    ) else {
        return;
    };
    let root = Root::new("rest-customers");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let device = trial.device_id.clone();
    use_rest(
        &mut trial,
        rest(&url, &owner, &manager).with_device(&device),
    );
    trial.set_owner(true).unwrap();
    let contact = |id: &str, name: &str, gstin: &str, opening: &str| crate::customers::Contact {
        id: id.into(),
        name: name.into(),
        mobile: "90000 00031".into(),
        gstin: gstin.into(),
        opening: opening.into(),
        intent: "save".into(),
        ..Default::default()
    };
    trial.customer_edit("new").unwrap();
    trial
        .customer_save(contact("", "REST Buyer", "", "0"))
        .unwrap();
    let id = trial
        .projected()
        .unwrap()
        .snapshot
        .customers
        .iter()
        .find(|c| c.name == "REST Buyer")
        .expect("the new customer")
        .id
        .clone();
    trial.receipt_open("customers", Some(&id)).unwrap();
    trial
        .receipt_dialog_save(crate::receipts::DialogTerms {
            customer: id.clone(),
            customer_q: "REST Buyer".into(),
            date: day().to_string(),
            amount: "50".into(),
            mode: "Cash".into(),
            note: "UPI ref 7".into(),
        })
        .unwrap();
    trial.customer_edit(&id).unwrap();
    trial
        .customer_save(contact(&id, "REST Corner", "27AAAPL1234C1ZV", "100"))
        .unwrap();
    let stored = trial.projected().unwrap();
    let row = stored
        .snapshot
        .customers
        .iter()
        .find(|c| c.id == id)
        .unwrap();
    assert_eq!(
        (row.name.as_str(), row.gstin.as_str()),
        ("REST Corner", "27AAAPL1234C1ZV")
    );
    trial.customers.open = Some(id.clone());
    let ledger = trial.render("customers").unwrap();
    assert!(ledger.contains("Payment (Cash) — UPI ref 7"), "{ledger}");
    trial.customers.open = None;

    let refused = trial
        .send(&alm_sync::Intent::DeleteCustomer { id: id.clone() })
        .unwrap_err();
    assert!(
        refused.contains("REST Corner still owes ₹50 — settle it first"),
        "{refused}"
    );
    trial.receipt_open("customers", Some(&id)).unwrap();
    trial
        .receipt_dialog_save(crate::receipts::DialogTerms {
            customer: id.clone(),
            customer_q: "REST Corner".into(),
            date: day().to_string(),
            amount: "50".into(),
            mode: "Online".into(),
            note: String::new(),
        })
        .unwrap();
    trial.customer_edit(&id).unwrap();
    let mut delete = contact(&id, "REST Corner", "27AAAPL1234C1ZV", "100");
    delete.intent = "delete".into();
    trial.customer_save(delete).unwrap();
    trial.customer_delete(&id).unwrap();
    let list = trial.render("customers").unwrap();
    assert!(!list.contains("REST Corner"), "{list}");
    assert!(
        !trial
            .projected()
            .unwrap()
            .snapshot
            .customers
            .iter()
            .any(|c| c.id == id)
    );
}

/// E5 through REST: the Owner orders and receives goods, a Manager may not delete the order,
/// the Owner deletes it and its goods leave stock; the order leaves the Purchases list and the
/// pulled order rows, and the next order keeps its own number.
#[test]
#[ignore = "requires disposable local PostgREST and synthetic tokens"]
fn a_purchase_order_is_deleted_through_rest() {
    let (Some(url), Some(owner), Some(manager)) = (
        env("ALM_REST_URL"),
        env("ALM_JWT_OWNER"),
        env("ALM_JWT_MANAGER"),
    ) else {
        return;
    };
    let root = Root::new("rest-po-delete");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let device = trial.device_id.clone();
    use_rest(
        &mut trial,
        rest(&url, &owner, &manager).with_device(&device),
    );
    trial.set_owner(true).unwrap();
    let order = |trial: &mut Trial| {
        trial
            .send(&alm_sync::Intent::SavePurchaseOrder(
                alm_sync::PurchaseOrderTerms {
                    supplier: Some((None, "REST Depot".into())),
                    date: Some(day()),
                    note: String::new(),
                    lines: vec![alm_sync::PurchaseLineTerms {
                        item: "Synthetic Soda".into(),
                        product: Some(2),
                        ordered: 10,
                        rate: Money::from_minor_units(3_600),
                    }],
                },
            ))
            .unwrap();
    };
    let on_hand = |trial: &mut Trial, product: u64| {
        let stored = trial.projected().unwrap();
        let row = stored.snapshot.stock.iter().find(|r| r.product == product);
        row.unwrap().on_hand
    };
    order(&mut trial);
    let stock = on_hand(&mut trial, 2);
    let terms = [
        ("po", "0"),
        ("date", "2025-04-30"),
        ("qty_0", "4"),
        ("rate_0", "36"),
    ];
    trial.po_receive_open(0).unwrap();
    trial
        .po_receive_save(
            terms
                .iter()
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect(),
        )
        .unwrap();
    assert_eq!(on_hand(&mut trial, 2), stock + 4);

    trial.set_owner(false).unwrap();
    assert!(
        trial.po_delete_open(0).is_err(),
        "a Manager may not delete an order"
    );
    trial.set_owner(true).unwrap();
    trial.po_delete_open(0).unwrap();
    trial.po_delete().unwrap();
    assert_eq!(on_hand(&mut trial, 2), stock, "its goods leave stock");
    let list = trial.render("purchases").unwrap();
    assert!(!list.contains("PO-001"), "{list}");
    let stored = trial.projected().unwrap();
    assert!(stored.snapshot.owner.unwrap().purchase_orders.is_empty());
    order(&mut trial);
    let list = trial.render("purchases").unwrap();
    assert!(list.contains("<b>PO-002</b>"), "{list}");
}
