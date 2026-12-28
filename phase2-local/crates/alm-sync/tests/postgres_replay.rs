//! Set `ALM_PG_URL` to a fresh disposable, migrated local database, then run:
//! `cargo test --locked --offline -p alm-sync --test postgres_replay -- --ignored --test-threads=1`
//! The overlap test commits synthetic fixture rows. Run it last or reset before other suites.
#![forbid(unsafe_code)]

use postgres::{Client, Error, NoTls};
use serde_json::{Value, json};

fn client() -> Option<Client> {
    let url = match std::env::var("ALM_PG_URL") {
        Ok(url) => url,
        Err(error) => panic!("invalid ALM_PG_URL: {error}"),
    };
    let mut client = Client::connect(&url, NoTls).expect("connect to test database");
    client
        .batch_execute(
            "BEGIN; SELECT set_config('request.jwt.claims', '{\"app_metadata\": {\"role\": \"owner\"}}', true),
                 set_config('alm.allow_claim_roles', 'on', true)",
        )
        .expect("begin test transaction as the owner");
    Some(client)
}

fn post_sale(client: &mut Client, request_id: &str, terms_json: &Value) -> Result<Value, Error> {
    let statement = client.prepare("SELECT public.post_sale($1, $2)")?;
    client
        .query_one(&statement, &[&request_id, terms_json])?
        .try_get(0)
}

fn allocate_gst_bill_number(client: &mut Client, bill_id: &str) -> Result<i64, Error> {
    let statement = client.prepare("SELECT public.allocate_gst_bill_number($1)")?;
    client.query_one(&statement, &[&bill_id])?.try_get(0)
}

fn terms(draft: &str, quantity: i32) -> Value {
    json!({"draft_id": draft, "lines": [{"product_id": 900000000000000001_i64,
        "quantity": quantity, "unit_price_minor": 125}],
        "customer_id": "replay-customer", "customer": "Synthetic", "date": "2025-04-30"})
}

fn seed(client: &mut Client) {
    client
        .execute(
            "INSERT INTO public.products (id, item, sell_minor, stock) VALUES ($1, $2, $3, $4)",
            &[
                &900000000000000001_i64,
                &"Synthetic product",
                &125_i64,
                &5_i32,
            ],
        )
        .expect("insert synthetic product");
    client
        .batch_execute(
            "INSERT INTO public.product_lots (product_id, remaining) VALUES (900000000000000001, 5);
             INSERT INTO public.customers (id, name) VALUES ('replay-customer', 'Synthetic')",
        )
        .expect("insert its lot and a customer");
}

fn stock(client: &mut Client) -> i32 {
    client
        .query_one(
            "SELECT stock FROM public.products WHERE id = $1",
            &[&900000000000000001_i64],
        )
        .expect("read stock")
        .get(0)
}

#[test]
#[ignore = "requires local ALM_PG_URL"]
fn successful_sale_and_lost_response_replay_have_one_effect() {
    let Some(mut client) = client() else { return };
    seed(&mut client);
    let first = post_sale(
        &mut client,
        "sync-replay-request",
        &terms("test:sync-replay-1", 2),
    )
    .expect("post sale");
    assert_eq!(first["draft_id"], "test:sync-replay-1");
    assert_eq!(first["quantity"], 2);
    assert_eq!(first["total_minor"], 250);
    assert_eq!(stock(&mut client), 3);
    client
        .execute(
            "UPDATE public.products SET sell_minor = 400 WHERE id = $1",
            &[&900000000000000001_i64],
        )
        .expect("change price");
    let retry = post_sale(
        &mut client,
        "sync-replay-request",
        &terms("test:sync-replay-1", 2),
    )
    .expect("replay sale");
    assert_eq!(retry, first);
    assert_eq!(stock(&mut client), 3);
    let row = client.query_one("SELECT (SELECT count(*) FROM public.sale_requests WHERE request_id = $1), (SELECT count(*) FROM public.sales WHERE draft_id = $2)", &[&"sync-replay-request", &"test:sync-replay-1"]).expect("read effects");
    assert_eq!((row.get::<_, i64>(0), row.get::<_, i64>(1)), (1, 1));
}

