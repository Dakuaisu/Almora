//! A bill's payment as the HTML takes it: Payment Mode (ALM_Business_Manager.html L3524-3533),
//! Paid Now with Paid Full, Full + Old and On Credit (L3854-3897), and Bill Amount, Old Balance,
//! Paid and New Balance (L3915-3938), updated as the amount is typed.
use std::fmt::Write as _;

use alm_core::Money;
use alm_core::confirmation::{PaymentMode, full_and_old, new_balance};

use super::money_r;

/// The bill the payment is for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PaymentView {
    pub total: Money,
    /// The customer's balance before this bill (`custBalance`); `None` for a walk-in, which
    /// has none, and on a device holding no balances.
    pub old: Option<Money>,
    pub walk_in: bool,
}

/// The payment entered for a bill whose post the authority refused as stale: Owner review drawn
/// again keeps it with its date, a walk-in's Paid following the new total.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EnteredPayment {
    pub draft: alm_core::DraftId,
    pub date: Option<alm_core::BillDate>,
    pub paid: Money,
    pub mode: PaymentMode,
}

pub const PAY_TOTALS: &str = "pay-totals";

/// An amount as a payment or loading box starts with it: "0" for none (`newDraft`), not "0.00".
pub fn paid_text(paid: Money) -> String {
    if paid.is_zero() {
        "0".to_owned()
    } else {
        paid.to_rupee_text()
    }
}

/// Paid Now as typed: a cleared box is 0 (`+draft.paid || 0`), and money given back is below zero.
///
/// # Errors
/// What to say when it is no amount in rupees.
pub fn typed_payment(paid: &str) -> Result<Money, &'static str> {
    match paid.trim() {
        "" => Ok(Money::from_minor_units(0)),
        typed => Money::parse_signed_rupees(typed).map_err(|_| "Enter the amount paid in rupees."),
    }
}

/// The Payment Mode field of a payment form.
pub fn payment_mode(walk_in: bool, mode: PaymentMode) -> String {
    format!(
        r#"<div><label for="pay-mode">Payment Mode</label>{}</div>"#,
        mode_select(walk_in, mode)
    )
}

/// The Payment Mode select. A walk-in pays in full in cash or online (DEC-040): no Credit.
pub fn mode_select(walk_in: bool, mode: PaymentMode) -> String {
    let modes: &[PaymentMode] = if walk_in {
        &[PaymentMode::Cash, PaymentMode::Online]
    } else {
        &PaymentMode::ALL
    };
    let mut options = String::new();
    for &choice in modes {
        let _ = write!(
            options,
            r#"<option value="{0}"{1}>{0}</option>"#,
            choice.label(),
            if choice == mode { " selected" } else { "" }
        );
    }
    format!(r#"<select id="pay-mode" class="inp" name="mode">{options}</select>"#)
}

/// The Paid Now box; `form` names its form when it stands outside of it.
pub fn paid_now(form: &str, paid: &str, extra: &str) -> String {
    format!(
        r#"<div><label for="pay-paid">Paid Now ₹</label><input id="pay-paid" class="inp num"{form} name="paid" inputmode="decimal" value="{}" placeholder="0"{extra}></div>"#,
        crate::gst_print::esc(paid)
    )
}

/// Paid Full, Full + Old and On Credit; a walk-in has only the first.
pub fn payment_buttons(form: &str, view: &PaymentView) -> String {
    let button = |paid: Money, label: &str| {
        format!(
            r#"<button class="pill" type="button"{form} data-set="paid={}">{label}</button>"#,
            paid_text(paid)
        )
    };
    let mut buttons = button(view.total, "Paid Full");
    if !view.walk_in {
        if let Some(both) = view.old.and_then(|old| full_and_old(view.total, old)) {
            buttons += &button(both, "Full + Old");
        }
        buttons += &button(Money::from_minor_units(0), "On Credit");
    }
    format!(r#"<div class="row pay-quick">{buttons}</div>"#)
}

/// The payment fields of a form of their own (Owner review), with the buttons when the bill
/// could be priced (`view`).
pub fn payment_fields(
    view: Option<&PaymentView>,
    walk_in: bool,
    mode: PaymentMode,
    paid: &str,
) -> String {
    payment_mode(walk_in, mode)
        + &paid_now("", paid, " required")
        + &view.map_or_else(String::new, |view| payment_buttons("", view))
}

/// One line of a bill's totals: its name and its amount.
pub fn total_line(label: &str, value: &str, class: &str) -> String {
    let class = if class.is_empty() {
        String::new()
    } else {
        format!(r#" class="{class}""#)
    };
    format!(
        r#"<div class="row" style="justify-content:space-between;padding:5px 0;gap:12px;flex-wrap:nowrap"><span class="muted">{label}</span><b{class}>{value}</b></div>"#
    )
}

/// Bill Amount, Old Balance (when there is one), Paid and New Balance for the typed amount. An
/// amount that is not rupees counts as 0 here, as the HTML's `+draft.paid || 0`; posting still
/// refuses it.
pub fn payment_totals(view: &PaymentView, paid: &str) -> String {
    let paid = typed_payment(paid).unwrap_or(Money::from_minor_units(0));
    let mut html = format!(r#"<div id="{PAY_TOTALS}" class="bill-totals" aria-live="polite">"#);
    html += &total_line("Bill Amount", &money_r(view.total), "");
    // Shown when `custBalance` (whole rupees, L3829) is not 0; New Balance stays exact.
    if let Some(old) = view.old.filter(|old| old.rounded_rupees() != 0) {
        let class = if old.rounded_rupees() > 0 {
            "neg"
        } else {
            "pos"
        };
        html += &total_line("Old Balance", &money_r(old), class);
    }
    html += &total_line("Paid", &money_r(paid), "pos");
    if let Some(old) = view.old {
        let new = new_balance(view.total, old, paid);
        let _ = write!(
            html,
            r#"<hr class="sep" style="margin:7px 0"><div class="row" style="justify-content:space-between;padding:8px 11px;background:var(--bg2);border-radius:9px;margin-top:4px;flex-wrap:nowrap"><b>New Balance</b><b class="{}" style="font-size:18px">{}</b></div>"#,
            if new.minor_units() > 0 { "neg" } else { "pos" },
            money_r(new)
        );
    }
    html + "</div>"
}
