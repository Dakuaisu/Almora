//! Rust-rendered screen fragments. HTML source: ALM_Business_Manager.html L329–352, L1994–2017.

mod backup;
mod bill;
mod cashbook;
mod compare;
mod counter;
mod crate_builder;
mod crates;
mod customers;
mod dashboard;
mod drafts;
mod godown;
mod gst;
mod gst_sales;
mod icons;
mod invoice;
mod legacy;
mod nav;
mod order;
mod payment;
mod po_form;
mod products;
mod purchases;
mod ratelist;
mod receipt;
mod reorder;
mod report_movement;
mod report_movement_state;
mod report_movement_totals;
mod reports;
mod sale_edit;
mod sales;
mod settings;
mod stock;
mod suppliers;
mod updates;
mod widgets;

pub use backup::{
    FILL_WORD, FillReview, FillStage, FillView, RestoredSummary, backup_section, fill_card,
};
pub use bill::{
    BillCustomerNote, BillView, OnServer, WALK_IN_CHOICE, bill_body, bill_screen, bill_status,
};
pub(crate) use bill::{UnsavedBill, unsaved_bill};
pub use cashbook::{CashBookView, cash_system_card, cashbook_screen};
pub use compare::{NEW_SUPPLIER, compare_dialog, compare_row, price_box, supplier_name_dialog};
pub use counter::counter_screen;
pub use crate_builder::{crate_builder, crate_builder_body};
pub use crates::crates_screen;
pub use customers::{
    CustomerForm, CustomersState, customer_ledger, customers_list, customers_screen, plain_rupees,
};
pub use dashboard::{DashDetail, collected_list, dashboard_screen, period_labels, sales_detail};
pub use drafts::{ReviewView, posting_review, review_screen};
pub use godown::{GodownState, godown_list, godown_screen};
pub use gst::{gst_screen, print_page};
pub(crate) use gst_sales::gst_parts;
pub use gst_sales::{GstQuestion, GstTyped, gst_form_number, gst_sales_screen};
pub use invoice::{InvoiceView, invoice_screen};
pub use legacy::{LegacyStage, legacy_card};
pub use nav::{Header, footer_status, session_header, tabs, tabs_titled};
pub use order::{OrderState, order_groups, order_groups_html, order_screen};
pub use payment::{
    EnteredPayment, PAY_TOTALS, PaymentView, mode_select, paid_now, paid_text, payment_buttons,
    payment_fields, payment_mode, payment_totals, total_line, typed_payment,
};
pub use po_form::po_form;
pub use products::{
    ProductAsk, ProductExtra, ProductsState, product_form, product_rate_box, products_list,
    products_screen,
};
pub use purchases::{PurchasesView, purchases_screen};
pub use ratelist::{rate_picker, ratelist_screen};
pub use receipt::{PaymentDialog, payment_balance, payment_dialog, receipt_customer_options};
pub use reorder::reorder_screen;
pub use report_movement::{ReportsView, movement, reports_page};
pub use report_movement_state::ReportsState;
pub use reports::reports_screen;
pub use sale_edit::{
    SaleEditView, sale_cancel_form, sale_edit_body, sale_edit_form, sale_restore_form,
};
#[cfg(test)]
pub use sales::sales_screen;
pub use sales::{Filter, SalesFilter, sales_list, sales_screen_with_inventory};
pub use settings::{FolderView, ProfileForm, SettingsView, settings_screen};
pub use stock::{StockState, stock_list, stock_screen};
pub use suppliers::{SuppliersState, suppliers_screen};
pub use updates::{UpdateOffer, UpdateState, UpdateView, installing_screen};
pub use widgets::{
    CODE_INPUT, DIGITS_CODE_INPUT, EMAIL_INPUT, PASSWORD_INPUT, SearchOption, URL_INPUT,
    confirm_dialog, denied, empty_row, guarded_modal, kpi, modal, money_r, notice, search_options,
    toast,
};
