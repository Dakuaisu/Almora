//! One-screen Tauri trial: a Manager draft, an Owner review and a standalone GST invoice.
//! Every rule lives in `alm-core`/`alm-store`; the page only displays returned HTML.
#![forbid(unsafe_code)]

#[cfg(test)]
mod adjust_log_tests;
mod backup;
#[cfg(test)]
mod batch2;
#[cfg(test)]
mod batch3;
#[cfg(test)]
mod batch4;
#[cfg(test)]
mod below_zero_tests;
mod bill_entry;
mod billing;
#[cfg(test)]
mod billing_tests;
#[cfg(test)]
mod cash_notes_tests;
mod cashbook;
mod commands;
mod compare;
mod copy;
#[cfg(test)]
mod counter_dashboard_tests;
#[cfg(test)]
mod crate_builder_tests;
mod crates;
mod credentials;
#[cfg(test)]
mod credentials_tests;
mod customers;
#[cfg(test)]
mod dec039_tests;
#[cfg(test)]
mod dec040_tests;
#[cfg(test)]
mod dec041_tests;
mod dev_authority;
mod device;
mod device_log;
#[cfg(test)]
mod device_tests;
#[cfg(test)]
mod field_attribute_tests;
mod file_pick;
mod folder_backup;
#[cfg(test)]
mod follow_tests;
mod godown;
#[cfg(test)]
mod godown_tests;
mod gst_migration;
mod gst_print;
mod gst_sales;
mod image;
mod ipc;
mod legacy_import;
#[cfg(test)]
mod lists_tests;
#[cfg(test)]
mod manager_tests;
#[cfg(test)]
mod messages_tests;
mod navigation;
#[cfg(test)]
mod once_tests;
#[cfg(test)]
mod one_press_tests;
mod order;
#[cfg(test)]
mod order_groups_tests;
mod outputs;
#[cfg(test)]
mod part_quantity_tests;
mod po_form;
#[cfg(test)]
mod po_form_tests;
#[cfg(test)]
mod product_tax_tests;
mod products;
#[cfg(test)]
mod products_dialog_tests;
#[cfg(test)]
mod products_pack_tests;
#[cfg(test)]
mod pull_tests;
mod purchases;
mod quantity_display;
#[cfg(test)]
mod rate_select_tests;
mod receipts;
mod refusals;
mod reminders;
mod render;
#[cfg(test)]
mod report_movement_tests;
#[cfg(test)]
mod rest_e2e;
#[cfg(test)]
mod restart_tests;
mod sale_edit;
#[cfg(test)]
mod sale_edit_tests;
#[cfg(test)]
mod scale_tests;
#[cfg(test)]
mod screen_tests;
#[cfg(test)]
mod second_audit_tests;
mod session_policy;
#[cfg(test)]
mod session_policy_tests;
mod settings;
#[cfg(test)]
mod settings_tests;
mod shop_day;
#[cfg(test)]
mod shop_details_tests;
#[cfg(test)]
mod stale_post_tests;
mod stock;
#[cfg(test)]
mod supplier_tests;
mod suppliers;
#[cfg(test)]
mod sync_tests;
#[cfg(test)]
mod total_invariant_tests;
mod trial;
mod updates;
mod views;
#[cfg(test)]
mod walk_in_tests;
#[cfg(test)]
mod whatsapp_tests;

#[cfg(test)]
use std::num::NonZeroU32;
use std::sync::Mutex;

use crate::ipc::State;
#[cfg(test)]
use alm_core::confirmation::ConfirmationFixture;
#[cfg(test)]
use alm_core::{BillDate, DraftId, ProvisionalDraft, Role};
#[cfg(test)]
use alm_core::{DraftCustomer, DraftLine, ProductId};
use tauri::Manager;

pub(crate) use trial::{AppState, Trial};
#[cfg(test)]
pub(crate) use trial::{SELLER, TRIAL_BILL};

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn refusal(error: impl std::fmt::Debug) -> String {
    refusals::user_message(&format!("{error:?}"))
}

