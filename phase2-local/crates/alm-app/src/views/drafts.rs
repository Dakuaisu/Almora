//! Review fragments. HTML source: ALM_Business_Manager.html L3373–4359 (bill entry).
//! Line amounts and totals come from `alm_core` (`priced_draft`); no arithmetic here.
use std::fmt::Write as _;

use alm_core::confirmation::ConfirmationError;
use alm_core::confirmation::owner_billing::PricedDraft;
use alm_core::{DraftCustomer, Money, ProvisionalDraft};

use crate::gst_print::{esc, inr};

fn rupees(money: Money) -> String {
    format!("₹{}", inr(money))
}

pub fn customer(draft: &ProvisionalDraft) -> &str {
    match draft.customer() {
        DraftCustomer::Unassigned => "Unassigned",
        DraftCustomer::Typed(name) | DraftCustomer::Selected { name, .. } => name,
    }
}

pub struct ReviewView<'a> {
    pub role_is_owner: bool,
    /// The signed-in account (REST authority); `None` in the built-in simulation.
    pub signed_in: Option<&'a str>,
    /// The built-in simulation, whose role is switched here instead of signing in.
    pub simulated: bool,
    pub draft: Option<&'a ProvisionalDraft>,
    pub priced: Result<PricedDraft, ConfirmationError>,
    /// The pulled catalog that names each item line, from whichever authority the device uses.
    pub catalog: &'a [alm_core::projection::ProjectedProduct],
}

pub fn review_screen(view: &ReviewView<'_>) -> String {
    let (owner, manager) = if view.role_is_owner {
        ("btn primary", "btn")
    } else {
        ("btn", "btn primary")
    };
    let mut html = match view.signed_in {
        // The role comes from the account's token: no switch, only signing out.
        Some(email) => format!(
            "<div class=\"card\"><h3>Owner review</h3><div class=\"row\" style=\"gap:6px;margin:8px 0\"><span class=\"help\">Signed in as <b>{}</b> ({}).</span><button class=\"btn\" data-action=\"rest_logout\">Sign out / switch account</button></div>",
            esc(email),
            if view.role_is_owner {
                "Owner"
            } else {
                "Manager"
            }
        ),
        None if !view.simulated => "<div class=\"card\"><h3>Owner review</h3>".to_owned(),
        None => format!(
            "<div class=\"card\"><h3>Owner review</h3><div class=\"row\" style=\"gap:6px;margin:8px 0\"><span class=\"help\">Development simulation only: synthetic role (not a login):</span><button class=\"{owner}\" data-action=\"review_role\" data-owner=\"true\">Owner</button><button class=\"{manager}\" data-action=\"review_role\" data-owner=\"false\">Manager</button></div>"
        ),
    };
    let Some(draft) = view.draft else {
        return html + "<div class=\"help\">Open or save a Manager draft first.</div></div>";
    };
    match &view.priced {
        // The Owner review stays the Owner's (DEC-034); a Manager posts from New Bill.
        _ if !view.role_is_owner => {
            html += &format!("<div class=\"help\">{}</div>", crate::refusals::OWNER_ONLY);
        }
        Err(ConfirmationError::AccessDenied) => {
            html += &format!("<div class=\"help\">{}</div>", crate::refusals::OWNER_ONLY);
        }
        Err(error) => {
            let _ = write!(
                html,
                "<div class=\"help\">Review unavailable: {}</div>",
                esc(&crate::refusal(error))
            );
        }
        Ok(priced) => {
            let _ = write!(
                html,
                "<div>Draft #{} · Customer: {}</div><div class=\"tbl-wrap\" style=\"margin-top:8px\"><table class=\"tbl\"><thead><tr><th>Product</th><th class=\"num\">Qty</th><th class=\"num\">Unit price</th><th class=\"num\">Amount</th></tr></thead><tbody>",
                draft.id().value(),
                esc(customer(draft))
            );
            for line in &priced.lines {
                let id = line.product_id.value();
                let name = view
                    .catalog
                    .iter()
                    .find(|p| p.id == id)
                    .map_or_else(|| format!("Product {}", line.product_id), |p| esc(&p.name));
                // DEC-039: a Piece line counts pieces; a typed rate is marked as typed.
                let _ = write!(
                    html,
                    "<tr><td>{}</td><td class=\"num\">{}{}</td><td class=\"num\">{}{}</td><td class=\"num\">{}</td></tr>",
                    name,
                    line.quantity,
                    if line.unit == alm_core::SaleUnit::Piece {
                        " pc"
                    } else {
                        ""
                    },
                    rupees(line.unit_price),
                    if line.typed {
                        " <span class=\"muted\">(typed)</span>"
                    } else {
                        ""
                    },
                    rupees(line.amount)
                );
            }
            for line in &priced.crates {
                let _ = write!(
                    html,
                    "<tr><td>📦 Crate: {}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td></tr>",
                    esc(&line.name),
                    line.quantity,
                    rupees(line.rate),
                    rupees(line.amount)
                );
            }
            if !priced.loading.is_zero() {
                let _ = write!(
                    html,
                    "<tr><td>Loading</td><td></td><td></td><td class=\"num\">{}</td></tr>",
                    rupees(priced.loading)
                );
            }
            let _ = write!(
                html,
                "</tbody></table></div><div style=\"margin-top:8px\"><b>Owner total {}</b></div>",
                rupees(priced.total)
            );
        }
    }
    html + "</div>"
}

