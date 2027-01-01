//! Customers: ALM_Business_Manager.html L7094–7207 (VIEWS.customers), L7209–7318 (editCustomer,
//! opening balance only), L7320–7440 (openCustomer ledger, shown inline instead of a modal).
//! Balances, totals, debtor rule and filter come from the account's projection
//! (`ProjectionSnapshot::customer_view`); the ledger modal is read from the authority on demand.
use std::fmt::Write as _;

use alm_core::confirmation::owner_billing::{BalanceSide, BillingDirectory, CustomerFilter};
use alm_core::confirmation::{
    ConfirmationError, ConfirmationFixture, CustomerLedgerKind, OpeningLedgerKind, ReceiptMode,
};
use alm_core::projection::{CustomerView, ProjectionSnapshot};
use alm_core::{DraftCustomerId, Money, Role};

use super::widgets::live_search;
use super::{denied, kpi, money_r};
use crate::gst_print::esc;

#[derive(Clone, Debug, Default)]
pub struct CustomersState {
    pub query: String,
    pub due_only: bool,
    pub open: Option<String>,
    /// The Add / Edit Customer form, when open.
    pub form: Option<CustomerForm>,
    /// The customer Delete asks about (the form stays open under the question).
    pub delete: Option<String>,
}

/// The Add / Edit Customer form as last sent, and what it opened with: the name, GSTIN and
/// opening balance go to the authority only when changed (DEC-042).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CustomerForm {
    pub id: Option<String>,
    pub name: String,
    pub mobile: String,
    pub addr1: String,
    pub addr2: String,
    pub gstin: String,
    /// The Opening Balance box as typed.
    pub opening: String,
    pub opened_name: String,
    pub opened_gstin: String,
    pub opened_opening: Money,
}

impl Default for CustomerForm {
    fn default() -> Self {
        Self {
            id: None,
            name: String::new(),
            mobile: String::new(),
            addr1: String::new(),
            addr2: String::new(),
            gstin: String::new(),
            opening: String::new(),
            opened_name: String::new(),
            opened_gstin: String::new(),
            opened_opening: Money::from_minor_units(0),
        }
    }
}

/// A rupee amount as the HTML's number box shows it: `2000`, `-150.5`, `0`.
pub fn plain_rupees(amount: Money) -> String {
    let paise = amount.minor_units();
    let sign = if paise < 0 { "-" } else { "" };
    let (whole, part) = (paise.unsigned_abs() / 100, paise.unsigned_abs() % 100);
    match part {
        0 => format!("{sign}{whole}"),
        p if p % 10 == 0 => format!("{sign}{whole}.{}", p / 10),
        p => format!("{sign}{whole}.{p:02}"),
    }
}

impl CustomersState {
    fn filter(&self) -> CustomerFilter {
        if self.due_only {
            CustomerFilter::Due
        } else if self.query.is_empty() {
            CustomerFilter::All
        } else {
            CustomerFilter::Name(self.query.clone())
        }
    }
}

fn side(side: BalanceSide) -> (&'static str, String) {
    match side {
        BalanceSide::Due(amount) => (" neg", money_r(amount)),
        BalanceSide::Advance(amount) => (" pos", format!("{} adv", money_r(amount))),
        BalanceSide::Settled => ("", "—".into()),
    }
}

fn shown(amount: Money) -> String {
    if amount.is_zero() {
        String::new()
    } else {
        money_r(amount)
    }
}

