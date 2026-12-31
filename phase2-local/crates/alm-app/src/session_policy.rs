//! Who may run each registered command: the DEC-034 matrix (`alm_core::permissions`) through one
//! capability per command. The authority checks the same matrix again; this gate only keeps the
//! app from offering what it would refuse.
use alm_core::permissions::{self, Capability as C};

use crate::Trial;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Access {
    Public,
    Session,
    Simulation,
    Switch,
    /// Signed in, not revoked, and the account's role may use the capability.
    Gate(C),
}

pub(crate) fn classify(command: &str) -> Option<Access> {
    let capability = match command {
        // A version that waits when the app opens is installed before anyone signs in.
        "start" | "screen" | "rest_login" | "rest_logout" | "update_open" | "update_done" => {
            return Some(Access::Public);
        }
        // The "Unsaved bill" question is asked on the locked page too, before a sign-out; a bill it
        // goes on to checks its own capability.
        "sync_pull" | "bill_new_discard" | "bill_new_close" => return Some(Access::Session),
        "account_switch" => return Some(Access::Switch),
        "review_role" => return Some(Access::Simulation),
        "bill_fresh"
        | "bill_header"
        | "bill_header_live"
        | "bill_add"
        | "bill_quantity"
        | "bill_remove"
        | "bill_row_add"
        | "bill_row_remove"
        | "bill_row_typed"
        | "bill_open"
        | "bill_live"
        | "bill_customer_search"
        | "bill_item_search"
        | "bill_crate_add"
        | "bill_crate_quantity"
        | "bill_crate_row_live"
        | "bill_crate_remove"
        | "bill_crate_build"
        | "bill_crate_builder"
        | "bill_crate_live"
        | "bill_crate_builder_close"
        | "bill_crate_item_search"
        | "bill_new"
        | "bill_new_continue" => C::NewBill,
        "pay_live" => C::PostSale,
        "settings_theme" | "settings_balance" | "settings_privacy" | "update_check"
        | "update_now" => C::DeviceAppearance,
        "settings_rest" | "settings_rest_off" => C::AuthorityConnection,
        "outbox_check" | "outbox_retry" | "outbox_remove" | "outbox_another" => C::RequestStatus,
        "sale_prepare" | "sale_confirm" => C::OwnerReview,
        "sales_filter" | "sales_filter_live" | "sales_detail_close" => C::Sales,
        "sales_detail" => C::CashBookHistory,
        "sale_cancel_open" | "sale_cancel" | "sale_cancel_close" => C::CancelSale,
        "sale_restore_open" | "sale_restore" | "sale_restore_close" => C::RestoreSale,
        "sale_edit_open"
        | "sale_edit_close"
        | "sale_edit_save"
        | "sale_edit_live"
        | "sale_edit_customer_search"
        | "sale_edit_crate_builder"
        | "sale_edit_crate_close"
        | "sale_edit_item_search" => C::EditSale,
        "bill_image_share" | "open_url" | "link_paste" | "bill_whatsapp_url" | "bill_chat_url" => {
            C::ShareBill
        }
        "customer_reminder_url" => C::Customers,
        "po_image_share" | "po_chat_url" | "po_whatsapp_url" => C::PrintPurchaseOrder,
        "export_file" => C::Export,
        // The PO print view is checked again for its own row (`PrintPurchaseOrder`).
        "print_open" | "invoice_balance" | "invoice_close" => C::PrintEstimate,
        "print_page" => C::PrintBill,
        "settings_profile" => C::Settings,
        "backup_create" | "backup_restore" | "backup_share" | "folder_choose" | "folder_save"
        | "folder_stop" => C::Backup,
        "backup_fill_open" | "backup_fill" | "backup_fill_close" => C::FillFromBackup,
        "receipt_save"
        | "receipt_customer_search"
        | "receipt_open"
        | "receipt_close"
        | "receipt_live" => C::RecordReceipt,
        "customers_filter" | "customers_filter_live" | "customer_close" => C::Customers,
        "customer_edit" | "customer_save" => C::SaveCustomer,
        "customer_delete" | "customer_delete_close" => C::DeleteCustomer,
        "customer_open" => C::CustomerLedger,
        "cash_entry" | "cash_new" | "cash_close" | "cash_live" => C::CashBook,
        "cash_edit" => C::EditCashDay,
        "cash_delete" | "cash_delete_close" => C::DeleteCashDay,
        "dash_period" | "dash_detail" | "dash_detail_close" => C::Dashboard,
        "reports_movement" | "reports_date" | "reports_date_live" => C::Reports,
        "reorder_copy_text" => C::Reorder,
        "rate_copy_text" | "rate_whatsapp_url" | "rate_brand" | "rate_group" | "rate_search"
        | "rate_toggle" | "rate_shown" | "rate_search_live" => C::RateList,
        "godown_copy_text" | "godown_item_search" | "godown_filter" | "godown_filter_live" => {
            C::Godown
        }
        "godown_save" => C::SaveGodown,
        "godown_delete" | "godown_delete_close" => C::DeleteGodown,
        "gst_item_search"
        | "gst_new"
        | "gst_edit"
        | "gst_submit"
        | "gst_live"
        | "gst_back"
        | "gst_cancel_open"
        | "gst_delete_open"
        | "gst_ask_close"
        | "gst_cancel"
        | "gst_delete"
        | "gst_view"
        | "gst_customer_search"
        | "share_text" => C::GstSales,
        "stock_filter" | "stock_filter_live" => C::Stock,
        "stock_lots" | "stock_lots_close" | "stock_log" | "stock_log_close" => C::StockLots,
        "stock_count" | "stock_adjust" | "stock_adjust_close" => C::CountStock,
        "products_filter"
        | "products_filter_live"
        | "product_new"
        | "product_edit"
        | "product_save"
        | "product_close"
        | "product_delete_open"
        | "product_delete"
        | "product_delete_close"
        | "product_preview" => C::Products,
        "supplier_edit" | "supplier_close" | "supplier_whatsapp_url" => C::Suppliers,
        "supplier_save" | "price_supplier_ask" | "price_supplier_close" | "price_supplier_add" => {
            C::AddSupplier
        }
        "supplier_delete" | "supplier_delete_close" => C::DeleteSupplier,
        "compare_open" | "compare_close" | "supplier_quotes" => C::SetSupplierPrices,
        "order_add" | "order_qty" | "order_remove" | "order_clear" | "order_copy_text"
        | "order_low" | "order_mode" | "order_search" | "order_search_live" | "order_typed"
        | "order_checkout" => C::OrderPlanner,
        "po_new" | "po_edit" | "po_form" | "po_form_close" | "po_item_search"
        | "po_supplier_search" => C::SavePurchaseOrder,
        "po_view" | "po_receive" | "po_dialog_close" => C::Purchases,
        "po_receive_save" => C::ReceiveGoods,
        "po_close" | "po_close_keep" => C::ClosePurchaseOrder,
        "po_delete_open" | "po_delete" => C::DeletePurchaseOrder,
        "crate_new" | "crate_edit" | "crate_close" => C::Crates,
        "crate_submit" => C::SaveCrate,
        "crate_delete_open" | "crate_delete" => C::DeleteCrate,
        "legacy_dry_run"
        | "legacy_import_confirm"
        | "legacy_close"
        | "legacy_resolve"
        | "file_pick"
        | "file_picked" => C::LegacyImport,
        _ => return None,
    };
    Some(Access::Gate(capability))
}

