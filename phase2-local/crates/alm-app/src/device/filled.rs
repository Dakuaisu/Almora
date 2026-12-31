//! Requests that waited here while the server was filled from a backup. It holds no request from
//! before, so only the shop's records can say whether one was saved. What a second sending could
//! record twice is asked about, and nothing is sent, or taken off the list, unless a person says so.
use alm_core::confirmation::{GstBill, GstBillNumber};
use alm_core::projection::book::OwnerBook;
use alm_store::{OutboxEntry, OutboxStatus};
use alm_sync::{Intent, Lookup, Outcome, ShopFill};

use super::{NOT_CHECKED_MSG, SyncStatus, again, refused, still_unknown};
use crate::gst_print::esc;
use crate::{Trial, refusal, text};

/// The note of a waiting request that a filled server knows nothing of.
pub(super) const FILLED: &str = "filled";
const REMOVED: &str = "removed after the server was filled from a backup";
const SENT_ANEW: &str = "sent with a new number after the server was filled from a backup";

fn waits(entry: &OutboxEntry) -> bool {
    matches!(entry.status, OutboxStatus::Pending | OutboxStatus::Unknown)
}

fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Whether `book` holds a record like the one `intent` adds; `None` for every request the server
/// takes only once by its own rules (a bill's draft, a name, what it was made from).
fn holds_like(book: &OwnerBook, intent: &Intent) -> Option<bool> {
    Some(match intent {
        Intent::RecordReceipt {
            customer,
            date,
            amount,
            ..
        } => (book.receipts.iter())
            .any(|r| r.customer == *customer && r.date == *date && r.amount == *amount),
        Intent::SaveCashDay { id: None, date, .. } => {
            book.cash_days.iter().any(|day| day.date == *date)
        }
        Intent::SaveCrate(terms) if terms.id.is_none() => {
            (book.crates.templates.iter()).any(|held| same_name(&held.name, &terms.name))
        }
        Intent::SavePurchaseOrder(terms) => {
            let supplier = terms.supplier.as_ref().map_or("", |(_, name)| name);
            book.purchasing.orders.iter().any(|order| {
                !order.deleted
                    && same_name(&order.supplier_name, supplier)
                    && terms.date.is_none_or(|date| date == order.date)
            })
        }
        _ => return None,
    })
}

impl Trial {
    fn held_like(&self, intent: &Intent) -> Option<bool> {
        let held = &self.held_stored().snapshot;
        let owner = held.owner.as_ref().map(|owner| &owner.book);
        let book = owner.or(held.manager.as_ref().map(|manager| &manager.book));
        // Rows without a book cannot say it, so the person is asked.
        book.map_or_else(
            || holds_like(&OwnerBook::default(), intent).map(|_| true),
            |book| holds_like(book, intent),
        )
    }

    /// Notes that a filled server knows nothing of a waiting request, and lets it go there unless
    /// the shop holds one like it already.
    pub(super) fn after_filling(&mut self, request: &str, intent: &Intent) -> Result<(), String> {
        self.outbox
            .mark(request, OutboxStatus::Unknown, Some(FILLED))
            .map_err(refusal)?;
        if self.held_like(intent).is_none() {
            return Ok(());
        }
        // The records must be the ones the server holds now.
        self.refresh()?;
        if !matches!(self.sync.status, SyncStatus::Synced { .. }) {
            return Err(NOT_CHECKED_MSG.into());
        }
        if self.held_like(intent) == Some(true) {
            return Err(format!(
                "Nothing was sent. The server was filled from a backup after this {} was first sent, and it holds one like it. The Sales page asks whether it is the same one.",
                again(intent).1
            ));
        }
        Ok(())
    }

    /// Before a waiting request goes again: one that could be recorded twice is asked about, and a
    /// new GST invoice is returned with the number it has now, when that is another one.
    pub(super) fn clear_to_send(
        &mut self,
        request: &str,
        intent: &Intent,
    ) -> Result<Option<Intent>, String> {
        let invoice = match intent {
            Intent::SaveReviewedGstBill {
                bill,
                previous: None,
            } => Some(GstBill::from_record_text(bill).map_err(refusal)?),
            _ if self.held_like(intent).is_none() => return Ok(None),
            _ => None,
        };
        if self.ask(self.role(), request, intent)? != Lookup::Filled {
            return Ok(None);
        }
        self.after_filling(request, intent)?;
        let Some(mut bill) = invoice else {
            return Ok(None);
        };
        // The lost server gave the number: a filled one takes only a number it gave itself.
        let (rest, local) = (&mut self.rest, &mut self.authority);
        let number = crate::dev_authority::allocate_gst(rest, local, bill.id.0)
            .map_err(|error| still_unknown(true, refused(&error)))?;
        if bill.number.0 == number {
            return Ok(None);
        }
        bill.number = GstBillNumber(number);
        Ok(Some(Intent::SaveReviewedGstBill {
            bill: bill.to_record_text().map_err(refusal)?,
            previous: None,
        }))
    }

