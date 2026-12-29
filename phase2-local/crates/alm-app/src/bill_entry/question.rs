//! The "Unsaved bill" question (`openNewBill`, ALM_Business_Manager.html L3369-3410), asked before
//! any press that would throw the open bill away.
use alm_core::permissions::Capability;
use alm_core::{DraftCustomer, DraftId};

use super::has_work;
use crate::{Trial, views};

/// What the press asked for, done at once or when the open bill may go.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Next {
    /// A fresh bill, for the listed customer when given.
    Fresh(Option<String>),
    /// Another saved draft, or the open one as it was saved.
    Open(DraftId),
    SignOut,
    /// The simulation's role and account switches.
    Role {
        owner: bool,
    },
    Account(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct BillQuestion {
    /// The screen it is asked over.
    pub(crate) from: &'static str,
    pub(crate) next: Next,
}

impl Trial {
    /// The open bill has work no saved draft holds; what is typed in a row with no item picked
    /// counts too.
    fn bill_unsaved(&self) -> bool {
        self.current
            .as_ref()
            .is_some_and(|(draft, saved)| !*saved && has_work(draft) || self.bill_rows.typed())
    }

    /// Does `next`, or asks over `from` first when unsaved work would go with the open bill.
    /// Returns the screen to draw.
    pub(crate) fn bill_leave(
        &mut self,
        from: &'static str,
        next: Next,
    ) -> Result<&'static str, String> {
        if self.bill_unsaved() {
            self.bill_question = Some(BillQuestion { from, next });
            return Ok(from);
        }
        self.bill_go_on(next)
    }

    /// The question's "Discard". A refusal leaves the question, and the bill, as they are.
    pub(crate) fn bill_discard(&mut self) -> Result<&'static str, String> {
        let question = self.bill_question.clone().ok_or("No bill is open.")?;
        let tab = self.bill_go_on(question.next)?;
        self.bill_question = None;
        Ok(tab)
    }

    fn bill_go_on(&mut self, next: Next) -> Result<&'static str, String> {
        match next {
            Next::Fresh(customer) => {
                self.require(Capability::NewBill)?;
                self.start_bill(customer.as_deref())?;
                Ok("bill")
            }
            Next::Open(id) => {
                self.require(Capability::NewBill)?;
                self.bill_open(id)?;
                Ok("bill")
            }
            Next::SignOut => {
                self.rest_logout()?;
                Ok("review")
            }
            Next::Role { owner } => {
                self.posting.invalidate();
                self.set_owner(owner)?;
                Ok("review")
            }
            Next::Account(account) => {
                self.switch_simulation_account(&account)?;
                Ok("review")
            }
        }
    }

    /// The question over `tab`, if it is asked there. The locked page asks only before a sign-out,
    /// and names no customer and no figure.
    pub(crate) fn bill_question_modal(&self, tab: &str) -> Result<String, String> {
        let (Some(question), Some((draft, _))) = (&self.bill_question, &self.current) else {
            return Ok(String::new());
        };
        let locked = self.offline_locked();
        if question.from != tab || locked && question.next != Next::SignOut {
            return Ok(String::new());
        }
        if locked {
            return Ok(views::unsaved_bill(None, &question.next));
        }
        let customer = match draft.customer() {
            DraftCustomer::Selected { name, .. } | DraftCustomer::Typed(name) => name.trim(),
            DraftCustomer::Unassigned => "",
        };
        let bill = views::UnsavedBill {
            number: draft.id().value(),
            customer,
            items: draft.lines().len() + draft.crate_rows().len(),
            kept: self.saved_ids()?.contains(&draft.id()),
        };
        Ok(views::unsaved_bill(Some(&bill), &question.next))
    }
}
