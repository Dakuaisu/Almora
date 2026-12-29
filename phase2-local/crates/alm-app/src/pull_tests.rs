//! Step 2a tests: screens draw from what the device holds, saved actions pull once,
//! unchanged pulls neither read nor rebuild the stored book, role/account boundaries clear
//! everything kept in memory, and a second device's change appears only after opening a screen.
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use alm_core::confirmation::owner_billing::CustomerContact;
use alm_core::projection::as_of_text;
use alm_core::{Money, ProductId, Role};
use alm_sync::{Intent, LocalAuthority, RequestId, SalesAuthority};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::Trial;
use crate::billing_tests::day;
use crate::ipc::State;
use crate::screen_tests::Root;

fn from_json<T: DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).unwrap()
}

fn map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

fn cmd<'a>(state: &'a Mutex<Trial>, name: &str) -> State<'a, Mutex<Trial>> {
    State::for_test(state, name).unwrap()
}

fn pulls_of<R>(state: &Mutex<Trial>, f: impl FnOnce() -> Result<R, String>) -> (usize, R) {
    state.lock().unwrap().reset_counts();
    let result = f().unwrap();
    let pulls = state.lock().unwrap().pulls();
    (pulls, result)
}

#[test]
fn local_commands_do_not_pull_and_saved_actions_pull_once() {
    let root = Root::new("pull-counts");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();

    // Seed a saved crate template, a posted bill, and a purchase order.
    trial
        .send(&Intent::SaveCrate(alm_sync::CrateTerms {
            id: None,
            name: "Party Pack".into(),
            price: Money::from_minor_units(25_000),
            components: vec![(1, 2, false)],
        }))
        .unwrap();
    let crate_id = trial.bill_crates()[0].0;
    let posted_id = {
        trial.render("bill").unwrap();
        trial
            .bill_add(ProductId::new(1), std::num::NonZeroU32::new(2).unwrap())
            .unwrap();
        trial
            .bill_header(crate::bill_entry::Header::new(
                "batch1-customer",
                "2025-04-30",
                None,
                crate::bill_entry::HeaderIntent::Save,
            ))
            .unwrap();
        let id = trial.current.as_ref().unwrap().0.id();
        trial
            .sale_prepare(&crate::billing::Terms {
                date: "2025-04-30".into(),
                paid: "0".into(),
                mode: String::new(),
            })
            .unwrap();
        let serial = trial.posting.pending(Role::Owner).unwrap().serial();
        trial.sale_confirm(serial).unwrap();
        id
    };
    trial.po_new("purchases").unwrap();
    trial
        .po_form_submit(map(&[
            ("supplier", "Synthetic Wholesale"),
            ("date", "2025-04-30"),
            ("item_0", "Synthetic Lime"),
            ("product_0", "1"),
            ("ordered_0", "2"),
            ("rate_0", "90"),
            ("intent", "save"),
        ]))
        .unwrap();
    let po_index = trial.posted.purchase_order_list(Role::Owner).unwrap().rows[0]
        .id
        .index();

    // Keep counts clean before measuring each command.
    let state = Mutex::new(trial);
    let mut zero_failures = Vec::new();
    let mut check_zero = |name: &str, f: &mut dyn FnMut() -> Result<String, String>| {
        let (pulls, _) = pulls_of(&state, f);
        if pulls != 0 {
            zero_failures.push(format!("{name}: {pulls}"));
        }
    };

    // New Bill commands
    check_zero("bill_fresh", &mut || {
        crate::bill_entry::commands::bill_fresh(cmd(&state, "bill_fresh"))
    });
    check_zero("bill_row_typed", &mut || {
        crate::bill_entry::blank_rows::bill_row_typed(
            cmd(&state, "bill_row_typed"),
            from_json(json!({"row": "1", "product_q": "sod", "quantity": "2"})),
        )
    });
    check_zero("bill_row_add", &mut || {
        crate::bill_entry::blank_rows::bill_row_add(cmd(&state, "bill_row_add"), None)
    });
    check_zero("bill_row_remove", &mut || {
        crate::bill_entry::blank_rows::bill_row_remove(
            cmd(&state, "bill_row_remove"),
            from_json(json!("1")),
        )
    });
    check_zero("bill_add", &mut || {
        crate::bill_entry::commands::bill_add(
            cmd(&state, "bill_add"),
            from_json(json!({"product": "1", "quantity": "2"})),
        )
    });
    check_zero("bill_quantity", &mut || {
        crate::bill_entry::commands::bill_quantity(
            cmd(&state, "bill_quantity"),
            from_json(json!({"line": "1", "qty": "3", "_changed": "qty"})),
        )
    });
    check_zero("bill_live", &mut || {
        crate::bill_entry::commands::bill_live(
            cmd(&state, "bill_live"),
            from_json(json!({"line": "1", "qty": "4", "_changed": "qty"})),
        )
    });
    check_zero("bill_header(select)", &mut || {
        crate::bill_entry::commands::bill_header(
            cmd(&state, "bill_header"),
            from_json(json!({
                "customer": "batch1-customer",
                "date": "2025-04-30",
                "intent": "select"
            })),
        )
    });
    check_zero("bill_header_live", &mut || {
        crate::bill_entry::commands::bill_header_live(
            cmd(&state, "bill_header_live"),
            from_json(json!({
                "customer": "batch1-customer",
                "customer_q": "Synthetic Customer",
                "date": "2025-04-30",
                "loading": "1"
            })),
        )
    });
    check_zero("bill_header(save)", &mut || {
        crate::bill_entry::commands::bill_header(
            cmd(&state, "bill_header"),
            from_json(json!({
                "customer": "batch1-customer",
                "date": "2025-04-30",
                "intent": "save"
            })),
        )
    });
    let saved_id = state.lock().unwrap().current.as_ref().unwrap().0.id();
    check_zero("pay_live", &mut || {
        crate::billing::pay_live(cmd(&state, "pay_live"), from_json(json!({"paid": "10"})))
    });
    check_zero("bill_customer_search", &mut || {
        crate::bill_entry::commands::bill_customer_search(
            cmd(&state, "bill_customer_search"),
            "syn".into(),
        )
    });
    check_zero("bill_item_search", &mut || {
        crate::bill_entry::commands::bill_item_search(
            cmd(&state, "bill_item_search"),
            "lime".into(),
        )
    });
    check_zero("bill_open", &mut || {
        crate::bill_entry::commands::bill_open(
            cmd(&state, "bill_open"),
            from_json(json!(saved_id.to_string())),
        )
    });

    // Crate builder and crate row commands
    check_zero("bill_crate_build", &mut || {
        crate::bill_entry::crate_builder::bill_crate_build(cmd(&state, "bill_crate_build"), None)
    });
    check_zero("bill_crate_live", &mut || {
        crate::bill_entry::crate_builder::bill_crate_live(
            cmd(&state, "bill_crate_live"),
            map(&[("name", "Mixed"), ("qty_0", "4"), ("_changed", "qty_0")]),
        )
    });
    check_zero("bill_crate_builder(add)", &mut || {
        crate::bill_entry::crate_builder::bill_crate_builder(
            cmd(&state, "bill_crate_builder"),
            map(&[("intent", "add")]),
        )
    });
    check_zero("bill_crate_builder(remove:0)", &mut || {
        crate::bill_entry::crate_builder::bill_crate_builder(
            cmd(&state, "bill_crate_builder"),
            map(&[("intent", "remove:0")]),
        )
    });
    check_zero("bill_crate_builder_close", &mut || {
        crate::bill_entry::crate_builder::bill_crate_builder_close(cmd(
            &state,
            "bill_crate_builder_close",
        ))
    });
    check_zero("bill_crate_add", &mut || {
        crate::bill_entry::crate_row::bill_crate_add(
            cmd(&state, "bill_crate_add"),
            from_json(json!({"template": crate_id.to_string(), "quantity": "1"})),
        )
    });
    check_zero("bill_crate_quantity", &mut || {
        crate::bill_entry::crate_row::bill_crate_quantity(
            cmd(&state, "bill_crate_quantity"),
            from_json(json!({"quantity": "2"})),
            Some(0),
        )
    });
    check_zero("bill_crate_row_live", &mut || {
        crate::bill_entry::crate_row::bill_crate_row_live(
            cmd(&state, "bill_crate_row_live"),
            from_json(json!({"line": "0", "quantity": "3"})),
        )
    });
    check_zero("bill_crate_remove", &mut || {
        crate::bill_entry::crate_row::bill_crate_remove(cmd(&state, "bill_crate_remove"), Some(0))
    });
    check_zero("bill_remove", &mut || {
        crate::bill_entry::commands::bill_remove(cmd(&state, "bill_remove"), from_json(json!("1")))
    });

    // Unsaved bill question flow
    check_zero("bill_new(ask)", &mut || {
        let _ = crate::bill_entry::commands::bill_add(
            cmd(&state, "bill_add"),
            from_json(json!({"product": "1", "quantity": "1"})),
        )?;
        crate::bill_entry::commands::bill_new(cmd(&state, "bill_new"), Some("bill".into()), None)
    });
    check_zero("bill_new_close", &mut || {
        crate::bill_entry::commands::bill_new_close(cmd(&state, "bill_new_close"))
    });
    check_zero("bill_new_continue", &mut || {
        let _ = crate::bill_entry::commands::bill_new(
            cmd(&state, "bill_new"),
            Some("bill".into()),
            None,
        )?;
        crate::bill_entry::commands::bill_new_continue(cmd(&state, "bill_new_continue"))
    });
    check_zero("bill_new_discard", &mut || {
        let _ = crate::bill_entry::commands::bill_new(
            cmd(&state, "bill_new"),
            Some("bill".into()),
            None,
        )?;
        crate::bill_entry::commands::bill_new_discard(cmd(&state, "bill_new_discard"))
    });

    // Dialog open/close commands
    check_zero("stock_adjust", &mut || {
        crate::stock::stock_adjust(cmd(&state, "stock_adjust"), from_json(json!("1")))
    });
    check_zero("stock_adjust_close", &mut || {
        crate::stock::stock_adjust_close(cmd(&state, "stock_adjust_close"))
    });
    check_zero("stock_lots", &mut || {
        crate::stock::stock_lots(cmd(&state, "stock_lots"), from_json(json!("1")))
    });
    check_zero("stock_lots_close", &mut || {
        crate::stock::stock_lots_close(cmd(&state, "stock_lots_close"))
    });
    check_zero("stock_log", &mut || {
        crate::stock::stock_log(cmd(&state, "stock_log"))
    });
    check_zero("stock_log_close", &mut || {
        crate::stock::stock_log_close(cmd(&state, "stock_log_close"))
    });
    check_zero("customer_open", &mut || {
        crate::customers::customer_open(
            cmd(&state, "customer_open"),
            "batch1-customer".into(),
            None,
        )
    });
    check_zero("customer_close", &mut || {
        crate::customers::customer_close(cmd(&state, "customer_close"))
    });
    check_zero("customer_edit", &mut || {
        crate::customers::customer_edit(cmd(&state, "customer_edit"), "new".into())
    });
    check_zero("receipt_open", &mut || {
        crate::receipts::receipt_open(
            cmd(&state, "receipt_open"),
            Some("customers".into()),
            Some("batch1-customer".into()),
        )
    });
    check_zero("receipt_live", &mut || {
        crate::receipts::receipt_live(
            cmd(&state, "receipt_live"),
            from_json(json!({"customer": "batch1-customer", "customer_q": "Synthetic Customer"})),
        )
    });
    check_zero("receipt_close", &mut || {
        crate::receipts::receipt_close(cmd(&state, "receipt_close"))
    });
    check_zero("sale_cancel_open", &mut || {
        crate::billing::sale_cancel_open(
            cmd(&state, "sale_cancel_open"),
            from_json(json!(posted_id.to_string())),
        )
    });
    check_zero("sale_cancel_close", &mut || {
        crate::billing::sale_cancel_close(cmd(&state, "sale_cancel_close"))
    });
    check_zero("cash_new", &mut || {
        crate::cashbook::cash_new(cmd(&state, "cash_new"))
    });
    check_zero("cash_close", &mut || {
        crate::cashbook::cash_close(cmd(&state, "cash_close"))
    });
    check_zero("product_new", &mut || {
        crate::products::product_new(cmd(&state, "product_new"))
    });
    check_zero("product_edit", &mut || {
        crate::products::product_edit(cmd(&state, "product_edit"), from_json(json!("1")))
    });
    check_zero("price_supplier_ask", &mut || {
        crate::compare::price_supplier_ask(cmd(&state, "price_supplier_ask"))
    });
    check_zero("price_supplier_close", &mut || {
        crate::compare::price_supplier_close(cmd(&state, "price_supplier_close"))
    });
    check_zero("product_delete_open", &mut || {
        crate::products::product_delete_open(cmd(&state, "product_delete_open"))
    });
    check_zero("product_delete_close", &mut || {
        crate::products::product_delete_close(cmd(&state, "product_delete_close"))
    });
    check_zero("product_close", &mut || {
        crate::products::product_close(cmd(&state, "product_close"))
    });
    check_zero("compare_open", &mut || {
        crate::compare::compare_open(
            cmd(&state, "compare_open"),
            String::new(),
            "suppliers".into(),
        )
    });
    check_zero("supplier_quotes(as drawn)", &mut || {
        crate::compare::supplier_quotes(
            cmd(&state, "supplier_quotes"),
            map(&[("product", "1"), ("s0", "69"), ("was_s0", "69")]),
        )
    });
    check_zero("compare_close", &mut || {
        crate::compare::compare_close(cmd(&state, "compare_close"))
    });
    check_zero("supplier_edit", &mut || {
        crate::suppliers::supplier_edit(cmd(&state, "supplier_edit"), "new".into())
    });
    check_zero("supplier_close", &mut || {
        crate::suppliers::supplier_close(cmd(&state, "supplier_close"))
    });
    check_zero("po_new", &mut || {
        crate::po_form::po_new(cmd(&state, "po_new"), "purchases".into())
    });
    check_zero("po_form_close", &mut || {
        crate::po_form::po_form_close(cmd(&state, "po_form_close"))
    });
    check_zero("po_view", &mut || {
        crate::purchases::po_view(
            cmd(&state, "po_view"),
            from_json(json!(po_index.to_string())),
        )
    });
    check_zero("po_dialog_close", &mut || {
        crate::purchases::po_dialog_close(cmd(&state, "po_dialog_close"))
    });
    check_zero("crate_new", &mut || {
        crate::crates::crate_new(cmd(&state, "crate_new"))
    });
    check_zero("crate_submit(add)", &mut || {
        crate::crates::crate_submit(cmd(&state, "crate_submit"), map(&[("intent", "add")]))
    });
    check_zero("crate_edit", &mut || {
        crate::crates::crate_edit(
            cmd(&state, "crate_edit"),
            from_json(json!(crate_id.to_string())),
        )
    });
    check_zero("crate_delete_open", &mut || {
        crate::crates::crate_delete_open(
            cmd(&state, "crate_delete_open"),
            from_json(json!(crate_id.to_string())),
        )
    });
    check_zero("crate_close", &mut || {
        crate::crates::crate_close(cmd(&state, "crate_close"))
    });
    check_zero("dash_detail", &mut || {
        crate::commands::dash_detail(cmd(&state, "dash_detail"), "receivables".into())
    });
    check_zero("dash_detail_close", &mut || {
        crate::commands::dash_detail_close(cmd(&state, "dash_detail_close"))
    });
    check_zero("print_open", &mut || {
        crate::outputs::export::print_open(
            cmd(&state, "print_open"),
            posted_id.to_string(),
            "estimate".into(),
            Some("sales".into()),
        )
    });
    check_zero("invoice_balance", &mut || {
        crate::outputs::export::invoice_balance(cmd(&state, "invoice_balance"), "latest".into())
    });
    check_zero("invoice_close", &mut || {
        crate::outputs::export::invoice_close(cmd(&state, "invoice_close"))
    });

    // Edit Bill non-save commands
    check_zero("sale_edit_open", &mut || {
        crate::billing::sale_edit_open(
            cmd(&state, "sale_edit_open"),
            from_json(json!(posted_id.to_string())),
        )
    });
    check_zero("sale_edit_live", &mut || {
        crate::billing::sale_edit_live(
            cmd(&state, "sale_edit_live"),
            map(&[("qty_0", "3"), ("_changed", "qty_0")]),
        )
    });
    check_zero("sale_edit_save(pick)", &mut || {
        crate::billing::sale_edit_save(
            cmd(&state, "sale_edit_save"),
            map(&[
                ("intent", "pick"),
                ("customer", "batch1-customer"),
                ("customer_q", "Synthetic Customer"),
            ]),
        )
    });
    check_zero("sale_edit_customer_search", &mut || {
        crate::billing::sale_edit_customer_search(
            cmd(&state, "sale_edit_customer_search"),
            "syn".into(),
        )
    });
    check_zero("sale_edit_item_search", &mut || {
        crate::billing::sale_edit_item_search(cmd(&state, "sale_edit_item_search"), "lime".into())
    });
    check_zero("sale_edit_close", &mut || {
        crate::billing::sale_edit_close(cmd(&state, "sale_edit_close"))
    });

    // GST form non-save commands
    check_zero("gst_new", &mut || {
        crate::gst_sales::gst_new(cmd(&state, "gst_new"))
    });
    check_zero("gst_live", &mut || {
        crate::gst_sales::gst_live(cmd(&state, "gst_live"), map(&[("customer", "Buyer")]))
    });
    check_zero("gst_submit(add)", &mut || {
        crate::gst_sales::gst_submit(cmd(&state, "gst_submit"), map(&[("intent", "add")]))
    });
    check_zero("gst_back", &mut || {
        crate::gst_sales::gst_back(cmd(&state, "gst_back"))
    });
    check_zero("gst_cancel_open", &mut || {
        crate::gst_sales::gst_cancel_open(cmd(&state, "gst_cancel_open"), from_json(json!("1")))
    });
    check_zero("gst_ask_close", &mut || {
        crate::gst_sales::gst_ask_close(cmd(&state, "gst_ask_close"))
    });
    check_zero("gst_delete_open", &mut || {
        crate::gst_sales::gst_delete_open(cmd(&state, "gst_delete_open"), from_json(json!("1")))
    });
    check_zero("gst_view", &mut || {
        crate::gst_sales::gst_view(cmd(&state, "gst_view"), from_json(json!("1")))
    });

    // Order planner filters & typed qty (no planner() call)
    check_zero("order_low", &mut || {
        crate::order::order_low(cmd(&state, "order_low"), Some("off".into()))
    });
    check_zero("order_mode", &mut || {
        crate::order::order_mode(cmd(&state, "order_mode"), "supplier".into())
    });
    check_zero("order_search", &mut || {
        crate::order::order_search(cmd(&state, "order_search"), from_json(json!({"q": "lime"})))
    });
    check_zero("order_typed", &mut || {
        crate::order::order_typed(cmd(&state, "order_typed"), map(&[("qty_1", "5")]))
    });

    // Other filters & preferences
    check_zero("sales_filter", &mut || {
        crate::billing::sales_filter(
            cmd(&state, "sales_filter"),
            from_json(json!({"period": "all", "q": "", "from": "", "to": ""})),
        )
    });
    check_zero("customers_filter", &mut || {
        crate::customers::customers_filter(
            cmd(&state, "customers_filter"),
            from_json(json!({"q": "", "mode": "all"})),
        )
    });
    check_zero("stock_filter", &mut || {
        crate::stock::stock_filter(
            cmd(&state, "stock_filter"),
            from_json(json!({"q": "", "low": ""})),
        )
    });
    check_zero("godown_filter", &mut || {
        crate::godown::godown_filter(cmd(&state, "godown_filter"), from_json(json!({"q": ""})))
    });
    check_zero("products_filter", &mut || {
        crate::products::products_filter(
            cmd(&state, "products_filter"),
            from_json(json!({"q": "", "brand": ""})),
        )
    });
    // Searches as they are typed, and the lists behind the Sales cards
    check_zero("sales_filter_live", &mut || {
        crate::billing::sales_filter_live(
            cmd(&state, "sales_filter_live"),
            from_json(json!({"q": "lime", "from": "", "to": ""})),
        )
    });
    check_zero("customers_filter_live", &mut || {
        crate::customers::customers_filter_live(
            cmd(&state, "customers_filter_live"),
            from_json(json!({"q": "syn"})),
        )
    });
    check_zero("stock_filter_live", &mut || {
        crate::stock::stock_filter_live(
            cmd(&state, "stock_filter_live"),
            from_json(json!({"q": "lime"})),
        )
    });
    check_zero("godown_filter_live", &mut || {
        crate::godown::godown_filter_live(
            cmd(&state, "godown_filter_live"),
            from_json(json!({"q": "lime"})),
        )
    });
    check_zero("products_filter_live", &mut || {
        crate::products::products_filter_live(
            cmd(&state, "products_filter_live"),
            from_json(json!({"q": "lime"})),
        )
    });
    check_zero("sales_detail", &mut || {
        crate::commands::sales_detail(cmd(&state, "sales_detail"), "collected".into())
    });
    check_zero("sales_detail_close", &mut || {
        crate::commands::sales_detail_close(cmd(&state, "sales_detail_close"))
    });
    check_zero("rate_brand", &mut || {
        crate::commands::rate_brand(cmd(&state, "rate_brand"), String::new())
    });
    check_zero("rate_toggle", &mut || {
        crate::commands::rate_toggle(cmd(&state, "rate_toggle"), from_json(json!("1")))
    });
    check_zero("rate_search", &mut || {
        crate::commands::rate_search(cmd(&state, "rate_search"), from_json(json!({"q": "lime"})))
    });
    check_zero("rate_search_live", &mut || {
        crate::commands::rate_search_live(
            cmd(&state, "rate_search_live"),
            from_json(json!({"q": "soda"})),
        )
    });
    check_zero("dash_period", &mut || {
        crate::commands::dash_period(cmd(&state, "dash_period"), "week".into())
    });
    check_zero("reports_movement", &mut || {
        crate::commands::reports_movement(cmd(&state, "reports_movement"), "daily".into())
    });
    check_zero("reports_date", &mut || {
        crate::commands::reports_date(
            cmd(&state, "reports_date"),
            from_json(json!({"date": "2025-04-30"})),
        )
    });
    check_zero("reports_date_live", &mut || {
        crate::commands::reports_date_live(
            cmd(&state, "reports_date_live"),
            from_json(json!({"date": "2025-04-29"})),
        )
    });
    check_zero("settings_theme", &mut || {
        crate::settings::settings_theme(cmd(&state, "settings_theme"), "dark".into())
    });
    check_zero("settings_balance", &mut || {
        crate::settings::settings_balance(cmd(&state, "settings_balance"), "latest".into())
    });
    check_zero("settings_privacy", &mut || {
        crate::settings::settings_privacy(cmd(&state, "settings_privacy"), "off".into())
    });

    // Order cart and its search stay on the device (0 pulls).
    check_zero("order_search_live", &mut || {
        crate::order::order_search_live(
            cmd(&state, "order_search_live"),
            from_json(json!({"q": "lime"})),
        )
    });
    check_zero("order_add", &mut || {
        crate::order::order_add(
            cmd(&state, "order_add"),
            map(&[("add", "1"), ("qty_1", "2")]),
        )
    });
    check_zero("order_qty", &mut || {
        crate::order::order_qty(
            cmd(&state, "order_qty"),
            from_json(json!({"product": "1", "qty": "3"})),
        )
    });
    check_zero("order_checkout", &mut || {
        crate::order::order_checkout(cmd(&state, "order_checkout"))
    });
    check_zero("po_form_close(from_cart)", &mut || {
        crate::po_form::po_form_close(cmd(&state, "po_form_close"))
    });
    check_zero("order_copy_text", &mut || {
        crate::order::order_copy_text(cmd(&state, "order_copy_text"))
    });
    check_zero("order_remove", &mut || {
        crate::order::order_remove(cmd(&state, "order_remove"), from_json(json!("1")))
    });
    check_zero("order_clear", &mut || {
        crate::order::order_clear(cmd(&state, "order_clear"))
    });
    check_zero("godown_delete_close", &mut || {
        crate::godown::godown_delete_close(cmd(&state, "godown_delete_close"))
    });

    assert!(
        zero_failures.is_empty(),
        "expected 0 pulls for local commands, got: {zero_failures:#?}"
    );

    // Commands that must pull exactly once.
    let mut once_failures = Vec::new();
    let mut check_count =
        |name: &str, expected: usize, f: &mut dyn FnMut() -> Result<String, String>| {
            let (pulls, _) = pulls_of(&state, f);
            if pulls != expected {
                once_failures.push(format!("{name}: got {pulls}, expected {expected}"));
            }
        };

    check_count("screen(sales)", 0, &mut || {
        crate::commands::screen(cmd(&state, "screen"), "sales".into())
    });
    check_count("sync_pull(sales)", 1, &mut || {
        let reply = crate::commands::sync_pull(cmd(&state, "sync_pull"), "sales".into())?;
        Ok(reply.authority)
    });
    check_count("start", 1, &mut || {
        crate::commands::start(cmd(&state, "start"), "2025-04-30".into(), Some(0))
    });
    check_count("outbox_check", 1, &mut || {
        crate::device::account::outbox_check(cmd(&state, "outbox_check"))
    });
    check_count("review_role(manager)", 1, &mut || {
        crate::commands::review_role(cmd(&state, "review_role"), false)
    });
    check_count("review_role(owner)", 1, &mut || {
        crate::commands::review_role(cmd(&state, "review_role"), true)
    });
    check_count("account_switch", 1, &mut || {
        crate::device::account::account_switch(cmd(&state, "account_switch"), "trial-b".into())
    });
    check_count("account_switch(back)", 1, &mut || {
        crate::device::account::account_switch(cmd(&state, "account_switch"), "trial".into())
    });

    // Posted bill via sale_confirm (sale_prepare itself is 0 pulls).
    crate::bill_entry::commands::bill_fresh(cmd(&state, "bill_fresh")).unwrap();
    crate::bill_entry::commands::bill_add(
        cmd(&state, "bill_add"),
        from_json(json!({"product": "1", "quantity": "1"})),
    )
    .unwrap();
    crate::bill_entry::commands::bill_header(
        cmd(&state, "bill_header"),
        from_json(json!({"customer": "batch1-customer", "date": "2025-04-30", "intent": "save"})),
    )
    .unwrap();
    check_count("sale_prepare", 0, &mut || {
        crate::billing::sale_prepare(
            cmd(&state, "sale_prepare"),
            from_json(json!({"date": "2025-04-30", "paid": "0"})),
        )
    });
    let serial = state
        .lock()
        .unwrap()
        .posting
        .pending(Role::Owner)
        .unwrap()
        .serial();
    check_count("sale_confirm", 1, &mut || {
        crate::billing::sale_confirm(
            cmd(&state, "sale_confirm"),
            from_json(json!(serial.to_string())),
        )
    });

    // Posted bill via bill_post.
    crate::bill_entry::commands::bill_fresh(cmd(&state, "bill_fresh")).unwrap();
    crate::bill_entry::commands::bill_add(
        cmd(&state, "bill_add"),
        from_json(json!({"product": "1", "quantity": "1"})),
    )
    .unwrap();
    crate::bill_entry::commands::bill_header(
        cmd(&state, "bill_header"),
        from_json(json!({"customer": "batch1-customer", "date": "2025-04-30", "intent": "save"})),
    )
    .unwrap();
    check_count("bill_post", 1, &mut || {
        crate::billing::bill_post(cmd(&state, "bill_post"), from_json(json!({"paid": "0"})))
    });

    // Posted crate bill via bill_crate_post.
    crate::bill_entry::commands::bill_fresh(cmd(&state, "bill_fresh")).unwrap();
    crate::bill_entry::crate_row::bill_crate_add(
        cmd(&state, "bill_crate_add"),
        from_json(json!({"template": crate_id.to_string(), "quantity": "1"})),
    )
    .unwrap();
    crate::bill_entry::commands::bill_header(
        cmd(&state, "bill_header"),
        from_json(json!({"customer": "batch1-customer", "date": "2025-04-30", "intent": "save"})),
    )
    .unwrap();
    check_count("bill_crate_post", 1, &mut || {
        crate::bill_entry::crate_row::bill_crate_post(
            cmd(&state, "bill_crate_post"),
            from_json(json!({"paid": "0"})),
        )
    });

    // Saved bill edit via sale_edit_save.
    crate::billing::sale_edit_open(
        cmd(&state, "sale_edit_open"),
        from_json(json!(posted_id.to_string())),
    )
    .unwrap();
    check_count("sale_edit_save(save)", 1, &mut || {
        crate::billing::sale_edit_save(
            cmd(&state, "sale_edit_save"),
            map(&[("qty_0", "3"), ("intent", "save")]),
        )
    });

    // Payment via receipt_save.
    crate::receipts::receipt_open(
        cmd(&state, "receipt_open"),
        Some("customers".into()),
        Some("batch1-customer".into()),
    )
    .unwrap();
    check_count("receipt_save", 1, &mut || {
        crate::receipts::receipt_save(
            cmd(&state, "receipt_save"),
            from_json(json!({
                "customer": "batch1-customer",
                "customer_q": "Synthetic Customer",
                "amount": "10",
                "mode": "Cash",
                "date": "2025-04-30",
                "note": ""
            })),
        )
    });

    // Customer save.
    crate::customers::customer_edit(cmd(&state, "customer_edit"), "new".into()).unwrap();
    check_count("customer_save", 1, &mut || {
        crate::customers::customer_save(
            cmd(&state, "customer_save"),
            from_json(json!({
                "id": "",
                "name": "Pull Test Buyer",
                "intent": "save"
            })),
        )
    });

    // GST invoice save.
    crate::gst_sales::gst_new(cmd(&state, "gst_new")).unwrap();
    check_count("gst_submit(save)", 1, &mut || {
        crate::gst_sales::gst_submit(
            cmd(&state, "gst_submit"),
            map(&[
                ("customer", "Synthetic Buyer"),
                ("date", "2025-04-30"),
                ("item_0", "Synthetic Lime"),
                ("hsn_0", "22029090"),
                ("unit_0", "Pkt"),
                ("qty_0", "1"),
                ("rate_0", "120"),
                ("gst_0", "12"),
                ("pack_0", "1"),
                ("intent", "save"),
            ]),
        )
    });

    // Received purchase order.
    crate::purchases::po_receive(
        cmd(&state, "po_receive"),
        from_json(json!(po_index.to_string())),
    )
    .unwrap();
    check_count("po_receive_save", 1, &mut || {
        crate::purchases::po_receive_save(
            cmd(&state, "po_receive_save"),
            map(&[
                ("po", &po_index.to_string()),
                ("date", "2025-04-30"),
                ("qty_0", "1"),
                ("rate_0", "90"),
            ]),
        )
    });

    // Point 3 intentional pre-action pulls:
    // - stock_count pulls once in stock.rs:62 before acting + once in deliver after commit = 2 (was 3).
    let (on_hand, on_hand_pieces, pack) = {
        let trial = state.lock().unwrap();
        let count = trial
            .posted
            .open_physical_count(Role::Owner, ProductId::new(1))
            .unwrap();
        (count.on_hand, count.on_hand_pieces, count.pack)
    };
    check_count("stock_count", 2, &mut || {
        crate::stock::stock_count(
            cmd(&state, "stock_count"),
            from_json(json!({
                "product": "1",
                "on_hand": on_hand.to_string(),
                "on_hand_pieces": on_hand_pieces.to_string(),
                "pack": pack.to_string(),
                "counted": on_hand.to_string(),
                "loose": "",
                "fridge": "1",
                "reason": "count",
                "note": ""
            })),
        )
    });

    assert!(
        once_failures.is_empty(),
        "unexpected pull counts: {once_failures:#?}"
    );
}

