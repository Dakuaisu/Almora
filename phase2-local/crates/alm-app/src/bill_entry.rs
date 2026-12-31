use std::num::NonZeroUsize;

use alm_core::confirmation::is_walk_in;
use alm_core::{DraftId, ProductId, ProvisionalDraft, Quantity};

use crate::{Trial, refusal, text, views};
use payment::BillPayment;

#[derive(serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Intent {
    Select,
    Save,
}

#[derive(serde::Deserialize)]
pub struct Header {
    customer: String,
    #[serde(default)]
    customer_q: Option<String>,
    date: String,
    /// "Loading/Delivery ₹ per packet"; absent leaves the draft's rate.
    #[serde(default)]
    loading: Option<String>,
    /// "Note (optional)"; absent leaves the draft's note.
    #[serde(default)]
    note: Option<String>,
    /// "Paid Now" and "Payment Mode"; absent leaves the bill's payment.
    #[serde(default)]
    paid: Option<String>,
    #[serde(default)]
    mode: Option<String>,
    intent: Intent,
}

impl Header {
    pub(crate) const fn saves(&self) -> bool {
        matches!(self.intent, Intent::Save)
    }
}

/// `#bill-header` as it is typed: no button was pressed, so it has no intent.
#[derive(Default, serde::Deserialize)]
pub struct HeaderTyped {
    #[serde(default)]
    customer: String,
    #[serde(default)]
    customer_q: Option<String>,
    #[serde(default)]
    date: String,
    #[serde(default)]
    loading: Option<String>,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    paid: Option<String>,
    #[serde(default)]
    mode: Option<String>,
}

#[cfg(test)]
pub(crate) use Intent as HeaderIntent;

#[cfg(test)]
impl Header {
    pub(crate) fn new(customer: &str, date: &str, loading: Option<&str>, intent: Intent) -> Self {
        Self {
            customer: customer.into(),
            customer_q: None,
            date: date.into(),
            loading: loading.map(str::to_owned),
            note: None,
            paid: None,
            mode: None,
            intent,
        }
    }

    pub(crate) fn typed(self, name: &str) -> Self {
        Self {
            customer_q: Some(name.into()),
            ..self
        }
    }

    pub(crate) fn noted(self, note: &str) -> Self {
        Self {
            note: Some(note.into()),
            ..self
        }
    }
}

#[cfg(test)]
impl HeaderTyped {
    pub(crate) fn new(customer: &str, typed: &str, date: &str, loading: &str) -> Self {
        Self {
            customer: customer.into(),
            customer_q: Some(typed.into()),
            date: date.into(),
            loading: Some(loading.into()),
            ..Self::default()
        }
    }

    pub(crate) fn noted(self, note: &str) -> Self {
        Self {
            note: Some(note.into()),
            ..self
        }
    }
}

/// A blank row's form: its number, the item box, the picked product's ID (blank until an item is
/// picked) and the quantity.
#[derive(serde::Deserialize)]
pub struct Line {
    #[serde(default)]
    row: String,
    #[serde(default)]
    product_q: String,
    #[serde(default)]
    product: String,
    #[serde(default)]
    quantity: String,
}

impl Line {
    fn of(row: &blank_rows::BlankRow) -> Self {
        Self {
            row: row.number.to_string(),
            product_q: row.item.clone(),
            product: row.product.clone(),
            quantity: row.quantity.clone(),
        }
    }

    fn number(&self) -> Option<u64> {
        self.row.trim().parse().ok()
    }

    fn wrong_quantity(&self, message: &str) -> String {
        crate::field_error(&format!("bill-item-qty-{}", self.row.trim()), message)
    }

    /// The picked product and its quantity, 1 when none is typed (L4000); a row without an item
    /// is refused in the HTML's words.
    pub(crate) fn picked(&self) -> Result<(ProductId, Quantity), String> {
        let product = self
            .product
            .trim()
            .parse()
            .map(ProductId::new)
            .map_err(|_| crate::refusals::NO_ITEM.to_owned())?;
        let quantity = match self.quantity.trim() {
            "" => Quantity::ONE,
            text => quantity(text).map_err(|message| self.wrong_quantity(&message))?,
        };
        Ok((product, quantity))
    }
}

