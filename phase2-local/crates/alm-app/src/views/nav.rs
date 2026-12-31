//! Sidebar navigation and per-screen header actions (HTML NAV, L1896–1975).
use std::fmt::Write as _;

use super::icons;
use crate::gst_print::esc;

/// Sidebar sections follow the HTML NAV (L1896–1975); only ported screens are listed.
const NAV: &[(&str, &[(&str, &str)])] = &[
    (
        "Daily",
        &[
            ("counter", "Counter"),
            ("bill", "New Bill"),
            ("review", "Owner review"),
            ("sales", "Sales"),
            ("purchases", "Purchase Orders"),
            ("gstsales", "GST Sales"),
            ("expenses", "Cash Book"),
        ],
    ),
    (
        "Manage",
        &[
            ("customers", "Customers"),
            ("products", "Products"),
            ("crates", "Crates"),
            ("suppliers", "Suppliers"),
            ("stock", "Stock"),
            ("godown", "Godown"),
            ("reorder", "Reorder"),
            ("order", "Order Planner"),
        ],
    ),
    (
        "More",
        &[
            ("ratelist", "Rate List"),
            ("dashboard", "Dashboard"),
            ("reports", "Reports"),
            ("settings", "Settings"),
        ],
    ),
];

/// A screen's own header, where it depends on what the screen shows (the shop's name, the GST
/// form's number, a GST invoice's): its title, subtitle and top actions (`None`: the tab's own).
pub struct Header {
    pub title: String,
    pub subtitle: String,
    pub actions: Option<&'static str>,
}

pub fn tabs(active: &str, role: alm_core::Role) -> String {
    tabs_titled(active, role, None, None)
}

