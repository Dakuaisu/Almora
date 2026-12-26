//! Suppliers' Mobile and Note / Area, Edit with its rename, and Delete (HTML `editSupplier`
//! L10433-10512, `renameSupplierRefs` L757-774), through the Owner book and back.
#![cfg(feature = "demo-fixture")]
use std::num::NonZeroU32;

use alm_core::confirmation::demo_fixture::{fixture, seed_purchasing};
use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::confirmation::{
    ConfirmationFixture, PurchaseDraft, PurchaseLine, PurchaseSupplier, SupplierContact,
    SupplierContactError,
};
use alm_core::projection::book;
use alm_core::{BillDate, Money, ProductId, Role};

const OWNER: Role = Role::Owner;

fn contact(_: Option<()>, name: &str, mobile: &str, note: &str) -> SupplierContact {
    SupplierContact {
        id: None,
        name: name.into(),
        mobile: mobile.into(),
        note: note.into(),
    }
}

fn shop() -> ConfirmationFixture {
    let mut shop = fixture().unwrap();
    seed_purchasing(&mut shop).unwrap();
    shop
}

fn order(shop: &mut ConfirmationFixture, supplier: &str) {
    shop.save_purchase_order(
        OWNER,
        &PurchaseDraft {
            supplier: Some(PurchaseSupplier {
                id: None,
                name: supplier.into(),
            }),
            date: Some(BillDate::new(2025, 4, 30).unwrap()),
            note: String::new(),
            items: vec![PurchaseLine {
                item: "Synthetic Lime".into(),
                product_id: Some(ProductId::new(1)),
                ordered: NonZeroU32::new(2).unwrap(),
                rate: Money::from_minor_units(6_900),
            }],
        },
    )
    .unwrap();
}

fn rows(shop: &ConfirmationFixture) -> book::OwnerBook {
    shop.owner_book(OWNER, &ManualCashBook::default()).unwrap()
}

fn through_the_book(shop: &ConfirmationFixture) -> (ConfirmationFixture, serde_json::Value) {
    let rows = shop.owner_book(OWNER, &ManualCashBook::default()).unwrap();
    let json = book::to_json(&rows);
    let read = book::from_json(&json).unwrap();
    assert_eq!(read, rows, "the book reads back as written");
    (ConfirmationFixture::from_owner_book(&read).unwrap().0, json)
}