/// An item row's form (`lineRow`): its quantity, Packet/Piece and rate, and the box edited last
/// (`_changed`, sent by the live form; empty on Set).
#[derive(Default, serde::Deserialize)]
pub struct LineTerms {
    #[serde(default)]
    pub(crate) line: String,
    #[serde(default)]
    pub(crate) qty: String,
    #[serde(default)]
    pub(crate) unit: Option<String>,
    #[serde(default)]
    pub(crate) rate: Option<String>,
    #[serde(default, rename = "_changed")]
    pub(crate) changed: String,
}

#[cfg(test)]
impl LineTerms {
    /// A quantity edit alone.
    pub(crate) fn quantity(line: &str, qty: &str) -> Self {
        Self {
            line: line.into(),
            qty: qty.into(),
            changed: "qty".into(),
            ..Self::default()
        }
    }
}

fn rate_text(text: &str) -> Result<Option<alm_core::Money>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    alm_core::Money::parse_rupees(text)
        .map(Some)
        .map_err(|_| "Enter the rate in rupees (0 or more).".to_owned())
}

impl Trial {
    /// The rate an item row shows now: typed, else its unit's default (`None` when a Piece has
    /// no MRP or the bill cannot be priced).
    fn shown_rate(&self, index: usize) -> Option<alm_core::Money> {
        let (draft, _) = self.current.as_ref()?;
        let line = draft.lines().get(index)?;
        if line.rate().is_some() {
            return line.rate();
        }
        let catalog = self.manager_catalog();
        self.directory
            .new_bill_pricing(self.drafting(), catalog, draft)
            .ok()
            .and_then(|pricing| pricing.items.get(index).map(|i| i.inclusive_unit_price))
    }

    /// Applies an item row (`lineRow`): its quantity; a changed unit resets the rate to that
    /// unit's default (`li.rate = unit === "Piece" ? p.mrp : p.sellRate`); a rate typed in the box
    /// is kept as typed (DEC-039), blank going back to the default.
    pub(crate) fn bill_line(&mut self, terms: &LineTerms) -> Result<(), String> {
        let number = terms
            .line
            .trim()
            .parse::<usize>()
            .ok()
            .and_then(NonZeroUsize::new)
            .ok_or("Unknown line.")?;
        let qty = quantity(&terms.qty)
            .map_err(|msg| crate::field_error(&format!("bill-qty-{number}"), &msg))?;
        let shown = self.shown_rate(number.get() - 1);
        let changed: Vec<&str> = terms.changed.split_whitespace().collect();
        let unit_pos = changed.iter().rposition(|&f| f == "unit");
        let rate_pos = changed.iter().rposition(|&f| f == "rate");
        let use_rate =
            changed.is_empty() || rate_pos.is_some_and(|r| unit_pos.is_none_or(|u| r > u));
        let typed = if use_rate {
            match terms.rate.as_deref() {
                Some(text) => Some(
                    rate_text(text)
                        .map_err(|msg| crate::field_error(&format!("bill-rate-{number}"), &msg))?,
                ),
                None => None,
            }
        } else {
            None
        };
        if self.revoked {
            return Err(crate::trial::REVOKED.into());
        }
        let (draft, _) = self.current.as_ref().ok_or("No draft is open.")?;
        let current = *draft.lines().get(number.get() - 1).ok_or("Unknown line.")?;
        let unit = match terms.unit.as_deref().map(str::trim) {
            None => current.unit(),
            Some("Packet") => alm_core::SaleUnit::Case,
            Some("Piece") => alm_core::SaleUnit::Piece,
            Some(_) => {
                return Err(crate::field_error(
                    &format!("bill-unit-{number}"),
                    "Choose Packet or Piece.",
                ));
            }
        };
        let rate = if changed.is_empty() {
            if unit != current.unit() {
                // A changed unit starts at that unit's default rate.
                None
            } else {
                match typed {
                    // Set: a rate that differs from what the row showed was typed.
                    Some(Some(rate)) if Some(rate) != shown || current.rate().is_some() => {
                        Some(rate)
                    }
                    Some(None) => None,
                    _ => current.rate(),
                }
            }
        } else if rate_pos.is_some_and(|r| unit_pos.is_none_or(|u| r > u)) {
            // Typed in the rate box after any unit change: as typed, even if it equals the
            // default; a cleared box goes back to the default.
            typed.unwrap_or_else(|| current.rate())
        } else if unit_pos.is_some() || unit != current.unit() {
            // HTML L3700-3708: a unit edit resets to that unit's normal rate, also when it
            // ends where it began.
            None
        } else {
            current.rate()
        };
        let line = alm_core::DraftLine::new(current.product_id(), qty)
            .with_unit(unit)
            .with_rate(rate);
        self.check_line(line)
            .map_err(|words| crate::field_error(&format!("bill-qty-{number}"), &words))?;
        self.edit_bill(|draft| Ok(draft.replace_line(number, line) != Some(line)))
    }