    /// Sends `anew` in the place of a waiting request, which goes off the list once it is saved.
    pub(super) fn send_anew(&mut self, request: &str, anew: &Intent) -> Result<Outcome, String> {
        let (outcome, _) = self.press(anew)?;
        self.outbox
            .mark(request, OutboxStatus::Rejected, Some(SENT_ANEW))
            .map_err(refusal)?;
        Ok(outcome)
    }

    /// The card of a waiting request a filled server knows nothing of; `None` for any other.
    pub(super) fn filled_card(&self, entry: &OutboxEntry) -> Option<String> {
        let intent = Intent::parse(&entry.intent).filter(|_| is_filled(entry))?;
        let what = again(&intent).1;
        let request = esc(&entry.request_id);
        let like = self.held_like(&intent);
        let help = match like {
            Some(true) => format!(
                "The shop holds a {what} like it. If that is the same one, remove this. Send it only if it is a second one."
            ),
            Some(false) => format!(
                "The shop holds no {what} like it. Send it again to save it, or remove it if it was entered again since."
            ),
            None => "Send it again: if the backup holds it, it is not saved a second time. Remove it if it was entered again since.".to_owned(),
        };
        let send = if like == Some(true) {
            format!(
                r#"<button class="btn sm" data-once data-action="outbox_another" data-q="{0}">Send it as a second one</button>"#,
                request
            )
        } else {
            format!(
                r#"<button class="btn sm" data-once data-action="outbox_retry" data-q="{0}">Send again</button>"#,
                request
            )
        };
        Some(format!(
            r#"<div class="card" role="status" style="margin:8px 0;border-left:3px solid var(--warn)"><b>Sent before the server was filled from a backup: the {what}</b><div class="help">The server cannot say whether it was saved. {help}</div><div class="row" style="margin-top:6px"><button class="btn sm" data-once data-action="outbox_remove" data-q="{0}">Remove it</button>{send}</div></div>"#,
            request
        ))
    }

    fn filled_entry(&self, request: &str) -> Result<(OutboxEntry, Intent), String> {
        self.require(alm_core::permissions::Capability::RequestStatus)?;
        let entry = (self.outbox.get(request).map_err(text)?)
            .filter(|entry| waits(entry) && is_filled(entry))
            .ok_or("This request does not wait any more.")?;
        let intent = Intent::parse(&entry.intent).ok_or("The stored intent is unreadable.")?;
        Ok((entry, intent))
    }

    /// The person says that the shop holds what a waiting request asked for.
    pub(crate) fn outbox_remove(&mut self, request: &str) -> Result<(), String> {
        let (entry, intent) = self.filled_entry(request)?;
        self.outbox
            .mark(&entry.request_id, OutboxStatus::Rejected, Some(REMOVED))
            .map_err(refusal)?;
        self.message = format!("Removed: the {} was not sent again.", again(&intent).1);
        Ok(())
    }

    /// The person says that a waiting request is another one than the shop holds.
    pub(crate) fn outbox_another(&mut self, request: &str) -> Result<(), String> {
        let (entry, intent) = self.filled_entry(request)?;
        let role = self.require(intent.capability())?;
        self.deliver(role, &entry.request_id, &intent)?;
        self.message = format!("Saved: the {}.", again(&intent).1);
        Ok(())
    }

    /// The server answered the request that fills it. Its text is as large as the shop, and every
    /// later press would read it again.
    pub(super) fn fill_answered(&mut self, intent: &Intent, taken: bool) {
        if !matches!(intent, Intent::FillFromBackup(_)) {
            return;
        }
        if taken {
            self.fill_taken(intent);
        }
        if let Err(error) = self.outbox.scrub_resolved_of(ShopFill::KIND) {
            // The answer stands; the text goes with the sign-out at the latest.
            crate::device_log::record(&self.device_root, "backup", &error.to_string());
        }
    }
}

fn is_filled(entry: &OutboxEntry) -> bool {
    entry.outcome.as_deref() == Some(FILLED)
}
