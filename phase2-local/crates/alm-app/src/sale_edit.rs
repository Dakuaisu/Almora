//! Edit Bill on the whole bill (ALM_Business_Manager.html `editBill` L4137-4198 → `buildBillForm`
//! L3440-3940 → `saveBill` L4022-4132), Cancel with its Reason (`cancelSale` L6190-6226) and
//! Undo (`undoCancelSale` L6228-6239). The edit works on its own copy of the bill: the New Bill
//! draft is never touched (L4134-4136).
use std::collections::HashMap;

use alm_core::confirmation::{BillEdit, EditedCrate, EditedLine, PaymentMode};
use alm_core::permissions::Capability;
use alm_core::{DraftCustomer, DraftId, DraftLine, Money, ProductId, Quantity, Role, SaleUnit};
use alm_sync::{AuthorityError, Intent, Outcome};

use crate::{Trial, refusal, views};

/// A line's quantity that is no number or zero, or a rate that is no rupees.
pub(crate) const BAD_LINE: &str = "Each line needs a quantity that is not zero, with up to three decimals, and a rate in rupees. A return is below zero, such as -2.";

/// What a save made from an older copy of the bill, or at a price no longer current, reads.
pub(crate) const STALE_EDIT: &str =
    "The bill or a price changed since this edit was opened — close it and edit the bill again.";

#[derive(Clone, Copy, Eq, PartialEq)]
enum SkipLine {
    Ordinary(usize),
    Crate(usize),
}

/// The Edit Bill dialog's own copy of a posted bill.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SaleEdit {
    pub(crate) id: DraftId,
    pub(crate) invoice: u64,
    /// The bill as the dialog opened it; the copy is unsaved while it differs.
    pub(crate) opened: BillEdit,
    /// The bill's due as stored, left out of its customer's old balance (HTML L3510).
    pub(crate) due: Money,
    pub(crate) edit: BillEdit,
    /// Paid Now and the loading charge as typed: a box keeps what is typed.
    pub(crate) paid: String,
    pub(crate) loading: String,
    /// A customer name typed that names no listed customer; `edit.customer` keeps the last one
    /// that did, since the bill's totals need a listed customer.
    pub(crate) typed_customer: Option<String>,
    /// 0-based line added last, whose quantity box takes focus on the next draw only.
    pub(crate) focus_line: Option<usize>,
}

impl SaleEdit {
    pub(crate) fn unsaved(&self) -> bool {
        self.edit != self.opened
            || self.paid != self.opened.paid.to_rupee_text()
            || self.loading != self.opened.loading_rate.to_rupee_text()
            || self.typed_customer.is_some()
    }

    /// The price the rate box of ordinary line `index` shows.
    pub(crate) fn rate_text(&self, index: usize) -> String {
        self.edit
            .lines
            .get(index)
            .map_or_else(String::new, |line| line.price.to_rupee_text())
    }

    fn opened_price(&self, keep: usize) -> Option<Money> {
        self.opened
            .lines
            .iter()
            .find(|line| line.keep == Some(keep))
            .map(|line| line.price)
    }
}

/// The Cancel Bill dialog: the bill and the Reason as typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CancelDialog {
    pub(crate) id: DraftId,
    pub(crate) reason: String,
}

fn field<'a>(terms: &'a HashMap<String, String>, name: &str) -> Option<&'a str> {
    terms.get(name).map(String::as_str)
}

fn quantity(text: &str) -> Option<Quantity> {
    crate::bill_entry::quantity(text).ok()
}

fn rupees(text: &str) -> Option<Money> {
    let text = text.trim();
    if text.is_empty() {
        return Some(Money::from_minor_units(0));
    }
    Money::parse_rupees(text)
        .ok()
        .filter(|money| money.minor_units() >= 0)
}

