//! Scale (development evidence, synthetic data only): a shop of 500 products, 1,000 customers
//! and 20,000 posted bills (one in ten mixes a crate row with its items) is posted through the
//! LocalAuthority, pulled in full, and the Sales, Customers, Stock and Dashboard screens are
//! rendered from it. Each step's time is printed and must stay within 5x the time recorded on
//! the development machine (`BASELINE_MS`, debug build); `ALM_SKIP_PERF` skips that assertion.
use std::time::Instant;

use alm_core::Role;
use alm_sync::{LocalAuthority, RequestId, SalesAuthority};

use crate::screen_tests::Root;

#[path = "../../alm-sync/tests/scale/shop.rs"]
mod shop;

/// Milliseconds recorded on the development machine (debug build), per step.
const BASELINE_MS: &[(&str, u128)] = &[
    ("post 20000 bills", 8_217),
    ("pull", 4_995),
    ("render sales", 3_337),
    ("render customers", 2_682),
    ("render stock", 2_839),
    ("render dashboard", 6_437),
    ("owner customer search", 20),
    ("manager bill_live", 20),
    ("manager customer search", 20),
];

fn check(step: &str, started: Instant) {
    let ms = started.elapsed().as_millis();
    eprintln!("scale: {step} {ms} ms");
    if std::env::var_os("ALM_SKIP_PERF").is_some() {
        return;
    }
    let base = BASELINE_MS
        .iter()
        .find(|(s, _)| *s == step)
        .map_or(0, |(_, ms)| *ms);
    assert!(
        ms <= (base * 5).max(50),
        "{step}: {ms} ms is over 5x the recorded {base} ms"
    );
}

#[test]
fn a_shop_of_twenty_thousand_bills_posts_pulls_and_renders_within_its_recorded_times() {
    let (shop, book) = shop::shop();
    let mut authority = LocalAuthority::new(shop, book.clone()).with_clock(|| 1_700_000_000_000);
    let snapshot = authority.pull(Role::Owner, None).unwrap().snapshot.unwrap();

    let started = Instant::now();
    for bill in 1..=shop::BILLS {
        let sale = shop::bill(bill, &book, &snapshot);
        authority
            .submit(
                Role::Owner,
                &RequestId::new(&format!("scale-{bill}")).unwrap(),
                &sale,
            )
            .unwrap();
    }
    check("post 20000 bills", started);

    let started = Instant::now();
    let batch = authority.pull(Role::Owner, None).unwrap();
    check("pull", started);
    assert_eq!(
        batch.snapshot.unwrap().sales.len(),
        usize::try_from(shop::BILLS).unwrap()
    );

    let root = Root::new("scale-render");
    let mut trial = crate::Trial::open(&root.0, Some(super::billing_tests::day())).unwrap();
    trial.authority = authority;
    trial.directory = book;
    trial.projection.clear().unwrap();
    trial.refresh().unwrap();
    for tab in ["sales", "customers", "stock", "dashboard"] {
        let started = Instant::now();
        let html = trial.render(tab).unwrap();
        check(&format!("render {tab}"), started);
        assert!(!html.contains("role=\"alert\""), "{tab} renders");
    }

    let started = Instant::now();
    let options = trial.bill_customer_search("");
    check("owner customer search", started);
    assert!(options.contains("data-fill"), "owner customer search");

    trial.set_owner(false).unwrap();
    trial.fresh_bill(&[]).unwrap();
    trial
        .bill_add(alm_core::ProductId::new(1), std::num::NonZeroU32::MIN)
        .unwrap();

    let started = Instant::now();
    let body = trial
        .bill_live(&crate::bill_entry::LineTerms::quantity("1", "2"))
        .unwrap();
    check("manager bill_live", started);
    assert!(body.contains('₹'), "manager bill_live");

    let started = Instant::now();
    let options = trial.bill_customer_search("");
    check("manager customer search", started);
    assert!(options.contains("data-fill"), "manager customer search");
}

