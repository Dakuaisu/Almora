//! Receive Payment: ALM_Business_Manager.html L5860–5965 (openPaymentModal with the customer
//! autocomplete), a guarded dialog over the screen it was opened from. Matching customers and
//! their balances come from core (`search_customers`, `customer_ledger`).
use alm_core::Role;
use alm_core::confirmation::ConfirmationError;
use alm_core::confirmation::ConfirmationFixture;
use alm_core::confirmation::owner_billing::BillingDirectory;
use alm_core::{DraftCustomerId, Money};

use super::{SearchOption, money_r, search_options, widgets::search_popup};
use crate::gst_print::esc;

/// The dialog as last typed, and the screen it opened over.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PaymentDialog {
    pub from: String,
    /// The picked customer's ID (cleared by typing over the name).
    pub customer: String,
    pub customer_q: String,
    pub amount: String,
    pub mode: String,
    pub date: String,
    pub note: String,
}

/// "Current balance: ₹X" under the chosen customer (`upd`, L5893-5898); blank without one.
pub fn payment_balance(balance: Option<Money>) -> String {
    let line = balance.map_or_else(String::new, |balance| {
        format!(
            r#"Current balance: <b class="neg">{}</b>"#,
            money_r(balance)
        )
    });
    format!(r#"<div class="help" id="receipt-balance">{line}</div>"#)
}

pub fn payment_dialog(dialog: &PaymentDialog, balance: Option<Money>) -> String {
    let option = |value: &str| {
        let selected = if dialog.mode == value {
            " selected"
        } else {
            ""
        };
        format!(r#"<option{selected}>{value}</option>"#)
    };
    let save = super::icons::icon("save", 15);
    let body = format!(
        r#"<form data-action="receipt_save" data-payload="terms" data-live="receipt_live" data-target="receipt-balance" data-flush><button type="submit" disabled hidden aria-hidden="true" tabindex="-1"></button><input type="hidden" name="from" value="{}"><div class="autobox field"><label>Customer <input class="inp" id="receipt-customer" role="combobox" aria-autocomplete="list" aria-expanded="false" aria-controls="receipt-customer-list" name="customer_q" data-search="receipt_customer_search" autocomplete="off" placeholder="Customer…" value="{}"></label><input type="hidden" name="customer" value="{}">{}{}</div><div class="f2"><div><label>Amount ₹ <input class="inp num" id="receipt-amount" name="amount" placeholder="0" inputmode="decimal" value="{}"></label></div><div><label>Mode <select class="inp" id="receipt-mode" name="mode">{}{}</select></label></div></div><div class="field"><label>Date <input class="inp" id="receipt-date" type="date" name="date" value="{}"></label></div><div class="field"><label>Note <input class="inp" id="receipt-note" name="note" placeholder="Note (optional)" value="{}"></label></div><div class="row" style="justify-content:flex-end"><button class="btn primary" data-once type="submit" name="intent" value="save"><span class="bi">{save}</span>Save Payment</button></div></form>"#,
        esc(&dialog.from),
        esc(&dialog.customer_q),
        esc(&dialog.customer),
        search_popup("receipt-customer-list", "Customer"),
        payment_balance(balance),
        esc(&dialog.amount),
        option("Cash"),
        option("Online"),
        esc(&dialog.date),
        esc(&dialog.note),
    );
    super::guarded_modal(
        "💵",
        "Receive Payment",
        "receipt_close",
        false,
        &body,
        "payment",
    )
}

/// The customer autocomplete with each match's current balance: from the ledger, or from
/// `balances` (a Manager's customers, DEC-034). A pick only fills the boxes (L5883-5886); the
/// form's live update then draws the balance.
pub fn receipt_customer_options(
    fixture: &ConfirmationFixture,
    directory: &BillingDirectory,
    role: Role,
    balances: Option<&[alm_core::projection::ProjectedCustomer]>,
    query: &str,
) -> Result<String, ConfirmationError> {
    let found = directory.search_customers(fixture, query);
    let mut shown = Vec::new();
    for customer in &found {
        let closing = match balances {
            Some(rows) => rows
                .iter()
                .find(|row| row.id == customer.id)
                .map_or(Money::from_minor_units(0), |row| row.balance),
            None => {
                fixture
                    .customer_ledger(role, &DraftCustomerId::new(customer.id.clone()))?
                    .closing
            }
        };
        // `moneyR(bm[c.id] || 0) + " due"` (L5881).
        shown.push(format!("{} due", money_r(closing)));
    }
    let balances = shown;
    let fills: Vec<_> = found
        .iter()
        .map(|c| [("customer", c.id.as_str()), ("customer_q", c.name.as_str())])
        .collect();
    let options: Vec<_> = found
        .iter()
        .zip(&fills)
        .zip(&balances)
        .map(|((c, fill), sub)| SearchOption {
            fill,
            label: &c.name,
            sub,
            submit: None,
        })
        .collect();
    Ok(search_options(&options))
}
