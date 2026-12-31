//! What an update waits for (DEC-045): work that is not saved, a request without its answer, a
//! backup being written, and a file another program may still be reading.
use std::sync::atomic::Ordering;
use std::sync::{Mutex, TryLockError};

use crate::sale_edit::SaleEdit;
use crate::{Trial, text};

/// How long a printer or another app may take to read the file it was given.
const HANDED_MS: u64 = 2 * 60 * 1000;

fn held(lock: &Mutex<()>) -> bool {
    matches!(lock.try_lock(), Err(TryLockError::WouldBlock))
}

impl Trial {
    /// What stands in the way of an update now, with what to do; `typed`: the page holds
    /// something typed that was not sent.
    pub(super) fn update_waits(&self, typed: bool) -> Result<Option<&'static str>, String> {
        let handed = self.updates.handed_ms.load(Ordering::Relaxed);
        let since = self.now_ms().checked_sub(handed);
        Ok(if let Some(unfinished) = self.unfinished(typed)? {
            Some(unfinished)
        } else if held(&self.folder.writing()) || held(&self.device_file_reading) {
            Some("A backup is being written. Press Update now again in a moment.")
        } else if since.is_some_and(|since| since < HANDED_MS) {
            Some(
                "A document was printed or shared just now. Press Update now again in two minutes.",
            )
        } else {
            None
        })
    }

    /// Work that an install would lose, or a request whose answer it would miss.
    pub(super) fn unfinished(&self, typed: bool) -> Result<Option<&'static str>, String> {
        let editing = self.bill_edit.as_ref().is_some_and(SaleEdit::unsaved)
            || (self.sale_cancel.as_ref()).is_some_and(|dialog| !dialog.reason.trim().is_empty());
        let cart = (self.order.planner.as_ref()).is_some_and(|planner| !planner.cart().is_empty());
        Ok(Some(if typed {
            "What is typed on this page is not saved yet. Save it or clear it, then press Update now again."
        } else if self.bill_unsaved() || self.entered.is_some() {
            "The open bill has work that is not saved. Save it, post it or discard it on New Bill, then press Update now again."
        } else if editing {
            "A bill is open in Edit Bill or Cancel Bill with changes that are not saved. Save or close it on Sales, then press Update now again."
        } else if self.cash_unsaved() {
            "The Cash Book has an entry that is not saved. Save or close it, then press Update now again."
        } else if cart {
            "The Order Planner's cart is not ordered yet. Create the purchase order or clear the cart, then press Update now again."
        } else if !self.outbox.unresolved().map_err(text)?.is_empty() {
            "A request still waits for the server's answer. Press Update now again once this device is up to date."
        } else if self.renewal_active() {
            "The app is talking to the server. Press Update now again in a moment."
        } else {
            return Ok(None);
        }))
    }
}