/// The Paid field's note for the walk-in customer, who pays the whole bill (DEC-040).
pub(crate) const WALK_IN_NOTE: &str = r#"<span class="help pay-note">Local - Neighbor is a walk-in bill: paid in full, in cash or online, no udhaar.</span>"#;

/// A payment form's live totals, when the bill could be priced.
pub(crate) fn live_totals(payment: Option<&super::PaymentView>) -> String {
    payment.map_or_else(String::new, |_| {
        format!(
            r#" data-live="pay_live" data-target="{}""#,
            super::PAY_TOTALS
        )
    })
}

/// The payment fields, the walk-in note and the live totals of a payment form.
pub(crate) fn payment_block(
    leading: &str,
    payment: Option<&super::PaymentView>,
    walk_in: bool,
    mode: alm_core::confirmation::PaymentMode,
    paid: &str,
) -> String {
    format!(
        r#"<div class="row pay-block"><div class="pay-grid">{leading}{}{}</div>{}</div>"#,
        super::payment_fields(payment, walk_in, mode, paid),
        if walk_in { WALK_IN_NOTE } else { "" },
        payment.map_or_else(String::new, |view| super::payment_totals(view, paid)),
    )
}

/// `simulated`: the bill goes to the built-in simulation, which the card says.
pub fn posting_review(
    today: alm_core::BillDate,
    simulated: bool,
    posting: Option<&alm_core::confirmation::owner_billing::PostingReview>,
    saved: Option<&ProvisionalDraft>,
    payment: Option<super::PaymentView>,
    entered: Option<super::EnteredPayment>,
) -> String {
    let mut html = format!(
        r#"<div class="card"><h3>Owner posting</h3><p class="help">{}The Owner's prices can differ from the draft. Confirming posts the bill: stock and the customer's balance change with it.</p>"#,
        if simulated {
            "Development only: posts in the local simulation. "
        } else {
            ""
        }
    );
    let Some(saved) = saved else {
        return html + "<p>Save or reopen the Manager draft first.</p></div>";
    };
    // The terms last reviewed for this bill stay in the form; a bill starts unpaid (`paid: 0`)
    // and in cash (`newDraft`); a walk-in starts paid in full.
    let reviewed = posting
        .map(alm_core::confirmation::owner_billing::PostingReview::review)
        .filter(|review| review.draft().id() == saved.id());
    // Before a review, and after a confirm refused as stale, the terms entered for the bill.
    let entered = entered.filter(|entered| entered.draft == saved.id());
    let date = reviewed
        .and_then(|review| review.draft().bill_date())
        .or_else(|| entered.and_then(|entered| entered.date))
        .or_else(|| saved.bill_date())
        .unwrap_or(today);
    let walk_in = alm_core::confirmation::is_walk_in(saved.customer());
    let paid = payment
        .filter(|view| view.walk_in)
        .map(|view| view.total)
        .or_else(|| match reviewed?.payment() {
            alm_core::confirmation::ProposedPayment::Named(paid)
            | alm_core::confirmation::ProposedPayment::WalkIn(paid) => Some(paid),
            alm_core::confirmation::ProposedPayment::Legacy => None,
        })
        .or_else(|| entered.map(|entered| entered.paid));
    let paid = super::paid_text(paid.unwrap_or(Money::from_minor_units(0)));
    let mode = reviewed
        .map(alm_core::confirmation::Review::mode)
        .or_else(|| entered.map(|entered| entered.mode))
        .unwrap_or(alm_core::confirmation::PaymentMode::Cash);
    let date_field = format!(
        r#"<div><label for="pay-date">Bill date</label><input id="pay-date" class="inp" type="date" name="date" value="{date}" required></div>"#
    );
    let _ = write!(
        html,
        r#"<form class="pay-form" data-action="sale_prepare" data-payload="terms"{}>{}<div class="row" style="justify-content:flex-end;margin-top:10px"><button class="btn" type="submit">Review sale terms</button></div></form>"#,
        live_totals(payment.as_ref()),
        payment_block(&date_field, payment.as_ref(), walk_in, mode, &paid),
    );
    if let Some(posting) = posting {
        let review = posting.review();
        if let (
            Ok(amounts),
            Some(date),
            alm_core::confirmation::ProposedPayment::Named(paid)
            | alm_core::confirmation::ProposedPayment::WalkIn(paid),
        ) = (
            review.amounts(),
            review.draft().bill_date(),
            review.payment(),
        ) {
            let _ = write!(
                html,
                r#"<p>Draft #{} · {} · {} · Total <b>{}</b> · Paid ({}) <b>{}</b></p><button class="btn primary" data-once data-action="sale_confirm" data-id="{}">Confirm sale</button>"#,
                review.draft().id().value(),
                esc(customer(review.draft())),
                date.display(),
                rupees(amounts.total),
                review.mode().label(),
                rupees(paid),
                posting.serial()
            );
        }
    }
    html + "</div>"
}
