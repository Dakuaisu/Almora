use super::*;

const ID: ProductId = ProductId::new(42);
const OTHER: ProductId = ProductId::new(43);

fn fixture() -> ConfirmationFixture {
    ConfirmationFixture::with_ordered_lots(
        ID,
        &[
            (4, Money::from_minor_units(80)),
            (7, Money::from_minor_units(90)),
        ],
        Money::from_minor_units(200),
    )
    .unwrap()
    .with_product_reorder_default(13)
}

#[test]
fn l09_01_fresh_fixture_saves_blank_reorder_as_five_and_keeps_blank_tax() {
    let mut fixture = ConfirmationFixture::new(ID, 0, Money::from_minor_units(200)).unwrap();
    let mut form = fixture.begin_product_entry(Role::Owner, OTHER).unwrap();
    form.item = "Synthetic Soda".into();
    assert_eq!(form.reorder_level, None);

    let result = fixture.save_product_entry(Role::Owner, &form);

    assert_eq!(result, Ok(()));
    let saved = fixture.open_product_entry(Role::Owner, OTHER).unwrap();
    assert_eq!(saved.reorder_level, Some(5));
    assert_eq!(saved.tax, ProductTaxOverrides::default());
    assert_eq!(
        saved.effective_tax(),
        ResolvedProductTax {
            gst_rate: 1800,
            cess: 0,
            hsn: "22011010",
        }
    );
}

#[test]
fn l09_01_duplicate_warns_with_existing_name_without_mutating_fixture() {
    let mut fixture = fixture();
    let mut existing = fixture.open_product_entry(Role::Owner, ID).unwrap();
    existing.item = "Synthetic Soda".into();
    existing.brand = "Grove".into();
    fixture.save_product_entry(Role::Owner, &existing).unwrap();
    let mut duplicate = fixture.begin_product_entry(Role::Owner, OTHER).unwrap();
    duplicate.item = "  synthetic sODA  ".into();
    duplicate.brand = "Other Brand".into();
    let before = fixture.clone();

    let warning = fixture
        .save_product_entry(Role::Owner, &duplicate)
        .unwrap_err();

    assert_eq!(
        warning.duplicate_warning_text().as_deref(),
        Some(concat!(
            "A product called “Synthetic Soda” already exists — ",
            "use a different name (e.g. add the pack size)"
        ))
    );
    assert_eq!(fixture, before);
}

#[test]
fn l09_01_brand_filter_selects_exact_matches_without_mutating_fixture() {
    let mut fixture = fixture();
    let mut soda = fixture.open_product_entry(Role::Owner, ID).unwrap();
    soda.item = "Synthetic Soda".into();
    soda.brand = "Grove".into();
    fixture.save_product_entry(Role::Owner, &soda).unwrap();
    let mut juice = fixture.begin_product_entry(Role::Owner, OTHER).unwrap();
    juice.item = "Synthetic Juice".into();
    juice.brand = "grove".into();
    fixture.save_product_entry(Role::Owner, &juice).unwrap();
    let before = fixture.clone();

    let matches = fixture.filter_products_by_brand(Role::Owner, Some("Grove"));

    assert_eq!(matches, Ok(vec![ID]));
    assert_eq!(fixture, before);
}

#[test]
fn l09_01_existing_product_save_preserves_stock_lots_and_movement_epoch() {
    let mut fixture = fixture();
    let mut form = fixture.open_product_entry(Role::Owner, ID).unwrap();
    form.item = "Synthetic Water".into();
    form.apply_price(ProductPriceInput::Sell(Money::from_minor_units(225)))
        .unwrap();
    let before = &fixture.catalog.products[&ID.value()];
    let lots = before.lots.clone();
    let movement_epoch = fixture.movement_epoch;

    fixture.save_product_entry(Role::Owner, &form).unwrap();

    assert_eq!(fixture.catalog.products[&ID.value()].lots, lots);
    assert_eq!(fixture.product_stock(ID), Some(11));
    assert_eq!(fixture.movement_epoch, movement_epoch);
}

#[test]
fn l09_01_denied_saves_leave_the_entire_fixture_unchanged() {
    let mut fixture = fixture();
    let mut edit = fixture.open_product_entry(Role::Owner, ID).unwrap();
    edit.item = "Synthetic Water".into();
    let mut add = fixture
        .begin_product_entry(Role::Owner, ProductId::new(43))
        .unwrap();
    add.item = "Synthetic Juice".into();
    let before = fixture.clone();

    assert_eq!(
        fixture.save_product_entry(Role::Manager, &edit),
        Err(ProductEntryError::AccessDenied)
    );
    assert_eq!(
        fixture.save_product_entry(Role::Manager, &add),
        Err(ProductEntryError::AccessDenied)
    );
    assert_eq!(fixture, before);
}

fn rename(fixture: &mut ConfirmationFixture, id: ProductId, item: &str) {
    let mut form = fixture.open_product_entry(Role::Owner, id).unwrap();
    form.item = item.into();
    fixture.save_product_entry(Role::Owner, &form).unwrap();
}

fn godown(fixture: &mut ConfirmationFixture, item: &str, cases: &str, note: &str) {
    let input = crate::confirmation::ManualGodownInput { item, cases, note };
    fixture.save_manual_godown(Role::Manager, input).unwrap();
}

