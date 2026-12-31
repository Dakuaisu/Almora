//! Suppliers as the HTML has them (VIEWS.suppliers L10362-10431, editSupplier L10433-10512):
//! Mobile and Note / Area, Edit with its rename, Delete, and the list's WA button.
use alm_core::{Money, Role};
use alm_sync::{Intent, PurchaseLineTerms, PurchaseOrderTerms};

use crate::billing_tests::day;
use crate::screen_tests::Root;
use crate::suppliers::SupplierForm;

fn form(id: &str, name: &str, mobile: &str, note: &str) -> SupplierForm {
    serde_json::from_value(serde_json::json!({
        "id": id, "name": name, "mobile": mobile, "note": note
    }))
    .unwrap()
}

fn order(trial: &mut crate::Trial, supplier: &str) {
    trial
        .send(&Intent::SavePurchaseOrder(PurchaseOrderTerms {
            supplier: Some((None, supplier.into())),
            date: Some(day()),
            note: String::new(),
            lines: vec![PurchaseLineTerms {
                product: Some(2),
                item: "Synthetic Soda".into(),
                ordered: 2.into(),
                rate: Money::from_minor_units(3_600),
            }],
        }))
        .unwrap();
}

fn index(trial: &crate::Trial, name: &str) -> String {
    trial
        .posted
        .purchase_suppliers(Role::Owner)
        .unwrap()
        .iter()
        .find(|s| s.name == name)
        .unwrap()
        .id
        .index()
        .to_string()
}