    pub(super) fn render_bill(&mut self) -> Result<String, String> {
        let saved_ids = self.saved_ids()?;
        if self.current.is_none() {
            self.fresh_bill(&saved_ids)?;
        }
        // An empty bill that still holds the date the app gave it follows the new day after
        // midnight; a date chosen by the user stays.
        if let Ok(today) = self.today()
            && let Some(auto) = self.bill_auto_date
            && today != auto
            && !self.bill_has_work()
            && let Some((draft, saved)) = self.current.as_mut()
            && !*saved
            && draft.bill_date() == Some(auto)
        {
            *draft = draft.clone().with_bill_date(Some(today));
            self.bill_auto_date = Some(today);
        }
        self.follow_rename()?;
        // Saved drafts lists the drafts not posted yet (row 38).
        let saved_ids: Vec<_> = saved_ids
            .into_iter()
            .filter(|id| !self.draft_posted(*id))
            .collect();
        let crates = self.bill_crates();
        let focus_line = self.bill_focus_line.take();
        let focus_row = self.bill_rows.take_focus();
        if let Some((draft, _)) = &self.current
            && !has_rows(draft)
        {
            self.bill_rows.at_least_one();
        }
        self.show_prices();
        let catalog = self.manager_catalog();
        let (draft, saved) = self.current.as_ref().ok_or("No draft is open.")?;
        let customer_note = if self.manager_customers().is_none()
            && let alm_core::DraftCustomer::Selected { id, name } = draft.customer()
        {
            let balance = self.customer_balance_for_picker(id.value());
            Some(self.customer_note(id.value(), name, balance))
        } else {
            None
        };
        let html = views::bill_screen(&views::BillView {
            authority: self.drafting(),
            directory: &self.directory,
            draft,
            saved: *saved,
            saved_ids: &saved_ids,
            role: self.role(),
            crates: &crates,
            catalog,
            paid: &self.bill_payment.paid,
            mode: self.bill_payment.mode,
            old: self.old_balance(draft),
            work: self.bill_has_work(),
            on_server: self.bill_on_server(draft.id())?,
            customer_note,
            focus_line,
            rows: self.bill_rows.rows(),
            focus_row,
        });
        self.bill_rows.drawn();
        Ok(html + &self.crate_builder_modal(false)?)
    }

    /// A chosen customer's mobile, `balance` and the customers of the same name (`showCustBal`).
    pub(crate) fn customer_note(
        &self,
        id: &str,
        name: &str,
        balance: alm_core::Money,
    ) -> views::BillCustomerNote {
        views::BillCustomerNote {
            mobile: self
                .directory
                .customer(self.drafting(), id)
                .map_or_else(|_| String::new(), |c| c.mobile),
            balance,
            twins: self
                .directory
                .customers(self.drafting())
                .filter(|c| c.name == name)
                .count(),
        }
    }

    /// Live row edit: applies the row like `bill_quantity` and returns `#bill-body`.
    pub(crate) fn bill_live(&mut self, terms: &LineTerms) -> Result<String, String> {
        self.bill_line(terms)?;
        self.bill_body()
    }