impl Trial {
    /// The bill as the Edit Bill dialog opens it: refused for a walk-in (DEC-038) and for a
    /// cancelled bill, whichever authority holds it.
    fn bill_copy(&self, role: Role, id: DraftId) -> Result<SaleEdit, String> {
        let (_, _, _, cancelled) = self.posted.sale_summary(role, id).map_err(refusal)?;
        let (review, receipt) = self.posted.current_sale(role, id).map_err(refusal)?;
        let draft = review.draft();
        if alm_core::confirmation::is_walk_in(draft.customer()) {
            return Err(alm_core::confirmation::WALK_IN_NOT_EDITABLE.into());
        }
        if cancelled {
            return Err("This bill is cancelled.".into());
        }
        let opened = BillEdit {
            revision: self.posted.sale_revision(role, id).map_err(refusal)?,
            customer: draft.customer().clone(),
            date: draft.bill_date().ok_or("This bill has no date.")?,
            mode: review.mode(),
            paid: receipt.received.unwrap_or(Money::from_minor_units(0)),
            loading_rate: review.loading_rate(),
            lines: draft
                .lines()
                .iter()
                .zip(review.unit_prices())
                .enumerate()
                .map(|(index, (line, price))| EditedLine {
                    keep: Some(index),
                    line: *line,
                    price: *price,
                })
                .collect(),
            crates: draft
                .crate_rows()
                .iter()
                .enumerate()
                .map(|(index, row)| EditedCrate {
                    keep: Some(index),
                    row: row.clone(),
                })
                .collect(),
            note: Some(draft.note().to_owned()),
        };
        Ok(SaleEdit {
            id,
            invoice: receipt.invoice,
            due: receipt.due.unwrap_or(Money::from_minor_units(0)),
            edit: opened.clone(),
            paid: opened.paid.to_rupee_text(),
            loading: opened.loading_rate.to_rupee_text(),
            opened,
            typed_customer: None,
            focus_line: None,
        })
    }

    pub(crate) fn sale_edit_open(&mut self, id: DraftId) -> Result<(), String> {
        let role = self.require(Capability::EditSale)?;
        let copy = self.bill_copy(role, id)?;
        self.sale_cancel = None;
        self.sale_restore = None;
        self.sale_edit = Some(id);
        self.bill_edit = Some(copy);
        Ok(())
    }

    pub(crate) fn sale_edit_close(&mut self) {
        self.sale_edit = None;
        self.bill_edit = None;
    }

    /// The open dialog's copy, made from the bill when the dialog was opened without one.
    pub(crate) fn sale_edit_copy(&mut self) -> Result<&mut SaleEdit, String> {
        let role = self.require(Capability::EditSale)?;
        let id = self.sale_edit.ok_or("No bill is open for editing.")?;
        if self.bill_edit.as_ref().is_none_or(|copy| copy.id != id) {
            self.bill_edit = Some(self.bill_copy(role, id)?);
        }
        self.bill_edit
            .as_mut()
            .ok_or_else(|| "No bill is open for editing.".into())
    }

