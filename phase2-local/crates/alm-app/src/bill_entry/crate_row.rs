//! New Bill's crate rows (ALM_Business_Manager.html L3640 "Add Crate", L3755 `crateRow`): the
//! Owner adds a saved crate template as a line beside the bill's items, changes its crates or
//! removes it. A bill of one crate row and no items posts through the authority's crate-sale
//! command; any other bill with crate rows goes through the sale command.
use crate::ipc::State;
use alm_core::confirmation::ConfirmationFixture;
use alm_core::{CrateRow, DraftCustomer, DraftId, Money, ProvisionalDraft, Quantity, Role};
use alm_sync::{AuthorityError, CrateSale, Intent, Outcome};

use super::quantity;
use crate::{AppState, Trial, refusal, with};

#[derive(serde::Deserialize)]
pub struct CrateLine {
    #[serde(default)]
    template: String,
    #[serde(default)]
    quantity: String,
}

#[derive(serde::Deserialize)]
pub struct CrateQuantity {
    quantity: String,
    #[serde(default)]
    rate: Option<String>,
    #[serde(default, rename = "_changed")]
    changed: String,
}

#[derive(Default, serde::Deserialize)]
pub struct CrateRowTerms {
    #[serde(default)]
    pub(crate) line: String,
    #[serde(default)]
    pub(crate) quantity: String,
    #[serde(default)]
    pub(crate) rate: Option<String>,
    #[serde(default, rename = "_changed")]
    pub(crate) changed: String,
}

/// The crate of a bill that is one saved crate, as it is saved, and no items: it posts through the
/// crate-sale command. A crate built or changed on the bill goes the way of any other bill.
pub(crate) fn single_crate<'a>(
    authority: &ConfirmationFixture,
    role: Role,
    draft: &'a ProvisionalDraft,
) -> Option<&'a CrateRow> {
    match (draft.crate_rows(), draft.lines().is_empty()) {
        ([row], true) => authority
            .crate_template_of(role, row)
            .is_ok()
            .then_some(row),
        _ => None,
    }
}

