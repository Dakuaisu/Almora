//! Edit Bill on the whole bill: HTML `editBill` L4137-4198 opens `buildBillForm` L3440-3940 on
//! a copy of the bill and `saveBill` L4022-4132 replaces it. The bill keeps its number, identity
//! and creation order; its date, listed customer, Payment Mode, amount paid, loading charge,
//! lines and crate rows may all change.
use std::collections::BTreeSet;
use std::num::NonZeroU32;

use super::catalog::{EditedBill, EditedDemand};
use super::{
    CheckoutTerms, ConfirmationError, ConfirmationFixture, DraftId, Money, PacketRatio,
    PaymentMode, PieceDemand, PostedLineItem, ProposedPayment, Receipt, Review, Role,
};
use crate::{BillDate, CrateRow, DraftCustomer, DraftLine, ProvisionalDraft, Quantity};

/// An ordinary line of the edited bill. `keep` names the posted line it continues (its frozen
/// cost, pack and Pack Size, Unit and MRP stay); its product and unit must be the posted ones.
/// A new line's `price` is its typed rate (`line.rate()`), else the current price as shown.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EditedLine {
    pub keep: Option<usize>,
    pub line: DraftLine,
    pub price: Money,
}

/// A crate row of the edited bill, with its copied name and rate; a kept row keeps its contents.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EditedCrate {
    pub keep: Option<usize>,
    pub row: CrateRow,
}

/// The whole bill as the Edit Bill dialog saves it, made from the bill at `revision`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BillEdit {
    pub revision: u64,
    pub customer: DraftCustomer,
    pub date: BillDate,
    pub mode: PaymentMode,
    pub paid: Money,
    pub loading_rate: Money,
    pub lines: Vec<EditedLine>,
    pub crates: Vec<EditedCrate>,
    /// The bill's new note; `None` (a request from before it) leaves the note as it is.
    pub note: Option<String>,
}

/// The edited bill's totals as it would save: each line's and crate row's amount, the packets,
/// the items total, the loading charge and the bill amount.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BillEditAmounts {
    pub lines: Vec<Money>,
    pub crates: Vec<Money>,
    pub packets: PacketRatio,
    pub items: Money,
    pub loading: Money,
    pub total: Money,
}

type EditedReview = (Review, Vec<Option<usize>>, Vec<NonZeroU32>);

fn amount(price: Money, quantity: Quantity) -> Result<Money, ConfirmationError> {
    quantity.amount(price).ok_or(ConfirmationError::Overflow)
}

impl ConfirmationFixture {
    /// The edited bill's revision as the device must send it: the bill's edits so far.
    ///
    /// # Errors
    /// As [`Self::current_sale`].
    pub fn sale_revision(&self, role: Role, id: DraftId) -> Result<u64, ConfirmationError> {
        self.current_sale(role, id)?;
        self.current_sales
            .get(&id)
            .map(|(_, _, revision)| *revision)
            .ok_or(ConfirmationError::DraftNotFound)
    }

    /// The rate a new line of an edited bill saves at: its typed rate, else its unit's current
    /// price (the sell rate for a Packet, the MRP for a Piece; DEC-039).
    ///
    /// # Errors
    /// `PieceRateRequired` for a Piece without an MRP; an unknown product is invalid.
    pub fn edit_line_rate(&self, line: DraftLine) -> Result<Money, ConfirmationError> {
        self.catalog.line_rate(line)
    }

    /// Each posted line's item text and Pack Size, Unit and MRP as sold (ordinary lines, then
    /// each crate row's components). None is a cost, so a Manager may read them (DEC-034).
    ///
    /// # Errors
    /// As [`Self::current_sale`].
    pub fn sale_line_items(
        &self,
        role: Role,
        id: DraftId,
    ) -> Result<&[PostedLineItem], ConfirmationError> {
        self.current_sale(role, id)?;
        self.posted_sale_items
            .get(&id)
            .map(Vec::as_slice)
            .ok_or(ConfirmationError::DraftNotFound)
    }