fn with<T>(
    state: &State<'_, AppState>,
    tab: &str,
    change: impl FnOnce(&mut Trial) -> Result<T, String>,
) -> Result<String, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut trial = state.lock()?;
        let had_session = !trial.signed_out() && !trial.revoked;
        if let Err(error) = change(&mut trial) {
            if had_session && (trial.signed_out() || trial.revoked) {
                if trial.message.is_empty() {
                    trial.message = error;
                }
                return trial.draw(tab);
            }
            return Err(error);
        }
        trial.draw(tab)
    }))
    .unwrap_or_else(|_| {
        Err("The command stopped unexpectedly. Check its status before retrying.".into())
    })
}

/// Names the wrong box for the page to scroll to, focus and select (as `file_pick` uses `COPY\t`).
pub(crate) fn field_error(id: &str, message: &str) -> String {
    format!("FIELD\t{id}\t{message}")
}

/// As [`with`], for a command that returns its own HTML fragment (or screen).
fn with_html(
    state: &State<'_, AppState>,
    run: impl FnOnce(&mut Trial) -> Result<String, String>,
) -> Result<String, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut trial = state.lock()?;
        run(&mut trial)
    }))
    .unwrap_or_else(|_| {
        Err("The command stopped unexpectedly. Check its status before retrying.".into())
    })
}

/// As [`with`], for a command whose outcome decides the screen drawn after it.
fn with_screen(
    state: &State<'_, AppState>,
    change: impl FnOnce(&mut Trial) -> Result<&'static str, String>,
) -> Result<String, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut trial = state.lock()?;
        let had_session = !trial.signed_out() && !trial.revoked;
        let tab = match change(&mut trial) {
            Ok(tab) => tab,
            Err(error) => {
                if had_session && (trial.signed_out() || trial.revoked) {
                    if trial.message.is_empty() {
                        trial.message = error;
                    }
                    return trial.draw("review");
                }
                return Err(error);
            }
        };
        trial.draw(tab)
    }))
    .unwrap_or_else(|_| {
        Err("The command stopped unexpectedly. Check its status before retrying.".into())
    })
}