    /// Applies the dialog's fields: line quantities and rates are always refused when unreadable
    /// (except the line being removed via `skip`); `strict` (Save) also refuses an unlisted
    /// customer or invalid date.
    fn sale_edit_apply(
        &mut self,
        terms: &HashMap<String, String>,
        strict: bool,
        skip: Option<SkipLine>,
    ) -> Result<(), String> {
        let id = field(terms, "customer").unwrap_or_default();
        let typed = field(terms, "customer_q");
        // Listed customers only: an edit never makes a bill a walk-in (DEC-038).
        let chosen =
            (typed.is_some() || !id.is_empty()).then(|| self.box_customer(id, typed, false));
        if strict && matches!(chosen, Some(None)) {
            return Err("Select a listed customer.".into());
        }
        let mut next = self.sale_edit_copy()?.clone();
        let fail = |strict: bool, message: &str| -> Result<(), String> {
            if strict { Err(message.into()) } else { Ok(()) }
        };
        match chosen {
            Some(Some(customer)) => {
                next.edit.customer = customer;
                next.typed_customer = None;
            }
            Some(None) => next.typed_customer = typed.map(str::to_owned),
            None => {}
        }
        if let Some(text) = field(terms, "date") {
            match text.parse() {
                Ok(date) => next.edit.date = date,
                Err(_) => fail(
                    strict,
                    &crate::field_error("edit-date", crate::refusals::NO_BILL_DATE),
                )?,
            }
        }
        if let Some(mode) = field(terms, "mode").and_then(PaymentMode::from_label) {
            next.edit.mode = mode;
        }
        if let Some(text) = field(terms, "paid") {
            next.paid = text.to_owned();
        }
        if let Some(text) = field(terms, "loading") {
            next.loading = text.to_owned();
        }
        if let Some(text) = terms.get("note") {
            next.edit.note = Some(text.clone());
        }
        let changed: Vec<&str> = field(terms, "_changed")
            .unwrap_or_default()
            .split_whitespace()
            .collect();
        let ordinary = next.edit.lines.len();
        let mut reprice_lines = Vec::new();
        for index in 0..ordinary {
            if skip == Some(SkipLine::Ordinary(index)) {
                continue;
            }
            if let Some(text) = field(terms, &format!("qty_{index}")) {
                let n = quantity(text)
                    .ok_or_else(|| crate::field_error(&format!("edit-qty-{index}"), BAD_LINE))?;
                let line = next.edit.lines[index].line;
                next.edit.lines[index].line = DraftLine::new(line.product_id(), n)
                    .with_unit(line.unit())
                    .with_rate(line.rate());
            }
            let unit_name = format!("unit_{index}");
            let rate_name = format!("rate_{index}");
            let unit_pos = changed.iter().rposition(|&f| f == unit_name);
            let rate_pos = changed.iter().rposition(|&f| f == rate_name);
            let unit = match field(terms, &unit_name) {
                Some("Piece") => Some(SaleUnit::Piece),
                Some("Packet") => Some(SaleUnit::Case),
                _ => None,
            };
            let unit_changed =
                unit_pos.is_some() || unit.is_some_and(|u| u != next.edit.lines[index].line.unit());
            if unit_changed {
                // A named or changed unit makes a new line at that unit's rate (`li.costAtSale = null`).
                let line = next.edit.lines[index].line;
                let new_unit = unit.unwrap_or_else(|| line.unit());
                next.edit.lines[index].keep = None;
                next.edit.lines[index].line =
                    DraftLine::new(line.product_id(), line.quantity()).with_unit(new_unit);
                reprice_lines.push(index);
            }
            let apply_rate = if changed.is_empty() {
                !unit_changed
            } else {
                rate_pos.is_some_and(|r| unit_pos.is_none_or(|u| r > u))
            };
            if !apply_rate {
                continue;
            }
            let Some(text) = field(terms, &rate_name) else {
                continue;
            };
            if changed.is_empty() && text.trim() == next.rate_text(index) {
                continue;
            }
            let edited = next.edit.lines[index];
            if text.trim().is_empty() {
                match edited.keep.and_then(|keep| next.opened_price(keep)) {
                    Some(price) => next.edit.lines[index].price = price,
                    None => {
                        next.edit.lines[index].line = edited.line.with_rate(None);
                        reprice_lines.push(index);
                    }
                }
                continue;
            }
            let rate = Money::parse_rupees(text.trim())
                .ok()
                .filter(|rate| rate.minor_units() >= 0)
                .ok_or_else(|| crate::field_error(&format!("edit-rate-{index}"), BAD_LINE))?;
            next.edit.lines[index].price = rate;
            if edited.keep.is_none() {
                next.edit.lines[index].line = edited.line.with_rate(Some(rate));
            }
        }
        for row in 0..next.edit.crates.len() {
            if skip == Some(SkipLine::Crate(row)) {
                continue;
            }
            let index = ordinary + row;
            if let Some(text) = field(terms, &format!("qty_{index}")) {
                let n = quantity(text)
                    .ok_or_else(|| crate::field_error(&format!("edit-qty-{index}"), BAD_LINE))?;
                next.edit.crates[row].row = next.edit.crates[row].row.with_quantity(n);
            }
            let rate_name = format!("rate_{index}");
            let apply_rate = changed.is_empty() || changed.contains(&rate_name.as_str());
            if apply_rate && let Some(text) = field(terms, &rate_name) {
                let current = next.edit.crates[row].row.rate();
                let rate = rupees(text)
                    .ok_or_else(|| crate::field_error(&format!("edit-rate-{index}"), BAD_LINE))?;
                if Some(rate) != current && !text.trim().is_empty() {
                    let name = next.edit.crates[row]
                        .row
                        .name()
                        .unwrap_or("Crate")
                        .to_owned();
                    next.edit.crates[row].row =
                        next.edit.crates[row].row.clone().with_price(name, rate);
                }
            }
        }
        // A bill that cannot be judged here draws no totals, and the authority refuses it.
        if let Ok(Some((index, error))) =
            self.posted
                .bill_edit_split(self.role(), next.id, &next.edit)
        {
            self.quantity_refusal(Err(error))
                .map_err(|words| crate::field_error(&format!("edit-qty-{index}"), &words))?;
        }
        *self.sale_edit_copy()? = next;
        // On Save, keep untouched untyped rates as they were shown so the authority refuses a
        // rate that moved meanwhile (STALE_EDIT) instead of silently saving the newer price.
        if strict {
            self.sale_edit_reprice_lines(&reprice_lines);
        } else {
            self.sale_edit_reprice();
        }
        Ok(())
    }