    /// What `edit` comes to, for the dialog's totals, by the rules [`Self::edit_bill`] saves with.
    ///
    /// # Errors
    /// As [`Self::edit_bill`], without the revision check.
    pub fn bill_edit_amounts(
        &self,
        role: Role,
        id: DraftId,
        edit: &BillEdit,
    ) -> Result<BillEditAmounts, ConfirmationError> {
        crate::permissions::require(role, crate::permissions::Capability::EditSale)
            .map_err(|_| ConfirmationError::AccessDenied)?;
        let (original, _) = self.current_sale(role, id)?;
        let (review, _, _) = self.edited_review(id, original, edit, false)?;
        let amounts = review.amounts()?;
        Ok(BillEditAmounts {
            lines: review
                .draft
                .lines()
                .iter()
                .zip(&review.prices)
                .map(|(line, price)| amount(*price, line.quantity()))
                .collect::<Result<_, _>>()?,
            crates: review
                .draft
                .crate_rows()
                .iter()
                .zip(&review.prices[review.draft.lines().len()..])
                .map(|(row, rate)| amount(*rate, row.quantity()))
                .collect::<Result<_, _>>()?,
            packets: amounts.exact_packets,
            items: amounts.subtotal,
            loading: amounts.loading,
            total: amounts.total,
        })
    }

    /// The first row of `edit` (its lines, then its crate rows) whose quantity would split a
    /// piece (DEC-044), with the refusal; a kept row is judged at the pack it was sold in.
    ///
    /// # Errors
    /// As [`Self::current_sale`]; an edit naming an unknown posted row or product.
    pub fn bill_edit_split(
        &self,
        role: Role,
        id: DraftId,
        edit: &BillEdit,
    ) -> Result<Option<(usize, ConfirmationError)>, ConfirmationError> {
        let (original, _) = self.current_sale(role, id)?;
        let split = |demand: Result<PieceDemand, ConfirmationError>| {
            demand.err().filter(|error| {
                matches!(
                    error,
                    ConfirmationError::SplitsPiece { .. } | ConfirmationError::PartPiece(_)
                )
            })
        };
        for (index, edited) in edit.lines.iter().enumerate() {
            let line = edited.line;
            let pack = match edited.keep {
                Some(old) => self.kept_pack(id, original, old, line, false)?,
                None => self.component_pack(line.product_id(), line.unit())?,
            };
            let demand = PieceDemand::new(line.product_id(), line.quantity(), line.unit(), pack);
            if let Some(error) = split(demand) {
                return Ok(Some((index, error)));
            }
        }
        for (index, edited) in edit.crates.iter().enumerate() {
            let start = edited.keep.map(|old| {
                let before = original.draft.crate_rows().iter().take(old);
                original.draft.lines().len()
                    + before.map(|row| row.components().len()).sum::<usize>()
            });
            for (offset, component) in edited.row.components().iter().enumerate() {
                let product = component.product;
                let pack = match start {
                    Some(start) => {
                        self.kept_crate_pack(id, original, start + offset, product, false)?
                    }
                    None => self.component_pack(product, component.unit)?,
                };
                let demand = PieceDemand::in_crates(
                    product,
                    edited.row.quantity(),
                    component.quantity,
                    component.unit,
                    pack,
                );
                if let Some(error) = split(demand) {
                    return Ok(Some((edit.lines.len() + index, error)));
                }
            }
        }
        Ok(None)
    }