impl Trial {
    /// The saved crate templates New Bill offers (DEC-034: the Owner and a Manager).
    pub(crate) fn bill_crates(&self) -> Vec<(u64, String)> {
        self.posted
            .crate_template_list(self.role())
            .map(|rows| {
                rows.into_iter()
                    .map(|row| (row.id.value(), row.template.name))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(crate) fn bill_crate_add(
        &mut self,
        template: u64,
        crates: impl Into<Quantity>,
    ) -> Result<(), String> {
        let role = self.require(alm_core::permissions::Capability::NewBill)?;
        let id = self
            .posted
            .crate_template_id(role, template)
            .map_err(|_| "Choose a saved crate.".to_owned())?;
        let mut loaded = ProvisionalDraft::new(DraftId::new(0), Vec::new());
        self.posted
            .load_crate_template(role, id, crates, &mut loaded)
            .map_err(refusal)?;
        let row = loaded.remove_crate_row(0).ok_or("Choose a saved crate.")?;
        self.check_crate(&row)
            .map_err(|words| crate::field_error("bill-crate-qty", &words))?;
        self.edit_bill(|draft| {
            draft.add_crate_row(row);
            Ok(true)
        })?;
        self.bill_rows.give_place();
        Ok(())
    }

    /// A number of crates must come to whole pieces for every product in the crate (DEC-044).
    pub(crate) fn check_crate(&self, row: &CrateRow) -> Result<(), String> {
        self.quantity_refusal(self.drafting().check_crate_row(row))
    }

    #[cfg(test)]
    pub(crate) fn bill_crate_quantity(
        &mut self,
        index: usize,
        crates: impl Into<Quantity>,
    ) -> Result<(), String> {
        let crates = crates.into();
        self.require(alm_core::permissions::Capability::NewBill)?;
        self.edit_bill(|draft| {
            let row = draft
                .crate_rows()
                .get(index)
                .ok_or("No such crate on this bill.")?;
            if row.quantity() == crates {
                return Ok(false);
            }
            let row = row.with_quantity(crates);
            draft.replace_crate_row(index, row);
            Ok(true)
        })
    }

    /// Applies a crate row's number of crates and rate (`crateRow`, HTML L3755-3818). A blank rate
    /// keeps the last one, as on Edit Bill.
    pub(crate) fn bill_crate_row(
        &mut self,
        index: usize,
        terms: &CrateRowTerms,
    ) -> Result<(), String> {
        self.require(alm_core::permissions::Capability::NewBill)?;
        let crates = quantity(&terms.quantity)
            .map_err(|msg| crate::field_error(&format!("bill-crates-{index}"), &msg))?;
        let changed: Vec<&str> = terms.changed.split_whitespace().collect();
        let use_rate = changed.is_empty() || changed.contains(&"rate");
        let rate = if use_rate {
            match terms.rate.as_deref().map(str::trim) {
                None | Some("") => None,
                Some(text) => Some(Money::parse_rupees(text).map_err(|_| {
                    crate::field_error(
                        &format!("bill-crate-rate-{index}"),
                        "Enter the rate in rupees (0 or more).",
                    )
                })?),
            }
        } else {
            None
        };
        let (draft, _) = self.current.as_ref().ok_or("No draft is open.")?;
        let row = draft
            .crate_rows()
            .get(index)
            .ok_or("No such crate on this bill.")?;
        let mut updated = row.with_quantity(crates);
        if let Some(rate) = rate
            && Some(rate) != row.rate()
        {
            let name = row.name().unwrap_or("Crate").to_owned();
            updated = updated.with_price(name, rate);
        }
        self.check_crate(&updated)
            .map_err(|words| crate::field_error(&format!("bill-crates-{index}"), &words))?;
        self.edit_bill(|draft| {
            Ok(draft
                .replace_crate_row(index, updated.clone())
                .is_some_and(|was| was != updated))
        })
    }

    /// Live crate row edit: updates the row's crates/rate and returns `#bill-body`.
    pub(crate) fn bill_crate_row_live(&mut self, terms: &CrateRowTerms) -> Result<String, String> {
        let index: usize = terms
            .line
            .trim()
            .parse()
            .map_err(|_| "No such crate on this bill.".to_owned())?;
        self.bill_crate_row(index, terms)?;
        self.bill_body()
    }

    pub(crate) fn bill_crate_remove(&mut self, index: usize) -> Result<(), String> {
        self.require(alm_core::permissions::Capability::NewBill)?;
        self.edit_bill(|draft| Ok(draft.remove_crate_row(index).is_some()))
    }

    /// Posts the saved crate bill: the crate row's template, crates, rate and contents as shown,
    /// the bill's customer and date, and the amount paid. The authority rechecks all of them.
    #[cfg(test)]
    pub(crate) fn bill_crate_post(&mut self, paid: &str) -> Result<(), String> {
        self.bill_crate_post_in(paid, alm_core::confirmation::PaymentMode::Cash)
            .map(drop)
    }

    /// `None`: refused as stale, for New Bill to be drawn again (`refused_stale`).
    pub(crate) fn bill_crate_post_in(
        &mut self,
        paid: &str,
        mode: alm_core::confirmation::PaymentMode,
    ) -> Result<Option<u64>, String> {
        let role = self.require(alm_core::permissions::Capability::SellCrate)?;
        self.follow_rename()?;
        let (draft, saved) = self.current.clone().ok_or("No draft is open.")?;
        if !saved {
            return Err("Save the bill as a draft first.".into());
        }
        let ([row], true) = (draft.crate_rows(), draft.lines().is_empty()) else {
            return Err(
                "A bill with items or several crates is posted through Owner review.".into(),
            );
        };
        let template = self.posted.crate_template_of(role, row).map_err(|_| {
            "The crate changed since it was added to this bill: add it again.".to_owned()
        })?;
        let current = self
            .posted
            .crate_template(role, template)
            .map_err(refusal)?
            .clone();
        let DraftCustomer::Selected { id, name } = draft.customer() else {
            if alm_core::confirmation::is_walk_in(draft.customer()) {
                return Err(alm_core::confirmation::WALK_IN_ITEMS_ONLY.into());
            }
            return Err(crate::refusals::NO_CUSTOMER.into());
        };
        let date = draft.bill_date().ok_or(crate::refusals::NO_BILL_DATE)?;
        let paid = Money::parse_rupees(if paid.trim().is_empty() {
            "0"
        } else {
            paid.trim()
        })
        .map_err(|_| "Enter the amount paid in rupees.")?;
        let intent = Intent::SellCrate(CrateSale {
            draft: draft.id(),
            template: template.value(),
            quantity: row.quantity(),
            customer: (id.value().to_owned(), name.clone()),
            date,
            paid,
            rate: current.price,
            components: current
                .components
                .iter()
                .map(|c| {
                    (
                        c.product.value(),
                        c.quantity,
                        c.unit == alm_core::SaleUnit::Piece,
                    )
                })
                .collect(),
            mode,
            note: draft.note().to_owned(),
        });
        if self.posted_before(draft.id(), &intent)? {
            return Err(crate::device::refused(&AuthorityError::AlreadyPosted));
        }
        if self.shown_prices_moved(&draft)? {
            self.refused_stale(&crate::device::refused(&AuthorityError::StaleReview), None)?;
            return Ok(None);
        }
        // The receipt counts whole packets: half a crate would read as 0.
        let shop = self.drafting();
        let packets = shop
            .crate_line_amounts(role, row)
            .map_err(|error| crate::refusals::crate_pricing(shop, &error))?
            .exact_packets;
        match self.send(&intent) {
            Ok(Outcome::Sale(receipt)) => {
                self.current = None;
                self.entered = None;
                self.open_saved_bill(draft.id());
                self.message = format!(
                    "Crate bill #{} posted: {} packets ✓",
                    receipt.invoice,
                    crate::quantity_display::packet_ratio(packets)
                );
                Ok(Some(receipt.invoice))
            }
            Ok(Outcome::Done | Outcome::GstNumber(_) | Outcome::Created(_)) => {
                Err("Unexpected outcome.".into())
            }
            Err(error) if crate::billing::is_stale(&error) => {
                self.refused_stale(&error, None)?;
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }
}

#[tauri::command(async)]
pub fn bill_crate_add(state: State<'_, AppState>, line: CrateLine) -> Result<String, String> {
    with(&state, "bill", |trial| {
        let template = line
            .template
            .trim()
            .parse()
            .map_err(|_| "Choose a saved crate.".to_owned())?;
        let crates = quantity(&line.quantity)
            .map_err(|message| crate::field_error("bill-crate-qty", &message))?;
        trial.bill_crate_add(template, crates)
    })
}

#[tauri::command(async)]
pub fn bill_crate_quantity(
    state: State<'_, AppState>,
    terms: CrateQuantity,
    line: Option<usize>,
) -> Result<String, String> {
    with(&state, "bill", |trial| {
        trial.bill_crate_row(
            line.unwrap_or(0),
            &CrateRowTerms {
                line: String::new(),
                quantity: terms.quantity,
                rate: terms.rate,
                changed: terms.changed,
            },
        )
    })
}

#[tauri::command(async)]
pub fn bill_crate_row_live(
    state: State<'_, AppState>,
    terms: CrateRowTerms,
) -> Result<String, String> {
    crate::with_html(&state, |trial| trial.bill_crate_row_live(&terms))
}

#[tauri::command(async)]
pub fn bill_crate_remove(
    state: State<'_, AppState>,
    line: Option<usize>,
) -> Result<String, String> {
    with(&state, "bill", |trial| {
        trial.bill_crate_remove(line.unwrap_or(0))
    })
}

/// Sells `crates` of `template` to `customer` from a fresh New Bill: customer and date, the
/// crate row, save, post.
#[cfg(test)]
pub(crate) fn sell_on_new_bill(
    trial: &mut Trial,
    template: u64,
    customer: &str,
    crates: u32,
    date: &str,
    paid: &str,
) -> Result<(), String> {
    use super::{Header, HeaderIntent};
    trial.current = None;
    trial.render("bill")?;
    trial.bill_header(Header::new(customer, date, None, HeaderIntent::Select))?;
    trial.bill_crate_add(template, crates)?;
    trial.bill_header(Header::new(customer, date, None, HeaderIntent::Save))?;
    trial.bill_crate_post(paid)
}