    fn sale_edit_reprice_lines(&mut self, indices: &[usize]) {
        let Some(copy) = self.bill_edit.as_mut() else {
            return;
        };
        for &index in indices {
            if let Some(edited) = copy.edit.lines.get_mut(index)
                && edited.keep.is_none()
                && edited.line.rate().is_none()
            {
                edited.price = self
                    .posted
                    .edit_line_rate(edited.line)
                    .unwrap_or(Money::from_minor_units(0));
            }
        }
    }

    /// A new line at its unit's default rate follows the current price (DEC-039).
    fn sale_edit_reprice(&mut self) {
        let Some(copy) = self.bill_edit.as_mut() else {
            return;
        };
        for edited in &mut copy.edit.lines {
            if edited.keep.is_none() && edited.line.rate().is_none() {
                edited.price = self
                    .posted
                    .edit_line_rate(edited.line)
                    .unwrap_or(Money::from_minor_units(0));
            }
        }
    }

    /// The whole bill as Save sends it.
    fn sale_edit_terms(&self) -> Result<(DraftId, BillEdit), String> {
        let copy = self
            .bill_edit
            .as_ref()
            .ok_or("No bill is open for editing.")?;
        let mut edit = copy.edit.clone();
        // An untouched note goes without its key, so the request reads as it did before notes.
        if edit.note == copy.opened.note {
            edit.note = None;
        }
        edit.paid = views::typed_payment(&copy.paid)
            .map_err(|words| crate::field_error("edit-paid", words))?;
        edit.loading_rate = rupees(&copy.loading).ok_or_else(|| {
            crate::field_error(
                "edit-loading",
                "Enter the loading charge in rupees per packet.",
            )
        })?;
        Ok((copy.id, edit))
    }

