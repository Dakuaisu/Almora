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
                "<div>Draft #{} · Customer: {}</div><table class=\"tbl\" style=\"width:100%;margin-top:8px\"><thead><tr><th>Product</th><th class=\"num\">Qty</th><th class=\"num\">Unit price</th><th class=\"num\">Amount</th></tr></thead><tbody>",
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
                "</tbody></table><div style=\"margin-top:8px\"><b>Owner total {}</b></div>",
                rupees(priced.total)
            );
        }
    }
    html + "</div>"
}

/// The Paid field's note for the walk-in customer, who pays the whole bill in cash.
pub(crate) const WALK_IN_NOTE: &str = r#"<span class="help">Local - Neighbor is a walk-in cash bill: paid in full, no udhaar.</span>"#;

pub fn posting_review(
    today: alm_core::BillDate,
    authority: &str,
    posting: Option<&alm_core::confirmation::owner_billing::PostingReview>,
    saved: Option<&ProvisionalDraft>,
    walk_in_total: Option<alm_core::Money>,
) -> String {
    let mut html = format!(
        r#"<div class="card"><h3>Owner posting</h3><p class="help">Development only. Owner prices can differ from the provisional draft. Confirming sends the sale through this device's outbox to be posted {authority}; posted sales are shown from this device's projection.</p>"#,
    );
    let Some(saved) = saved else {
        return html + "<p>Save or reopen the Manager draft first.</p></div>";
    };
    // The terms last reviewed for this bill stay in the form; a bill starts unpaid (`paid: 0`).
    let reviewed = posting
        .map(alm_core::confirmation::owner_billing::PostingReview::review)
        .filter(|review| review.draft().id() == saved.id());
    let date = reviewed
        .and_then(|review| review.draft().bill_date())
        .or_else(|| saved.bill_date())
        .unwrap_or(today);
    let paid = walk_in_total.or_else(|| match reviewed?.payment() {
        alm_core::confirmation::ProposedPayment::Named(paid)
        | alm_core::confirmation::ProposedPayment::WalkInCash(paid) => Some(paid),
        alm_core::confirmation::ProposedPayment::Legacy => None,
    });
    let _ = write!(
        html,
        r#"<form class="row" data-action="sale_prepare" data-payload="terms"><label>Bill date <input class="inp" type="date" name="date" value="{date}" required></label><label>Paid in cash (₹) <input class="inp" name="paid" inputmode="decimal" value="{paid}" required></label>{note}<button class="btn" type="submit">Review sale terms</button></form>"#,
        paid = paid.map_or_else(|| "0".to_owned(), alm_core::Money::to_rupee_text),
        note = if walk_in_total.is_some() {
            WALK_IN_NOTE
        } else {
            ""
        },
    );
    if let Some(posting) = posting {
        let review = posting.review();
        if let (
            Ok(amounts),
            Some(date),
            alm_core::confirmation::ProposedPayment::Named(paid)
            | alm_core::confirmation::ProposedPayment::WalkInCash(paid),
        ) = (
            review.amounts(),
            review.draft().bill_date(),
            review.payment(),
        ) {
            let _ = write!(
                html,
                r#"<p>Draft #{} · {} · {} · Total <b>{}</b> · Paid (cash) <b>{}</b></p><button class="btn primary" data-action="sale_confirm" data-id="{}">Confirm sale</button>"#,
                review.draft().id().value(),
                esc(customer(review.draft())),
                date.display(),
                rupees(amounts.total),
                rupees(paid),
                posting.serial()
            );
        }
    }
    html + "</div>"
}
