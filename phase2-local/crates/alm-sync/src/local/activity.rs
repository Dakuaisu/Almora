//! The activity log: the HTML's `logAct` entries the simulated authority records for the
//! commands it commits, with the time, device and account of the request.
use alm_core::confirmation::manual_cashbook::CashBookAmounts;
use alm_core::projection::book::{ActivityRow, OwnerBook, indian_number, money_r};
use alm_core::{Money, Quantity, Role};

use super::State;
use crate::{Intent, Outcome};

fn book(state: &State) -> Option<OwnerBook> {
    state.fixture.owner_book(Role::Owner, &state.cashbook).ok()
}

/// A bill's `#no customer` and total, and whether it is cancelled (read from the bill itself,
/// not by building the whole book).
fn bill(state: &State, draft: alm_core::DraftId) -> Option<(String, alm_core::Money, bool)> {
    let (invoice, name, total, cancelled) = state.fixture.sale_summary(Role::Owner, draft).ok()?;
    Some((format!("#{invoice} {name}"), total, cancelled))
}

fn gst(book: &OwnerBook, id: u64) -> Option<(String, bool)> {
    let bill = book.gst_bills.iter().find(|b| b.id.0 == id)?;
    Some((
        format!("GST {} {}", bill.number.0, bill.customer),
        bill.cancelled,
    ))
}

/// "returned ₹-500": what the rows that came back add up to; `None` when none did.
fn returned(rows: impl Iterator<Item = (Quantity, Option<Money>)>) -> Option<String> {
    let back: Vec<i64> = rows
        .filter(|(quantity, _)| quantity.thousandths() < 0)
        .map(|(_, amount)| amount.map_or(0, Money::minor_units))
        .collect();
    let sum = Money::from_minor_units(back.iter().sum());
    (!back.is_empty()).then(|| format!("returned {}", money_r(sum)))
}

/// What of a bill is below zero, the goods and then the money: the total alone would not show it.
fn bill_below_zero(state: &State, draft: alm_core::DraftId) -> String {
    let Ok((review, receipt)) = state.fixture.current_sale(Role::Owner, draft) else {
        return String::new();
    };
    let bill = review.draft();
    let lines = (bill.lines().iter())
        .zip(review.unit_prices())
        .map(|(line, rate)| (line.quantity(), line.quantity().amount(*rate)));
    let crates = bill.crate_rows().iter().map(|row| {
        let amount = row.rate().and_then(|rate| row.quantity().amount(rate));
        (row.quantity(), amount)
    });
    let paid = (receipt.received)
        .filter(|paid| paid.minor_units() < 0)
        .map(|paid| format!("paid {}", money_r(paid)));
    let parts: Vec<String> = returned(lines.chain(crates))
        .into_iter()
        .chain(paid)
        .collect();
    parts.join(", ")
}

/// The amounts below zero of a Cash Book day under the names of their columns.
fn cash_below_zero(a: &CashBookAmounts) -> Vec<String> {
    [
        ("Cash", a.cash),
        ("Paytm", a.paytm),
        ("PhonePe", a.phonepe),
        ("Debt", a.debt),
        ("Goods Purchase", a.goods),
        ("Misc Expense", a.misc),
        ("Salary", a.salary),
    ]
    .into_iter()
    .filter(|(_, amount)| amount.minor_units() < 0)
    .map(|(name, amount)| format!("{name} {}", money_r(amount)))
    .collect()
}

/// The Stock adjust dialog's reason labels by intent code.
pub(super) fn reason_label(code: &str) -> &'static str {
    match code {
        "count" => "Count correction",
        "damage" => "Damage / leakage",
        "expired" => "Expired",
        "theft" => "Theft / unknown",
        "own-use" => "Own use / sample",
        _ => "Other",
    }
}