#[test]
#[ignore = "requires local ALM_PG_URL"]
fn reused_request_with_different_review_conflicts() {
    let Some(mut client) = client() else { return };
    seed(&mut client);
    post_sale(
        &mut client,
        "sync-conflict-request",
        &terms("test:sync-conflict-1", 2),
    )
    .expect("post sale");
    client
        .batch_execute("SAVEPOINT before_conflict")
        .expect("savepoint");
    let error = post_sale(
        &mut client,
        "sync-conflict-request",
        &terms("test:sync-conflict-1", 3),
    )
    .expect_err("conflict");
    assert_eq!(error.code().map(|code| code.code()), Some("ALM01"));
    client
        .batch_execute("ROLLBACK TO SAVEPOINT before_conflict")
        .expect("recover transaction");
    assert_eq!(stock(&mut client), 3);
}

#[test]
#[ignore = "requires local ALM_PG_URL"]
fn changed_draft_or_terms_rejects_stale_review() {
    let Some(mut client) = client() else { return };
    seed(&mut client);
    post_sale(
        &mut client,
        "sync-draft-request",
        &terms("test:sync-draft-1", 2),
    )
    .expect("post sale");
    client
        .batch_execute("SAVEPOINT before_conflict")
        .expect("savepoint");
    let error = post_sale(
        &mut client,
        "sync-draft-request",
        &terms("test:sync-draft-2", 1),
    )
    .expect_err("conflict");
    assert_eq!(error.code().map(|code| code.code()), Some("ALM01"));
    client
        .batch_execute("ROLLBACK TO SAVEPOINT before_conflict")
        .expect("recover transaction");
    assert_eq!(stock(&mut client), 3);
}

#[test]
#[ignore = "requires local ALM_PG_URL"]
fn gst_allocation_replays_the_same_number() {
    let Some(mut client) = client() else { return };
    let first = allocate_gst_bill_number(&mut client, "sync-gst-a").expect("allocate");
    let second = allocate_gst_bill_number(&mut client, "sync-gst-b").expect("allocate second");
    assert_eq!(second, first + 1);
    assert_eq!(
        allocate_gst_bill_number(&mut client, "sync-gst-a").expect("replay"),
        first
    );
}

fn call(client: &mut Client, command: &str, request: &str, terms: &Value) -> Value {
    client
        .query_one(
            &format!("select public.{command}($1, $2)"),
            &[&request, terms],
        )
        .unwrap()
        .get(0)
}

fn replay_effects(client: &mut Client) -> Value {
    client.query_one("select jsonb_build_array(
        (select jsonb_agg(to_jsonb(s) order by id) from public.sales s),
        (select jsonb_agg(to_jsonb(r) order by id) from public.receipts r),
        (select jsonb_agg(to_jsonb(l) order by id) from public.product_lots l),
        (select jsonb_agg(to_jsonb(p) order by id) from public.products p),
        (select jsonb_agg(to_jsonb(r) order by po_id, position, seq) from public.purchase_receipts r))", &[]).unwrap().get(0)
}