    /// Saves `edit` over posted bill `id` (`saveBill` on an edited bill). Stock and lots follow
    /// every line (lot-exact), the frozen cost keeps each kept line's unit cost and adds each new
    /// line at today's FIFO cost, and the ledgers, Cash Book and balances follow the new amount,
    /// mode and payment: a changed customer takes the bill's balance off the old ledger.
    ///
    /// # Errors
    /// Denies a role without the matrix row; `StaleReview` when the bill changed since
    /// `edit.revision` or a new line's current price is not the price sent; rejects walk-in,
    /// cancelled and unknown bills, a walk-in or unlisted customer, a negative rate and a crate
    /// row without its rate, all before any change.
    pub fn edit_bill(
        &mut self,
        role: Role,
        id: DraftId,
        edit: &BillEdit,
    ) -> Result<Receipt, ConfirmationError> {
        crate::permissions::require(role, crate::permissions::Capability::EditSale)
            .map_err(|_| ConfirmationError::AccessDenied)?;
        let (original, receipt, revision) = self
            .current_sales
            .get(&id)
            .cloned()
            .ok_or(ConfirmationError::DraftNotFound)?;
        if super::is_walk_in(original.draft.customer())
            || self
                .lifecycle
                .get(&id)
                .is_some_and(|(cancelled, _)| *cancelled)
        {
            return Err(ConfirmationError::InvalidDraft);
        }
        if revision != edit.revision {
            return Err(ConfirmationError::StaleReview);
        }
        let (review, keeps, packs) = self.edited_review(id, &original, edit, true)?;
        let amounts = review.amounts()?;
        let demands = review.piece_demands_with_packs(&packs)?;
        let posted = original.draft.lines().len()
            + original
                .draft
                .crate_rows()
                .iter()
                .map(|row| row.components().len())
                .sum::<usize>();
        let was = original.piece_demands_with_packs(&self.catalog.sale_packs(id, posted)?)?;
        let lines: Vec<_> = demands
            .iter()
            .zip(&keeps)
            .map(|(demand, keep)| EditedDemand {
                keep: *keep,
                product: demand.product().value(),
                pieces: match keep {
                    Some(old) => super::piece_demand::kept_pieces(
                        self.catalog.line_pieces(id, *old),
                        was[*old].pieces(),
                        demand.pieces(),
                    ),
                    None => demand.pieces(),
                },
                pack: demand.pack(),
            })
            .collect();
        let bill = EditedBill {
            sale: id,
            posted,
            date: edit.date,
            lines: &lines,
        };
        let catalog = (self.catalog).stage_bill_edit(bill, &|sale| self.live_place(sale))?;
        let (DraftCustomer::Selected { id: before, .. }, DraftCustomer::Selected { id: after, .. }) =
            (original.draft.customer(), review.draft.customer())
        else {
            return Err(ConfirmationError::InvalidDraft);
        };
        let old_due = receipt
            .due
            .ok_or(ConfirmationError::InvalidDraft)?
            .minor_units();
        let total = amounts.total.minor_units();
        let due = total
            .checked_sub(edit.paid.minor_units())
            .ok_or(ConfirmationError::Overflow)?;
        let mut balances = self.customer_balances.clone();
        let old_balance = balances
            .get(before.value())
            .copied()
            .ok_or(ConfirmationError::InvalidDraft)?
            .checked_sub(old_due)
            .ok_or(ConfirmationError::Overflow)?;
        balances.insert(before.value().to_owned(), old_balance);
        let balance = balances
            .get(after.value())
            .copied()
            .unwrap_or_default()
            .checked_add(due)
            .ok_or(ConfirmationError::Overflow)?;
        balances.insert(after.value().to_owned(), balance);
        let ledger = self
            .ledger
            .checked_sub(receipt.total.minor_units())
            .and_then(|value| value.checked_add(total))
            .ok_or(ConfirmationError::Overflow)?;
        let received_ledger = self
            .received_ledger
            .checked_sub(receipt.received.map_or(0, Money::minor_units))
            .and_then(|value| value.checked_add(edit.paid.minor_units()))
            .ok_or(ConfirmationError::Overflow)?;
        let movement = self
            .movement_epoch
            .checked_add(1)
            .ok_or(ConfirmationError::Overflow)?;
        let revision = revision.checked_add(1).ok_or(ConfirmationError::Overflow)?;
        let old_items = self
            .posted_sale_items
            .get(&id)
            .ok_or(ConfirmationError::InvalidDraft)?;
        let items = lines
            .iter()
            .zip(&keeps)
            .map(|(line, old)| match *old {
                Some(old) => old_items
                    .get(old)
                    .cloned()
                    .ok_or(ConfirmationError::InvalidDraft),
                None => Ok(PostedLineItem::capture(
                    &catalog,
                    crate::ProductId::new(line.product),
                )),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let receipt = Receipt {
            draft_id: id,
            invoice: receipt.invoice,
            quantity: amounts.packets,
            total: amounts.total,
            received: Some(edit.paid),
            due: Some(Money::from_minor_units(due)),
            customer_balance: Some(Money::from_minor_units(balance)),
        };
        self.catalog = catalog;
        self.customer_balances = balances;
        self.ledger = ledger;
        self.received_ledger = received_ledger;
        self.movement_epoch = movement;
        self.lifecycle.insert(id, (false, movement));
        self.posted_sale_items.insert(id, items);
        self.current_sales
            .insert(id, (review, receipt.clone(), revision));
        Ok(receipt)
    }

    /// The edited bill's review and, per piece demand (ordinary lines, then each crate row's
    /// components), the posted demand it keeps and its pack. With `authority`, a kept line's pack
    /// must come from its lots. Refuses a quantity that would split a piece (DEC-044).
    fn edited_review(
        &self,
        id: DraftId,
        original: &Review,
        edit: &BillEdit,
        authority: bool,
    ) -> Result<EditedReview, ConfirmationError> {
        if super::is_walk_in(original.draft.customer())
            || !matches!(original.payment, ProposedPayment::Named(_))
            || original
                .checkout
                .as_ref()
                .is_some_and(|checkout| !checkout.lines.is_empty())
        {
            return Err(ConfirmationError::InvalidDraft);
        }
        let DraftCustomer::Selected { id: customer, name } = &edit.customer else {
            return Err(ConfirmationError::InvalidDraft);
        };
        if customer.value().trim().is_empty() || name.trim().is_empty() {
            return Err(ConfirmationError::InvalidDraft);
        }
        if edit.loading_rate.minor_units() < 0 {
            return Err(ConfirmationError::InvalidAmount);
        }
        let old_lines = original.draft.lines();
        let old_crates = original.draft.crate_rows();
        let mut kept = BTreeSet::new();
        let mut keeps = Vec::new();
        let mut lines = Vec::with_capacity(edit.lines.len());
        let mut prices = Vec::new();
        let mut packs = Vec::new();
        // The pack each line was sold with (DEC-035), for the review's amounts; `packs` are the
        // lots' current ones, for its pieces.
        let mut sold_packs = Vec::new();
        for edited in &edit.lines {
            if edited.price.minor_units() < 0 {
                return Err(ConfirmationError::InvalidAmount);
            }
            let line = edited.line;
            match edited.keep {
                Some(old) => {
                    let posted = *old_lines.get(old).ok_or(ConfirmationError::InvalidDraft)?;
                    if posted.product_id() != line.product_id()
                        || posted.unit() != line.unit()
                        || !kept.insert(old)
                    {
                        return Err(ConfirmationError::InvalidDraft);
                    }
                    lines.push(
                        DraftLine::new(line.product_id(), line.quantity())
                            .with_unit(line.unit())
                            .with_rate(posted.rate()),
                    );
                    let pack = self.kept_pack(id, original, old, line, authority)?;
                    packs.push(pack);
                    sold_packs.push(
                        original
                            .line_packs
                            .as_ref()
                            .and_then(|packs| packs.get(old))
                            .copied()
                            .unwrap_or(pack),
                    );
                }
                None => {
                    match line.rate() {
                        Some(rate) if rate != edited.price => {
                            return Err(ConfirmationError::InvalidDraft);
                        }
                        Some(_) => {}
                        None if self.catalog.line_rate(line)? != edited.price => {
                            return Err(ConfirmationError::StaleReview);
                        }
                        None => {}
                    }
                    lines.push(line);
                    let pack = self.component_pack(line.product_id(), line.unit())?;
                    packs.push(pack);
                    sold_packs.push(pack);
                }
            }
            keeps.push(edited.keep);
            prices.push(edited.price);
        }
        let mut draft = ProvisionalDraft::new(id, lines)
            .with_customer(edit.customer.clone())
            .with_bill_date(Some(edit.date))
            .with_loading_rate(edit.loading_rate)
            .with_note(edit.note.as_deref().unwrap_or(original.draft.note()));
        let mut kept_crates = BTreeSet::new();
        let mut crate_packs = Vec::new();
        let mut sold_crate_packs = Vec::new();
        let starts: Vec<usize> = old_crates
            .iter()
            .scan(old_lines.len(), |next, row| {
                let start = *next;
                *next += row.components().len();
                Some(start)
            })
            .collect();
        for edited in &edit.crates {
            let row = &edited.row;
            let rate = row.rate().ok_or(ConfirmationError::InvalidDraft)?;
            if rate.minor_units() < 0 {
                return Err(ConfirmationError::InvalidAmount);
            }
            if row.components().is_empty() || row.name().is_none() {
                return Err(ConfirmationError::InvalidDraft);
            }
            match edited.keep {
                Some(old) => {
                    let posted = old_crates.get(old).ok_or(ConfirmationError::InvalidDraft)?;
                    if posted.components() != row.components() || !kept_crates.insert(old) {
                        return Err(ConfirmationError::InvalidDraft);
                    }
                    for (offset, component) in row.components().iter().enumerate() {
                        let index = starts[old] + offset;
                        keeps.push(Some(index));
                        let pack = self.kept_crate_pack(
                            id,
                            original,
                            index,
                            component.product,
                            authority,
                        )?;
                        crate_packs.push(pack);
                        sold_crate_packs.push(
                            original
                                .crate_packs
                                .as_ref()
                                .and_then(|packs| packs.get(index - old_lines.len()))
                                .copied()
                                .unwrap_or(pack),
                        );
                    }
                }
                None => {
                    for component in row.components() {
                        keeps.push(None);
                        let pack = self.component_pack(component.product, component.unit)?;
                        crate_packs.push(pack);
                        sold_crate_packs.push(pack);
                    }
                }
            }
            prices.push(rate);
            draft.add_crate_row(row.clone());
        }
        super::posting::validate_bill(&draft)?;
        let ordinary = draft.lines().len();
        // Piece lines freeze their packs; so does a line whose pack a declaration converted.
        let line_packs =
            (draft.has_piece_lines() || sold_packs != packs).then(|| sold_packs.clone());
        let checkout = (original.checkout.is_some() && ordinary == 0).then(|| CheckoutTerms {
            lines: Vec::new(),
            loading_rate: edit.loading_rate,
        });
        let demand_packs: Vec<_> = packs.iter().chain(&crate_packs).copied().collect();
        let review = Review {
            draft,
            draft_revision: original.draft_revision,
            terms_revision: original.terms_revision,
            prices,
            payment: ProposedPayment::Named(edit.paid),
            payment_mode: edit.mode,
            checkout,
            crate_packs: (!edit.crates.is_empty()).then_some(sold_crate_packs),
            line_packs,
        };
        review.piece_demands_with_packs(&demand_packs)?;
        Ok((review, keeps, demand_packs))
    }

    /// The pack a kept ordinary line was sold in: the lots' record, else (a device without lots)
    /// the review's frozen pack, else the product's current pack.
    fn kept_pack(
        &self,
        id: DraftId,
        original: &Review,
        old: usize,
        line: DraftLine,
        authority: bool,
    ) -> Result<NonZeroU32, ConfirmationError> {
        if let Some(pack) = self.catalog.sale_line_pack(id, old) {
            return Ok(pack);
        }
        if authority {
            return Err(ConfirmationError::InvalidDraft);
        }
        match original
            .line_packs
            .as_ref()
            .and_then(|packs| packs.get(old))
        {
            Some(pack) => Ok(*pack),
            None => self.component_pack(line.product_id(), line.unit()),
        }
    }

    fn kept_crate_pack(
        &self,
        id: DraftId,
        original: &Review,
        index: usize,
        product: crate::ProductId,
        authority: bool,
    ) -> Result<NonZeroU32, ConfirmationError> {
        if let Some(pack) = self.catalog.sale_line_pack(id, index) {
            return Ok(pack);
        }
        if authority {
            return Err(ConfirmationError::InvalidDraft);
        }
        let frozen = original
            .crate_packs
            .as_ref()
            .and_then(|packs| packs.get(index - original.draft.lines().len()));
        match frozen {
            Some(pack) => Ok(*pack),
            None => self.component_pack(product, crate::SaleUnit::Piece),
        }
    }
}