#[test]
fn suppliers_add_edit_rename_and_delete_as_the_html_and_survive_a_restart() {
    let root = Root::new("supplier-contacts");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    let html = trial.render("suppliers").unwrap();
    assert!(html.contains(r#"<th>Supplier</th><th>Mobile</th><th>Note / Area</th><th class="num">Purchases</th><th class="num">Total Bought</th><th class="num">Actions</th>"#), "{html}");
    assert!(html.contains(r#"data-action="supplier_edit" data-id="new">＋ Add Supplier</button>"#));
    assert!(html.contains(
        r#"<td><b>Synthetic Depot</b></td><td class="muted">—</td><td class="muted">—</td>"#
    ));
    assert!(
        !html.contains("supplier_whatsapp_url"),
        "no WA without a mobile"
    );

    trial.supplier_edit("new").unwrap();
    let html = trial.render("suppliers").unwrap();
    assert!(html.contains(r#"aria-label="Add Supplier""#));
    assert!(html.contains(r#"<label>Name * <input class="inp" name="name" value="""#));
    assert!(html.contains(r#"<label>Mobile <input class="inp" name="mobile" inputmode="numeric""#));
    assert!(html.contains(r#"<label>Note / Area <input class="inp" name="note""#));
    assert!(!html.contains(r#"value="delete""#), "Add has no Delete");
    assert_eq!(
        trial.supplier_save(form("new", "  ", "", "")),
        Err("Enter name".into())
    );
    assert_eq!(
        trial.supplier_save(form("new", "synthetic DEPOT", "", "")),
        Err("Enter a new supplier name.".into())
    );
    trial
        .supplier_save(form(
            "new",
            " Shree Agencies ",
            " +91 98765-43210 ",
            " Sadar Bazar ",
        ))
        .unwrap();
    assert_eq!(trial.message, "Supplier saved ✓");
    let shree = index(&trial, "Shree Agencies");
    let html = trial.render("suppliers").unwrap();
    assert!(
        !html.contains(r#"aria-label="Add Supplier""#),
        "the dialog closed"
    );
    assert!(html.contains(&format!(
        r#"<td><b>Shree Agencies</b></td><td class="muted">+91 98765-43210</td><td class="muted">Sadar Bazar</td><td class="num">0</td><td class="num">₹0</td><td class="num"><button class="btn sm wa" type="button" data-action="open_url" data-command="supplier_whatsapp_url" data-id="{shree}" aria-label="WhatsApp Shree Agencies">WA</button> <button class="btn sm" type="button" data-action="supplier_edit" data-id="{shree}""#
    )), "{html}");
    assert_eq!(
        trial.supplier_whatsapp_url(&shree).unwrap(),
        "https://wa.me/919876543210"
    );

    // Sorted by name, as the HTML's localeCompare for these names.
    let position = |html: &str, name: &str| html.find(&format!("<b>{name}</b>")).unwrap();
    assert!(position(&html, "Shree Agencies") < position(&html, "Synthetic Depot"));

    // Edit: a new name moves the supplier's orders and quotes with it.
    order(&mut trial, "Shree Agencies");
    trial.supplier_edit(&shree).unwrap();
    let html = trial.render("suppliers").unwrap();
    assert!(html.contains(r#"aria-label="Edit Supplier""#));
    assert!(html.contains(r#"name="name" value="Shree Agencies""#));
    assert!(html.contains(r#"name="mobile" inputmode="numeric" value="+91 98765-43210""#));
    assert!(html.contains(
        r#"style="margin-right:auto" type="submit" name="intent" value="delete" formnovalidate>Delete</button>"#
    ));
    assert_eq!(
        trial.supplier_save(form(&shree, "Synthetic Wholesale", "", "")),
        Err("Enter a new supplier name.".into())
    );
    trial
        .supplier_save(form(&shree, "Shree & Sons", "12345", ""))
        .unwrap();
    let orders = trial.posted.purchase_orders(Role::Owner).unwrap();
    assert_eq!(orders.last().unwrap().supplier_name, "Shree & Sons");
    let html = trial.render("suppliers").unwrap();
    assert!(html.contains(r#"<td><b>Shree &amp; Sons</b></td><td class="muted">12345</td><td class="muted">—</td><td class="num">0</td>"#), "{html}");
    // A mobile that is not ten digits opens the bare chat, as the HTML's link does.
    assert_eq!(
        trial.supplier_whatsapp_url(&shree).unwrap(),
        "https://wa.me/91"
    );

    // Delete asks first; the order stays and the supplier leaves the list.
    trial.supplier_delete_open(&shree).unwrap();
    let html = trial.render("suppliers").unwrap();
    assert!(
        html.contains(r#"aria-label="Delete Shree &amp; Sons?""#),
        "{html}"
    );
    assert!(html.contains("Purchase history stays, and any buy rates recorded under this name stay visible in the price comparison."));
    assert!(html.contains(&format!(
        r#"<button class="btn" type="button" data-drop data-action="supplier_delete_close" data-dismiss>Cancel</button><button class="btn danger" type="button" data-once data-action="supplier_delete" data-id="{shree}">Yes, continue</button>"#
    )));
    trial.supplier_delete(&shree).unwrap();
    let html = trial.render("suppliers").unwrap();
    assert!(!html.contains("Shree &amp; Sons</b></td>"), "{html}");
    assert!(trial.supplier_edit(&shree).is_err());
    assert!(trial.supplier_whatsapp_url(&shree).is_err());
    assert_eq!(
        trial
            .posted
            .purchase_orders(Role::Owner)
            .unwrap()
            .last()
            .unwrap()
            .supplier_name,
        "Shree & Sons"
    );
    let purchases = trial.render("purchases").unwrap();
    assert!(
        purchases.contains("Shree &amp; Sons"),
        "the order keeps its supplier"
    );

    // Kept across a restart; a purchase order naming it lists it again.
    drop(trial);
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    assert!(
        !trial
            .render("suppliers")
            .unwrap()
            .contains("Shree &amp; Sons</b></td>")
    );
    order(&mut trial, "Shree & Sons");
    let html = trial.render("suppliers").unwrap();
    assert!(
        html.contains(
            r#"<td><b>Shree &amp; Sons</b></td><td class="muted">—</td><td class="muted">—</td>"#
        ),
        "{html}"
    );
}

/// Delete's question lies over Edit Supplier: Cancel shows the form again, as it was typed.
#[test]
fn cancel_on_deletes_question_is_edit_supplier_again() {
    let root = Root::new("supplier-delete-cancel");
    let trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    let depot = index(&trial, "Synthetic Depot");
    let state = std::sync::Mutex::new(trial);
    let cmd = |name| crate::ipc::State::for_test(&state, name).unwrap();
    crate::suppliers::supplier_edit(cmd("supplier_edit"), depot.clone()).unwrap();
    let asked = crate::suppliers::supplier_save(
        cmd("supplier_save"),
        serde_json::from_value(serde_json::json!({
            "id": depot, "name": "Synthetic Depot", "mobile": "98 & 1", "note": "", "intent": "delete"
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(asked.contains(r#"aria-label="Delete Synthetic Depot?""#));
    assert!(!asked.contains(r#"aria-label="Edit Supplier""#));
    let back = crate::suppliers::supplier_delete_close(cmd("supplier_delete_close")).unwrap();
    assert!(!back.contains(r#"aria-label="Delete Synthetic Depot?""#));
    assert!(back.contains(r#"aria-label="Edit Supplier" data-guard="supplier" data-dirty"#));
    assert!(back.contains(r#"value="98 &amp; 1""#), "{back}");
    // Answered with yes, the question and the form are both gone.
    let mut trial = state.into_inner().unwrap();
    trial.supplier_delete_open(&depot).unwrap();
    trial.supplier_delete(&depot).unwrap();
    let html = trial.render("suppliers").unwrap();
    assert!(!html.contains("screen-modal"), "{html}");
}

#[test]
fn a_manager_has_no_suppliers_and_cannot_change_one() {
    let root = Root::new("supplier-manager");
    let mut trial = crate::Trial::open(&root.0, Some(day())).unwrap();
    let depot = index(&trial, "Synthetic Depot");
    trial.set_owner(false).unwrap();
    let html = trial.render("suppliers").unwrap();
    assert!(html.contains("role=\"alert\""));
    assert!(!html.contains("Synthetic Depot"));
    assert!(trial.supplier_edit("new").is_err());
    assert!(
        trial
            .supplier_save(form("new", "Manager Traders", "", ""))
            .is_err()
    );
    assert!(trial.supplier_delete(&depot).is_err());
    assert!(trial.supplier_whatsapp_url(&depot).is_err());
    for command in [
        "supplier_edit",
        "supplier_close",
        "supplier_whatsapp_url",
        "supplier_save",
        "supplier_delete",
        "supplier_delete_close",
    ] {
        let access = crate::session_policy::classify(command).unwrap();
        let crate::session_policy::Access::Gate(capability) = access else {
            panic!("{command}");
        };
        assert!(
            !alm_core::permissions::allows(Role::Manager, capability),
            "{command}"
        );
    }
}