#[test]
fn unchanged_pull_does_not_load_or_rebuild_and_advances_as_of() {
    static CLOCK: AtomicU64 = AtomicU64::new(1_700_000_000_000);
    CLOCK.store(1_700_000_000_000, Ordering::Relaxed);
    let root = Root::new("pull-unchanged");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.authority =
        LocalAuthority::new(trial.authority.fixture().clone(), trial.directory.clone())
            .with_clock(|| CLOCK.load(Ordering::Relaxed));
    trial.projection.clear().unwrap();
    trial.refresh().unwrap();

    trial.reset_counts();
    let later = 1_700_000_000_000 + 300_000;
    CLOCK.store(later, Ordering::Relaxed);
    trial.refresh().unwrap();
    for tab in ["sales", "customers", "stock", "review", "settings"] {
        let html = trial.render(tab).unwrap();
        if matches!(tab, "sales" | "customers" | "stock" | "review") {
            let expected = as_of_text(later);
            assert!(
                html.contains(&expected),
                "{tab} should show {expected}: {html}"
            );
        }
    }
    assert!(trial.pulls() >= 6, "pulls={}", trial.pulls());
    assert_eq!(trial.loads(), 0, "unchanged pull must not load SQLite");
    assert_eq!(trial.rebuilds(), 0, "unchanged pull must not rebuild");

    // A real change loads and rebuilds exactly once.
    trial.reset_counts();
    trial
        .authority
        .submit(
            Role::Owner,
            &RequestId::new("other-device-cust").unwrap(),
            &Intent::SaveCustomer(CustomerContact {
                name: "Changed Shop".into(),
                ..Default::default()
            }),
        )
        .unwrap();
    trial.refresh().unwrap();
    assert_eq!(trial.pulls(), 1);
    assert_eq!(trial.loads(), 1);
    assert_eq!(trial.rebuilds(), 1);

    // Manager drafting reads from memory with zero pulls, loads or rebuilds.
    trial.set_owner(false).unwrap();
    trial.render("bill").unwrap();
    trial
        .bill_add(ProductId::new(1), std::num::NonZeroU32::MIN)
        .unwrap();
    trial.reset_counts();
    trial
        .bill_live(&crate::bill_entry::LineTerms::quantity("1", "2"))
        .unwrap();
    trial.bill_item_search("lime");
    trial.bill_customer_search("syn");
    trial
        .bill_header(crate::bill_entry::Header::new(
            "batch1-customer",
            "2025-04-30",
            None,
            crate::bill_entry::HeaderIntent::Select,
        ))
        .unwrap();
    assert_eq!(trial.pulls(), 0);
    assert_eq!(trial.loads(), 0);
    assert_eq!(trial.rebuilds(), 0);
}

