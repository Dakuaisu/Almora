use crate::Trial;
use crate::billing_tests::day;
use crate::commands::{self, ReportDate};
use crate::ipc::State;
use crate::screen_tests::Root;
use std::sync::Mutex;

use alm_core::confirmation::ConfirmationFixture;
use alm_core::{ProductId, Role};

#[path = "report_movement_fixture.rs"]
mod fixture;
use fixture::movement_fixture;

fn action(state: &crate::AppState, q: &str) -> Result<String, String> {
    commands::reports_movement(
        State::for_test(state, "reports_movement").unwrap(),
        q.into(),
    )
}

fn select_date(state: &crate::AppState, date: &str) -> Result<String, String> {
    commands::reports_date(
        State::for_test(state, "reports_date").unwrap(),
        ReportDate { date: date.into() },
    )
}

#[test]
fn owner_reports_offer_movement_and_dated_register_controls() {
    assert!(std::env::var_os("ALM_HOSTED_REST").is_none());
    let root = Root::new("report-movement-controls");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();

    let html = trial.render("reports").unwrap();

    assert!(html.contains("Monthly Movement"), "{html}");
    assert!(html.contains("Daily Movement"), "{html}");
    assert!(html.contains("Movement Register"), "{html}");
    assert!(html.contains("data-action=\"reports_movement\""), "{html}");
}

#[test]
fn reports_render_exact_daily_monthly_and_dated_movements_through_commands() {
    assert!(std::env::var_os("ALM_HOSTED_REST").is_none());
    let root = Root::new("report-movement-render");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    *trial.authority.fixture_mut() = movement_fixture();
    trial.render("reports").unwrap();
    let state = Mutex::new(trial);

    let daily = action(&state, "daily").unwrap();
    assert!(
        daily.contains("<caption>Daily Movement — 30-Apr-2025</caption>")
            && daily.contains("<th scope=\"col\">Item</th>"),
        "{daily}"
    );
    assert!(
        daily.contains("Daily Movement") && daily.contains("value=\"2025-04-30\""),
        "{daily}"
    );
    assert!(daily.contains("<td>Synthetic Lime</td><td class=\"num\">24 + 5pc</td><td class=\"num pos\">+0 + 3pc</td><td class=\"num neg\">−0 + 2pc</td><td class=\"num\">0</td><td class=\"num\"><b>25</b></td>"), "{daily}");

    let monthly = action(&state, "monthly").unwrap();
    assert!(
        monthly.contains("<caption>Monthly Movement — Apr 25</caption>"),
        "{monthly}"
    );
    assert!(
        monthly.contains("type=\"month\"") && monthly.contains("value=\"2025-04\""),
        "{monthly}"
    );
    assert!(monthly.contains("TOTAL (pkt)</b></td><td class=\"num\">45</td><td class=\"num\">0.5</td><td class=\"num\">0.58</td>"), "{monthly}");
    let previous = action(&state, "prev").unwrap();
    assert!(previous.contains("value=\"2025-03\""), "{previous}");
    let current = action(&state, "today").unwrap();
    assert!(current.contains("value=\"2025-04\""), "{current}");

    let register = action(&state, "register").unwrap();
    assert!(
        register.contains("Movement Register")
            && !register.contains("<th scope=\"col\" class=\"num\">Adjustment</th>"),
        "{register}"
    );
    let next = action(&state, "next").unwrap();
    assert!(next.contains("value=\"2025-05-01\""), "{next}");
    assert!(next.contains("<td>Synthetic Lime</td><td class=\"num\">25</td><td class=\"num pos\">—</td><td class=\"num neg\">−1</td><td class=\"num\"><b>24</b></td>"), "{next}");
    assert!(select_date(&state, "2025-02-30").is_err());
    let unchanged = action(&state, "prev").unwrap();
    assert!(unchanged.contains("value=\"2025-04-30\""), "{unchanged}");
    let selected = select_date(&state, "2025-04-29").unwrap();
    assert!(selected.contains("value=\"2025-04-29\""), "{selected}");
}

