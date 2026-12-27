//! Writes a snapshot's rows, replacing every stored row.
use rusqlite::Transaction;

use alm_core::confirmation::PaymentMode;
use alm_core::projection::ProjectionSnapshot;
use alm_core::{Money, Role};

use super::books::{write_books, write_owner_books};
use super::{ProjectionError, clear_snapshot_rows, signed};

pub(super) fn write_snapshot(
    tx: &Transaction<'_>,
    role: Role,
    s: &ProjectionSnapshot,
) -> Result<(), ProjectionError> {
    clear_snapshot_rows(tx, role)?;
    let m = |money: Money| money.minor_units();
    let unsupported = s.sales_unsupported.map(|id| id.to_string());
    tx.execute("INSERT INTO projected_notes VALUES (1, ?1)", [unsupported])?;
    for (i, r) in s.sales.iter().enumerate() {
        tx.execute(
            "INSERT INTO projected_sales VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            rusqlite::params![
                signed(i as u64)?,
                r.draft_id.to_string(),
                signed(r.invoice)?,
                r.date.to_string(),
                r.customer,
                r.items.join("\n"),
                r.lines,
                r.packets,
                m(r.total),
                m(r.paid),
                r.mode == PaymentMode::Online,
                r.cancelled,
                m(r.balance)
            ],
        )?;
        if r.mode == PaymentMode::Credit {
            tx.execute(
                "INSERT INTO projected_credit_sales VALUES (?1)",
                [signed(i as u64)?],
            )?;
        }
        if let Some(reason) = &r.cancel_reason {
            tx.execute(
                "INSERT INTO projected_cancel_reasons VALUES (?1, ?2)",
                rusqlite::params![signed(i as u64)?, reason],
            )?;
        }
    }
    for (i, r) in s.receipts.iter().enumerate() {
        tx.execute(
            "INSERT INTO projected_receipts VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![
                signed(i as u64)?,
                signed(r.slot)?,
                r.date.to_string(),
                r.customer,
                m(r.amount),
                r.online
            ],
        )?;
    }
    for (i, r) in s.customers.iter().enumerate() {
        tx.execute(
            "INSERT INTO projected_customers VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![signed(i as u64)?, r.id, r.name, m(r.balance)],
        )?;
        tx.execute(
            "INSERT INTO projected_customer_contacts VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![signed(i as u64)?, r.mobile, r.addr1, r.addr2],
        )?;
        if !r.gstin.is_empty() && role == Role::Owner {
            tx.execute(
                "INSERT INTO owner_customer_gstins VALUES (?1, ?2)",
                rusqlite::params![signed(i as u64)?, r.gstin],
            )?;
        }
    }
    for (i, r) in s.customer_names.iter().enumerate() {
        tx.execute(
            "INSERT INTO projected_customer_names VALUES (?1, ?2, ?3)",
            rusqlite::params![signed(i as u64)?, r.id, r.name],
        )?;
    }
    for (i, r) in s.stock.iter().enumerate() {
        tx.execute(
            "INSERT INTO projected_stock VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![
                signed(i as u64)?,
                signed(r.product)?,
                r.item,
                r.brand,
                r.on_hand,
                r.reorder_level
            ],
        )?;
    }
    for (i, r) in s.catalog.iter().enumerate() {
        tx.execute(
            "INSERT INTO projected_catalog VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![signed(i as u64)?, signed(r.id)?, r.name, m(r.rate)],
        )?;
        tx.execute(
            "INSERT INTO projected_catalog_labels VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![
                signed(i as u64)?,
                r.label.pack_size,
                r.label.uom,
                r.label.mrp.map(m),
                r.pack.max(1)
            ],
        )?;
    }
    for (i, r) in s.cash_days.iter().enumerate() {
        let a = r.amounts;
        tx.execute(
            "INSERT INTO projected_cash_days VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            rusqlite::params![
                signed(i as u64)?,
                signed(r.id)?,
                r.date.to_string(),
                m(a.cash),
                m(a.paytm),
                m(a.phonepe),
                m(a.goods),
                m(a.misc),
                m(a.salary),
                m(a.debt)
            ],
        )?;
        if !r.notes.is_empty() {
            tx.execute(
                "INSERT INTO projected_cash_notes VALUES (?1, ?2, ?3)",
                rusqlite::params![signed(i as u64)?, r.notes.goods, r.notes.misc],
            )?;
        }
    }
    write_books(tx, s)?;
    match (&s.manager, role) {
        (Some(manager), Role::Manager) => {
            for (section, body) in alm_core::projection::book::manager_sections(&manager.book) {
                tx.execute(
                    "INSERT INTO projected_manager_book VALUES (?1, ?2)",
                    (section, body),
                )?;
            }
            tx.execute(
                "INSERT INTO projected_manager_loading VALUES (1, ?1)",
                [m(manager.loading)],
            )?;
        }
        (None, _) => {}
        (Some(_), Role::Owner) => return Err(ProjectionError::Rejected),
    }
    match (&s.owner, role) {
        (Some(owner), Role::Owner) => {
            for (i, (draft, revenue, cost)) in owner.sale_costs.iter().enumerate() {
                tx.execute(
                    "INSERT INTO owner_sale_costs VALUES (?1, ?2, ?3, ?4)",
                    (
                        signed(i as u64)?,
                        draft.to_string(),
                        m(*revenue),
                        cost.map(m),
                    ),
                )?;
            }
            tx.execute(
                "INSERT INTO owner_stock_value VALUES (1, ?1)",
                [owner.stock_value.map(m)],
            )?;
            write_owner_books(tx, owner)?;
        }
        (None, _) => {}
        (Some(_), Role::Manager) => return Err(ProjectionError::Rejected),
    }
    Ok(())
}