#[test]
fn role_and_account_boundaries_clear_everything_kept_in_memory() {
    // 1. Downgrade (simulation re-pulls as Manager; no Owner data remains).
    let root = Root::new("mem-downgrade");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.render("bill").unwrap();
    trial
        .bill_add(ProductId::new(1), std::num::NonZeroU32::MIN)
        .unwrap();
    trial
        .bill_header(crate::bill_entry::Header::new(
            "batch1-customer",
            "2025-04-30",
            None,
            crate::bill_entry::HeaderIntent::Save,
        ))
        .unwrap();
    trial
        .sale_prepare(&crate::billing::Terms {
            date: "2025-04-30".into(),
            paid: "0".into(),
            mode: String::new(),
        })
        .unwrap();
    let serial = trial.posting.pending(Role::Owner).unwrap().serial();
    trial.sale_confirm(serial).unwrap();
    assert!(
        trial
            .posted
            .fixture
            .product_stock(ProductId::new(1))
            .is_some()
    );
    assert!(
        !trial
            .posted
            .fixture
            .stock_lot_quantities(Role::Owner, ProductId::new(1))
            .unwrap()
            .is_empty(),
        "Owner's in-memory view holds FIFO lots"
    );
    assert!(
        trial
            .posted
            .stored()
            .is_some_and(|s| s.snapshot.owner.is_some()),
        "Owner's in-memory projection holds Owner snapshot"
    );
    assert!(!trial.posted.balances().is_empty());

    trial.authority.set_granted(Some(Role::Manager));
    trial.refresh().unwrap();
    assert_eq!(trial.role(), Role::Manager);
    assert!(
        trial
            .posted
            .fixture
            .stock_lot_quantities(Role::Owner, ProductId::new(1))
            .unwrap()
            .is_empty(),
        "Manager's in-memory view must hold no FIFO lots"
    );
    assert!(
        trial
            .posted
            .stored()
            .is_some_and(|s| s.snapshot.owner.is_none()),
        "Manager's in-memory projection must hold no Owner snapshot"
    );

    // 1b. Downgrade with REST configured does not re-pull: nothing stays in memory.
    let root = Root::new("mem-downgrade-rest");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.rest_config = Some(crate::dev_authority::RestConfig {
        url: "http://127.0.0.1:9".into(),
        auth: "http://127.0.0.1:9".into(),
        apikey: String::new(),
    });
    assert!(
        trial
            .posted
            .fixture
            .product_stock(ProductId::new(1))
            .is_some()
    );
    trial.downgrade(Role::Manager).unwrap();
    assert_eq!(trial.role(), Role::Manager);
    assert!(
        trial
            .posted
            .fixture
            .product_stock(ProductId::new(1))
            .is_none()
    );
    assert!(trial.posted.stored().is_none());
    assert!(trial.posted.balances().is_empty());
    assert!(trial.directory.customers.is_empty());

    // 2. Revocation clears everything in memory.
    let root = Root::new("mem-revoke");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    assert!(
        trial
            .posted
            .fixture
            .product_stock(ProductId::new(1))
            .is_some()
    );
    assert!(!trial.directory.customers.is_empty());
    trial.authority.set_granted(None);
    trial.refresh().unwrap();
    assert!(trial.revoked);
    assert!(
        trial
            .posted
            .fixture
            .product_stock(ProductId::new(1))
            .is_none()
    );
    assert!(trial.posted.stored().is_none());
    assert!(trial.posted.balances().is_empty());
    assert!(trial.directory.customers.is_empty());

    // 3. Sign-out clears everything in memory.
    let root = Root::new("mem-logout");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    assert!(
        trial
            .posted
            .fixture
            .product_stock(ProductId::new(1))
            .is_some()
    );
    trial.end_session("Signed out.");
    assert!(
        trial
            .posted
            .fixture
            .product_stock(ProductId::new(1))
            .is_none()
    );
    assert!(trial.posted.stored().is_none());
    assert!(trial.posted.balances().is_empty());
    assert!(trial.directory.customers.is_empty());

    // 4. Account switch when the follow-up pull fails leaves nothing from the earlier account.
    let root = Root::new("mem-switch");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    assert!(
        trial
            .posted
            .fixture
            .product_stock(ProductId::new(1))
            .is_some()
    );
    trial.authority.fail_next_pulls(1);
    trial.switch_account("trial-b").unwrap();
    assert!(
        trial
            .posted
            .fixture
            .product_stock(ProductId::new(1))
            .is_none()
    );
    assert!(trial.posted.stored().is_none());
    assert!(trial.posted.balances().is_empty());

    // 5. Role switch when the follow-up pull fails leaves nothing from Owner in memory.
    let root = Root::new("mem-role-switch");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    assert!(
        trial
            .posted
            .fixture
            .product_stock(ProductId::new(1))
            .is_some()
    );
    trial.authority.fail_next_pulls(1);
    trial.set_owner(false).unwrap();
    assert!(
        trial
            .posted
            .fixture
            .product_stock(ProductId::new(1))
            .is_none()
    );
    assert!(trial.posted.stored().is_none());
    assert!(trial.posted.balances().is_empty());

    // 6. Panic in ipc.rs clears everything including directory customers.
    let root = Root::new("mem-panic");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.rest_config = Some(crate::dev_authority::RestConfig {
        url: "http://127.0.0.1:9".into(),
        auth: "http://127.0.0.1:9".into(),
        apikey: String::new(),
    });
    assert!(
        trial
            .posted
            .fixture
            .product_stock(ProductId::new(1))
            .is_some()
    );
    assert!(!trial.directory.customers.is_empty());
    let state = Mutex::new(trial);
    let err = crate::with(&cmd(&state, "screen"), "sales", |_| -> Result<(), String> {
        panic!("boom")
    });
    assert!(err.unwrap_err().contains("stopped unexpectedly"));
    // Locking via State::for_test recovers from poison and clears in-memory state.
    let command = cmd(&state, "screen");
    let guard = command.lock().unwrap();
    assert!(guard.session.is_none());
    assert!(
        guard
            .posted
            .fixture
            .product_stock(ProductId::new(1))
            .is_none()
    );
    assert!(guard.posted.stored().is_none());
    assert!(guard.posted.balances().is_empty());
    assert!(guard.directory.customers.is_empty());
}