    /// `#bill-header` as it is typed: the customer its box names, the date, the loading charge and
    /// the payment. A change, or a box that cannot be read, leaves the bill unsaved, so the Owner
    /// review asks for it to be saved first. Returns `#bill-body`, with the Payment Mode when its
    /// choices are others than the form holds.
    pub(crate) fn bill_header_live(&mut self, typed: &HeaderTyped) -> Result<String, String> {
        if self.revoked {
            return Err(crate::trial::REVOKED.into());
        }
        let customer = self.box_customer(&typed.customer, typed.customer_q.as_deref(), true);
        let (current, _) = self.current.as_ref().ok_or("No draft is open.")?;
        let date: Option<alm_core::BillDate> = typed.date.parse().ok();
        let loading = match typed.loading.as_deref().map(str::trim) {
            None => Some(current.loading_rate()),
            Some("") => Some(alm_core::Money::from_minor_units(0)),
            Some(text) => alm_core::Money::parse_rupees(text).ok(),
        };
        let unread = customer.is_none() || date.is_none() || loading.is_none();
        // The name stays in the box through a redraw, and the earlier customer is not kept; the
        // walk-in's own name would read as the walk-in.
        let customer = customer.unwrap_or_else(|| match typed.customer_q.as_deref() {
            Some(name) if !name.trim().is_empty() && name != alm_core::confirmation::WALK_IN => {
                alm_core::DraftCustomer::Typed(name.to_owned())
            }
            _ => alm_core::DraftCustomer::Unassigned,
        });
        let payment = self
            .typed_payment(&customer, typed.paid.as_deref(), typed.mode.as_deref())?
            .offered_to(&customer);
        let walk_in = is_walk_in(&customer);
        let choices = is_walk_in(current.customer()) != walk_in
            || typed
                .mode
                .as_deref()
                .is_some_and(|mode| mode != payment.mode.label());
        let draft = current
            .clone()
            .with_customer(customer)
            .with_bill_date(date)
            .with_loading_rate(loading.unwrap_or_else(|| current.loading_rate()))
            .with_note(
                typed
                    .note
                    .clone()
                    .unwrap_or_else(|| current.note().to_owned()),
            );
        if unread || &draft != current || payment != self.bill_payment {
            if date.is_some() && date != self.bill_auto_date {
                self.bill_auto_date = None;
            }
            self.current = Some((draft, false));
            self.bill_payment = payment;
            self.posting.invalidate();
        }
        let body = self.bill_body()?;
        Ok(if choices {
            body + &views::mode_select(walk_in, self.bill_payment.mode)
        } else {
            body
        })
    }

    pub(super) fn bill_body(&mut self) -> Result<String, String> {
        self.show_prices();
        let crates = self.bill_crates();
        let catalog = self.manager_catalog();
        let (draft, saved) = self.current.as_ref().ok_or("No draft is open.")?;
        Ok(views::bill_body(&views::BillView {
            authority: self.drafting(),
            directory: &self.directory,
            draft,
            saved: *saved,
            saved_ids: &[],
            role: self.role(),
            crates: &crates,
            catalog,
            paid: &self.bill_payment.paid,
            mode: self.bill_payment.mode,
            old: self.old_balance(draft),
            work: self.bill_has_work(),
            on_server: views::OnServer::default(),
            customer_note: None,
            focus_line: None,
            rows: self.bill_rows.rows(),
            focus_row: None,
        }) + views::bill_status(*saved))
    }

    pub(super) fn fresh_bill(&mut self, saved_ids: &[DraftId]) -> Result<(), String> {
        let next = saved_ids
            .iter()
            .map(|id| id.value())
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or("Draft limit reached.")?;
        let id = DraftId::scoped(&self.draft_origin(), next).map_err(refusal)?;
        let date = self.today()?;
        // `newDraft`: loadingRate starts at the business default (Settings, Owner only); a
        // Manager's drafts start at the shop's charge the authority sent it (DEC-034).
        let loading = match self.role() {
            alm_core::Role::Owner => self
                .shop
                .business_profile(alm_core::Role::Owner)
                .map_err(refusal)?
                .loading_charge(),
            alm_core::Role::Manager => self.manager_loading(),
        };
        let draft = ProvisionalDraft::new(id, Vec::new())
            .with_bill_date(Some(date))
            .with_loading_rate(loading);
        self.current = Some((draft, false));
        self.bill_payment = BillPayment::default();
        self.bill_auto_date = Some(date);
        self.shown_post_prices = None;
        self.bill_focus_line = None;
        self.bill_rows.clear();
        self.posting.invalidate();
        Ok(())
    }

