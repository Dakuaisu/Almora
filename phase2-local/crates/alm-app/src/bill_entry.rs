use std::num::{NonZeroU32, NonZeroUsize};

use alm_core::{DraftId, ProductId, ProvisionalDraft};

use crate::{Trial, refusal, text, views};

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
    intent: Intent,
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
            note: None,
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
    pub(crate) fn picked(&self) -> Result<(ProductId, NonZeroU32), String> {
        let product = self
            .product
            .trim()
            .parse()
            .map(ProductId::new)
            .map_err(|_| crate::refusals::NO_ITEM.to_owned())?;
        let quantity = match self.quantity.trim() {
            "" => NonZeroU32::MIN,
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
        self.edit_bill(|draft| {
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
            Ok(draft.replace_line(number, line) != Some(line))
        })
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
            && let Some((draft, saved)) = self.current.as_mut()
            && !*saved
            && !has_work(draft)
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
        let (posts_at, shown_prices) = {
            let (draft, saved) = self.current.as_ref().ok_or("No draft is open.")?;
            let priced = (self.role() == alm_core::Role::Manager && *saved)
                .then(|| {
                    alm_core::confirmation::owner_billing::priced_draft(
                        &self.posted,
                        alm_core::Role::Manager,
                        draft,
                    )
                    .ok()
                })
                .flatten();
            let posts_at = priced.as_ref().map(|p| p.total);
            let shown_prices = priced.map(|p| {
                (
                    draft.id(),
                    p.lines.iter().map(|line| line.unit_price).collect(),
                )
            });
            (posts_at, shown_prices)
        };
        self.shown_post_prices = shown_prices;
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
            posts_at,
            payment: self.payment_view(),
            customer_note,
            entered: self.entered,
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

    /// `#bill-header` as it is typed: the customer its box names, the date and the loading
    /// charge. A change, or a box that cannot be read, leaves the bill unsaved, so Post and the
    /// Owner review ask for it to be saved first. Returns `#bill-body`.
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
        if unread || &draft != current {
            if date.is_some() && date != self.bill_auto_date {
                self.bill_auto_date = None;
            }
            self.shown_post_prices = None;
            self.current = Some((draft, false));
            self.posting.invalidate();
        }
        self.bill_body()
    }

    pub(super) fn bill_body(&self) -> Result<String, String> {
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
            posts_at: None,
            payment: self.payment_view(),
            customer_note: None,
            entered: self.entered,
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

    pub(crate) fn bill_header(&mut self, header: Header) -> Result<(), String> {
        if self.revoked {
            return Err(crate::trial::REVOKED.into());
        }
        self.follow_rename()?;
        let saving = matches!(header.intent, Intent::Save);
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
        let draft = current
            .clone()
            .with_customer(customer)
            .with_bill_date(Some(date))
            .with_loading_rate(loading)
            .with_note(note);
        let changed = &draft != current;
        let saved = match header.intent {
            Intent::Select => *saved && !changed,
            Intent::Save => {
                if !draft.lines().is_empty() {
                    let catalog = self.manager_catalog();
                    self.directory
                        .new_bill_pricing(self.drafting(), catalog, &draft)
                        .map_err(|error| crate::refusals::pricing(&error))?;
                }
                self.drafts.save_draft(draft.clone()).map_err(text)?;
                self.bill_rows.let_go();
                self.message = format!(
                    "Saved draft {}: PROVISIONAL, NOT POSTED.",
                    draft.id().value()
                );
                true
            }
        };
        self.current = Some((draft, saved));
        if changed {
            if Some(date) != self.bill_auto_date {
                self.bill_auto_date = None;
            }
            self.shown_post_prices = None;
            self.posting.invalidate();
        }
        Ok(())
    }

    pub(crate) fn bill_add(
        &mut self,
        product: ProductId,
        quantity: NonZeroU32,
    ) -> Result<(), String> {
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

/// The "Unsaved bill" question (`openNewBill`, L3380-3407): asked over `from`, for the bill a
/// fresh one would start with `customer`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct BillQuestion {
    pub(crate) from: &'static str,
    pub(crate) customer: Option<String>,
}

pub(crate) fn has_rows(draft: &ProvisionalDraft) -> bool {
    !draft.lines().is_empty() || !draft.crate_rows().is_empty()
}

/// `draftHasWork` (L3369-3371): a line, a crate, a customer or a note.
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
        // What is typed in a row with no item picked counts as work too.
        let unsaved = self
            .current
            .as_ref()
            .is_some_and(|(draft, saved)| !*saved && has_work(draft) || self.bill_rows.typed());
        if unsaved {
            self.bill_question = Some(BillQuestion {
                from,
                customer: customer.map(str::to_owned),
            });
            return Ok(from);
        }
        self.start_bill(customer)?;
        Ok("bill")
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

    /// The question over `tab`, if it is asked there.
    pub(crate) fn bill_question_modal(&self, tab: &str) -> String {
        match (&self.bill_question, &self.current) {
            (Some(question), Some((draft, _))) if question.from == tab => {
                let customer = match draft.customer() {
                    alm_core::DraftCustomer::Selected { name, .. }
                    | alm_core::DraftCustomer::Typed(name) => name.trim().to_owned(),
                    alm_core::DraftCustomer::Unassigned => String::new(),
                };
                views::unsaved_bill(
                    draft.id().value(),
                    &customer,
                    draft.lines().len() + draft.crate_rows().len(),
                )
            }
            _ => String::new(),
        }
    }
}

pub(super) fn quantity(raw: &str) -> Result<NonZeroU32, String> {
    raw.trim()
        .parse()
        .map_err(|_| "Quantity must be a positive whole number.".to_owned())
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
mod search;
#[cfg(test)]
mod tests;
