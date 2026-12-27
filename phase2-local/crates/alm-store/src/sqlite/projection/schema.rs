//! The projection file's tables: shared, book and Owner-only.
use rusqlite::{Connection, Transaction};

use alm_core::Role;

pub(super) const SHARED_TABLES: &str = "
CREATE TABLE projection_scope (account_hex TEXT NOT NULL, role TEXT NOT NULL) STRICT;
CREATE TABLE projection_checkpoint (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    checkpoint INTEGER NOT NULL CHECK (checkpoint >= 0),
    as_of_ms INTEGER NOT NULL CHECK (as_of_ms >= 0)
) STRICT;
CREATE TABLE projected_notes (
    id INTEGER PRIMARY KEY CHECK (id = 1), sales_unsupported TEXT
) STRICT;
CREATE TABLE projected_sales (
    position INTEGER PRIMARY KEY, draft_id TEXT NOT NULL, invoice INTEGER NOT NULL,
    date TEXT NOT NULL, customer TEXT NOT NULL, items TEXT NOT NULL, lines INTEGER NOT NULL,
    packets INTEGER NOT NULL, total INTEGER NOT NULL, paid INTEGER NOT NULL,
    online INTEGER NOT NULL, cancelled INTEGER NOT NULL, balance INTEGER NOT NULL
) STRICT;
CREATE TABLE projected_receipts (
    position INTEGER PRIMARY KEY, slot INTEGER NOT NULL, date TEXT NOT NULL,
    customer TEXT NOT NULL, amount INTEGER NOT NULL, online INTEGER NOT NULL
) STRICT;
CREATE TABLE projected_customers (
    position INTEGER PRIMARY KEY, id TEXT NOT NULL, name TEXT NOT NULL, balance INTEGER NOT NULL
) STRICT;
CREATE TABLE projected_stock (
    position INTEGER PRIMARY KEY, product INTEGER NOT NULL, item TEXT NOT NULL,
    brand TEXT NOT NULL, on_hand INTEGER NOT NULL, reorder_level INTEGER NOT NULL
) STRICT;
CREATE TABLE projected_catalog (
    position INTEGER PRIMARY KEY, id INTEGER NOT NULL, name TEXT NOT NULL, rate INTEGER NOT NULL
) STRICT;
CREATE TABLE projected_cash_days (
    position INTEGER PRIMARY KEY, id INTEGER NOT NULL, date TEXT NOT NULL,
    cash INTEGER NOT NULL, paytm INTEGER NOT NULL, phonepe INTEGER NOT NULL,
    goods INTEGER NOT NULL, misc INTEGER NOT NULL, salary INTEGER NOT NULL, debt INTEGER NOT NULL
) STRICT;
";

