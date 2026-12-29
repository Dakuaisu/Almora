//! The Rate List picker (HTML VIEWS.ratelist L11295-11465): All Brands, ✓ Select shown and
//! ✕ Clear shown with the count line, and each brand's Select all / Clear all.
use alm_core::Role;

use crate::Trial;
use crate::billing_tests::day;
use crate::screen_tests::Root;

/// `renderPreview` (L11475-11493): under the picker the list as it is printed, by the ticks alone.
#[test]
fn the_list_to_print_is_shown_under_the_picker_and_follows_each_tick() {
    let root = Root::new("rate-preview");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let shown = |html: &str| {
        let (_, card) = html.split_once(r#"<div class="card" id="rlmount">"#)?;
        Some(card.to_owned())
    };
    let printed = trial.render("rateprint").unwrap();
    let (_, printed) = printed.split_once(r#"data-paper="plain">"#).unwrap();
    let html = trial.render("ratelist").unwrap();
    assert_eq!(shown(&html).unwrap(), printed, "the list that is printed");
    // Neither the search nor a brand changes what is ticked.
    trial.rates.query = "soda".into();
    assert_eq!(shown(&trial.render("ratelist").unwrap()).unwrap(), printed);
    trial.rates.query.clear();
    let tick = |trial, id: &str| {
        let state = std::sync::Mutex::new(trial);
        let html = crate::commands::rate_toggle(
            crate::ipc::State::for_test(&state, "rate_toggle").unwrap(),
            serde_json::from_value(serde_json::json!(id)).unwrap(),
        )
        .unwrap();
        (state.into_inner().unwrap(), html)
    };
    let (trial, html) = tick(trial, "2");
    let card = shown(&html).unwrap();
    assert!(card.contains("Synthetic Lime") && !card.contains("Synthetic Soda"));
    let (mut trial, html) = tick(trial, "1");
    assert!(shown(&html).is_none(), "{html}");
    assert!(html.ends_with(r#"<div class="card"><div class="empty"><div class="big">🏷️</div>Nothing selected — tick some items above to build the rate list.</div></div>"#), "{html}");
    assert!(html.contains(r#"<div id="rate-picker""#));
    assert_eq!(
        trial.render("rateprint"),
        Err("Tick at least one item first".to_owned())
    );
}

/// `renderPicker` (L11437-11444) puts the list's scroll back after a tick. The page keeps the place
/// of a list drawn again under the same name; a new search is another name.
#[test]
fn the_picker_keeps_its_name_at_a_tick_and_changes_it_with_the_search() {
    use crate::counter_dashboard_tests::cmd;
    use serde_json::{from_value, json};
    let root = Root::new("rate-place");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let name = |html: &str| {
        let (_, picker) = html.split_once(r#"<div id="rate-picker""#).unwrap();
        let (_, name) = picker[..picker.find('>').unwrap()]
            .split_once(r#" data-list=""#)
            .expect("the picker has a name");
        name.split('"').next().unwrap().to_owned()
    };
    assert_eq!(name(&trial.render("ratelist").unwrap()), "");
    let brand = trial
        .posted
        .rate_list_rows(Role::Owner, &mut trial.rates)
        .unwrap()
        .remove(0)
        .brand;
    let state = std::sync::Mutex::new(trial);
    let terms = |q: &str| from_value(json!({ "q": q })).unwrap();
    let presses = |state: &crate::AppState| {
        [
            crate::commands::rate_toggle(
                cmd(state, "rate_toggle"),
                from_value(json!("1")).unwrap(),
            ),
            crate::commands::rate_group(cmd(state, "rate_group"), brand.clone()),
            crate::commands::rate_brand(cmd(state, "rate_brand"), brand.clone()),
            crate::commands::rate_shown(cmd(state, "rate_shown"), "off".into()),
        ]
        .map(|html| name(&html.unwrap()))
    };
    assert_eq!(presses(&state), [""; 4]);
    let typed = crate::commands::rate_search_live(cmd(&state, "rate_search_live"), terms("li\"m"));
    assert_eq!(name(&typed.unwrap()), "li&quot;m");
    let searched = crate::commands::rate_search(cmd(&state, "rate_search"), terms("lime"));
    assert_eq!(name(&searched.unwrap()), "lime");
    assert_eq!(presses(&state), ["lime"; 4]);
}

/// L11312-11321: without a product there is nothing to pick from.
#[test]
fn a_shop_without_products_is_told_where_to_add_them() {
    let shop = crate::device::Posted::empty().unwrap();
    let html = crate::views::ratelist_screen(
        &shop,
        Role::Manager,
        &mut Default::default(),
        ("", "", ""),
        day(),
    );
    assert_eq!(
        html.unwrap(),
        r#"<div class="card"><div class="empty"><div class="big">🏷️</div>No products yet — add some in Products first.</div></div>"#
    );
}

/// L11524-11542: one press on the list's own screen prints it, and Save PDF says what to choose.
#[test]
fn print_and_save_pdf_are_one_press_on_the_rate_list() {
    let root = Root::new("rate-print");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let html = trial.render("ratelist").unwrap();
    for button in [
        r#"<button type="button" class="btn" data-action="print" data-tab="rateprint" data-title="Rate List">🖨️ Print</button>"#,
        r#"<button type="button" class="btn" data-action="print" data-tab="rateprint" data-title="Rate List" data-said="In the dialog, choose 'Save as PDF'">📄 Save PDF</button>"#,
    ] {
        assert!(html.contains(button), "{button}\n{html}");
    }
    let page = trial.render("rateprint").unwrap();
    assert!(page.contains(r#"data-action="screen" data-tab="ratelist">Close</button>"#));
}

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
