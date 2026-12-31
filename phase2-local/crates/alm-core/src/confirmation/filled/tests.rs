use serde_json::json;

use super::{FillError, FilledShop, ShopTotals, difference, records_in};
use crate::Role;
use crate::confirmation::demo_fixture::{directory, fixture};
use crate::confirmation::manual_cashbook::ManualCashBook;
use crate::projection::rows::{decode_rows, encode_rows};

#[test]
fn a_difference_is_named_by_its_first_place_and_computed_lists_are_no_difference() {
    let file = json!({"sales": [1], "owner": {"sale_costs": [2],
        "book": {"sales": [{"total": 5, "note": "a"}, {"total": 7}]}}, "stock": []});
    let mut held = file.clone();
    held.as_object_mut().unwrap().remove("sales");
    held["owner"]["sale_costs"] = json!([]);
    assert_eq!(difference(&file, &held), None);
    held["shop"] = json!({"saved": false});
    assert_eq!(difference(&file, &held), None, "a file without details");
    held["owner"]["book"]["sales"][1]["total"] = json!(8);
    assert_eq!(
        difference(&file, &held).as_deref(),
        Some("owner › book › sales › row 2 › total")
    );
    held["owner"]["book"]["sales"] = json!([{"total": 5, "note": "a"}]);
    assert_eq!(
        difference(&file, &held).as_deref(),
        Some("owner › book › sales › row 2"),
        "a row that is not there"
    );
    held["owner"]["book"]["sales"] = json!([{"total": 5}, {"total": 7}]);
    assert_eq!(
        difference(&file, &held).as_deref(),
        Some("owner › book › sales › row 1 › note")
    );
    held["owner"]["book"]["sales"] = file["owner"]["book"]["sales"].clone();
    let mut named = file.clone();
    named["shop"] = json!({"saved": true});
    assert_eq!(difference(&named, &held).as_deref(), Some("shop › saved"));
}

#[test]
fn a_shop_goes_out_as_rows_and_comes_back_the_same() {
    let shop = fixture().unwrap();
    let cashbook = ManualCashBook::default();
    let snapshot = shop
        .projection(Role::Owner, &directory(), &cashbook)
        .unwrap();
    let rows = encode_rows(&snapshot);
    let filled = FilledShop::from_rows(&rows).unwrap();
    let again = filled
        .fixture
        .projection(Role::Owner, &filled.directory, &filled.cashbook)
        .unwrap();
    assert_eq!(difference(&rows, &encode_rows(&again)), None);
    let read = decode_rows(&rows, Role::Owner).unwrap();
    assert_eq!(
        ShopTotals::of(&read).unwrap(),
        ShopTotals::of(&again).unwrap()
    );
    assert_eq!(records_in(&read.owner.unwrap().book), Some("products"));
}

#[test]
fn rows_that_are_no_shop_are_refused_and_every_refusal_says_nothing_was_changed() {
    for rows in [json!(null), json!({}), json!({"owner": {"book": []}})] {
        assert_eq!(
            FilledShop::from_rows(&rows).map(drop),
            Err(FillError::Unreadable),
            "{rows}"
        );
    }
    assert_eq!(
        FillError::Holds("bills").words(),
        "This server already holds bills: only an empty server can be filled from a backup. Nothing was changed."
    );
    for error in [
        FillError::Unreadable,
        FillError::Bill(7),
        FillError::Stock("Synthetic Cola".into()),
        FillError::Number("bill"),
        FillError::Unknown("a customer"),
        FillError::Differs("stock › row 1".into()),
    ] {
        assert!(error.words().ends_with(super::NOTHING_CHANGED), "{error:?}");
    }
}