#[test]
#[ignore = "requires local ALM_PG_URL"]
fn committed_retries_do_not_apply_follow_up_writes_during_another_commit() {
    // Only the disposable local suite runs this fixture: it needs real commits on two connections.
    let Some(mut writer) = client() else { return };
    writer
        .batch_execute(
            "insert into public.products(id, item, sell_minor, stock)
        values (912345600, 'Synthetic overlap product', 125, 5);
        insert into public.product_lots(product_id, remaining) values (912345600, 5);
        insert into public.customers(id, name) values ('overlap-buyer', 'Synthetic Overlap Buyer')",
        )
        .unwrap();
    let product = json!({"id":912345601, "new":true,"item":"Synthetic replay order item",
        "brand":"Test","buy_minor":60,"sell_minor":125,"reorder":null,"reviewed":null});
    let created_product = call(
        &mut writer,
        "save_product",
        "replay-initial-save_product",
        &product,
    );
    let receipt =
        json!({"customer_id":"overlap-buyer","date":"2025-04-30","amount_minor":30,"online":false});
    let sale = json!({"draft_id":"test:overlap-1","lines":[{"product_id":912345600,"quantity":1,"unit_price_minor":125}],
        "customer_id":"overlap-buyer","customer":"Synthetic Overlap Buyer","date":"2025-04-30"});
    let po = call(
        &mut writer,
        "save_purchase_order",
        "replay-po",
        &json!({
        "supplier":{"id":null,"name":"Synthetic replay supplier"}, "date":"2025-04-30",
        "note":"", "lines":[{"item":"Synthetic replay order item","product_id":912345601,"ordered":4,"rate_minor":60}]}),
    );
    let receive = json!({"po":po["created"],"date":"2025-05-01","lines":[{"quantity":2,"rate_minor":65}],"remaining":[4]});
    let cases = [
        (
            "save_product",
            product,
            "set_reorder_default",
            json!({"level":8}),
        ),
        ("post_sale", sale, "record_receipt", receipt.clone()),
        (
            "record_receipt",
            receipt,
            "record_receipt",
            json!({"customer_id":"overlap-buyer",
            "date":"2025-05-02","amount_minor":10,"online":true}),
        ),
        (
            "receive_purchase_order",
            receive,
            "receive_purchase_order",
            json!({"po":po["created"],
            "date":"2025-05-03","lines":[{"quantity":1,"rate_minor":90}],"remaining":[2]}),
        ),
    ];
    let mut original = vec![created_product];
    original.extend(cases.iter().skip(1).map(|(command, terms, _, _)| {
        call(
            &mut writer,
            command,
            &format!("replay-initial-{command}"),
            terms,
        )
    }));
    writer.batch_execute("COMMIT").unwrap();
    for ((command, terms, other, other_terms), outcome) in cases.iter().zip(original) {
        let request = format!("replay-initial-{command}");
        let mut writer = client().unwrap();
        let concurrent_id = (0..1024)
            .map(|n| format!("replay-other-{command}-{n}"))
            .find(|id| {
                writer
                    .query_one(
                        "select (hashtext('sale_request:' || $1) & 1023)
                <> (hashtext('sale_request:' || $2) & 1023)",
                        &[&id, &request],
                    )
                    .unwrap()
                    .get::<_, bool>(0)
            })
            .unwrap();
        writer
            .query_one(
                "select alm_private.xact_lock(1, 'sale_request:' || $1)",
                &[&request],
            )
            .unwrap();
        let mut reader = client().unwrap();
        let pid: i32 = reader
            .query_one("select pg_backend_pid()", &[])
            .unwrap()
            .get(0);
        reader
            .batch_execute("SET LOCAL statement_timeout = '10s'")
            .unwrap();
        let retry = std::thread::spawn({
            let (command, request, terms) = ((*command).to_owned(), request, terms.clone());
            move || {
                let returned = call(&mut reader, &command, &request, &terms);
                (returned, replay_effects(&mut reader))
            }
        });
        let waiting = (0..200).any(|_| {
            let waiting: bool = writer
                .query_one(
                    "select exists (select from pg_locks
                where pid = $1 and locktype = 'advisory' and not granted)",
                    &[&pid],
                )
                .unwrap()
                .get(0);
            if !waiting {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            waiting
        });
        assert!(waiting, "retry must already be running: {command}");
        call(&mut writer, other, &concurrent_id, other_terms);
        let expected = replay_effects(&mut writer);
        writer.batch_execute("COMMIT").unwrap();
        assert_eq!(
            retry.join().unwrap(),
            (outcome, expected),
            "{command} replay changed rows"
        );
    }
}

