//! New Bill's payment (ALM_Business_Manager.html L3524-3533, L3854-3897), held as it is typed, and
//! the press on Save Bill that keeps the bill and posts it with its payment (DEC-044).
use alm_core::confirmation::{
    DraftPayment, PaymentMode, WALK_IN_CASH_OR_ONLINE, is_walk_in, owner_billing,
};
use alm_core::{DraftCustomer, DraftId, Money, ProvisionalDraft};
use alm_sync::{AuthorityError, Intent};

use super::crate_row::single_crate;
use super::{Header, has_work};
use crate::device::{NOT_SENT_MSG, refused, still_unknown};
use crate::{Trial, field_error, refusal, text, views};

/// `draft.paid` as typed, and `draft.paymentMode`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct BillPayment {
    pub(crate) paid: String,
    pub(crate) mode: PaymentMode,
}

impl Default for BillPayment {
    fn default() -> Self {
        DraftPayment::default().into()
    }
}

impl From<DraftPayment> for BillPayment {
    fn from(kept: DraftPayment) -> Self {
        Self {
            paid: views::paid_text(kept.paid),
            mode: kept.mode,
        }
    }
}

impl BillPayment {
    /// What is paid; a cleared box is 0, as `+draft.paid || 0`.
    fn amount(&self) -> Result<Money, String> {
        match self.paid.trim() {
            "" => Ok(Money::from_minor_units(0)),
            typed => Money::parse_rupees(typed)
                .map_err(|_| field_error("pay-paid", "Enter the amount paid in rupees.")),
        }
    }

    /// The payment to keep with a bill of `customer`. DEC-040: a walk-in pays the total the bill
    /// has when it posts, in cash or online.
    pub(super) fn kept(&self, customer: &DraftCustomer) -> Result<DraftPayment, String> {
        if !is_walk_in(customer) {
            return Ok(DraftPayment {
                paid: self.amount()?,
                mode: self.mode,
            });
        }
        if self.mode == PaymentMode::Credit {
            return Err(field_error("pay-mode", WALK_IN_CASH_OR_ONLINE));
        }
        Ok(DraftPayment {
            paid: Money::from_minor_units(0),
            mode: self.mode,
        })
    }

    /// Credit is no longer offered once the bill is a walk-in's.
    pub(super) fn offered_to(self, customer: &DraftCustomer) -> Self {
        if is_walk_in(customer) && self.mode == PaymentMode::Credit {
            Self {
                mode: PaymentMode::Cash,
                ..self
            }
        } else {
            self
        }
    }
}

impl Trial {
    /// The payment as the form of a bill for `customer` sends it; a part left out stays. A
    /// walk-in's box shows the bill's total, which is not what a listed customer paid, so the
    /// amount is not taken from it.
    pub(super) fn typed_payment(
        &self,
        customer: &DraftCustomer,
        paid: Option<&str>,
        mode: Option<&str>,
    ) -> Result<BillPayment, String> {
        let held = &self.bill_payment;
        let was_walk_in = self
            .current
            .as_ref()
            .is_some_and(|(draft, _)| is_walk_in(draft.customer()));
        Ok(BillPayment {
            paid: match paid {
                Some(typed) if !was_walk_in && !is_walk_in(customer) => typed.to_owned(),
                _ => held.paid.clone(),
            },
            mode: mode.map_or(Ok(held.mode), crate::billing::payment_mode)?,
        })
    }

    /// `draftHasWork` (L3369-3371): what [`has_work`] counts, or an amount paid.
    pub(crate) fn bill_has_work(&self) -> bool {
        self.current
            .as_ref()
            .is_some_and(|(draft, _)| has_work(draft))
            || self
                .bill_payment
                .amount()
                .map_or(true, |paid| !paid.is_zero())
    }

    /// The payment kept with the open saved bill, which Owner review starts from.
    pub(crate) fn kept_payment(&self) -> Option<views::EnteredPayment> {
        let (draft, saved) = self.current.as_ref()?;
        let kept = self.bill_payment.kept(draft.customer()).ok()?;
        saved.then(|| views::EnteredPayment {
            draft: draft.id(),
            date: None,
            paid: kept.paid,
            mode: kept.mode,
        })
    }

    /// The prices `draft` posts at, as its page shows them: each line's rate, or the total of a
    /// bill that is one saved crate.
    fn post_prices(&self, draft: &ProvisionalDraft) -> Result<Vec<Money>, String> {
        let role = self.role();
        if let Some(row) = single_crate(&self.posted, role, draft) {
            let amounts = self.posted.crate_line_amounts(role, row).map_err(refusal)?;
            return Ok(vec![amounts.total]);
        }
        let priced = owner_billing::priced_draft(&self.posted, role, draft).map_err(refusal)?;
        Ok(priced.lines.iter().map(|line| line.unit_price).collect())
    }