/// Prints the device's part of a pull (read, apply, write, rebuild the view) after one more bill
/// and after one payment, for both roles, with the size of each answer: the lowest and the
/// middle of five rounds.
fn time_the_device(bills: u64) {
    use alm_core::projection::PulledRows;
    const ROUNDS: u64 = 5;
    let (shop, book) = shop::shop();
    let mut authority = LocalAuthority::new(shop, book.clone()).with_clock(|| 1_700_000_000_000);
    let snapshot = authority.pull(Role::Owner, None).unwrap().snapshot.unwrap();
    for bill in 1..=bills {
        let request = RequestId::new(&format!("scale-{bill}")).unwrap();
        authority
            .submit(Role::Owner, &request, &shop::bill(bill, &book, &snapshot))
            .unwrap();
    }
    let root = Root::new(&format!("scale-device-{bills}"));
    let mut trial = crate::Trial::open(&root.0, Some(super::billing_tests::day())).unwrap();
    trial.authority = authority;
    trial.directory = book.clone();
    trial.projection.clear().unwrap();
    let mut next = bills;
    for role in [Role::Owner, Role::Manager] {
        trial.set_owner(role == Role::Owner).unwrap();
        trial.refresh().unwrap();
        for step in ["bill", "payment"] {
            let (mut times, mut sizes) = (Vec::new(), Vec::new());
            for _ in 0..ROUNDS {
                next += 1;
                let intent = if step == "bill" {
                    shop::bill(next, &book, &snapshot)
                } else {
                    alm_sync::Intent::RecordReceipt {
                        customer: format!("scale-customer-{}", 10 + next % 900),
                        date: super::billing_tests::day(),
                        amount: alm_core::Money::from_minor_units(100),
                        online: false,
                        note: String::new(),
                    }
                };
                let request = RequestId::new(&format!("scale-{next}")).unwrap();
                trial
                    .authority
                    .submit(Role::Owner, &request, &intent)
                    .unwrap();
                let (since, as_of) = trial.projection.checkpoint().unwrap().unwrap();
                let batch = trial
                    .authority
                    .pull(role, Some(alm_sync::PullSince::new(since, as_of)))
                    .unwrap();
                let Some(PulledRows::Changes(delta)) = &batch.rows else {
                    panic!("changes only")
                };
                sizes.push(delta.to_string().len());
                let started = Instant::now();
                let done = trial.apply_pull_answer(role, Some(since), Ok(batch), None);
                times.push(started.elapsed().as_micros());
                assert!(matches!(
                    done,
                    crate::device::InitialPull::Done(crate::device::PullDone::Changed)
                ));
            }
            times.sort_unstable();
            sizes.sort_unstable();
            let middle = usize::try_from(ROUNDS).unwrap() / 2;
            eprintln!(
                "device: {bills} bills, {role:?}, one more {step}: {} ms (lowest {}), answer {} bytes",
                times[middle] / 1000,
                times[0] / 1000,
                sizes[middle]
            );
        }
    }
}

/// Prints how long a folder backup takes at 10,000 bills, and the longest time a page that asks
/// for the app all the while waits for it.
#[test]
#[ignore = "timing"]
fn a_page_does_not_wait_for_a_folder_backup_at_10000_bills() {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};
    let (shop, book) = shop::shop();
    let mut authority = LocalAuthority::new(shop, book.clone()).with_clock(|| 1_700_000_000_000);
    let snapshot = authority.pull(Role::Owner, None).unwrap().snapshot.unwrap();
    for bill in 1..=shop::BILLS / 2 {
        let request = RequestId::new(&format!("scale-{bill}")).unwrap();
        authority
            .submit(Role::Owner, &request, &shop::bill(bill, &book, &snapshot))
            .unwrap();
    }
    let (root, out) = (Root::new("scale-folder"), Root::new("scale-folder-out"));
    let mut trial = crate::Trial::open(&root.0, Some(super::billing_tests::day())).unwrap();
    trial.authority = authority;
    trial.directory = book;
    trial.projection.clear().unwrap();
    trial.refresh().unwrap();
    let chosen = root.0.join("backup-folder");
    std::fs::create_dir_all(&chosen).unwrap();
    std::fs::write(
        chosen.join(format!(
            "{}.txt",
            crate::backup::account_name(&trial.account)
        )),
        format!("folder\t{}\n", out.0.display()),
    )
    .unwrap();
    let started = Instant::now();
    trial.render("sales").unwrap();
    let alone = started.elapsed();

    let state = Mutex::new(trial);
    let written = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let page = scope.spawn(|| {
            let (mut longest, mut asked) = (std::time::Duration::ZERO, 0);
            while !written.load(Ordering::Relaxed) {
                let started = Instant::now();
                drop(state.lock().unwrap());
                longest = longest.max(started.elapsed());
                asked += 1;
                std::thread::sleep(std::time::Duration::from_micros(200));
            }
            (longest, asked)
        });
        let started = Instant::now();
        crate::folder_backup::look(&crate::ipc::State::for_backup(&state)).unwrap();
        let whole = started.elapsed();
        written.store(true, Ordering::Relaxed);
        let (longest, asked) = page.join().unwrap();
        let size = std::fs::metadata(out.0.join("ALM_data.json"))
            .unwrap()
            .len();
        eprintln!(
            "folder backup: 10000 bills, {size} bytes, {} ms; the page asked {asked} times and waited {} us at most",
            whole.as_millis(),
            longest.as_micros()
        );
    });

    std::thread::scope(|scope| {
        let source = state.lock().unwrap().backup_source().unwrap();
        let making = scope.spawn(move || {
            let started = Instant::now();
            source.make().unwrap();
            started.elapsed()
        });
        let started = Instant::now();
        state.lock().unwrap().render("sales").unwrap();
        let beside = started.elapsed();
        eprintln!(
            "folder backup: making the bytes {} ms; Sales drawn in {} ms alone, {} ms beside it",
            making.join().unwrap().as_millis(),
            alone.as_millis(),
            beside.as_millis()
        );
    });
}

#[test]
#[ignore = "timing, for a release build"]
fn the_device_s_part_of_a_pull_at_3000_bills() {
    time_the_device(3_000);
}

#[test]
#[ignore = "timing, for a release build"]
fn the_device_s_part_of_a_pull_at_10000_bills() {
    time_the_device(10_000);
}