/// The Godown rows as "item cases note", by name.
fn rows(fixture: &ConfirmationFixture) -> Vec<String> {
    let list = fixture.manual_godown_list(Role::Owner, "").unwrap();
    list.rows
        .iter()
        .map(|row| {
            let note = row.note.as_deref().unwrap_or("-");
            format!("{} {} {note}", row.item, row.cases.get())
        })
        .collect()
}

/// `renameProductRefs` (L734-750): the Godown row of a renamed product follows it.
#[test]
fn a_renamed_products_godown_row_takes_the_new_name() {
    let mut fixture = fixture();
    rename(&mut fixture, ID, "Synthetic Soda");
    godown(&mut fixture, "Synthetic Soda", "7", "back rack");
    godown(&mut fixture, "Synthetic Soda crates", "2", "");

    rename(&mut fixture, ID, " Synthetic Water ");
    assert_eq!(
        rows(&fixture),
        ["Synthetic Soda crates 2 -", "Synthetic Water 7 back rack"]
    );
    // The same name in other letters is the same row.
    rename(&mut fixture, ID, "SYNTHETIC Water");
    assert_eq!(rows(&fixture)[1], "SYNTHETIC Water 7 back rack");
    // A save without a new name, and a row of other letters than the old name, change nothing.
    godown(&mut fixture, "Loose Ice", "1", "");
    rename(&mut fixture, ID, "SYNTHETIC Water");
    rename(&mut fixture, ID, "loose ice");
    rename(&mut fixture, ID, "Ice Slab");
    assert_eq!(
        rows(&fixture),
        ["Ice Slab 8 back rack", "Synthetic Soda crates 2 -"]
    );
}

#[test]
fn a_renamed_products_godown_row_joins_the_row_of_the_new_name() {
    let mut fixture = fixture();
    rename(&mut fixture, ID, "Synthetic Soda");
    for (old, new, joined) in [
        ("", "", "-"),
        ("", "front", "front"),
        ("back", "", "back"),
        ("back", "back", "back"),
        ("back", "front", "front, back"),
    ] {
        let mut fixture = fixture.clone();
        godown(&mut fixture, "Synthetic Soda", "7", old);
        godown(&mut fixture, "synthetic water", "5", new);
        rename(&mut fixture, ID, "Synthetic Water");
        assert_eq!(rows(&fixture), [format!("Synthetic Water 12 {joined}")]);
    }
    godown(&mut fixture, "Synthetic Soda", "999999999", "");
    godown(&mut fixture, "Synthetic Water", "1", "");
    rename(&mut fixture, ID, "Synthetic Water");
    assert_eq!(rows(&fixture), ["Synthetic Water 999999999 -"]);
}

/// L740: two products of one name cannot say whose row it is, so it stays with the other.
#[test]
fn a_godown_row_stays_with_another_product_of_the_old_name() {
    let mut fixture = fixture();
    rename(&mut fixture, ID, "Synthetic Soda");
    let mut twin = fixture.begin_product_entry(Role::Owner, OTHER).unwrap();
    twin.item = "Synthetic Twin".into();
    fixture.save_product_entry(Role::Owner, &twin).unwrap();
    let details = fixture.catalog.products[&ID.value()].details.clone();
    let product = fixture.catalog.products.get_mut(&OTHER.value()).unwrap();
    product.details = details;
    godown(&mut fixture, "Synthetic Soda", "7", "");

    rename(&mut fixture, ID, "Synthetic Water");

    assert_eq!(rows(&fixture), ["Synthetic Soda 7 -"]);
}

/// L7613, L7808: the box of a product without an MRP shows 0, which is saved as none.
#[test]
fn an_mrp_of_nothing_is_no_mrp() {
    let mut form = fixture().open_product_entry(Role::Owner, ID).unwrap();
    let some = Some(Money::from_minor_units(1_050));
    for (text, mrp) in [("10.50", some), ("0", None), ("0.00", None), ("", None)] {
        form.apply_mrp(text).unwrap();
        assert_eq!(form.label.as_ref().unwrap().mrp, mrp, "{text}");
    }
}

/// L1234, L7806: a blank or 0 opening cost is automatic: the average, else the buy price.
#[test]
fn an_opening_cost_of_nothing_is_the_average_cost() {
    use crate::confirmation::ProductCosts;
    let mut fixture = fixture();
    let mut form = fixture.open_product_entry(Role::Owner, ID).unwrap();
    form.item = "Synthetic Soda".into();
    form.apply_price(ProductPriceInput::Buy(Money::from_minor_units(70)))
        .unwrap();
    fixture.save_product_entry(Role::Owner, &form).unwrap();
    let paise = |paise| Some(Money::from_minor_units(paise));
    for (average, opening, cost) in [
        (paise(120), paise(95), 95),
        (paise(120), paise(0), 120),
        (paise(130), None, 120),
        (paise(0), paise(0), 70),
        (None, paise(0), 70),
    ] {
        let costs = ProductCosts { average, opening };
        fixture.set_product_costs(Role::Owner, ID, costs).unwrap();
        assert_eq!(
            fixture.product_costs(Role::Owner, ID).unwrap().1,
            paise(cost),
            "{costs:?}"
        );
    }
}