    /// Remembers the prices the page is drawn with; a bill that cannot be priced shows none.
    pub(super) fn show_prices(&mut self) {
        self.shown_post_prices = self.current.as_ref().and_then(|(draft, _)| {
            let prices = self.post_prices(draft).ok()?;
            Some((draft.id(), prices))
        });
    }

    /// Whether `draft` posts at another price than its page shows. A line the press itself added
    /// stands after those shown.
    pub(crate) fn shown_prices_moved(&self, draft: &ProvisionalDraft) -> Result<bool, String> {
        match &self.shown_post_prices {
            Some((id, shown)) if *id == draft.id() => {
                Ok(!self.post_prices(draft)?.starts_with(shown))
            }
            _ => Ok(false),
        }
    }

    /// This device holds the draft as a posted bill, and `intent` is not the request that posted
    /// it: nothing is sent for a second one.
    pub(crate) fn posted_before(&self, id: DraftId, intent: &Intent) -> Result<bool, String> {
        Ok(self.draft_posted(id) && !self.unanswered(intent)?)
    }

    /// Whether a request that posts this draft waits without an answer.
    fn post_waits(&self, id: DraftId) -> Result<bool, String> {
        Ok(self.outbox.unresolved().map_err(text)?.iter().any(|entry| {
            match Intent::parse(&entry.intent) {
                Some(Intent::PostSale(sale)) => sale.draft.id() == id,
                Some(Intent::SellCrate(sale)) => sale.draft == id,
                _ => false,
            }
        }))
    }

    pub(super) fn bill_on_server(&self, id: DraftId) -> Result<views::OnServer, String> {
        Ok(if self.draft_posted(id) {
            views::OnServer::Posted
        } else if self.post_waits(id)? {
            views::OnServer::Unknown
        } else {
            views::OnServer::NotPosted
        })
    }

    /// Save Bill (L3964-3984): the bill is kept on this device with its payment and posted in one
    /// press. A bill that could not be posted stays a draft, and the page says why.
    pub(crate) fn bill_save(&mut self, header: Header) -> Result<(), String> {
        let shown = self.shown_post_prices.clone();
        let kept = self.bill_header(header);
        // The page still shows the prices it was drawn with.
        self.shown_post_prices = shown;
        kept?;
        self.message.clear();
        let (draft, _) = self.current.clone().ok_or("No draft is open.")?;
        let BillPayment { mut paid, mode } = self.bill_payment.clone();
        if is_walk_in(draft.customer()) {
            paid = self
                .payment_view()
                .map_or_else(String::new, |view| view.total.to_rupee_text());
        }
        let id = draft.id();
        let posted = if single_crate(&self.posted, self.role(), &draft).is_some() {
            self.bill_crate_post_in(&paid, mode)
        } else {
            self.bill_post_in(&paid, mode)
        };
        match posted {
            Ok(Some(_)) => Ok(()),
            // Refused as stale, and the pull that followed may have brought the bill itself.
            Ok(None) => {
                if self.draft_posted(id) {
                    self.open_posted_before(id);
                }
                Ok(())
            }
            Err(error) => self.kept_as_draft(id, error),
        }
    }

    /// The press ended with `error`: the page opens the bill if it was posted before, else says
    /// what became of it, and never that a bill which may be posted is not.
    fn kept_as_draft(&mut self, id: DraftId, error: String) -> Result<(), String> {
        if self.signed_out() || self.revoked {
            return Err(error);
        }
        let already = error == refused(&AuthorityError::AlreadyPosted);
        if already && !self.draft_posted(id) && self.refresh().is_err() {
            self.mark_sync_problem();
        }
        if already || self.draft_posted(id) {
            self.open_posted_before(id);
            return Ok(());
        }
        let number = id.value();
        let said = if self.post_waits(id)? {
            format!(
                "{} The bill is kept on this device as draft #{number}.",
                still_unknown(true, error)
            )
        } else if error == NOT_SENT_MSG {
            format!(
                "No connection: the bill is not posted. It is kept on this device as draft #{number}. Press Save Bill again when the connection is back."
            )
        } else {
            format!("{error} The bill is not posted: it is kept as draft #{number}.")
        };
        self.warn(said);
        Ok(())
    }

    fn open_posted_before(&mut self, id: DraftId) {
        let bill = self
            .posted
            .sale_summary(self.role(), id)
            .map_or_else(|_| "This bill".to_owned(), |(n, ..)| format!("Bill #{n}"));
        self.current = None;
        self.entered = None;
        self.open_saved_bill(id);
        self.warn(format!(
            "{bill} was already posted. It opens as it was posted: a change made after that is not on it."
        ));
    }
}
