//! Opt-in: the conformance suite and the Manager checks through the REST transport against a
//! running PostgREST over the migrated local schema. Set `ALM_REST_URL` (the PostgREST root),
//! `ALM_PG_URL` (to reset and seed the database before each case) and either `ALM_JWT_OWNER`
//! and `ALM_JWT_MANAGER` or `ALM_JWT_SECRET` (the tests then mint both tokens themselves);
//! `ALM_REST_APIKEY` is sent as the `apikey` header when set. Without them every test returns
//! early. The cases share one database, so they run one at a time. The minted tokens name no
//! GoTrue user, so their role claim counts only on a database with `alm.allow_claim_roles` on
//! (`supabase/tests/plain_postgres/bootstrap.sql` sets it; migration 20261128060000).
#![forbid(unsafe_code)]

mod conformance;
#[path = "rest/jwt.rs"]
mod jwt;
mod pg_authority;

use std::sync::{Mutex, MutexGuard};

use alm_core::Role;
use alm_core::confirmation::demo_fixture::{directory, fixture, seed_purchasing};
use alm_core::projection::ProjectionBatch;
use alm_sync::{
    AuthorityError, Intent, LocalAuthority, Lookup, Outcome, PullSince, RequestId, RestAuthority,
    SalesAuthority,
};
use postgres::{Client, NoTls};
use serde_json::json;

static SHARED_DATABASE: Mutex<()> = Mutex::new(());

/// The REST authority holding the database for one case.
pub struct Rest {
    inner: RestAuthority,
    _database: MutexGuard<'static, ()>,
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn tokens() -> Option<(String, String)> {
    match (env("ALM_JWT_OWNER"), env("ALM_JWT_MANAGER")) {
        (Some(owner), Some(manager)) => Some((owner, manager)),
        _ => env("ALM_JWT_SECRET").map(|s| (jwt::mint(&s, "owner"), jwt::mint(&s, "manager"))),
    }
}

/// Resets the database to the seeded shop and connects as both roles.
fn rest() -> Option<Rest> {
    let (url, pg) = (
        env("ALM_REST_URL").expect("ALM_REST_URL for the disposable REST suite"),
        env("ALM_PG_URL").expect("ALM_PG_URL for the disposable REST suite"),
    );
    let (owner, manager) = tokens()?;
    let guard = SHARED_DATABASE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut client = Client::connect(&pg, NoTls).expect("connect to the test database");
    client
        .batch_execute(
            "DO $$ DECLARE t text; BEGIN
                 SELECT string_agg(format('public.%I', tablename), ', ') INTO t
                     FROM pg_tables WHERE schemaname = 'public';
                 EXECUTE 'TRUNCATE ' || t || ' RESTART IDENTITY CASCADE';
             END $$;
             INSERT INTO public.authority_state (id, revision) VALUES (1, 0);
             INSERT INTO public.invoice_counters (series, next_no) VALUES ('sale', 1);",
        )
        .expect("reset");
    let mut shop = fixture().unwrap();
    seed_purchasing(&mut shop).unwrap();
    pg_authority::seed_shop(&mut client, &LocalAuthority::new(shop, directory()));
    let inner = RestAuthority::new(&url, &env("ALM_REST_APIKEY").unwrap_or_default())
        .with_token(Role::Owner, &owner)
        .with_token(Role::Manager, &manager);
    Some(Rest {
        inner,
        _database: guard,
    })
}

impl SalesAuthority for Rest {
    fn submit(
        &mut self,
        role: Role,
        request: &RequestId,
        intent: &Intent,
    ) -> Result<Outcome, AuthorityError> {
        self.inner.submit(role, request, intent)
    }

    fn status(&self, role: Role, request: &RequestId) -> Result<Option<Outcome>, AuthorityError> {
        self.inner.status(role, request)
    }

    fn lookup(
        &self,
        role: Role,
        request: &RequestId,
        intent: &Intent,
    ) -> Result<Lookup, AuthorityError> {
        self.inner.lookup(role, request, intent)
    }

    fn allocate_gst_number(&mut self, role: Role, bill_id: &str) -> Result<u64, AuthorityError> {
        self.inner.allocate_gst_number(role, bill_id)
    }

