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