/// As [`with`], for a command that posts a bill: the saved bill opens after it, or, while this
/// device does not hold the bill yet or the post was refused as stale, the screen `change`
/// returns (the one it was posted from, or Owner review to review the bill again).
fn with_post(
    state: &State<'_, AppState>,
    change: impl FnOnce(&mut Trial) -> Result<&'static str, String>,
) -> Result<String, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut trial = state.lock()?;
        let had_session = !trial.signed_out() && !trial.revoked;
        let previous = match change(&mut trial) {
            Ok(previous) => previous,
            Err(error) => {
                if had_session && (trial.signed_out() || trial.revoked) {
                    if trial.message.is_empty() {
                        trial.message = error;
                    }
                    return trial.draw("review");
                }
                return Err(error);
            }
        };
        trial.after_post(previous)
    }))
    .unwrap_or_else(|_| {
        Err("The command stopped unexpectedly. Check its status before retrying.".into())
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let rehearsal = shop_day::Run::from_launch().expect("invalid offline rehearsal launch");
    let mut context = tauri::generate_context!();
    if let Some(run) = &rehearsal {
        for window in &mut context.config_mut().app.windows {
            window.incognito = true;
            window.data_directory = Some(run.root.join("webview"));
        }
    }
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri::plugin::Builder::<tauri::Wry, ()>::new("local-navigation")
                .on_navigation(|_, url| navigation::local_navigation(url))
                .build(),
        );
    #[cfg(target_os = "android")]
    let builder = builder.plugin(credentials::plugin());
    builder
        .setup(move |app| {
            if let Some(run) = rehearsal {
                let root = run.root.clone();
                let trial = Trial::open_shop_day(&root, run)?;
                app.manage(Mutex::new(trial));
                return Ok(());
            }
            let root = app.path().app_data_dir()?;
            std::fs::create_dir_all(&root)?;
            let version = &app.package_info().version;
            let version = updates::Version::new(version.major, version.minor, version.patch);
            // Until the version before has closed, its files are not opened.
            let claim = match updates::claim(&root, version, std::time::Duration::from_secs(10)) {
                Ok(claim) => claim,
                Err(why) => {
                    updates::refuse_to_open(app.handle(), &why);
                    return Ok(());
                }
            };
            let mut trial = Trial::open(&root, None).inspect_err(|error| {
                eprintln!("ALM setup failed at {}: {error}", root.display());
            })?;
            #[cfg(mobile)]
            {
                trial.outputs = app.path().app_cache_dir()?.join("outputs");
            }
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            {
                trial.credentials = Box::new(credentials::PlatformStore::new(credentials::APP_ID));
            }
            #[cfg(target_os = "android")]
            {
                let handle = app.state::<credentials::SecretsHandle>().0.clone();
                trial.credentials = Box::new(credentials::PlatformStore(handle));
            }
            // Open any saved session metadata from disk on the first `start`, never blocking setup
            // or contacting the network.
            trial.sync.open_saved_pending = true;
            trial.updates = updates::Updates::open(
                &root,
                app.config().plugins.0.get("updater"),
                version,
                claim.updated,
                trial.now_ms(),
            );
            // Without its settings the plugin would stop the app from opening.
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            if trial.updates.on()
                && let Err(error) =
                    (app.handle()).plugin(tauri_plugin_updater::Builder::new().build())
            {
                eprintln!("ALM update: {error}");
                trial.updates = updates::Updates::off(version);
            }
            app.manage(claim);
            app.manage(Mutex::new(trial));
            folder_backup::start(app.handle())?;
            updates::start(app.handle())?;
            Ok(())
        })
        .invoke_handler({
            let dispatch: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = tauri::generate_handler![
                commands::start,
                commands::screen,
                commands::sync_pull,
                bill_entry::commands::bill_fresh,
                bill_entry::commands::bill_header,
                bill_entry::commands::bill_header_live,
                bill_entry::commands::bill_add,
                bill_entry::commands::bill_quantity,
                bill_entry::commands::bill_remove,
                bill_entry::blank_rows::bill_row_add,
                bill_entry::blank_rows::bill_row_remove,
                bill_entry::blank_rows::bill_row_typed,
                bill_entry::commands::bill_open,
                bill_entry::commands::bill_new,
                bill_entry::commands::bill_new_discard,
                bill_entry::commands::bill_new_continue,
                bill_entry::commands::bill_new_close,
                bill_entry::commands::bill_live,
                bill_entry::commands::bill_customer_search,
                bill_entry::commands::bill_item_search,
                bill_entry::crate_row::bill_crate_add,
                bill_entry::crate_builder::bill_crate_build,
                bill_entry::crate_builder::bill_crate_builder,
                bill_entry::crate_builder::bill_crate_live,
                bill_entry::crate_builder::bill_crate_builder_close,
                bill_entry::crate_builder::sale_edit_crate_builder,
                bill_entry::crate_builder::sale_edit_crate_close,
                bill_entry::crate_builder::bill_crate_item_search,
                bill_entry::crate_row::bill_crate_quantity,
                bill_entry::crate_row::bill_crate_row_live,
                bill_entry::crate_row::bill_crate_remove,
                commands::review_role,
                dev_authority::settings_rest,
                dev_authority::settings_rest_off,
                dev_authority::rest_login,
                dev_authority::rest_logout,
                device::account::outbox_check,
                device::account::outbox_retry,
                device::account::outbox_remove,
                device::account::outbox_another,
                device::account::account_switch,
                billing::pay_live,
                billing::sale_prepare,
                billing::sale_confirm,
                billing::sales_filter,
                billing::sales_filter_live,
                billing::sale_cancel_open,
                billing::sale_cancel,
                billing::sale_cancel_close,
                billing::sale_restore_open,
                billing::sale_restore,
                billing::sale_restore_close,
                billing::sale_edit_open,
                billing::sale_edit_close,
                billing::sale_edit_save,
                billing::sale_edit_live,
                billing::sale_edit_customer_search,
                billing::sale_edit_item_search,
                outputs::platform::bill_image_share,
                outputs::platform::po_image_share,
                outputs::platform::open_url,
                outputs::platform::link_paste,
                reminders::customer_reminder_url,
                reminders::bill_whatsapp_url,
                reminders::bill_chat_url,
                reminders::po_whatsapp_url,
                reminders::po_chat_url,
                outputs::export::export_file,
                outputs::export::print_open,
                outputs::export::invoice_balance,
                outputs::export::invoice_close,
                settings::settings_profile,
                settings::settings_theme,
                settings::settings_balance,
                settings::settings_privacy,
                backup::backup_create,
                backup::backup_restore,
                backup::backup_share,
                backup::fill::backup_fill_open,
                backup::fill::backup_fill,
                backup::fill::backup_fill_close,
                folder_backup::commands::folder_choose,
                folder_backup::commands::folder_save,
                folder_backup::commands::folder_stop,
                updates::commands::update_check,
                updates::commands::update_now,
                updates::commands::update_open,
                updates::commands::update_done,
                receipts::receipt_save,
                receipts::receipt_open,
                receipts::receipt_close,
                receipts::receipt_live,
                customers::customers_filter,
                customers::customers_filter_live,
                customers::customer_open,
                customers::customer_close,
                customers::customer_edit,
                customers::customer_save,
                customers::customer_delete,
                customers::customer_delete_close,
                cashbook::cash_entry,
                cashbook::cash_new,
                cashbook::cash_edit,
                cashbook::cash_close,
                cashbook::cash_delete,
                cashbook::cash_delete_close,
                cashbook::cash_live,
                commands::dash_period,
                commands::dash_detail,
                commands::dash_detail_close,
                commands::sales_detail,
                commands::sales_detail_close,
                commands::reports_movement,
                commands::reports_date,
                commands::reports_date_live,
                copy::reorder_copy_text,
                copy::rate_copy_text,
                copy::rate_whatsapp_url,
                copy::godown_copy_text,
                copy::receipt_customer_search,
                copy::gst_item_search,
                copy::godown_item_search,
                stock::stock_filter,
                stock::stock_filter_live,
                stock::stock_lots,
                stock::stock_lots_close,
                stock::stock_log,
                stock::stock_log_close,
                stock::stock_count,
                stock::stock_adjust,
                stock::stock_adjust_close,
                godown::godown_save,
                godown::godown_delete,
                godown::godown_delete_close,
                godown::godown_filter,
                godown::godown_filter_live,
                gst_sales::gst_new,
                gst_sales::gst_edit,
                gst_sales::gst_submit,
                gst_sales::gst_live,
                gst_sales::gst_back,
                gst_sales::gst_cancel_open,
                gst_sales::gst_delete_open,
                gst_sales::gst_ask_close,
                gst_sales::gst_cancel,
                gst_sales::gst_delete,
                gst_sales::gst_view,
                gst_sales::gst_customer_search,
                products::products_filter,
                products::products_filter_live,
                products::product_new,
                products::product_edit,
                products::product_save,
                products::product_close,
                products::product_delete_open,
                products::product_delete,
                products::product_delete_close,
                products::product_preview,
                suppliers::supplier_edit,
                suppliers::supplier_close,
                suppliers::supplier_save,
                suppliers::supplier_delete,
                suppliers::supplier_delete_close,
                suppliers::supplier_whatsapp_url,
                compare::compare_open,
                compare::compare_close,
                compare::supplier_quotes,
                compare::price_supplier_ask,
                compare::price_supplier_close,
                compare::price_supplier_add,
                order::order_add,
                order::order_qty,
                order::order_remove,
                order::order_clear,
                order::order_copy_text,
                order::order_low,
                order::order_mode,
                order::order_search,
                order::order_search_live,
                order::order_typed,
                order::order_checkout,
                purchases::po_receive,
                purchases::po_view,
                purchases::po_dialog_close,
                purchases::po_receive_save,
                purchases::po_close,
                purchases::po_close_keep,
                purchases::po_delete_open,
                purchases::po_delete,
                po_form::po_new,
                po_form::po_edit,
                po_form::po_form,
                po_form::po_form_close,
                po_form::po_item_search,
                po_form::po_supplier_search,
                crates::crate_new,
                crates::crate_edit,
                crates::crate_submit,
                crates::crate_close,
                crates::crate_delete_open,
                crates::crate_delete,
                legacy_import::legacy_dry_run,
                legacy_import::legacy_import_confirm,
                legacy_import::legacy_close,
                legacy_import::legacy_resolve,
                file_pick::file_pick,
                file_pick::file_picked,
                commands::rate_brand,
                commands::rate_shown,
                commands::rate_group,
                commands::rate_search,
                commands::rate_search_live,
                commands::rate_toggle,
                commands::print_page,
                commands::share_text
            ];
            move |invoke: tauri::ipc::Invoke<tauri::Wry>| {
                if session_policy::classify(invoke.message.command()).is_none() {
                    invoke.resolver.reject("Unknown command policy.");
                    true
                } else {
                    dispatch(invoke)
                }
            }
        })
        .run(context)
        .expect("error while running the ALM trial");
}
