//! A bill's payment as the HTML takes it: Payment Mode (ALM_Business_Manager.html L3524-3533),
//! Paid Now with Paid Full, Full + Old and On Credit (L3854-3897), and Bill Amount, Old Balance,
//! Paid and New Balance (L3915-3938), updated as the amount is typed.
use std::fmt::Write as _;

use alm_core::Money;
use alm_core::confirmation::PaymentMode;

use super::money_r;

/// The saved bill the payment is for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PaymentView {
    pub total: Money,
    /// The customer's balance before this bill (`custBalance`); `None` for a walk-in, which
    /// has none, and on a device holding no balances.
    pub old: Option<Money>,
    pub walk_in: bool,
}

/// The payment entered for a bill whose post the authority refused as stale: the page drawn
/// again keeps it, a walk-in's Paid following the new total, and Owner review its date too.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EnteredPayment {
    pub draft: alm_core::DraftId,
    pub date: Option<alm_core::BillDate>,
    pub paid: Money,
    pub mode: PaymentMode,
}

pub const PAY_TOTALS: &str = "pay-totals";

impl PaymentView {
    /// "Full + Old": the bill and the old balance. An advance larger than the bill leaves
    /// nothing to pay, as no bill takes a negative payment.
    fn full_and_old(&self) -> Option<Money> {
        let old = self.old?;
        let sum = self.total.minor_units().checked_add(old.minor_units())?;
        Some(Money::from_minor_units(sum.max(0)))
    }
}

/// The Payment Mode select and the Paid Now box, with its buttons when the bill could be priced
/// (`view`). A walk-in pays in full in cash or online (DEC-040): it offers neither Credit,
/// Full + Old nor On Credit.
pub fn payment_fields(
    view: Option<&PaymentView>,
    walk_in: bool,
    mode: PaymentMode,
    paid: &str,
) -> String {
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
    let mut buttons = String::new();
    if let Some(view) = view {
        let _ = write!(
            buttons,
            r#"<div class="row pay-quick"><button class="pill" type="button" data-set="paid={}">Paid Full</button>"#,
            view.total.to_rupee_text()
        );
        if !walk_in {
            if let Some(both) = view.full_and_old() {
                let _ = write!(
                    buttons,
                    r#"<button class="pill" type="button" data-set="paid={}">Full + Old</button>"#,
                    both.to_rupee_text()
                );
            }
            buttons.push_str(
                r#"<button class="pill" type="button" data-set="paid=0">On Credit</button>"#,
            );
        }
        buttons.push_str("</div>");
    }
    format!(
        r#"<div><label for="pay-mode">Payment Mode</label><select id="pay-mode" class="inp" name="mode">{options}</select></div><div><label for="pay-paid">Paid Now ₹</label><input id="pay-paid" class="inp num" name="paid" inputmode="decimal" value="{}" placeholder="0" required></div>{buttons}"#,
        crate::gst_print::esc(paid)
    )
}

fn line(label: &str, value: &str, class: &str) -> String {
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
    let paid = Money::parse_rupees(paid).unwrap_or(Money::from_minor_units(0));
    let mut html = format!(r#"<div id="{PAY_TOTALS}" class="bill-totals" aria-live="polite">"#);
    html += &line("Bill Amount", &money_r(view.total), "");
    // Shown when `custBalance` (whole rupees, L3829) is not 0; New Balance stays exact.
    if let Some(old) = view.old.filter(|old| old.rounded_rupees() != 0) {
        let class = if old.rounded_rupees() > 0 {
            "neg"
        } else {
            "pos"
        };
        html += &line("Old Balance", &money_r(old), class);
    }
    html += &line("Paid", &money_r(paid), "pos");
    if let Some(old) = view.old {
        let new = view
            .total
            .minor_units()
            .saturating_add(old.minor_units())
            .saturating_sub(paid.minor_units());
        let _ = write!(
            html,
            r#"<hr class="sep" style="margin:7px 0"><div class="row" style="justify-content:space-between;padding:8px 11px;background:var(--bg2);border-radius:9px;margin-top:4px;flex-wrap:nowrap"><b>New Balance</b><b class="{}" style="font-size:18px">{}</b></div>"#,
            if new > 0 { "neg" } else { "pos" },
            money_r(Money::from_minor_units(new))
        );
    }
    html + "</div>"
}
