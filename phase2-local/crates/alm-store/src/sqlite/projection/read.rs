//! Reads the stored rows back into a snapshot.
use rusqlite::{Connection, OptionalExtension};

use alm_core::confirmation::manual_cashbook::CashBookAmounts;
use alm_core::projection::{
    OwnerValues, ProjectedCashDay, ProjectedCustomer, ProjectedCustomerName, ProjectedProduct,
    ProjectedReceipt, ProjectedSale, ProjectedStock, ProjectionSnapshot,
};
use alm_core::{BillDate, DraftId, Money, Role};

use super::books::{read_books, read_owner_books};
use super::{DraftStorageError, unsigned};

pub(super) fn rows<T>(
    conn: &Connection,
    sql: &str,
    read: impl Fn(&rusqlite::Row<'_>) -> Result<T, DraftStorageError>,
) -> Result<Vec<T>, DraftStorageError> {
    let mut query = conn.prepare(sql)?;
    let mut cursor = query.query([])?;
    let mut out = Vec::new();
    while let Some(row) = cursor.next()? {
        out.push(read(row)?);
    }
    Ok(out)
}

pub(super) fn read_snapshot(
    conn: &Connection,
    role: Role,
) -> Result<ProjectionSnapshot, DraftStorageError> {
    let sales = rows(
        conn,
        "SELECT s.draft_id, s.invoice, s.date, s.customer, s.items, s.lines, s.packets, s.total,
             s.paid, s.online, s.cancelled, s.balance, c.position IS NOT NULL, r.reason
         FROM projected_sales s LEFT JOIN projected_credit_sales c USING (position)
             LEFT JOIN projected_cancel_reasons r USING (position)
         ORDER BY s.position",
        |r| {
            let items: String = r.get(4)?;
            Ok(ProjectedSale {
                draft_id: draft(r, 0)?,
                invoice: id(r, 1)?,
                date: date(r, 2)?,
                customer: r.get(3)?,
                items: if items.is_empty() {
                    Vec::new()
                } else {
                    items.split('\n').map(str::to_owned).collect()
                },
                lines: r.get(5)?,
                packets: r.get(6)?,
                total: money(r, 7)?,
                paid: money(r, 8)?,
                mode: match (r.get::<_, bool>(12)?, r.get::<_, bool>(9)?) {
                    (true, _) => alm_core::confirmation::PaymentMode::Credit,
                    (false, true) => alm_core::confirmation::PaymentMode::Online,
                    (false, false) => alm_core::confirmation::PaymentMode::Cash,
                },
                cancelled: r.get(10)?,
                cancel_reason: r.get(13)?,
                balance: money(r, 11)?,
            })
        },
    )?;
    let receipts = rows(
        conn,
        "SELECT slot, date, customer, amount, online FROM projected_receipts ORDER BY position",
        |r| {
            Ok(ProjectedReceipt {
                slot: id(r, 0)?,
                date: date(r, 1)?,
                customer: r.get(2)?,
                amount: money(r, 3)?,
                online: r.get(4)?,
            })
        },
    )?;
    // A Manager file has no GSTIN table (DEC-042).
    let gstin = if role == Role::Owner {
        "coalesce((SELECT g.gstin FROM owner_customer_gstins g WHERE g.position = c.position), '')"
    } else {
        "''"
    };
    let customers = rows(
        conn,
        &format!(
            "SELECT c.id, c.name, c.balance, coalesce(k.mobile, ''), coalesce(k.addr1, ''),
             coalesce(k.addr2, ''), {gstin}
         FROM projected_customers c LEFT JOIN projected_customer_contacts k USING (position)
         ORDER BY c.position"
        ),
        |r| {
            Ok(ProjectedCustomer {
                id: r.get(0)?,
                name: r.get(1)?,
                balance: money(r, 2)?,
                mobile: r.get(3)?,
                addr1: r.get(4)?,
                addr2: r.get(5)?,
                gstin: r.get(6)?,
            })
        },
    )?;
    let stock = rows(
        conn,
        "SELECT product, item, brand, on_hand, reorder_level FROM projected_stock ORDER BY position",
        |r| {
            Ok(ProjectedStock {
                product: id(r, 0)?,
                item: r.get(1)?,
                brand: r.get(2)?,
                on_hand: r.get(3)?,
                reorder_level: r.get(4)?,
            })
        },
    )?;
    let catalog = rows(
        conn,
        "SELECT c.id, c.name, c.rate, coalesce(l.pack_size, ''), coalesce(l.uom, ''), l.mrp,
             coalesce(l.pack, 1)
         FROM projected_catalog c LEFT JOIN projected_catalog_labels l USING (position)
         ORDER BY c.position",
        |r| {
            Ok(ProjectedProduct {
                id: id(r, 0)?,
                name: r.get(1)?,
                rate: money(r, 2)?,
                label: alm_core::confirmation::ProductLabel {
                    pack_size: r.get(3)?,
                    uom: r.get(4)?,
                    mrp: r
                        .get::<_, Option<i64>>(5)?
                        .map(alm_core::Money::from_minor_units),
                },
                pack: r.get(6)?,
            })
        },
    )?;
    let customer_names = rows(
        conn,
        "SELECT id, name FROM projected_customer_names ORDER BY position",
        |r| {
            Ok(ProjectedCustomerName {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        },
    )?;
    let cash_days = rows(
        conn,
        "SELECT d.id, d.date, d.cash, d.paytm, d.phonepe, d.goods, d.misc, d.salary, d.debt,
             coalesce(n.goods, ''), coalesce(n.misc, '')
         FROM projected_cash_days d LEFT JOIN projected_cash_notes n USING (position)
         ORDER BY d.position",
        |r| {
            Ok(ProjectedCashDay {
                id: id(r, 0)?,
                date: date(r, 1)?,
                amounts: CashBookAmounts {
                    cash: money(r, 2)?,
                    paytm: money(r, 3)?,
                    phonepe: money(r, 4)?,
                    goods: money(r, 5)?,
                    misc: money(r, 6)?,
                    salary: money(r, 7)?,
                    debt: money(r, 8)?,
                },
                notes: alm_core::confirmation::manual_cashbook::CashDayNotes {
                    goods: r.get(9)?,
                    misc: r.get(10)?,
                },
            })
        },
    )?;
    let owner = if role == Role::Owner {
        let sale_costs = rows(
            conn,
            "SELECT draft_id, revenue, cost FROM owner_sale_costs ORDER BY position",
            |r| {
                let cost: Option<i64> = r.get(2)?;
                Ok((
                    draft(r, 0)?,
                    money(r, 1)?,
                    cost.map(Money::from_minor_units),
                ))
            },
        )?;
        let value: Option<Option<i64>> = conn
            .query_row("SELECT value FROM owner_stock_value", [], |r| r.get(0))
            .optional()?;
        Some(OwnerValues {
            sale_costs,
            stock_value: value.flatten().map(Money::from_minor_units),
            ..OwnerValues::default()
        })
    } else {
        None
    };
    let manager = if role == Role::Manager {
        let sections = rows(
            conn,
            "SELECT section, body FROM projected_manager_book ORDER BY section",
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let loading: Option<i64> = conn
            .query_row("SELECT rate FROM projected_manager_loading", [], |r| {
                r.get(0)
            })
            .optional()?;
        match (sections.is_empty(), loading) {
            (false, Some(loading)) => Some(alm_core::projection::ManagerValues {
                book: alm_core::projection::book::from_sections(&sections)
                    .map_err(|_| DraftStorageError::InvalidOutput)?,
                loading: Money::from_minor_units(loading),
            }),
            _ => None,
        }
    } else {
        None
    };
    let books = read_books(conn)?;
    let owner = match owner {
        Some(owner) => Some(read_owner_books(conn, owner)?),
        None => None,
    };
    let unsupported: Option<Option<String>> = conn
        .query_row("SELECT sales_unsupported FROM projected_notes", [], |r| {
            r.get(0)
        })
        .optional()?;
    Ok(ProjectionSnapshot {
        sales_unsupported: unsupported
            .flatten()
            .map(|text| DraftId::parse(&text).map_err(|_| DraftStorageError::InvalidOutput))
            .transpose()?,
        sales,
        receipts,
        customers,
        customer_names,
        stock,
        catalog,
        cash_days,
        owner,
        manager,
        ..books
    })
}

pub(super) fn date(row: &rusqlite::Row<'_>, index: usize) -> Result<BillDate, DraftStorageError> {
    row.get::<_, String>(index)?
        .parse()
        .map_err(|_| DraftStorageError::InvalidOutput)
}

pub(super) fn money(row: &rusqlite::Row<'_>, index: usize) -> Result<Money, DraftStorageError> {
    Ok(Money::from_minor_units(row.get(index)?))
}

pub(super) fn id(row: &rusqlite::Row<'_>, index: usize) -> Result<u64, DraftStorageError> {
    unsigned(row.get(index)?)
}

fn draft(row: &rusqlite::Row<'_>, index: usize) -> Result<DraftId, DraftStorageError> {
    DraftId::parse(&row.get::<_, String>(index)?).map_err(|_| DraftStorageError::InvalidOutput)
}