#[test]
fn second_device_change_shows_only_after_opening_a_screen() {
    let root = Root::new("pull-second-device");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.render("customers").unwrap();
    trial.render("sales").unwrap();
    trial.render("bill").unwrap();

    // A second device adds a customer directly at the authority.
    trial
        .authority
        .submit(
            Role::Owner,
            &RequestId::new("second-device-buyer").unwrap(),
            &Intent::SaveCustomer(CustomerContact {
                name: "Second Device Buyer".into(),
                ..Default::default()
            }),
        )
        .unwrap();

    let state = Mutex::new(trial);
    state.lock().unwrap().reset_counts();

    let customers_html = crate::customers::customers_filter(
        cmd(&state, "customers_filter"),
        from_json(json!({"q": "", "mode": "all"})),
    )
    .unwrap();
    assert!(!customers_html.contains("Second Device Buyer"));

    let sales_html = crate::billing::sales_filter(
        cmd(&state, "sales_filter"),
        from_json(json!({"period": "all", "q": "", "from": "", "to": ""})),
    )
    .unwrap();
    assert!(!sales_html.contains("Second Device Buyer"));

    crate::bill_entry::commands::bill_add(
        cmd(&state, "bill_add"),
        from_json(json!({"product": "1", "quantity": "1"})),
    )
    .unwrap();
    crate::bill_entry::commands::bill_live(
        cmd(&state, "bill_live"),
        from_json(json!({"line": "1", "qty": "2", "_changed": "qty"})),
    )
    .unwrap();
    assert_eq!(state.lock().unwrap().pulls(), 0);

    // Opening a screen draws immediately with 0 pulls (does not see the second device yet).
    state.lock().unwrap().reset_counts();
    let customers_before =
        crate::commands::screen(cmd(&state, "screen"), "customers".into()).unwrap();
    assert_eq!(state.lock().unwrap().pulls(), 0);
    assert!(!customers_before.contains("Second Device Buyer"));

    // The background sync command pulls once and reports changed; redrawing shows the buyer.
    state.lock().unwrap().reset_counts();
    let reply = crate::commands::sync_pull(cmd(&state, "sync_pull"), "customers".into()).unwrap();
    assert_eq!(state.lock().unwrap().pulls(), 1);
    assert!(reply.changed && !reply.force);

    state.lock().unwrap().reset_counts();
    let customers_after =
        crate::commands::screen(cmd(&state, "screen"), "customers".into()).unwrap();
    assert_eq!(state.lock().unwrap().pulls(), 0);
    assert!(
        customers_after.contains("Second Device Buyer"),
        "{customers_after}"
    );
}