    pub(crate) fn edit_bill(
        &mut self,
        edit: impl FnOnce(&mut ProvisionalDraft) -> Result<bool, String>,
    ) -> Result<(), String> {
        if self.revoked {
            return Err(crate::trial::REVOKED.into());
        }
        let (draft, saved) = self.current.as_mut().ok_or("No draft is open.")?;
        if edit(draft)? {
            *saved = false;
            self.shown_post_prices = None;
            self.posting.invalidate();
        }
        Ok(())
    }

    /// Sets the bill's customer, date, charge, note and payment, and with `Intent::Save` keeps the
    /// bill on this device as a draft; [`Self::bill_save`] posts it.
    pub(crate) fn bill_header(&mut self, header: Header) -> Result<(), String> {
        if self.revoked {
            return Err(crate::trial::REVOKED.into());
        }
        self.follow_rename()?;
        let saving = header.saves();
        if saving {
            self.bill_rows_fill()?;
            // `saveBill` (L4026-4038) asks for the items, the customer and the date, in this order.
            if !self
                .current
                .as_ref()
                .is_some_and(|(draft, _)| has_rows(draft))
            {
                return Err(crate::refusals::NO_ITEM.into());
            }
        }
        let typed = header.customer_q.as_deref();
        let customer = match self.box_customer(&header.customer, typed, true) {
            Some(customer) => customer,
            // The date and the loading charge may be set before a customer is chosen.
            None if !saving && typed.unwrap_or(&header.customer).trim().is_empty() => {
                alm_core::DraftCustomer::Unassigned
            }
            None => return Err(crate::refusals::NO_CUSTOMER.into()),
        };
        let date = header
            .date
            .parse()
            .map_err(|_| crate::field_error("bill-date", crate::refusals::NO_BILL_DATE))?;
        let (current, saved) = self.current.as_ref().ok_or("No draft is open.")?;
        let loading = match header.loading.as_deref().map(str::trim) {
            None => current.loading_rate(),
            Some("") => alm_core::Money::from_minor_units(0),
            Some(text) => alm_core::Money::parse_rupees(text).map_err(|_| {
                crate::field_error(
                    "bill-loading",
                    "Enter the loading charge in rupees per packet.",
                )
            })?,
        };
        let note = header
            .note
            .clone()
            .unwrap_or_else(|| current.note().to_owned());
        let mut payment =
            self.typed_payment(&customer, header.paid.as_deref(), header.mode.as_deref())?;
        if !saving {
            payment = payment.offered_to(&customer);
        }
        let draft = current
            .clone()
            .with_customer(customer)
            .with_bill_date(Some(date))
            .with_loading_rate(loading)
            .with_note(note);
        let changed = &draft != current || payment != self.bill_payment;
        let saved = match header.intent {
            Intent::Select => *saved && !changed,
            Intent::Save => {
                if !draft.lines().is_empty() {
                    let catalog = self.manager_catalog();
                    self.directory
                        .new_bill_pricing(self.drafting(), catalog, &draft)
                        .map_err(|error| crate::refusals::pricing(self.drafting(), &error))?;
                }
                let kept = payment.kept(draft.customer())?;
                self.drafts.save_bill(&draft, kept).map_err(text)?;
                self.bill_rows.let_go();
                self.message = format!("Draft #{} saved ✓ Not posted yet.", draft.id().value());
                true
            }
        };
        self.current = Some((draft, saved));
        self.bill_payment = payment;
        if changed {
            if Some(date) != self.bill_auto_date {
                self.bill_auto_date = None;
            }
            self.posting.invalidate();
        }
        Ok(())
    }

    pub(crate) fn bill_add(
        &mut self,
        product: ProductId,
        quantity: impl Into<Quantity>,
    ) -> Result<(), String> {
        let quantity = quantity.into();
        let line = match self.manager_catalog() {
            Some(catalog) => {
                alm_core::confirmation::owner_billing::BillingDirectory::select_catalog_line(
                    catalog, product, quantity,
                )
            }
            None => self
                .directory
                .select_line(self.drafting(), product, quantity),
        }
        .map_err(|_| "Select a connected product.".to_owned())?;
        let mut added = None;
        self.edit_bill(|draft| {
            draft.add_line(line);
            added = Some(draft.lines().len());
            Ok(true)
        })?;
        self.bill_focus_line = added;
        Ok(())
    }

