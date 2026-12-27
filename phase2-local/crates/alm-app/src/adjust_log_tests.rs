//! Stock's Adjust Log (HTML `showAdjustLog` L8266-8303): every count correction, newest first,
//! with its change, reason and note; the Owner's alone.
use alm_core::{ProductId, Role};

use crate::Trial;
use crate::billing_tests::day;
use crate::screen_tests::Root;

fn count(trial: &mut Trial, product: u64, counted: &str, reason: &str, note: &str) {
    let open = trial
        .posted
        .open_physical_count(Role::Owner, ProductId::new(product))
        .unwrap();
    trial
        .stock_count(&crate::stock::Count {
            product: product.to_string(),
            on_hand: open.on_hand.to_string(),
            on_hand_pieces: open.on_hand_pieces.to_string(),
            pack: open.pack.to_string(),
            counted: counted.into(),
            loose: "0".into(),
            fridge: String::new(),
            reason: reason.into(),
            note: note.into(),
        })
        .unwrap();
}

#[test]
fn the_adjust_log_lists_every_correction_newest_first_for_the_owner() {
    let root = Root::new("adjust-log");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let html = trial.render("stock").unwrap();
    assert!(html.contains(
        r#"<button type="button" class="btn" data-action="stock_log">🧾 Adjust Log</button>"#
    ));
    trial.stock.log = true;
    let html = trial.render("stock").unwrap();
    assert!(html.contains(r#"aria-label="Adjustment Log""#));
    assert!(html.contains("Every physical-count correction, newest first. This history is permanent — it never merges or disappears."));
    assert!(html.contains(r#"<th>Date</th><th>Item</th><th class="num">±Pkt</th><th class="num">Change</th><th>Reason</th><th>Note</th>"#));
    assert!(html.contains("No adjustments yet"));

    count(&mut trial, 2, "38", "damage", "two leaked");
    count(&mut trial, 2, "41", "count", "");
    let html = trial.render("stock").unwrap();
    let first = html
        .find(r#"<td>30-Apr-2025</td><td>Synthetic Soda</td><td class="num pos">+3</td><td class="num muted">38 → 41</td><td>Count correction</td><td class="muted"></td>"#)
        .unwrap_or_else(|| panic!("{html}"));
    let second = html
        .find(r#"<td>30-Apr-2025</td><td>Synthetic Soda</td><td class="num neg">-2</td><td class="num muted">40 → 38</td><td>Damage / leakage</td><td class="muted">two leaked</td>"#)
        .unwrap();
    assert!(first < second, "newest first");
    // Kept after a restart; closing hides it.
    drop(trial);
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.stock.log = true;
    assert!(trial.render("stock").unwrap().contains("two leaked"));
    trial.stock.log = false;
    assert!(!trial.render("stock").unwrap().contains("Adjustment Log"));

    // DEC-034: a Manager counts stock but has no count history.
    trial.set_owner(false).unwrap();
    trial.stock.log = true;
    let html = trial.render("stock").unwrap();
    assert!(!html.contains("stock_log") && !html.contains("Adjustment Log"));
    let gate = crate::session_policy::classify("stock_log").unwrap();
    let crate::session_policy::Access::Gate(capability) = gate else {
        panic!()
    };
    assert!(!alm_core::permissions::allows(Role::Manager, capability));
}

/// Item 12: ±Pkt and Change are `fmtN` packets (L8269-8275): 15 pieces lost from 6-packs are
/// -2.5, not "-3 + 3pc", which reads as a bigger loss.
#[test]
fn the_adjust_log_writes_packets_as_the_html_does() {
    let root = Root::new("adjust-log-packets");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let six = crate::products_pack_tests::sell_four_pieces_of_a_new_pack(&mut trial, "6");
    let open = trial.posted.open_physical_count(Role::Owner, six).unwrap();
    assert_eq!((open.on_hand_pieces, open.pack), (26, 6));
    trial
        .stock_count(&crate::stock::Count {
            product: six.value().to_string(),
            on_hand: open.on_hand.to_string(),
            on_hand_pieces: open.on_hand_pieces.to_string(),
            pack: open.pack.to_string(),
            counted: "1".into(),
            loose: "5".into(),
            fridge: String::new(),
            reason: "damage".into(),
            note: String::new(),
        })
        .unwrap();
    trial.stock.log = true;
    let html = trial.render("stock").unwrap();
    assert!(
        html.contains(r#"<td>Synthetic Six Pack</td><td class="num neg">-2.5</td><td class="num muted">4.33 → 1.83</td>"#),
        "{html}"
    );
}

/// D5 (L8266): within a day the last saved comes first, across products.
#[test]
fn the_adjust_log_lists_a_days_last_saved_count_first_across_products() {
    let root = Root::new("adjust-log-order");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    count(&mut trial, 1, "49", "count", "");
    count(&mut trial, 2, "38", "count", "");
    count(&mut trial, 2, "41", "count", "");
    trial.stock.log = true;
    let html = trial.render("stock").unwrap();
    let at = |row: &str| html.find(row).unwrap_or_else(|| panic!("{row}: {html}"));
    let lime = at(
        r#"<td>Synthetic Lime</td><td class="num neg">-1</td><td class="num muted">50 → 49</td>"#,
    );
    let soda = at(
        r#"<td>Synthetic Soda</td><td class="num neg">-2</td><td class="num muted">40 → 38</td>"#,
    );
    let again = at(
        r#"<td>Synthetic Soda</td><td class="num pos">+3</td><td class="num muted">38 → 41</td>"#,
    );
    assert!(again < soda && soda < lime, "{html}");
}