/// A date picked is answered at once (L11158), by the movements alone: the box stays as typed.
#[test]
fn a_picked_date_draws_its_movements_without_a_button() {
    let root = Root::new("report-movement-picked");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    *trial.authority.fixture_mut() = movement_fixture();
    trial.render("reports").unwrap();
    let state = Mutex::new(trial);
    let page = action(&state, "register").unwrap();
    assert!(page.contains(r#"<form class="row" data-action="reports_date" data-payload="terms" data-live="reports_date_live" data-target="reports-movement" data-flush><button type="submit" disabled hidden aria-hidden="true" tabindex="-1"></button><label>Date <input id="reports-date" class="inp" type="date" name="date" value="2025-04-30" required></label></form>"#), "{page}");
    assert!(!page.contains(">Show</button>"), "{page}");
    let pick = |date: &str| {
        commands::reports_date_live(
            State::for_test(&state, "reports_date_live").unwrap(),
            ReportDate { date: date.into() },
        )
    };
    let picked = pick("2025-05-01").unwrap();
    assert!(
        picked.starts_with(r#"<div id="reports-movement">"#) && picked.ends_with("</div>"),
        "{picked}"
    );
    assert!(!picked.contains("data-live") && !picked.contains("screen-nav"));
    assert!(picked.contains("<caption>Movement Register — 01-May-2025</caption>"));
    assert_eq!(pick("2025-02-30"), Err("Pick a valid date.".to_owned()));
    // What was picked is the page's date, also when the page is drawn again.
    let page = state.lock().unwrap().draw("reports").unwrap();
    assert!(
        page.contains(r#"value="2025-05-01""#) && page.contains(&picked),
        "{page}"
    );
    // A month as well.
    action(&state, "monthly").unwrap();
    let month = pick("2025-04").unwrap();
    assert!(
        month.contains("<caption>Monthly Movement — Apr 25</caption>"),
        "{month}"
    );
}

#[test]
fn manager_cannot_open_or_invoke_movement_reports() {
    assert!(std::env::var_os("ALM_HOSTED_REST").is_none());
    let root = Root::new("report-movement-manager");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    *trial.authority.fixture_mut() = movement_fixture();
    trial.set_owner(false).unwrap();
    let html = trial.render("reports").unwrap();
    assert!(
        !html.contains("Daily Movement") && !html.contains("Synthetic Lime"),
        "{html}"
    );
    let state = Mutex::new(trial);
    assert!(action(&state, "register").is_err());
    assert!(select_date(&state, "2025-04-30").is_err());
}

#[test]
fn missing_historical_snapshot_is_visible_and_does_not_disable_other_dates() {
    assert!(std::env::var_os("ALM_HOSTED_REST").is_none());
    let fixture = movement_fixture();
    let book = fixture
        .owner_book(Role::Owner, &Default::default())
        .unwrap();
    let mut encoded = alm_core::projection::book::to_json(&book);
    encoded["purchasing"]["orders"][0]["lines"][0]["receipts"][0]
        .as_array_mut()
        .unwrap()
        .truncate(3);
    let book = alm_core::projection::book::from_json(&encoded).unwrap();
    let (fixture, _) = ConfirmationFixture::from_owner_book(&book).unwrap();
    let root = Root::new("report-movement-missing-history");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    *trial.authority.fixture_mut() = fixture;
    trial.render("reports").unwrap();
    let state = Mutex::new(trial);

    let unavailable = action(&state, "daily").unwrap();
    assert!(
        unavailable.contains("role=\"alert\"")
            && unavailable.contains("lack exact piece or pack history"),
        "{unavailable}"
    );
    let earlier = select_date(&state, "2025-04-29").unwrap();
    assert!(
        earlier.contains("<td>Synthetic Lime</td>")
            && !earlier.contains("lack exact piece or pack history"),
        "{earlier}"
    );
}

#[test]
fn movement_controls_survive_unknown_profit_cost_and_escape_item_names() {
    assert!(std::env::var_os("ALM_HOSTED_REST").is_none());
    let fixture = movement_fixture();
    let mut book = fixture
        .owner_book(Role::Owner, &Default::default())
        .unwrap();
    book.sales[0].cost = None;
    let (mut fixture, _) = ConfirmationFixture::from_owner_book(&book).unwrap();
    let mut entry = fixture
        .open_product_entry(Role::Owner, ProductId::new(1))
        .unwrap();
    entry.item = "<script>item</script>".into();
    fixture.save_product_entry(Role::Owner, &entry).unwrap();
    let root = Root::new("report-movement-unknown-cost");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    *trial.authority.fixture_mut() = fixture;
    let overview = trial.render("reports").unwrap();
    assert!(
        overview.contains("data-action=\"reports_movement\"")
            && overview.contains("role=\"alert\""),
        "{overview}"
    );
    let state = Mutex::new(trial);

    let movement = action(&state, "register").unwrap();

    assert!(
        movement.contains("&lt;script&gt;item&lt;/script&gt;"),
        "{movement}"
    );
    assert!(!movement.contains("<script>item</script>"), "{movement}");
}

#[test]
fn movement_date_controls_handle_leap_days_and_supported_year_limits() {
    assert!(std::env::var_os("ALM_HOSTED_REST").is_none());
    let root = Root::new("report-movement-dates");
    let trial = Trial::open(&root.0, Some(day())).unwrap();
    let state = Mutex::new(trial);

    action(&state, "monthly").unwrap();
    let february = select_date(&state, "2024-02").unwrap();
    assert!(february.contains("value=\"2024-02\""), "{february}");
    let march = action(&state, "next").unwrap();
    assert!(march.contains("value=\"2024-03\""), "{march}");
    action(&state, "register").unwrap();
    select_date(&state, "2024-02-29").unwrap();
    let next = action(&state, "next").unwrap();
    assert!(next.contains("value=\"2024-03-01\""), "{next}");
    let previous = action(&state, "prev").unwrap();
    assert!(previous.contains("value=\"2024-02-29\""), "{previous}");
    select_date(&state, "0001-01-01").unwrap();
    assert!(action(&state, "prev").is_err());
    select_date(&state, "9999-12-31").unwrap();
    assert!(action(&state, "next").is_err());
}

#[test]
fn empty_movement_report_shows_an_empty_state_and_zero_totals() {
    assert!(std::env::var_os("ALM_HOSTED_REST").is_none());
    let root = Root::new("report-movement-empty");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    *trial.authority.fixture_mut() =
        ConfirmationFixture::new(ProductId::new(1), 0, alm_core::Money::from_minor_units(0))
            .unwrap();
    trial.render("reports").unwrap();
    let state = Mutex::new(trial);

    let html = action(&state, "daily").unwrap();

    assert!(html.contains("No movement in this period"), "{html}");
    assert!(
        html.contains("TOTAL (pkt)</b></td><td class=\"num\">0</td><td class=\"num\">0</td>"),
        "{html}"
    );
}