#[test]
fn add_edit_rename_and_delete_keep_orders_quotes_and_columns_as_the_html() {
    let mut shop = shop();
    let names = |shop: &ConfirmationFixture| {
        shop.supplier_book(OWNER)
            .unwrap()
            .into_iter()
            .map(|r| (r.name, r.mobile, r.note))
            .collect::<Vec<_>>()
    };
    let (_, json) = through_the_book(&shop);
    assert_eq!(
        json["purchasing"]["suppliers"],
        serde_json::json!([[0, "Synthetic Wholesale"], [1, "Synthetic Depot"]]),
        "a book without contacts is written as before"
    );

    // Add: trimmed, refusing a blank or listed name (ignoring case).
    for (form, refusal) in [
        (
            contact(None, "  ", "1", ""),
            SupplierContactError::NameRequired,
        ),
        (
            contact(None, "synthetic depot", "", ""),
            SupplierContactError::NameTaken,
        ),
    ] {
        let before = rows(&shop);
        assert_eq!(shop.save_supplier_contact(OWNER, &form), Err(refusal));
        assert_eq!(rows(&shop), before);
    }
    let added = shop
        .save_supplier_contact(OWNER, &contact(None, " Shree ", " 98765 43210 ", " Sadar "))
        .unwrap();
    assert_eq!(
        (added.mobile.as_str(), added.note.as_str()),
        ("98765 43210", "Sadar")
    );
    let shree = added.id;
    assert_eq!(
        names(&shop)[0],
        ("Shree".into(), "98765 43210".into(), "Sadar".into())
    );
    assert_eq!(
        shop.save_supplier_contact(Role::Manager, &contact(None, "Manager", "", "")),
        Err(SupplierContactError::AccessDenied)
    );

    // Edit renames the supplier's orders and quotes; another supplier's name is refused.
    order(&mut shop, "Shree");
    shop.edit_comparison_price(
        OWNER,
        alm_core::confirmation::SupplierPriceEdit {
            product: ProductId::new(1),
            supplier: shree,
            rate: Some(Money::from_minor_units(6_700)),
        },
    )
    .unwrap();
    let edit = |name: &str, mobile: &str| SupplierContact {
        id: Some(shree),
        name: name.into(),
        mobile: mobile.into(),
        note: String::new(),
    };
    assert_eq!(
        shop.save_supplier_contact(OWNER, &edit("SYNTHETIC WHOLESALE", "")),
        Err(SupplierContactError::NameTaken)
    );
    shop.save_supplier_contact(OWNER, &edit("Shree & Sons", ""))
        .unwrap();
    let orders = shop.purchase_orders(OWNER).unwrap();
    assert_eq!(orders.last().unwrap().supplier_name, "Shree & Sons");
    assert_eq!(orders.last().unwrap().supplier_id, shree);
    let grid = shop
        .compare_supplier_prices(OWNER, Some(ProductId::new(1)))
        .unwrap();
    let column = grid.suppliers.iter().position(|s| s.id == shree).unwrap();
    assert_eq!(
        grid.rows[0].prices[column],
        Some(Money::from_minor_units(6_700))
    );
    let (read, json) = through_the_book(&shop);
    assert_eq!(rows(&read), rows(&shop));
    assert_eq!(
        json["purchasing"]["suppliers"][2],
        serde_json::json!([2, "Shree & Sons"]),
    );

    // Delete: not listed, the order stays, the quoted column stays.
    shop.delete_supplier(OWNER, shree).unwrap();
    assert!(names(&shop).iter().all(|(n, ..)| n != "Shree & Sons"));
    assert_eq!(
        shop.purchase_orders(OWNER)
            .unwrap()
            .last()
            .unwrap()
            .supplier_name,
        "Shree & Sons"
    );
    let grid = shop.compare_supplier_prices(OWNER, None).unwrap();
    assert!(grid.suppliers.iter().any(|s| s.id == shree));
    assert_eq!(
        shop.delete_supplier(OWNER, shree),
        Err(SupplierContactError::SupplierNotFound)
    );
    assert_eq!(
        shop.save_supplier_contact(OWNER, &edit("Back", "")),
        Err(SupplierContactError::SupplierNotFound)
    );
    let (read, json) = through_the_book(&shop);
    assert_eq!(rows(&read), rows(&shop));
    assert_eq!(
        json["purchasing"]["suppliers"][2],
        serde_json::json!([2, "Shree & Sons", "", "", true])
    );

    // Adding the name lists it again; an unquoted delete drops its column; an order lists it.
    let again = shop
        .save_supplier_contact(OWNER, &contact(None, "shree & sons", "9", ""))
        .unwrap();
    assert_eq!(
        (again.id, again.name.as_str(), again.mobile.as_str()),
        (shree, "Shree & Sons", "9")
    );
    shop.edit_comparison_price(
        OWNER,
        alm_core::confirmation::SupplierPriceEdit {
            product: ProductId::new(1),
            supplier: shree,
            rate: None,
        },
    )
    .unwrap();
    shop.delete_supplier(OWNER, shree).unwrap();
    let grid = shop.compare_supplier_prices(OWNER, None).unwrap();
    assert!(grid.suppliers.iter().all(|s| s.id != shree));
    order(&mut shop, "Shree & Sons");
    let row = &shop.purchase_suppliers(OWNER).unwrap()[shree.index()];
    assert!(!row.deleted && row.mobile.is_empty());
    assert_eq!(rows(&through_the_book(&shop).0), rows(&shop));
}

/// A purchase order names its supplier ignoring case, as the authority finds it
/// (`lower(name) = lower(v_name)`): no second supplier is added.
#[test]
fn an_order_finds_its_supplier_ignoring_case() {
    let mut shop = shop();
    let before = shop.purchase_suppliers(OWNER).unwrap().len();
    order(&mut shop, "synthetic WHOLESALE");
    let suppliers = shop.purchase_suppliers(OWNER).unwrap();
    assert_eq!(suppliers.len(), before, "no second supplier");
    let order = shop.purchase_orders(OWNER).unwrap().last().unwrap();
    assert_eq!(
        suppliers[order.supplier_id.index()].name,
        "Synthetic Wholesale"
    );
    assert_eq!(
        order.supplier_name, "synthetic WHOLESALE",
        "the order keeps the typed name"
    );
}