    /// Edit Bill's form: its fields, then what was pressed (`intent`): Save (also the old form's
    /// plain submit), remove or add a line or crate row, pick a customer, or close unsaved
    /// (Esc and the backdrop ask first, as the HTML's `guard` does).
    pub(crate) fn sale_edit_save(
        &mut self,
        mut terms: HashMap<String, String>,
    ) -> Result<(), String> {
        let role = self.require(Capability::EditSale)?;
        if let Some(id) = terms
            .get("id")
            .and_then(|text| alm_core::DraftId::parse(text).ok())
            && self.sale_edit != Some(id)
        {
            let copy = self.bill_copy(role, id)?;
            self.sale_edit = Some(id);
            self.bill_edit = Some(copy);
        }
        let intent = terms.remove("intent").unwrap_or_else(|| "save".into());
        let skip = match intent.split_once(':') {
            Some(("remove", index)) => Some(SkipLine::Ordinary(
                index.parse().map_err(|_| "Unknown line.")?,
            )),
            Some(("remove_crate", index)) => {
                Some(SkipLine::Crate(index.parse().map_err(|_| "Unknown line.")?))
            }
            _ => None,
        };
        let saving = intent == "save";
        // `saveBill` asks for the items before the customer and the date (L4026-4038).
        let bill = &self.sale_edit_copy()?.edit;
        if saving && bill.lines.is_empty() && bill.crates.is_empty() {
            return Err(crate::refusals::NO_ITEM.into());
        }
        self.sale_edit_apply(&terms, saving, skip)?;
        let copy = self.sale_edit_copy()?;
        match intent.split_once(':') {
            Some(("remove", index)) => {
                let index: usize = index.parse().map_err(|_| "Unknown line.")?;
                if index < copy.edit.lines.len() {
                    copy.edit.lines.remove(index);
                }
                return Ok(());
            }
            Some(("remove_crate", index)) => {
                let index: usize = index.parse().map_err(|_| "Unknown line.")?;
                if index < copy.edit.crates.len() {
                    copy.edit.crates.remove(index);
                }
                return Ok(());
            }
            // The crate builder over Edit Bill (`✎ edit` on a crate row, "📦 Build a Crate").
            Some(("edit_crate", index)) => {
                let index: usize = index.parse().map_err(|_| "Unknown line.")?;
                let row = copy
                    .edit
                    .crates
                    .get(index)
                    .ok_or("No such crate on this bill.")?
                    .row
                    .clone();
                return self.sale_edit_crate_build(Some((index, row)));
            }
            _ => {}
        }
        match intent.as_str() {
            "build_crate" => self.sale_edit_crate_build(None),
            "add" => {
                let product = field(&terms, "add_product")
                    .and_then(|id| id.trim().parse().ok())
                    .map(ProductId::new)
                    .ok_or(crate::refusals::NO_ITEM)?;
                let n = match field(&terms, "add_qty") {
                    Some(text) => quantity(text)
                        .ok_or_else(|| crate::field_error("edit-add-qty", BAD_LINE))?,
                    None => Quantity::ONE,
                };
                let line = DraftLine::new(product, n);
                self.check_line(line)
                    .map_err(|words| crate::field_error("edit-add-qty", &words))?;
                let copy = self.sale_edit_copy()?;
                copy.edit.lines.push(EditedLine {
                    keep: None,
                    line,
                    price: Money::from_minor_units(0),
                });
                copy.focus_line = Some(copy.edit.lines.len() - 1);
                self.sale_edit_reprice();
                Ok(())
            }
            "crate" => {
                let template = field(&terms, "add_crate")
                    .and_then(|id| id.trim().parse::<u64>().ok())
                    .ok_or("Choose a crate.")?;
                let n = field(&terms, "add_crates")
                    .map_or(Some(Quantity::ONE), quantity)
                    .ok_or_else(|| crate::field_error("edit-add-crates", BAD_LINE))?;
                let role = self.role();
                let mut draft = alm_core::ProvisionalDraft::new(DraftId::new(0), Vec::new());
                let id = self
                    .drafting()
                    .crate_template_id(role, template)
                    .map_err(refusal)?;
                self.drafting()
                    .load_crate_template(role, id, n, &mut draft)
                    .map_err(refusal)?;
                let row = draft
                    .crate_rows()
                    .first()
                    .cloned()
                    .ok_or("Choose a crate.")?;
                self.check_crate(&row)
                    .map_err(|words| crate::field_error("edit-add-crates", &words))?;
                self.sale_edit_copy()?
                    .edit
                    .crates
                    .push(EditedCrate { keep: None, row });
                Ok(())
            }
            "pick" => Ok(()),
            _ => {
                let (id, edit) = self.sale_edit_terms()?;
                let from = edit.revision;
                let outcome = self
                    .send(&Intent::EditBill {
                        draft: id,
                        edit: Box::new(edit),
                    })
                    .map_err(|error| {
                        if error == crate::device::refused(&AuthorityError::StaleReview) {
                            STALE_EDIT.to_owned()
                        } else {
                            error
                        }
                    })?;
                self.sale_edit_close();
                if let Outcome::Sale(receipt) = outcome {
                    self.message = format!("Bill #{} saved ✓", receipt.invoice);
                }
                self.open_bill_after(id, false, Some("sales"));
                self.invoice_stale = Some(from);
                Ok(())
            }
        }
    }

