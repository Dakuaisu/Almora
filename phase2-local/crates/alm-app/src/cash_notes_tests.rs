//! Cash Book notes (HTML editExpense L8545-8566, VIEWS.expenses L8466-8470): the note beside
//! Goods Purchase and Misc Expense is saved with the day and shown with its amount.
use crate::Trial;
use crate::billing_tests::day;
use crate::screen_tests::{Root, entry};

#[test]
fn notes_are_saved_with_the_day_and_shown_beside_their_amounts() {
    let root = Root::new("cash-notes");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.cash_form = Some((
        alm_core::confirmation::manual_cashbook::ManualCashBookDraft::new(
            Some(day()),
            alm_core::confirmation::manual_cashbook::CashBookAmounts::ZERO,
        ),
        None,
    ));
    let html = trial.render("expenses").unwrap();
    assert!(html.contains(r#"<label>Goods Purchase — note <input class="inp" id="cash-goods-note" name="goods_note" value="" placeholder="e.g. Water Sure" autocomplete="off"></label>"#), "{html}");
    assert!(html.contains(r#"<label>Misc Expense — note <input class="inp" id="cash-misc-note" name="misc_note" value="" placeholder="e.g. Polythene" autocomplete="off"></label>"#));
    let mut form = entry("", "2025-04-30", "100", "save");
    form.goods = "500".into();
    form.goods_note = " Water Sure ".into();
    trial.cash_entry(form).unwrap();
    let html = trial.render("expenses").unwrap();
    // `goodsDesc ? goodsDesc + " " + moneyR(goodsAmt) : ""`: Misc has no note, so no amount.
    assert!(
        html.contains(r#"<td class="muted">Water Sure ₹500</td><td class="muted"></td>"#),
        "{html}"
    );
    let id = trial.posted.cashbook().rows(alm_core::Role::Owner).unwrap()[0]
        .id
        .value();
    trial.cash_edit_for_test(id);
    assert!(
        trial
            .render("expenses")
            .unwrap()
            .contains(r#"name="goods_note" value="Water Sure""#)
    );
    drop(trial);
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    assert!(
        trial
            .render("expenses")
            .unwrap()
            .contains("Water Sure ₹500")
    );
    // A Manager closes today with a note too (DEC-034).
    trial.set_owner(false).unwrap();
    trial.cash_form = Some((
        alm_core::confirmation::manual_cashbook::ManualCashBookDraft::new(
            Some(day()),
            alm_core::confirmation::manual_cashbook::CashBookAmounts::ZERO,
        ),
        None,
    ));
    trial.cash_notes = Default::default();
    assert!(
        trial
            .render("expenses")
            .unwrap()
            .contains(r#"name="goods_note""#)
    );
}

/// L8666-8676: Delete asks in a dialog; Cancel goes back to the form with what was typed in it,
/// which still counts as not saved.
#[test]
fn deleting_a_day_asks_in_a_dialog_and_cancel_keeps_what_was_typed() {
    use crate::counter_dashboard_tests::{cmd, dialog};
    let root = Root::new("cash-delete");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.cash_new().unwrap();
    let mut form = entry("", "2025-04-30", "100", "save");
    form.goods = "500".into();
    form.goods_note = "Water Sure".into();
    trial.cash_entry(form).unwrap();
    let days = |trial: &Trial| {
        let rows = trial.authority.cashbook().rows(alm_core::Role::Owner);
        rows.unwrap().len()
    };
    let id = trial.posted.cashbook().rows(alm_core::Role::Owner).unwrap()[0]
        .id
        .value();
    trial.cash_edit_for_test(id);
    let html = trial.render("expenses").unwrap();
    let open = dialog(&html);
    assert!(open.contains(r#"data-guard="cash_entry">"#), "{open}");
    assert!(
        open.contains(
            r#"type="submit" name="intent" value="delete" formnovalidate>Delete</button>"#
        ),
        "{open}"
    );
    assert!(!open.contains("<details"), "{open}");

    let typed = || {
        let mut form = entry(&id.to_string(), "2025-04-30", "250", "delete");
        form.misc_note = "Polythene".into();
        form
    };
    trial.cash_entry(typed()).unwrap();
    assert_eq!(days(&trial), 1, "only asked");
    let html = trial.render("expenses").unwrap();
    let question = dialog(&html);
    let yes = format!(r#"data-action="cash_delete" data-id="{id}">Yes, continue</button>"#);
    assert!(
        question.contains("⚠️ Delete this entry?") && question.contains(&yes),
        "{question}"
    );
    let state = std::sync::Mutex::new(trial);
    let html = crate::cashbook::cash_delete_close(cmd(&state, "cash_delete_close")).unwrap();
    let back = dialog(&html);
    for part in [
        r#"data-guard="cash_entry" data-dirty>"#,
        r#"name="cash" inputmode="decimal" value="250.00""#,
        r#"name="misc_note" value="Polythene""#,
    ] {
        assert!(back.contains(part), "{part}: {back}");
    }
    let mut trial = state.into_inner().unwrap();
    // An amount that cannot be read is no reason to keep the day.
    let mut form = typed();
    form.cash = "2o".into();
    trial.cash_entry(form).unwrap();
    trial.cash_delete(id).unwrap();
    assert_eq!(days(&trial), 0);
    assert_eq!(dialog(&trial.render("expenses").unwrap()), "");
    trial.set_owner(false).unwrap();
    assert!(trial.cash_entry(typed()).is_err(), "the Owner's (DEC-034)");
    assert!(trial.cash_delete(id).is_err());
}