/// `(kind, subject, amount, detail)` of the entry `intent` records, if any.
#[allow(clippy::too_many_lines)]
fn entry(
    before: &State,
    after: &State,
    directory: &alm_core::confirmation::owner_billing::BillingDirectory,
    intent: &Intent,
    outcome: &Outcome,
) -> Option<(&'static str, String, Option<alm_core::Money>, String)> {
    let none = String::new;
    Some(match (intent, outcome) {
        (Intent::PostSale(_) | Intent::SellCrate(_), Outcome::Sale(r)) => {
            let (subject, ..) = bill(after, r.draft)?;
            let detail = bill_below_zero(after, r.draft);
            ("bill-save", subject, Some(r.total), detail)
        }
        (Intent::EditSale { draft, .. } | Intent::EditBill { draft, .. }, Outcome::Sale(r)) => {
            let (subject, ..) = bill(after, *draft)?;
            let detail = bill_below_zero(after, *draft);
            ("bill-edit", subject, Some(r.total), detail)
        }
        (Intent::CancelSale { draft, .. }, _) => {
            let (_, _, was) = bill(before, *draft)?;
            let (subject, total, now) = bill(after, *draft)?;
            if was || !now {
                return None;
            }
            let reason = after.fixture.cancel_reason(*draft).unwrap_or_default();
            ("bill-cancel", subject, Some(total), reason.to_owned())
        }
        (Intent::RestoreSale { draft }, _) => {
            let (_, _, was) = bill(before, *draft)?;
            let (subject, _, now) = bill(after, *draft)?;
            if !was || now {
                return None;
            }
            ("bill-restore", subject, None, none())
        }
        (
            Intent::RecordReceipt {
                customer,
                amount,
                online,
                ..
            },
            _,
        ) => {
            let name = directory
                .customers
                .iter()
                .find(|c| c.id == *customer)
                .map_or(customer.as_str(), |c| c.name.as_str());
            (
                "payment",
                name.to_owned(),
                Some(*amount),
                if *online { "Online" } else { "Cash" }.to_owned(),
            )
        }
        // `logAct("cust-delete", c.name)` (L7280).
        (Intent::DeleteCustomer { id }, _) => {
            let name = directory
                .customers
                .iter()
                .find(|c| c.id == *id)?
                .name
                .clone();
            ("cust-delete", name, None, none())
        }
        (Intent::ReceivePurchaseOrder { po, .. } | Intent::ReceiveGoods { po, .. }, _) => {
            let after = book(after)?;
            let order = after.purchasing.orders.iter().find(|o| o.id == *po)?;
            (
                "grn",
                format!("PO-{:03} {}", po + 1, order.supplier_name),
                None,
                none(),
            )
        }
        // `logAct("po-delete", poNoStr(po) + " " + (po.supplier || ""))` (L6350).
        (Intent::DeletePurchaseOrder { po, .. }, _) => {
            let before = book(before)?;
            let order = before.purchasing.orders.iter().find(|o| o.id == *po)?;
            (
                "po-delete",
                format!("PO-{:03} {}", po + 1, order.supplier_name),
                None,
                none(),
            )
        }
        (Intent::DeleteProduct { id }, _) => {
            let before = book(before)?;
            let product = before.products.iter().find(|p| p.id == *id)?;
            (
                "prod-delete",
                product.details.as_ref()?.item.clone(),
                None,
                none(),
            )
        }
        (Intent::SaveCrate(c), _) => (
            if c.id.is_some() {
                "crate-edit"
            } else {
                "crate-save"
            },
            alm_core::confirmation::crate_name(&c.name).to_owned(),
            None,
            none(),
        ),
        (Intent::RecordRestore, _) => ("restore", "Backup file restored".into(), None, none()),
        // The HTML keeps no entry of it. What was typed stays out of the log.
        (Intent::SaveShopDetails(_), _) => {
            ("shop-details", "Shop details saved".into(), None, none())
        }
        (Intent::DeleteCrate { id }, _) => {
            let before = book(before)?;
            let template = before.crates.templates.iter().find(|t| t.id == *id)?;
            ("crate-delete", template.name.clone(), None, none())
        }
        (
            Intent::CountStock {
                product, reason, ..
            },
            _,
        ) => {
            let id = alm_core::ProductId::new(*product);
            let from = before.fixture.product_stock_pieces(id)?;
            let to = after.fixture.product_stock_quantity(Role::Owner, id)?;
            if from == to.pieces {
                return None;
            }
            let after = book(after)?;
            let item = after
                .products
                .iter()
                .find(|p| p.id == *product)?
                .details
                .as_ref()?
                .item
                .clone();
            // Below zero as `stockLabel`: −15 pieces of a 6-pack are "-3 + 3pc" (DEC-041).
            let describe = |pieces: i64| {
                let pack = i64::from(to.pack.get());
                let whole = indian_number(pieces.div_euclid(pack));
                match pieces.rem_euclid(pack) {
                    0 => whole,
                    loose => format!("{whole} + {}pc", indian_number(loose)),
                }
            };
            let moved = format!("{} → {}", describe(from), describe(to.pieces));
            let detail = match reason {
                Some(code) => format!("{moved} ({})", reason_label(code)),
                None => moved,
            };
            ("adjust", item, None, detail)
        }
        (
            Intent::SaveGstBill { bill: text } | Intent::SaveReviewedGstBill { bill: text, .. },
            _,
        ) => {
            let bill = alm_core::confirmation::GstBill::from_record_text(text).ok()?;
            let id = bill.id.0;
            let existed = gst(&book(before)?, id).is_some();
            let (subject, _) = gst(&book(after)?, id)?;
            let lines = bill.lines.iter().map(|l| (l.quantity, Some(l.amount)));
            (
                if existed { "gst-edit" } else { "gst-save" },
                subject,
                None,
                returned(lines).unwrap_or_default(),
            )
        }
        // The HTML keeps no entry of a day; one with an amount below zero is kept (DEC-044).
        (Intent::SaveCashDay { date, amounts, .. }, _) => {
            let below = cash_below_zero(amounts);
            if below.is_empty() {
                return None;
            }
            (
                "cash-day",
                format!("Cash Book {}", date.display()),
                None,
                below.join(", "),
            )
        }
        (Intent::CancelGstBill { id }, _) => {
            let (subject, was) = gst(&book(before)?, *id)?;
            if was {
                return None;
            }
            ("gst-cancel", subject, None, none())
        }
        (Intent::DeleteGstBill { id }, _) => {
            let (subject, _) = gst(&book(before)?, *id)?;
            ("gst-delete", subject, None, none())
        }
        _ => return None,
    })
}

/// The entry for a committed `intent`, stamped with the request's time, device and account.
pub(super) fn record(
    before: &State,
    after: &State,
    directory: &alm_core::confirmation::owner_billing::BillingDirectory,
    intent: &Intent,
    outcome: &Outcome,
    (at_ms, device, account): (u64, &str, &str),
) -> Option<ActivityRow> {
    let (kind, subject, amount, detail) = entry(before, after, directory, intent, outcome)?;
    Some(ActivityRow {
        at_ms,
        device: device.to_owned(),
        account: account.to_owned(),
        kind: kind.to_owned(),
        subject,
        amount,
        detail,
    })
}