    pub(crate) fn bill_open(&mut self, id: DraftId) -> Result<(), String> {
        let draft = self
            .drafts
            .reopen_draft(id)
            .map_err(text)?
            .ok_or("Draft not found.")?;
        self.bill_payment = self.drafts.draft_payment(id).map_err(text)?.into();
        self.current = Some((draft, true));
        self.bill_auto_date = None;
        self.shown_post_prices = None;
        self.bill_focus_line = None;
        self.bill_rows.clear();
        self.posting.invalidate();
        self.follow_rename()?;
        Ok(())
    }
}

pub(crate) fn has_rows(draft: &ProvisionalDraft) -> bool {
    !draft.lines().is_empty() || !draft.crate_rows().is_empty()
}

/// `draftHasWork` (L3369-3371) but for the payment: a line, a crate, a customer or a note.
pub(crate) fn has_work(draft: &ProvisionalDraft) -> bool {
    let named = match draft.customer() {
        alm_core::DraftCustomer::Unassigned => false,
        alm_core::DraftCustomer::Typed(name) | alm_core::DraftCustomer::Selected { name, .. } => {
            !name.trim().is_empty()
        }
    };
    has_rows(draft) || named || !draft.note().trim().is_empty()
}

impl Trial {
    /// The authority holds this draft as a posted bill.
    pub(crate) fn draft_posted(&self, id: DraftId) -> bool {
        self.posted
            .fixture
            .current_sale(alm_core::Role::Owner, id)
            .is_ok()
            || self
                .posted
                .lists
                .sales
                .iter()
                .any(|sale| sale.draft_id == id)
    }

    /// `openNewBill`: a fresh bill (for `customer`), unless the open one has unsaved work,
    /// when the question is asked over `from`. A saved draft stays under Saved drafts.
    pub(crate) fn bill_new(
        &mut self,
        from: &str,
        customer: Option<&str>,
    ) -> Result<&'static str, String> {
        self.require(alm_core::permissions::Capability::NewBill)?;
        let from = crate::session_policy::screen_name(from).unwrap_or("bill");
        if from == "customers" {
            self.customers.open = None;
        }
        self.dash_detail = None;
        self.bill_leave(from, question::Next::Fresh(customer.map(str::to_owned)))
    }

    /// A fresh bill, for `customer` when given (`DRAFT.customerId = cust.id`).
    pub(crate) fn start_bill(&mut self, customer: Option<&str>) -> Result<(), String> {
        let saved = self.saved_ids()?;
        self.fresh_bill(&saved)?;
        if let Some((id, name)) = customer.and_then(|id| self.listed_customer(id))
            && let Some((draft, _)) = self.current.as_mut()
        {
            *draft = draft
                .clone()
                .with_customer(alm_core::DraftCustomer::Selected {
                    id: alm_core::DraftCustomerId::new(id),
                    name,
                });
        }
        Ok(())
    }
}

/// A typed quantity (DEC-044): up to three decimals, below zero for goods that come back.
pub(crate) fn quantity(raw: &str) -> Result<Quantity, String> {
    Quantity::parse_signed(raw)
        .ok()
        .and_then(Quantity::nonzero)
        .ok_or_else(|| crate::refusals::BAD_QUANTITY.to_owned())
}

impl Trial {
    /// The words of a quantity that would split a piece (DEC-044), as the authority refuses it.
    /// A device without the shop's packs leaves the check to the authority.
    pub(crate) fn quantity_refusal(
        &self,
        checked: Result<(), alm_core::confirmation::ConfirmationError>,
    ) -> Result<(), String> {
        match checked
            .err()
            .and_then(|error| self.drafting().quantity_refusal(error))
        {
            Some(words) => Err(words),
            None => Ok(()),
        }
    }

    pub(crate) fn check_line(&self, line: alm_core::DraftLine) -> Result<(), String> {
        self.quantity_refusal(self.drafting().check_pieces(
            line.product_id(),
            line.quantity(),
            line.unit(),
        ))
    }
}

#[cfg(test)]
mod batch1;
#[cfg(test)]
mod batch1_edit;
pub mod blank_rows;
pub mod commands;
pub mod crate_builder;
pub mod crate_row;
#[cfg(test)]
mod form_tests;
pub(crate) mod payment;
pub(crate) mod question;
#[cfg(test)]
mod question_tests;
mod search;
#[cfg(test)]
mod tests;