/// As [`tabs`], with the screen's own `header`, and a line about the `waiting` version of the app.
pub fn tabs_titled(
    active: &str,
    role: alm_core::Role,
    header: Option<&Header>,
    waiting: Option<&str>,
) -> String {
    let (title, subtitle) = match active {
        // `setHead` names the shop and the day here, and the period on the Dashboard.
        "counter" => ("Counter", ""),
        "customers" => ("Customers", "Contacts & credit ledger (udhaar)"),
        "expenses" => ("Cash Book", "Daily income & expenses"),
        "dashboard" => ("Dashboard", ""),
        "reports" => ("Reports", "Business performance"),
        "settings" => ("Settings", "Business profile · Backup"),
        "reorder" => (
            "Reorder Planner",
            if role == alm_core::Role::Owner {
                "Items running low + cheapest supplier"
            } else {
                "Items running low"
            },
        ),
        "stock" => ("Stock", "Live inventory (billing stock)"),
        "products" => ("Products", "Price list, margins & supplier comparison"),
        "suppliers" => ("Suppliers", "Where you buy stock from"),
        "crates" => ("Crates", "Reusable mixed-crate templates for quick billing"),
        "ratelist" => (
            "Rate List",
            "Tick the brands and items you want, then print or send",
        ),
        "purchases" => (
            "Purchase Orders",
            "Order stock — inventory updates only when goods are received",
        ),
        "order" => (
            "Order Planner",
            "Pick items into the cart, then create the purchase",
        ),
        "godown" => ("Godown", "Simple list of what's stored in the godown"),
        "review" => (
            "Owner review",
            "Review a saved Manager draft before posting",
        ),
        "sales" => ("Sales", "All cash memos & sale records"),
        "gst" => ("GST Tax Invoice", ""),
        "rateprint" => ("Rate List", "Print or save as PDF"),
        "estimate" => ("Estimate", "The saved bill: print, save as PDF or send"),
        "poprint" => ("Purchase Order", "Print or save as PDF"),
        "gstsales" => (
            "GST Sales",
            "Standalone GST tax invoices — does NOT change stock or customer balance",
        ),
        _ => ("New Bill", "A draft until it is posted"),
    };
    let (title, subtitle) = header.map_or((title, subtitle), |header| {
        (header.title.as_str(), header.subtitle.as_str())
    });
    let mut html = format!(
        r#"<template id="screen-nav" data-title="{}" data-subtitle="{}" data-tab="{}">"#,
        esc(title),
        esc(subtitle),
        esc(active)
    );
    for (section, items) in NAV {
        let _ = write!(html, r#"<div class="navsec">{section}</div>"#);
        for (tab, label) in *items {
            let (class, current) = if *tab == active {
                ("navitem on", " aria-current=\"page\"")
            } else {
                ("navitem", "")
            };
            let _ = write!(
                html,
                "<button type=\"button\" class=\"{class}\"{current} data-drop data-action=\"screen\" data-tab=\"{tab}\"><span class=\"ic\">{}</span><span>{label}</span></button>",
                icons::nav(tab)
            );
        }
    }
    if let Some(version) = waiting {
        html += &super::updates::update_line(version);
    }
    // Alt+N starts a fresh bill from any screen (L11646-11650).
    let _ = write!(
        html,
        r#"<button type="button" hidden data-alt-key="n" data-action="bill_new" data-from="{}" tabindex="-1" aria-hidden="true"></button>"#,
        esc(active)
    );
    html += "</template>";
    if let Some(actions) = header.and_then(|header| header.actions) {
        if !actions.is_empty() {
            let _ = write!(
                html,
                r#"<template id="screen-actions">{actions}</template>"#
            );
        }
        return html;
    }
    let owner = role == alm_core::Role::Owner;
    // Ordering is the Owner's (DEC-034).
    let new_order = |from: &str| {
        format!(
            r#"<button type="button" class="btn primary" data-action="po_new" data-from="{from}">＋ New Purchase Order</button>"#
        )
    };
    if active == "gstsales" && owner {
        html += r#"<template id="screen-actions"><button type="button" class="btn primary" data-action="gst_new">＋ New GST Invoice</button></template>"#;
    }
    if active == "expenses" && owner {
        html += r#"<template id="screen-actions"><button type="button" class="btn primary" data-action="cash_new">＋ Add Day Entry</button></template>"#;
    }
    if active == "customers" {
        html += r#"<template id="screen-actions"><button type="button" class="btn" data-action="receipt_open" data-from="customers">💵 Receive Payment</button><button type="button" class="btn primary" data-action="customer_edit" data-id="new">＋ Add Customer</button></template>"#;
    }
    if active == "dashboard" && owner {
        let _ = write!(
            html,
            r#"<template id="screen-actions"><button type="button" class="btn primary" data-action="bill_new" data-from="dashboard"><span class="bi">{}</span>New Bill</button><button type="button" class="btn" data-action="receipt_open" data-from="dashboard"><span class="bi">{}</span>Receive Payment</button></template>"#,
            icons::icon("bill", 15),
            icons::icon("cash", 15)
        );
    }
    if active == "sales" {
        let _ = write!(
            html,
            r#"<template id="screen-actions"><button type="button" class="btn primary" data-action="bill_new" data-from="sales"><span class="bi">{}</span>New Bill</button>{}</template>"#,
            icons::icon("bill", 15),
            // DEC-034: exports are the Owner's. The same file as Reports, whatever is in view
            // (`exportSalesCSV`).
            if owner {
                r#"<button type="button" class="btn" data-action="share_file" data-command="export_file" data-q="csv" data-saved="Sales CSV downloaded ✓">⬇ Export</button>"#
            } else {
                ""
            }
        );
    }
    if active == "suppliers" && owner {
        html += r#"<template id="screen-actions"><button type="button" class="btn" data-action="compare_open" data-id="" data-from="suppliers">⚖️ Compare Prices</button><button type="button" class="btn primary" data-action="supplier_edit" data-id="new">＋ Add Supplier</button></template>"#;
    }
    if active == "crates" {
        html += r#"<template id="screen-actions"><button type="button" class="btn primary" data-action="crate_new">＋ New Crate</button></template>"#;
    }
    if active == "products" && owner {
        html += r#"<template id="screen-actions"><button type="button" class="btn" data-action="compare_open" data-id="" data-from="products">⚖️ Compare Suppliers</button><button type="button" class="btn primary" data-action="product_new">＋ Add Product</button></template>"#;
    }
    if active == "reports" && owner {
        html += r#"<template id="screen-actions"><button type="button" class="btn" data-action="share_file" data-command="export_file" data-q="csv" data-saved="Sales CSV downloaded ✓">⬇ Sales CSV</button></template>"#;
    }
    if active == "order" && owner {
        let _ = write!(
            html,
            r#"<template id="screen-actions"><button type="button" class="btn" data-copy="order_copy_text" data-copied="{}">📋 Copy Plan</button></template>"#,
            alm_core::confirmation::order_planner::CopyPlanFeedback::Copied.message()
        );
    }
    if active == "godown" {
        html += r#"<template id="screen-actions"><button type="button" class="btn" data-copy="godown_copy_text" data-copied="Godown list copied ✓">📋 Copy List</button></template>"#;
    }
    if active == "ratelist" {
        html += r#"<template id="screen-actions"><button type="button" class="btn" data-copy="rate_copy_text">📋 Copy</button><button type="button" class="btn" data-action="print" data-tab="rateprint" data-title="Rate List">🖨️ Print</button><button type="button" class="btn" data-action="print" data-tab="rateprint" data-title="Rate List" data-said="In the dialog, choose 'Save as PDF'">📄 Save PDF</button><button type="button" class="btn wa" data-action="open_url" data-command="rate_whatsapp_url">💬 WhatsApp</button></template>"#;
    }
    if active == "stock" {
        // The Adjust Log is the Owner's: a Manager's book holds no count history.
        html += r#"<template id="screen-actions"><button type="button" class="btn" data-action="screen" data-tab="reorder">🔁 Reorder List</button>"#;
        if owner {
            html += r#"<button type="button" class="btn" data-action="stock_log">🧾 Adjust Log</button>"#;
            html += &new_order(active);
        }
        html += "</template>";
    }
    if active == "reorder" {
        html += r#"<template id="screen-actions"><button type="button" class="btn" data-copy="reorder_copy_text" data-copied="Reorder list copied ✓">📋 Copy List</button>"#;
        if owner {
            html += &new_order(active);
        }
        html += "</template>";
    }
    if active == "purchases" && owner {
        let _ = write!(
            html,
            r#"<template id="screen-actions">{}</template>"#,
            new_order(active)
        );
    }
    if active == "bill" {
        html += r#"<template id="screen-actions"><button type="button" class="btn ghost" data-drop data-action="bill_fresh">＋ Fresh Bill</button></template>"#;
    }
    html
}

/// The sidebar's footer and its dot class, which tell the shop's staff whether this device is up
/// to date: when the server last answered, or since when it does not. The built-in simulation is
/// named; a server's address is in the Owner's Settings.
pub fn footer_status(
    simulated: bool,
    status: crate::device::SyncStatus,
    utc_offset_minutes: i32,
) -> (String, &'static str) {
    let at = |ms| alm_core::projection::activity_time(ms, utc_offset_minutes);
    let (said, dot) = match status {
        crate::device::SyncStatus::Idle => ("Not synced yet".to_owned(), "syncdot off"),
        crate::device::SyncStatus::Synced { at_ms } => {
            (format!("Synced {}", at(at_ms)), "syncdot ok")
        }
        crate::device::SyncStatus::Offline { since_ms } => (
            format!("No connection since {}", at(since_ms)),
            "syncdot off",
        ),
        crate::device::SyncStatus::Problem { since_ms } => (
            format!("Sync problem since {}", at(since_ms)),
            "syncdot off",
        ),
    };
    match (simulated, status) {
        (false, _) => (said, dot),
        (true, crate::device::SyncStatus::Idle) => ("Built-in simulation".to_owned(), dot),
        (true, _) => (format!("Built-in simulation · {said}"), dot),
    }
}

/// The sidebar's account line and footer, from the session: the signed-in account and its role
/// (or "Not signed in"), and the latest sync status. When `sync_active` is true, the page runs
/// background pulls via `sync_pull`.
pub fn session_header(
    signed_in: Option<(&str, alm_core::Role)>,
    simulated: bool,
    status: crate::device::SyncStatus,
    utc_offset_minutes: i32,
    sync_active: bool,
) -> String {
    let account = signed_in.map_or_else(
        || "Not signed in".to_owned(),
        |(account, role)| {
            let role = match role {
                alm_core::Role::Owner => "Owner",
                alm_core::Role::Manager => "Manager",
            };
            format!("{account} · {role}")
        },
    );
    let (authority, dot) = footer_status(simulated, status, utc_offset_minutes);
    let sync = if sync_active {
        r#" data-sync="sync_pull""#
    } else {
        ""
    };
    format!(
        r#"<template id="screen-session" data-account="{}" data-authority="{}" data-dot="{dot}"{sync}></template>"#,
        esc(&account),
        esc(&authority)
    )
}