    fn pull(
        &self,
        role: Role,
        since: Option<PullSince>,
    ) -> Result<ProjectionBatch, AuthorityError> {
        self.inner.pull(role, since)
    }
}

conformance_tests!(
    rest(),
    ignore = "requires disposable Postgres and PostgREST"
);
legacy_conformance_tests!(
    rest(),
    ignore = "requires disposable Postgres and PostgREST"
);

/// Through REST a Manager is denied every command, and its pull response (the raw body) holds
/// only the catalog and customer names: no cost, buy-rate, FIFO, margin, profit, quote, stock,
/// balance or contact field.
#[test]
#[ignore = "requires disposable Postgres and PostgREST"]
fn manager_posts_and_receives_no_owner_fields() {
    let Some(mut a) = rest() else { return };
    let w = conformance::world(&a);
    // DEC-034: a Manager posts and looks up its own request; Owner-only commands and the
    // Owner's requests stay denied.
    let sale = conformance::sale(&w, 161, 1, w.sell);
    let request = RequestId::new("rest-manager-1").unwrap();
    let posted = a.submit(Role::Manager, &request, &sale).unwrap();
    assert_eq!(
        a.lookup(Role::Manager, &request, &sale),
        Ok(alm_sync::Lookup::Committed(posted))
    );
    assert_eq!(
        a.submit(
            Role::Manager,
            &RequestId::new("rest-manager-2").unwrap(),
            &Intent::SetReorderDefault { level: 3 }
        ),
        Err(AuthorityError::Denied)
    );
    let owner_sale = conformance::sale(&w, 162, 1, w.sell);
    let owner_request = RequestId::new("rest-owner-1").unwrap();
    a.submit(Role::Owner, &owner_request, &owner_sale).unwrap();
    assert_eq!(
        a.lookup(Role::Manager, &owner_request, &owner_sale),
        Err(AuthorityError::Denied)
    );
    let body = a
        .inner
        .rpc(
            Role::Manager,
            "pull_projection",
            &json!({"p_checkpoint": null}),
        )
        .unwrap();
    let text = body.to_string().to_lowercase();
    for word in [
        "buy",
        "cost",
        "fifo",
        "margin",
        "profit",
        "lots",
        "stock_value",
        "quotes",
        "dev_state",
        "allocations",
        "activity",
        "7000",
        "3800",
    ] {
        assert!(
            !text.contains(word),
            "a Manager response carries {word}: {text}"
        );
    }
    assert_eq!(
        body["rows"].as_object().unwrap().keys().collect::<Vec<_>>(),
        ["catalog", "customer_names", "customers", "manager", "shop"]
    );
    for customer in body["rows"]["customer_names"].as_array().unwrap() {
        assert_eq!(
            customer.as_object().unwrap().keys().collect::<Vec<_>>(),
            ["id", "name"]
        );
    }
    let owner = a
        .inner
        .rpc(
            Role::Owner,
            "pull_projection",
            &json!({"p_checkpoint": null}),
        )
        .unwrap();
    assert!(owner["rows"]["owner"]["sale_costs"].is_array());
    // A token without a role claim is refused like a revoked account.
    let anonymous = RestAuthority::new(&env("ALM_REST_URL").unwrap(), "").with_token(
        Role::Owner,
        &jwt::mint(&env("ALM_JWT_SECRET").unwrap_or_default(), ""),
    );
    if env("ALM_JWT_SECRET").is_some() {
        assert_eq!(
            anonymous.pull(Role::Owner, None),
            Err(AuthorityError::Denied)
        );
    }
}

/// Two devices of one account (one Owner token, own device IDs) post their first draft (draft 1
/// on each) at the same moment from two threads: both commit with distinct invoices, and each
/// device's identical retry returns its own receipt.
#[test]
#[ignore = "requires disposable Postgres and PostgREST"]
fn two_devices_of_one_account_post_at_the_same_time() {
    let Some(a) = rest() else { return };
    let w = conformance::world(&a);
    let (owner, _) = tokens().unwrap();
    let url = env("ALM_REST_URL").unwrap();
    let post = |device: &str| {
        let mut client = RestAuthority::new(&url, &env("ALM_REST_APIKEY").unwrap_or_default())
            .with_token(Role::Owner, &owner)
            .with_device(device);
        let request = RequestId::new(&format!(
            "{}-1",
            alm_sync::request_prefix("rest-shop", device)
        ))
        .unwrap();
        // Each device's first draft: numbered 1 on both, told apart by the device's origin.
        let origin = alm_sync::request_prefix("rest-shop", device);
        let draft = alm_core::DraftId::scoped(&origin, 1).unwrap();
        let intent = conformance::draft_sale(&w, draft, 1, w.sell);
        let first = client.submit(Role::Owner, &request, &intent);
        let retry = client.submit(Role::Owner, &request, &intent);
        (first, retry)
    };
    let barrier = std::sync::Barrier::new(2);
    let (one, two) = std::thread::scope(|scope| {
        let one = scope.spawn(|| {
            barrier.wait();
            post("dev-00000000000000c1")
        });
        let two = scope.spawn(|| {
            barrier.wait();
            post("dev-00000000000000d2")
        });
        (one.join().unwrap(), two.join().unwrap())
    });
    let (Ok(Outcome::Sale(a1)), Ok(Outcome::Sale(b1))) = (&one.0, &two.0) else {
        panic!("both devices post: {one:?} {two:?}")
    };
    assert_ne!(a1.invoice, b1.invoice);
    assert_eq!(one.1, one.0, "identical retry, original receipt");
    assert_eq!(two.1, two.0, "identical retry, original receipt");
    let book = a.pull(Role::Owner, None).unwrap().snapshot.unwrap();
    let activity = book.owner.unwrap().book.activity;
    let devices: Vec<_> = activity.iter().map(|row| row.device.clone()).collect();
    // The account is the token's subject, not the account named in the request IDs.
    if env("ALM_JWT_OWNER").is_none() {
        assert!(
            activity.iter().all(|row| row.account == "alm-test-owner"),
            "{activity:?}"
        );
    }
    assert!(
        devices.contains(&"dev-00000000000000c1".to_owned()),
        "{devices:?}"
    );
    assert!(
        devices.contains(&"dev-00000000000000d2".to_owned()),
        "{devices:?}"
    );
}

/// Leaves the database reset and seeded with the app's shop, for the app's opt-in REST end to
/// end test. Runs only with `ALM_RESET_ONLY` set.
#[test]
#[ignore = "requires disposable Postgres and PostgREST; run separately with ALM_RESET_ONLY"]
fn reset_and_seed_for_the_app() {
    assert_eq!(
        env("ALM_RESET_ONLY").as_deref(),
        Some("1"),
        "explicitly select fixture reset"
    );
    assert!(
        rest().is_some(),
        "ALM_REST_URL, ALM_PG_URL and tokens are needed"
    );
}