pub fn customers_screen(
    projected: &ProjectionSnapshot,
    fixture: &ConfirmationFixture,
    directory: &BillingDirectory,
    role: Role,
    state: &CustomersState,
) -> Result<String, ConfirmationError> {
    let book = match projected.customer_view(role, &state.filter()) {
        Ok(book) => book,
        Err(ConfirmationError::AccessDenied) => return Ok(denied("Customers")),
        Err(error) => return Err(error),
    };
    let mut html = String::from(r#"<div class="kpis" style="margin-bottom:14px">"#);
    html += &kpi(
        "w",
        "Total Receivable",
        &money_r(book.receivable),
        &format!("{} customers", book.debtors),
        "⏳",
    );
    html += &kpi("g", "Advances", &money_r(book.advances), "paid extra", "💎");
    html += &kpi(
        "b",
        "Customers",
        &book.customers.to_string(),
        "on file",
        "👥",
    );
    html += "</div>";
    html += &live_search(
        "customers",
        [r#" style="margin-bottom:12px""#, "flex:1"],
        "Search customers…",
        "Search customers by name or mobile",
        &state.query,
    );
    html += r#"<button class="pill" type="submit" name="mode" value="due">Only Due</button><button class="pill" type="submit" name="mode" value="all">All</button></form>"#;
    html += &list(&book, role, state);
    if let (Some(form), Some(id)) = (&state.form, &state.delete) {
        html += &super::confirm_dialog(
            &format!("Delete {}?", form.opened_name),
            "Their sales history stays but contact is removed.",
            "customer_delete_close",
            &format!(r#"data-action="customer_delete" data-id="{}""#, esc(id)),
        );
    } else if let Some(form) = &state.form {
        html += &customer_form(form, role);
    }
    if let Some(open) = &state.open {
        let over = ("customers", "customer_close");
        html += &customer_ledger(projected, fixture, directory, role, open, over)?;
    }
    Ok(html)
}

/// The list alone, drawn again as the search is typed.
pub fn customers_list(
    projected: &ProjectionSnapshot,
    role: Role,
    state: &CustomersState,
) -> Result<String, ConfirmationError> {
    let book = projected.customer_view(role, &state.filter())?;
    Ok(list(&book, role, state))
}

fn list(book: &CustomerView<'_>, role: Role, state: &CustomersState) -> String {
    let mut html = format!(
        r#"<div id="customers-list" class="tbl-wrap" style="max-height:56vh" data-list="{} {}"><table><thead><tr><th>Name</th><th>Mobile</th><th>Address</th><th class="num">Balance</th><th class="num">Actions</th></tr></thead><tbody>"#,
        state.due_only,
        esc(&state.query)
    );
    if book.rows.is_empty() {
        html += r#"<tr><td colspan="5"><div class="empty">👥<br>No customers</div></td></tr>"#;
    }
    for (customer, balance_side) in &book.rows {
        let (class, balance) = side(*balance_side);
        let _ = write!(
            html,
            r#"<tr><td>{name}</td><td class="muted">{mobile}</td><td class="muted">{address}</td><td class="num{class}">{balance}</td><td class="num">{ledger}{remind}<button class="btn sm" data-action="customer_edit" data-id="{id}" aria-label="Edit customer">✎</button></td></tr>"#,
            // `c.mobile && b > 0` (HTML L7180).
            // `b` is whole rupees (`custBalanceMap`, L1125).
            remind = if !customer.mobile.is_empty() && customer.balance.rounded_rupees() > 0 {
                format!(
                    r#"<button class="btn sm wa" type="button" data-action="open_url" data-command="customer_reminder_url" data-id="{}" aria-label="Remind {}">Remind</button> "#,
                    esc(&customer.id),
                    esc(&customer.name)
                )
            } else {
                String::new()
            },
            // DEC-034: the ledger stays the Owner's.
            ledger = if role == Role::Owner {
                format!(
                    r#"<button class="btn sm" data-action="customer_open" data-id="{}">Ledger</button> "#,
                    esc(&customer.id)
                )
            } else {
                String::new()
            },
            id = esc(&customer.id),
            name = if role == Role::Owner {
                format!(
                    r#"<button class="list-link" type="button" data-action="customer_open" data-id="{}">{}</button>"#,
                    esc(&customer.id),
                    esc(&customer.name)
                )
            } else {
                esc(&customer.name)
            },
            mobile = if customer.mobile.is_empty() {
                "—".to_owned()
            } else {
                esc(&customer.mobile)
            },
            address = esc(&customer.address()),
        );
    }
    html + "</tbody></table></div>"
}

/// `openCustomer`: the customer's ledger over the screen `from`, which `close` returns to.
/// Nothing for a customer no longer on file.
pub fn customer_ledger(
    projected: &ProjectionSnapshot,
    fixture: &ConfirmationFixture,
    directory: &BillingDirectory,
    role: Role,
    id: &str,
    (from, close): (&str, &str),
) -> Result<String, ConfirmationError> {
    if !alm_core::permissions::allows(role, alm_core::permissions::Capability::CustomerLedger) {
        return Ok(String::new());
    }
    let Some(row) = directory.customers(fixture).find(|c| c.id == id) else {
        return Ok(String::new());
    };
    let contact = projected
        .customers
        .iter()
        .find(|c| c.id == row.id)
        .map_or_else(
            || "no mobile · ".to_owned(),
            |c| {
                let mobile = if c.mobile.is_empty() {
                    "no mobile"
                } else {
                    &c.mobile
                };
                format!("{mobile} · {}", c.address())
            },
        );
    let remind = projected
        .customers
        .iter()
        .find(|c| c.id == row.id)
        .is_some_and(|c| !c.mobile.is_empty() && c.balance.rounded_rupees() > 0);
    let body = ledger(fixture, role, &row.id, &contact, remind, from)?;
    Ok(super::modal("👤", &row.name, close, true, &body))
}

/// `editCustomer` (L7211-7318). The Owner's: Name, Mobile, Opening Balance, Address 1 and 2,
/// GSTIN, the help line and, editing, Delete (DEC-042). A Manager's: name (for a new customer),
/// mobile and address (DEC-034). The HTML's boxes are in no form, so Enter presses nothing: the
/// first submit button is a disabled one, never Delete.
fn customer_form(form: &CustomerForm, role: Role) -> String {
    let save = super::icons::icon("save", 15);
    let body = if role == Role::Owner {
        let delete = if form.id.is_some() {
            r#"<button class="btn danger" style="margin-right:auto" type="submit" name="intent" value="delete" formnovalidate>Delete</button>"#
        } else {
            ""
        };
        format!(
            r#"<form data-action="customer_save" data-payload="terms"><button type="submit" disabled hidden aria-hidden="true" tabindex="-1"></button><input type="hidden" name="id" value="{}"><div class="field"><label>Name * <input class="inp" name="name" value="{}" required></label></div><div class="f2"><div><label>Mobile <input class="inp" name="mobile" inputmode="numeric" value="{}"></label></div><div><label>Opening Balance ₹ <input class="inp num" name="opening" inputmode="decimal" value="{}"></label></div></div><div class="f2"><div><label>Address 1 <input class="inp" name="addr1" value="{}"></label></div><div><label>Address 2 <input class="inp" name="addr2" value="{}"></label></div></div><div class="field"><label>GSTIN (optional) <input class="inp" name="gstin"{} placeholder="optional — shows on GST invoices" value="{}"></label></div><div class="help">Opening balance = old udhaar before using this app (positive = customer owes you).</div><div class="row" style="justify-content:flex-end;margin-top:10px">{delete}<button class="btn" type="button" data-action="customer_close">Cancel</button><button class="btn primary" data-once type="submit" name="intent" value="save"><span class="bi">{save}</span>Save</button></div></form>"#,
            esc(form.id.as_deref().unwrap_or("")),
            esc(&form.name),
            esc(&form.mobile),
            esc(&form.opening),
            esc(&form.addr1),
            esc(&form.addr2),
            super::CODE_INPUT,
            esc(&form.gstin),
        )
    } else {
        let readonly = if form.id.is_some() { " readonly" } else { "" };
        format!(
            r#"<form data-action="customer_save" data-payload="terms"><button type="submit" disabled hidden aria-hidden="true" tabindex="-1"></button><input type="hidden" name="id" value="{}"><div class="field"><label>Name * <input class="inp" name="name" value="{}"{readonly} required></label></div><div class="field"><label>Mobile <input class="inp" name="mobile" inputmode="numeric" value="{}"></label></div><div class="f2"><div><label>Address 1 <input class="inp" name="addr1" value="{}"></label></div><div><label>Address 2 <input class="inp" name="addr2" value="{}"></label></div></div><div class="row" style="justify-content:flex-end;margin-top:10px"><button class="btn" type="button" data-action="customer_close">Cancel</button><button class="btn primary" data-once type="submit">Save</button></div></form>"#,
            esc(form.id.as_deref().unwrap_or("")),
            esc(&form.name),
            esc(&form.mobile),
            esc(&form.addr1),
            esc(&form.addr2)
        )
    };
    let title = if form.id.is_some() {
        "Edit Customer"
    } else {
        "Add Customer"
    };
    super::guarded_modal("👤", title, "customer_close", true, &body, "customer")
}

fn ledger(
    fixture: &ConfirmationFixture,
    role: Role,
    id: &str,
    contact: &str,
    remind: bool,
    from: &str,
) -> Result<String, ConfirmationError> {
    let ledger = fixture.customer_ledger_with_opening(role, &DraftCustomerId::new(id.into()))?;
    // BALANCE is `custBalance`, whole rupees (L7328).
    let (class, balance) = match BalanceSide::whole(ledger.closing)? {
        BalanceSide::Settled => ("pos", "₹0".to_owned()),
        other => {
            let (class, text) = side(other);
            (class.trim(), text)
        }
    };
    let mut html = format!(
        r#"<div class="row" style="justify-content:space-between"><div style="font-size:13px;color:var(--mut)">{contact}</div><div style="text-align:right"><div class="muted" style="font-size:11px">BALANCE</div><div style="font-size:22px;font-weight:800" class="{class}">{balance}</div></div></div><div class="row" style="margin:12px 0"><button class="btn primary sm" type="button" data-action="bill_new" data-from="{from}" data-id="{}"><span class="bi">{}</span>New Bill</button><button class="btn sm" type="button" data-action="receipt_open" data-from="{from}" data-id="{}">💵 Receive Payment</button>{}</div>"#,
        esc(id),
        super::icons::icon("bill", 15),
        esc(id),
        // `c.mobile && bal > 0` (HTML L7363).
        if remind {
            format!(
                r#"<button class="btn wa sm" type="button" data-action="open_url" data-command="customer_reminder_url" data-id="{}">💬 Send Reminder</button>"#,
                esc(id)
            )
        } else {
            String::new()
        }
    );
    html += r#"<div class="sectit" style="margin-top:8px">Ledger</div><div class="tbl-wrap tbl-dates" style="max-height:40vh"><table><thead><tr><th>Date</th><th>Particulars</th><th class="num">Debit</th><th class="num">Credit</th><th class="num">Balance</th></tr></thead><tbody>"#;
    // The Opening Balance row always shows, first (L7369-7375), at ₹0 without one.
    if ledger
        .entries
        .first()
        .is_none_or(|entry| entry.kind != OpeningLedgerKind::Opening)
    {
        html += r#"<tr><td></td><td>Opening Balance</td><td class="num"></td><td class="num pos"></td><td class="num">₹0</td></tr>"#;
    }
    for entry in &ledger.entries {
        let particulars = match &entry.kind {
            OpeningLedgerKind::Opening => "Opening Balance".to_owned(),
            OpeningLedgerKind::Transaction(CustomerLedgerKind::Bill { draft_id, invoice }) => {
                let (review, _) = fixture.current_sale(role, *draft_id)?;
                // The bill opens from the ledger (HTML L7399-7404); a crate row is an item.
                format!(
                    r#"<button class="list-link" type="button" data-action="print_open" data-q="estimate" data-id="{draft_id}" data-from="{from}">Bill #{invoice} ({} items)</button>"#,
                    review.draft().lines().len() + review.draft().crate_rows().len()
                )
            }
            OpeningLedgerKind::Transaction(CustomerLedgerKind::Receipt { mode }) => {
                let mode = match mode {
                    ReceiptMode::Cash => "Cash",
                    ReceiptMode::Online => "Online",
                };
                if entry.note.is_empty() {
                    format!("Payment ({mode})")
                } else {
                    format!("Payment ({mode}) — {}", esc(&entry.note))
                }
            }
        };
        let running = if matches!(BalanceSide::of(entry.balance)?, BalanceSide::Due(_)) {
            " neg"
        } else {
            ""
        };
        let _ = write!(
            html,
            r#"<tr><td>{}</td><td>{particulars}</td><td class="num">{}</td><td class="num pos">{}</td><td class="num{running}">{}</td></tr>"#,
            entry
                .date
                .map_or_else(String::new, alm_core::BillDate::display),
            shown(entry.debit),
            shown(entry.credit),
            money_r(entry.balance)
        );
    }
    html += "</tbody></table></div>";
    Ok(html)
}