/// Added with the catalog, purchasing, crate, godown and GST screens; created on older files.
pub(super) const BOOK_TABLES: &str = "
CREATE TABLE IF NOT EXISTS projected_customer_contacts (
    position INTEGER PRIMARY KEY, mobile TEXT NOT NULL, addr1 TEXT NOT NULL, addr2 TEXT NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS projected_products (
    position INTEGER PRIMARY KEY, id INTEGER NOT NULL, item TEXT NOT NULL, brand TEXT NOT NULL,
    sell INTEGER NOT NULL, reorder_level INTEGER NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS projected_suppliers (
    position INTEGER PRIMARY KEY, id INTEGER NOT NULL, name TEXT NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS projected_crates (
    position INTEGER PRIMARY KEY, id INTEGER NOT NULL, name TEXT NOT NULL,
    price INTEGER NOT NULL, components INTEGER NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS projected_godown (
    position INTEGER PRIMARY KEY, item TEXT NOT NULL, cases INTEGER NOT NULL, note TEXT NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS projected_gst_bills (
    position INTEGER PRIMARY KEY, id INTEGER NOT NULL, number INTEGER NOT NULL,
    date TEXT NOT NULL, customer TEXT NOT NULL, cancelled INTEGER NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS projected_customer_names (
    position INTEGER PRIMARY KEY, id TEXT NOT NULL, name TEXT NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS projected_manager_book (section TEXT PRIMARY KEY, body TEXT NOT NULL) STRICT;
CREATE TABLE IF NOT EXISTS projected_manager_loading (
    id INTEGER PRIMARY KEY CHECK (id = 1), rate INTEGER NOT NULL
) STRICT;
";

/// DEC-039: Pack Size, Unit and MRP beside the Products rows and the catalog (by position).
pub(super) const LABEL_TABLES: &str = "
CREATE TABLE IF NOT EXISTS projected_product_labels (
    position INTEGER PRIMARY KEY, pack_size TEXT NOT NULL, uom TEXT NOT NULL,
    mrp INTEGER CHECK (mrp >= 0)
) STRICT;
CREATE TABLE IF NOT EXISTS projected_catalog_labels (
    position INTEGER PRIMARY KEY, pack_size TEXT NOT NULL, uom TEXT NOT NULL,
    mrp INTEGER CHECK (mrp >= 0), pack INTEGER NOT NULL CHECK (pack > 0)
) STRICT;
";

/// DEC-040: the Sales rows (by position) whose Payment Mode is Credit; online is the sales row's
/// own column. Created on older files too, whose rows are all cash or online.
pub(super) const MODE_TABLES: &str = "
CREATE TABLE IF NOT EXISTS projected_credit_sales (position INTEGER PRIMARY KEY) STRICT;
";

/// The Reason each cancelled Sales row (by position) was cancelled with. Created on older files
/// too: no bill had a Reason before it.
pub(super) const REASON_TABLES: &str = "
CREATE TABLE IF NOT EXISTS projected_cancel_reasons (
    position INTEGER PRIMARY KEY, reason TEXT NOT NULL
) STRICT;
";

/// Suppliers' Mobile, Note / Area and deletion, by position, for the suppliers that have any.
/// Owner only, as every supplier row is; created on older Owner files, which had none.
pub(super) const SUPPLIER_TABLES: &str = "
CREATE TABLE IF NOT EXISTS owner_supplier_contacts (
    position INTEGER PRIMARY KEY, mobile TEXT NOT NULL, note TEXT NOT NULL,
    deleted INTEGER NOT NULL CHECK (deleted IN (0, 1))
) STRICT;
";

/// Cash Book days' Goods Purchase and Misc Expense notes, by position, for the days that have
/// any. Created on older files too: no day had a note before.
pub(super) const CASH_NOTE_TABLES: &str = "
CREATE TABLE IF NOT EXISTS projected_cash_notes (
    position INTEGER PRIMARY KEY, goods TEXT NOT NULL, misc TEXT NOT NULL
) STRICT;
";

/// Customers' GSTINs (DEC-042), by position, for the customers that have one. Owner only;
/// created on older Owner files, which had none.
pub(super) const CUSTOMER_GSTIN_TABLES: &str = "
CREATE TABLE IF NOT EXISTS owner_customer_gstins (
    position INTEGER PRIMARY KEY, gstin TEXT NOT NULL
) STRICT;
";

pub(super) const OWNER_BOOK_TABLES: &str = "
CREATE TABLE IF NOT EXISTS owner_buy_rates (product INTEGER PRIMARY KEY, buy INTEGER NOT NULL) STRICT;
CREATE TABLE IF NOT EXISTS owner_supplier_prices (
    product INTEGER NOT NULL, supplier INTEGER NOT NULL, rate INTEGER NOT NULL,
    PRIMARY KEY (product, supplier)
) STRICT;
CREATE TABLE IF NOT EXISTS owner_purchase_orders (
    position INTEGER PRIMARY KEY, id INTEGER NOT NULL, supplier TEXT NOT NULL,
    date TEXT NOT NULL, status TEXT NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS owner_purchase_lines (
    order_position INTEGER NOT NULL, position INTEGER NOT NULL, item TEXT NOT NULL,
    product INTEGER, ordered INTEGER NOT NULL, received INTEGER NOT NULL,
    remaining INTEGER NOT NULL, rate INTEGER NOT NULL, PRIMARY KEY (order_position, position)
) STRICT;
CREATE TABLE IF NOT EXISTS owner_state_sections (section TEXT PRIMARY KEY, body TEXT NOT NULL) STRICT;
";

/// The rows as the authority sent them (each list's rows by content hash), so later pulls can
/// carry changes only; created on older files too. A Manager file's rows are the Manager's.
pub(super) const RAW_TABLES: &str = "
CREATE TABLE IF NOT EXISTS projection_raw_skeleton (
    id INTEGER PRIMARY KEY CHECK (id = 1), skeleton TEXT NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS projection_raw_rows (
    path TEXT NOT NULL, position INTEGER NOT NULL, hash TEXT NOT NULL, body TEXT NOT NULL,
    PRIMARY KEY (path, position)
) STRICT;
";

pub(super) const OWNER_TABLES: &str = "
CREATE TABLE owner_sale_costs (
    position INTEGER PRIMARY KEY, draft_id TEXT NOT NULL UNIQUE, revenue INTEGER NOT NULL,
    cost INTEGER
) STRICT;
CREATE TABLE owner_stock_value (id INTEGER PRIMARY KEY CHECK (id = 1), value INTEGER) STRICT;
";

const PROJECTED: [&str; 21] = [
    "projected_cash_notes",
    "projected_cancel_reasons",
    "projected_credit_sales",
    "projected_product_labels",
    "projected_catalog_labels",
    "projected_notes",
    "projected_customer_contacts",
    "projected_sales",
    "projected_receipts",
    "projected_customers",
    "projected_stock",
    "projected_catalog",
    "projected_cash_days",
    "projected_products",
    "projected_suppliers",
    "projected_crates",
    "projected_godown",
    "projected_gst_bills",
    "projected_customer_names",
    "projected_manager_book",
    "projected_manager_loading",
];

const OWNER_PROJECTED: [&str; 9] = [
    "owner_customer_gstins",
    "owner_supplier_contacts",
    "owner_sale_costs",
    "owner_stock_value",
    "owner_buy_rates",
    "owner_supplier_prices",
    "owner_purchase_orders",
    "owner_purchase_lines",
    "owner_state_sections",
];

/// Tables whose draft IDs were numbers before drafts carried their device; a file with the
/// numeric layout gets them recreated and is rebuilt from the authority on the next pull.
pub(super) const DRAFT_TEXT_TABLES: [&str; 3] =
    ["projected_notes", "projected_sales", "owner_sale_costs"];

pub(super) fn has_numeric_draft_ids(conn: &Connection) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT count(*) FROM pragma_table_info('projected_sales')
         WHERE name = 'draft_id' AND type = 'INTEGER'",
        [],
        |row| row.get::<_, i64>(0),
    )
    .map(|count| count > 0)
}

const RAW_CACHE_TABLES: [&str; 2] = ["projection_raw_skeleton", "projection_raw_rows"];

/// Clears typed snapshot rows while keeping the raw delta cache intact for incremental updates.
pub(super) fn clear_snapshot_rows(tx: &Transaction<'_>, role: Role) -> rusqlite::Result<()> {
    for table in PROJECTED {
        if table_exists(tx, table)? {
            tx.execute(&format!("DELETE FROM {table}"), [])?;
        }
    }
    if role == Role::Owner {
        for table in OWNER_PROJECTED {
            if table_exists(tx, table)? {
                tx.execute(&format!("DELETE FROM {table}"), [])?;
            }
        }
    }
    Ok(())
}

pub(super) fn clear_rows(tx: &Transaction<'_>, role: Role) -> rusqlite::Result<()> {
    clear_snapshot_rows(tx, role)?;
    for table in RAW_CACHE_TABLES {
        if table_exists(tx, table)? {
            tx.execute(&format!("DELETE FROM {table}"), [])?;
        }
    }
    Ok(())
}

pub(super) fn table_exists(conn: &Connection, table: &str) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
        [table],
        |row| row.get::<_, i64>(0),
    )
    .map(|count| count > 0)
}

/// The `CREATE TABLE` statements of `script` for the named tables only.
pub(super) fn tables_named(script: &str, names: &[&str]) -> String {
    script
        .split_inclusive(';')
        .filter(|statement| {
            names
                .iter()
                .any(|name| statement.contains(&format!("CREATE TABLE {name} (")))
        })
        .collect()
}