    /// The Sales screen's open dialog: Cancel Bill, Undo's question or Edit Bill.
    pub(crate) fn sales_modal(&mut self) -> Result<String, String> {
        if self.crate_builder.as_ref().is_some_and(|b| b.edit) && self.sale_edit.is_some() {
            return self.crate_builder_modal(true);
        }
        if let Some(dialog) = &self.sale_cancel
            && let Ok(role) = self.require(Capability::CancelSale)
        {
            return views::sale_cancel_form(&self.posted, role, dialog).map_err(refusal);
        }
        if let Some(id) = self.sale_restore
            && let Ok(role) = self.require(Capability::RestoreSale)
        {
            return views::sale_restore_form(&self.posted, role, id).map_err(refusal);
        }
        let (Some(id), Ok(role)) = (self.sale_edit, self.require(Capability::EditSale)) else {
            return Ok(String::new());
        };
        // The bill may have been cancelled since the dialog opened, here or on another device.
        if let Err(error) = self.bill_copy(role, id) {
            self.sale_edit_close();
            self.warn(error);
            return Ok(String::new());
        }
        self.sale_edit_reprice();
        let focus_line = self.sale_edit_copy()?.focus_line.take();
        let old = self.sale_edit_old_balance();
        let note = self.sale_edit_note(old);
        let crates = self.bill_crates();
        let copy = self.sale_edit_copy()?.clone();
        Ok(views::sale_edit_form(&views::SaleEditView {
            fixture: &self.posted,
            directory: &self.directory,
            catalog: self.manager_catalog(),
            role,
            copy: &copy,
            old,
            note,
            crates: &crates,
            focus_line,
        }))
    }

    /// Live typing in Edit Bill: the fields as far as they read, and the dialog's body again.
    pub(crate) fn sale_edit_live(
        &mut self,
        terms: &HashMap<String, String>,
    ) -> Result<String, String> {
        self.sale_edit_apply(terms, false, None)?;
        self.sale_edit_body()
    }

    /// The dialog's body (`#edit-body`) for the copy as it stands.
    pub(crate) fn sale_edit_body(&mut self) -> Result<String, String> {
        let role = self.require(Capability::EditSale)?;
        self.sale_edit_copy()?;
        self.sale_edit_reprice();
        let old = self.sale_edit_old_balance();
        let note = self.sale_edit_note(old);
        let crates = self.bill_crates();
        let copy = self.sale_edit_copy()?.clone();
        Ok(views::sale_edit_body(&views::SaleEditView {
            fixture: &self.posted,
            directory: &self.directory,
            catalog: self.manager_catalog(),
            role,
            copy: &copy,
            old,
            note,
            crates: &crates,
            focus_line: None,
        }))
    }

    /// The chosen customer's balance without this bill (HTML L3510: `custBalance(id, draft.id)`);
    /// `None` on a device holding no balances (DEC-034).
    fn sale_edit_old_balance(&self) -> Option<Money> {
        if self.manager_customers().is_some() {
            return None;
        }
        let copy = self.bill_edit.as_ref()?;
        let (None, DraftCustomer::Selected { id, .. }) =
            (&copy.typed_customer, &copy.edit.customer)
        else {
            return None;
        };
        let balance = self.customer_balance_for_picker(id.value()).minor_units();
        let own =
            matches!(&copy.opened.customer, DraftCustomer::Selected { id: was, .. } if was == id);
        Some(Money::from_minor_units(if own {
            balance - copy.due.minor_units()
        } else {
            balance
        }))
    }

    fn sale_edit_note(&self, old: Option<Money>) -> Option<views::BillCustomerNote> {
        match (&self.bill_edit.as_ref()?.edit.customer, old) {
            (DraftCustomer::Selected { id, name }, Some(old)) => {
                Some(self.customer_note(id.value(), name, old))
            }
            _ => None,
        }
    }