/// Review 3: every command takes the checkpoint row right after its request lock. A customer's
/// delete or rename and a bill for that customer, both waiting behind a held checkpoint, run one
/// after the other in either order once it is let go: neither fails with deadlock detected
/// (40P01), a deleted customer never has the new bill, and the bill of a renamed customer never
/// keeps the old name.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn customer_changes_and_bills_for_the_customer_queue_on_the_checkpoint() {
    use postgres::error::SqlState;
    let Some(mut setup) = client() else { return };
    setup
        .batch_execute(
            "insert into public.products(id, item, sell_minor, stock)
                values (912345700, 'Synthetic queue product', 125, 10);
            insert into public.product_lots(product_id, remaining) values (912345700, 10);
            insert into public.customers(id, name) select 'queue-' || c || '-' || n,
                'Synthetic Queue ' || c || ' ' || n
                from unnest(array['delete', 'rename']) c, generate_series(0, 1) n;
            COMMIT",
        )
        .unwrap();
    let waits = |watcher: &mut Client, pid: i32| {
        (0..300).any(|_| {
            let waiting: bool = watcher
                .query_one(
                    "select exists (select from pg_locks where pid = $1 and not granted)",
                    &[&pid],
                )
                .unwrap()
                .get(0);
            if !waiting {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            waiting
        })
    };
    for case in ["delete", "rename"] {
        for (n, change_first) in [(0, true), (1, false)] {
            let customer = format!("queue-{case}-{n}");
            let name = format!("Synthetic Queue {case} {n}");
            let renamed = format!("{name} renamed");
            let draft = format!("test:queue-{case}-{n}");
            let change = if case == "delete" {
                ("delete_customer", json!({"id": customer}))
            } else {
                (
                    "save_customer",
                    json!({"id": customer, "name": renamed, "was": name,
                        "mobile": "", "addr1": "", "addr2": ""}),
                )
            };
            let bill = (
                "post_sale",
                json!({"draft_id": draft, "lines": [{"product_id": 912345700,
                    "quantity": 1, "unit_price_minor": 125}],
                    "customer_id": customer, "customer": name, "date": "2025-04-30"}),
            );
            let order = if change_first {
                [change, bill]
            } else {
                [bill, change]
            };
            let mut holder = client().unwrap();
            holder
                .batch_execute("select 1 from public.authority_state where id = 1 for update")
                .unwrap();
            let runs: Vec<_> = order
                .into_iter()
                .enumerate()
                .map(|(i, (command, terms))| {
                    let mut connection = client().unwrap();
                    let pid: i32 = connection
                        .query_one("select pg_backend_pid()", &[])
                        .unwrap()
                        .get(0);
                    let request = format!("queue-{case}-{n}-{i}");
                    let run = std::thread::spawn(move || {
                        let result = connection
                            .query_one(
                                &format!("select public.{command}($1, $2)"),
                                &[&request, &terms],
                            )
                            .map(|row| row.get::<_, Value>(0));
                        let end = if result.is_ok() { "COMMIT" } else { "ROLLBACK" };
                        connection.batch_execute(end).unwrap();
                        (command, result.map_err(|error| error.code().cloned()))
                    });
                    assert!(
                        waits(&mut holder, pid),
                        "{case}: {command} waits for the checkpoint"
                    );
                    run
                })
                .collect();
            holder.batch_execute("ROLLBACK").unwrap();
            let results: Vec<_> = runs.into_iter().map(|run| run.join().unwrap()).collect();
            for (command, result) in &results {
                assert_ne!(
                    result.as_ref().err(),
                    Some(&Some(SqlState::T_R_DEADLOCK_DETECTED)),
                    "{case}: {command} deadlocked"
                );
            }
            let mut reader = client().unwrap();
            let registered: bool = reader
                .query_one(
                    "select registered from public.customers where id = $1",
                    &[&customer],
                )
                .unwrap()
                .get(0);
            let billed: Option<String> = reader
                .query_opt(
                    "select customer_name from public.sales where draft_id = $1",
                    &[&draft],
                )
                .unwrap()
                .map(|row| row.get(0));
            if case == "delete" {
                assert!(
                    registered || billed.is_none(),
                    "a deleted customer has the new bill: {results:?}"
                );
                assert_eq!(
                    results.iter().filter(|(_, result)| result.is_ok()).count(),
                    1,
                    "the second is refused for what the first saved: {results:?}"
                );
            } else if let Some(billed) = billed {
                assert_eq!(billed, renamed, "the bill keeps the old name: {results:?}");
            }
        }
    }
}