/// The capability a screen tab needs (`None`: not a screen).
pub(crate) fn screen(tab: &str) -> Option<C> {
    Some(match tab {
        "bill" | "draft" => C::NewBill,
        "review" => C::OwnerReview,
        "sales" => C::Sales,
        "counter" => C::Counter,
        "customers" => C::Customers,
        "expenses" => C::CashBook,
        "dashboard" => C::Dashboard,
        "reorder" => C::Reorder,
        "stock" => C::Stock,
        "godown" => C::Godown,
        "gstsales" | "gst" => C::GstSales,
        "products" => C::Products,
        "suppliers" => C::Suppliers,
        "order" => C::OrderPlanner,
        "purchases" => C::Purchases,
        "crates" => C::Crates,
        "ratelist" | "rateprint" => C::RateList,
        "reports" => C::Reports,
        // A Manager's Settings tab holds this device's appearance only.
        "settings" => C::DeviceAppearance,
        "estimate" => C::PrintEstimate,
        "poprint" => C::PrintPurchaseOrder,
        _ => return None,
    })
}

/// A screen tab as the `'static` name the app keeps (`None`: not a screen).
pub(crate) fn screen_name(tab: &str) -> Option<&'static str> {
    const TABS: [&str; 23] = [
        "bill",
        "review",
        "sales",
        "counter",
        "customers",
        "expenses",
        "dashboard",
        "reorder",
        "stock",
        "godown",
        "gstsales",
        "gst",
        "products",
        "suppliers",
        "order",
        "purchases",
        "crates",
        "ratelist",
        "rateprint",
        "reports",
        "settings",
        "estimate",
        "poprint",
    ];
    TABS.iter().find(|name| **name == tab).copied()
}

pub(crate) fn authorize(trial: &Trial, access: Access) -> Result<(), String> {
    match access {
        Access::Public => Ok(()),
        Access::Session => trial.require_session(),
        Access::Switch if trial.rest_config.is_none() && trial.session.is_none() => Ok(()),
        Access::Switch => Err("Sign out to switch accounts.".into()),
        Access::Simulation if trial.rest_config.is_some() || trial.session.is_some() => {
            Err("The role comes from your account.".into())
        }
        Access::Simulation => trial.require_session(),
        Access::Gate(capability) => trial.require(capability).map(drop),
    }
}

pub(crate) const OFFLINE_LOCKED: &str =
    "This device is locked until it connects to the server again.";

impl Trial {
    /// Signed in and not revoked.
    pub(crate) fn require_session(&self) -> Result<(), String> {
        if self.revoked {
            return Err(crate::trial::REVOKED.into());
        }
        if self.signed_out() {
            return Err("Sign in first.".into());
        }
        Ok(())
    }

    /// The role, when it may use `capability` (DEC-034); a signed-in session acts with the
    /// lesser of the account's role and the role the device shows.
    pub(crate) fn require(&self, capability: C) -> Result<alm_core::Role, String> {
        self.require_session()?;
        if self.offline_locked() {
            return Err(OFFLINE_LOCKED.into());
        }
        let role = match &self.session {
            Some(session) if session.role() != Some(self.role()) => alm_core::Role::Manager,
            _ => self.role(),
        };
        if permissions::allows(role, capability) {
            Ok(role)
        } else {
            Err(crate::refusals::OWNER_ONLY.into())
        }
    }
}
