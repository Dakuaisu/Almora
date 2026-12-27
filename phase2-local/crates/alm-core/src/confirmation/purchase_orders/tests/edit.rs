use super::*;

/// E3: the PO form saves over a Pending order opened at its edits count, a blank row dropped; a
/// stale count, a Manager, a refused form or an order no longer Pending changes nothing; a
/// receipt, a close and a supplier rename each raise the count once.
#[test]
fn e3_the_form_saves_over_a_pending_order_opened_at_its_count() {
    let (mut fixture, draft) = fixture_with_prior_receipt();
    let id = fixture.save_purchase_order(OWNER, &draft).unwrap();
    let edits = |f: &ConfirmationFixture| f.purchases.orders[id.0].edits();
    assert_eq!(edits(&fixture), 0);
    let mut form = draft.clone();
    form.note = "edited".into();
    form.supplier = Some(PurchaseSupplier {
        id: None,
        name: "Synthetic Edit Wholesale".into(),
    });
    form.items[0].ordered = NonZeroU32::new(6).unwrap();
    form.items.push(PurchaseLine {
        item: " ".into(),
        ..form.items[0].clone()
    });
    fixture.edit_purchase_order(OWNER, id, 0, &form).unwrap();
    let order = &fixture.purchases.orders[id.0];
    assert_eq!(
        (
            order.supplier_name.as_str(),
            order.note.as_str(),
            order.items.len(),
            order.items[0].line.ordered.get(),
            order.edits()
        ),
        ("Synthetic Edit Wholesale", "edited", 1, 6, 1)
    );

    let before = fixture.clone();
    let mut blank = form.clone();
    blank.supplier = None;
    for (role, count, form, refused) in [
        (OWNER, 0, &form, PurchaseError::StaleOrder),
        (Role::Manager, 1, &form, PurchaseError::AccessDenied),
        (OWNER, 1, &blank, PurchaseError::MissingSupplier),
    ] {
        assert_eq!(
            fixture.edit_purchase_order(role, id, count, form),
            Err(refused)
        );
    }
    assert_eq!(fixture, before);

    let day = BillDate::new(2025, 1, 3).unwrap();
    let receipt = ReceiveRequest {
        role: OWNER,
        id,
        date: Some(day),
        today: day,
        lines: &[ReceiveLine {
            quantity: 2,
            rate: Money::from_minor_units(0),
        }],
    };
    fixture.receive_purchase_order(receipt).unwrap();
    assert_eq!(edits(&fixture), 2);
    assert_eq!(
        fixture.edit_purchase_order(OWNER, id, 2, &form),
        Err(PurchaseError::StaleOrder)
    );
    fixture.close_remaining(OWNER, id, true).unwrap();
    assert_eq!(edits(&fixture), 3);
    let supplier = fixture.purchases.orders[id.0].supplier_id;
    fixture
        .rename_purchase_supplier(OWNER, supplier, "Synthetic Edit Renamed")
        .unwrap();
    assert_eq!(edits(&fixture), 4);
}