/// A bill posted and committed while a pull transaction is still open neither waits for
/// the pull nor is lost when the pull commits; it appears in the next pull from that checkpoint.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn bill_committed_during_an_open_pull_is_in_the_next_pull() {
    let Some(mut setup) = client() else { return };
    setup
        .batch_execute(
            "insert into public.products(id, item, sell_minor, stock)
                values (912345800, 'Synthetic overlap pull product', 125, 10);
            insert into public.product_lots(product_id, remaining) values (912345800, 10);
            insert into public.customers(id, name)
                values ('overlap-pull-buyer', 'Synthetic Overlap Pull Buyer')",
        )
        .unwrap();
    let bill = |draft: &str| {
        json!({
            "draft_id": draft,
            "lines": [{"product_id": 912345800, "quantity": 1, "unit_price_minor": 125}],
            "customer_id": "overlap-pull-buyer",
            "customer": "Synthetic Overlap Pull Buyer",
            "date": "2025-04-30"
        })
    };
    post_sale(
        &mut setup,
        "overlap-pull-req-0",
        &bill("test:overlap-pull-0"),
    )
    .unwrap();
    setup.batch_execute("COMMIT").unwrap();

    // Keep the pull transaction open while another connection posts and commits a new bill.
    let mut puller = client().unwrap();
    let first: Value = puller
        .query_one("SELECT public.pull_changes(NULL::bigint, 'owner')", &[])
        .unwrap()
        .get(0);
    let checkpoint = first["checkpoint"].as_i64().unwrap();

    let mut writer = client().unwrap();
    writer
        .batch_execute("SET LOCAL statement_timeout = '5s'")
        .unwrap();
    post_sale(
        &mut writer,
        "overlap-pull-req-1",
        &bill("test:overlap-pull-1"),
    )
    .expect("post_sale must not wait for an open pull");
    writer.batch_execute("COMMIT").unwrap();

    puller.batch_execute("COMMIT").unwrap();

    let mut next = client().unwrap();
    let delta_pull: Value = next
        .query_one("SELECT public.pull_changes($1, 'owner')", &[&checkpoint])
        .unwrap()
        .get(0);
    assert_eq!(delta_pull["full"], false);
    assert!(delta_pull["checkpoint"].as_i64().unwrap() > checkpoint);
    let added = delta_pull["delta"]["added"].as_object().unwrap();
    assert!(
        added
            .values()
            .any(|row| row.get("draft_id").and_then(Value::as_str) == Some("test:overlap-pull-1")),
        "missing rows.sales entry for test:overlap-pull-1: {delta_pull}"
    );
    assert!(
        added
            .values()
            .any(|row| row.get("draft").and_then(Value::as_str) == Some("test:overlap-pull-1")),
        "missing owner.book.sales entry for test:overlap-pull-1: {delta_pull}"
    );
    let full: Value = next
        .query_one("SELECT public.pull_changes(NULL::bigint, 'owner')", &[])
        .unwrap()
        .get(0);
    let reference: Value = next
        .query_one("SELECT public.pull_projection(NULL::bigint)", &[])
        .unwrap()
        .get(0);
    assert_eq!(full["rows"], reference["rows"]);
    next.batch_execute("ROLLBACK").unwrap();
}