    /// Listed customers only: an edit never turns a bill into a walk-in (DEC-038).
    pub(crate) fn sale_edit_customer_search(&self, q: &str) -> String {
        let found: Vec<(String, String, String)> = match self.manager_customers() {
            Some(names) => {
                alm_core::confirmation::owner_billing::BillingDirectory::search_customer_names(
                    names, q,
                )
                .into_iter()
                .map(|c| (c.id.clone(), c.name.clone(), String::new()))
                .collect()
            }
            None => self
                .directory
                .search_customers(self.drafting(), q)
                .into_iter()
                .map(|c| {
                    let closing = self.customer_balance_for_picker(&c.id);
                    // `bm[c.id] > 0`, whole rupees (L3490).
                    let sub = if closing.rounded_rupees() > 0 {
                        format!("due {}", views::money_r(closing))
                    } else {
                        c.mobile
                    };
                    (c.id, c.name, sub)
                })
                .collect(),
        };
        let fills: Vec<_> = found
            .iter()
            .map(|(id, name, _)| [("customer", id.as_str()), ("customer_q", name.as_str())])
            .collect();
        views::search_options(
            &found
                .iter()
                .zip(&fills)
                .map(|((_, name, sub), fill)| views::SearchOption {
                    fill,
                    label: name,
                    sub,
                    submit: Some("pick"),
                })
                .collect::<Vec<_>>(),
        )
    }

    pub(crate) fn sale_edit_item_search(&self, q: &str) -> String {
        self.bill_item_options(q, ["add_product", "add_q"])
    }

    /// Cancel opens the HTML's dialog, which asks for an optional Reason.
    pub(crate) fn sale_cancel_open(&mut self, id: DraftId) -> Result<(), String> {
        let role = self.require(Capability::CancelSale)?;
        let (_, _, _, cancelled) = self.posted.sale_summary(role, id).map_err(refusal)?;
        if cancelled {
            return Err("This bill is cancelled.".into());
        }
        self.sale_edit_close();
        self.sale_restore = None;
        self.sale_cancel = Some(CancelDialog {
            id,
            reason: String::new(),
        });
        Ok(())
    }

    /// The Cancel Bill form: "Cancel this bill".
    pub(crate) fn sale_cancel(&mut self, terms: &HashMap<String, String>) -> Result<(), String> {
        self.require(Capability::CancelSale)?;
        let id = field(terms, "id")
            .and_then(|text| alm_core::DraftId::parse(text).ok())
            .or_else(|| self.sale_cancel.as_ref().map(|dialog| dialog.id))
            .ok_or("Unknown bill.")?;
        let reason = field(terms, "reason").unwrap_or_default().trim().to_owned();
        let invoice = self
            .posted
            .sale_summary(self.role(), id)
            .map(|(invoice, ..)| invoice)
            .ok();
        self.send(&Intent::CancelSale {
            draft: id,
            reason: (!reason.is_empty()).then_some(reason),
        })?;
        self.sale_cancel = None;
        if let Some(invoice) = invoice {
            self.message = format!("Bill #{invoice} cancelled");
        }
        Ok(())
    }

    pub(crate) fn sale_cancel_close(&mut self) -> Result<(), String> {
        self.require(Capability::CancelSale)?;
        self.sale_cancel = None;
        Ok(())
    }

    /// Undo asks first, as the HTML's `confirmDialog` does.
    pub(crate) fn sale_restore_open(&mut self, id: DraftId) -> Result<(), String> {
        let role = self.require(Capability::RestoreSale)?;
        self.posted.sale_summary(role, id).map_err(refusal)?;
        self.sale_edit_close();
        self.sale_cancel = None;
        self.sale_restore = Some(id);
        Ok(())
    }

    pub(crate) fn sale_restore(&mut self, id: DraftId) -> Result<(), String> {
        self.require(Capability::RestoreSale)?;
        let invoice = self
            .posted
            .sale_summary(self.role(), id)
            .map(|(invoice, ..)| invoice)
            .ok();
        self.send(&Intent::RestoreSale { draft: id })?;
        self.sale_restore = None;
        if let Some(invoice) = invoice {
            self.message = format!("Bill #{invoice} restored ✓");
        }
        Ok(())
    }

    pub(crate) fn sale_restore_close(&mut self) -> Result<(), String> {
        self.require(Capability::RestoreSale)?;
        self.sale_restore = None;
        Ok(())
    }
}
