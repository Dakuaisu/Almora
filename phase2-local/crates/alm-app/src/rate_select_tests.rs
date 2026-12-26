//! The Rate List picker (HTML VIEWS.ratelist L11295-11465): All Brands, ✓ Select shown and
//! ✕ Clear shown with the count line, and each brand's Select all / Clear all.
use alm_core::Role;

use crate::Trial;
use crate::billing_tests::day;
use crate::screen_tests::Root;

#[test]
fn select_and_clear_shown_and_per_brand_follow_the_filter_and_search() {
    let root = Root::new("rate-select");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let html = trial.render("ratelist").unwrap();
    let (ticked, total) = trial
        .posted
        .rate_list_count(Role::Owner, &mut trial.rates)
        .unwrap();
    for part in [
        r#"<button class="pill on" type="button" data-action="rate_brand" data-q="">All Brands</button>"#,
        r#"<button class="btn sm" type="button" data-action="rate_shown" data-q="on">✓ Select shown</button>"#,
        r#"<button class="btn sm" type="button" data-action="rate_shown" data-q="off">✕ Clear shown</button>"#,
    ] {
        assert!(html.contains(part), "{part}\n{html}");
    }
    assert!(html.contains(&format!("</span> of {total} selected")));
    // Clear shown with a search clears only what it shows.
    trial.rates.query = "lime".into();
    trial
        .posted
        .rate_list_select_shown(Role::Owner, &mut trial.rates, false)
        .unwrap();
    let after = trial
        .posted
        .rate_list_count(Role::Owner, &mut trial.rates)
        .unwrap();
    assert_eq!(after, (ticked - 1, total), "the Lime only");
    let html = trial.render("ratelist").unwrap();
    assert!(html.contains(r#"aria-pressed="false" aria-label="Tick Synthetic Lime">☐</button>"#));
    assert!(html.contains(">Select all</button>"), "{html}");
    trial
        .posted
        .rate_list_select_shown(Role::Owner, &mut trial.rates, true)
        .unwrap();
    assert_eq!(
        trial
            .posted
            .rate_list_count(Role::Owner, &mut trial.rates)
            .unwrap(),
        (ticked, total)
    );
    trial.rates.query.clear();
    // A brand's Clear all, then None ticked: the count turns red.
    let brands: Vec<_> = trial
        .posted
        .rate_list_rows(Role::Owner, &mut trial.rates)
        .unwrap()
        .into_iter()
        .map(|r| r.brand)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    for brand in &brands {
        trial
            .posted
            .rate_list_group_toggle(Role::Owner, &mut trial.rates, brand)
            .unwrap();
    }
    let html = trial.render("ratelist").unwrap();
    assert!(html.contains(&format!(
        r#"<span class="neg">0</span> of {total} selected"#
    )));
    // A Manager shares the Rate List (DEC-034).
    trial.set_owner(false).unwrap();
    assert!(trial.render("ratelist").unwrap().contains("✓ Select shown"));
}
