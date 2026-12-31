use std::num::NonZeroU32;

use crate::{DraftLine, ProductId, SaleUnit};

use super::PacketRatio;
use crate::confirmation::PieceDemand;

use super::{
    CheckoutAmounts, CheckoutTerms, ConfirmationError, ConfirmationFixture, DraftId, Money,
    ProposedPayment, Review,
};

impl Review {
    /// A bill with crate rows for a named customer (`sell_crate`, or New Bill's crate rows beside
    /// ordinary lines): an ordinary bill for ledgers, the Cash Book, the Dashboard, the Sales
    /// list, edits (lines, crates and rates), cancellation and the bill image, as the HTML's
    /// crate lines.
    pub fn is_named_crate_sale(&self) -> bool {
        !self.draft.crate_rows().is_empty()
            && matches!(self.payment, ProposedPayment::Named(_))
            && matches!(self.draft.customer(), crate::DraftCustomer::Selected { .. })
    }

    /// The rate of crate row `index`, after the ordinary lines' prices.
    pub(in crate::confirmation) fn crate_rate(
        &self,
        index: usize,
    ) -> Result<Money, ConfirmationError> {
        if self.prices.len() != self.draft.lines().len() + self.draft.crate_rows().len() {
            return Err(ConfirmationError::InvalidDraft);
        }
        self.prices
            .get(self.draft.lines().len() + index)
            .copied()
            .ok_or(ConfirmationError::InvalidDraft)
    }

    /// Returns the packet demand of every crate component, crate rows in order and each row's
    /// components in their original order (`linePackets`), or `None` without crate rows.
    pub fn crate_packet_demands(&self) -> Result<Option<Vec<DraftLine>>, ConfirmationError> {
        let rows = self.draft.crate_rows();
        if rows.is_empty() {
            return Ok(None);
        }
        let packs = self
            .crate_packs
            .as_deref()
            .ok_or(ConfirmationError::InvalidDraft)?;
        let components = rows.iter().map(|row| row.components().len()).sum::<usize>();
        if rows.iter().any(|row| row.components().is_empty()) || components != packs.len() {
            return Err(ConfirmationError::InvalidDraft);
        }
        rows.iter()
            .flat_map(|row| row.components().iter().map(move |c| (row, c)))
            .zip(packs)
            .map(|((row, component), pack)| {
                let demand = PieceDemand::in_crates(
                    component.product,
                    row.quantity(),
                    component.quantity,
                    component.unit,
                    *pack,
                )?;
                if demand.loose_pieces() != 0 {
                    return Err(ConfirmationError::InvalidAmount);
                }
                let packets = crate::Quantity::from_whole(demand.whole_packets())
                    .ok_or(ConfirmationError::Overflow)?;
                Ok(DraftLine::new(component.product, packets))
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Some)
    }

    /// The crate rows' packets and amounts (`linePackets`, `lineAmt`): rate times crates.
    pub(in crate::confirmation) fn crate_totals(
        &self,
    ) -> Result<(PacketRatio, i64), ConfirmationError> {
        if self.draft.crate_rows().is_empty() {
            return Ok((PacketRatio::ZERO, 0));
        }
        let packs = self
            .crate_packs
            .as_deref()
            .ok_or(ConfirmationError::InvalidDraft)?;
        let count = self
            .draft
            .crate_rows()
            .iter()
            .map(|row| row.components().len())
            .sum::<usize>();
        if count != packs.len()
            || self
                .draft
                .crate_rows()
                .iter()
                .any(|row| row.components().is_empty())
        {
            return Err(ConfirmationError::InvalidDraft);
        }
        let mut packets = PacketRatio::ZERO;
        for ((row, component), pack) in self
            .draft
            .crate_rows()
            .iter()
            .flat_map(|row| {
                row.components()
                    .iter()
                    .map(move |component| (row, component))
            })
            .zip(packs)
        {
            let pieces_of = (component.unit == SaleUnit::Piece).then_some(*pack);
            packets = packets.add(PacketRatio::of(
                row.quantity(),
                component.quantity,
                pieces_of,
            ))?;
        }
        let mut subtotal = 0_i64;
        for (index, row) in self.draft.crate_rows().iter().enumerate() {
            subtotal = row
                .quantity()
                .amount(self.crate_rate(index)?)
                .and_then(|amount| subtotal.checked_add(amount.minor_units()))
                .ok_or(ConfirmationError::Overflow)?;
        }
        Ok((packets, subtotal))
    }
}

impl ConfirmationFixture {
    /// Sets the authority's rate per crate and invalidates prior reviews.
    pub fn set_crate_rate(&mut self, rate: Money) -> Result<(), ConfirmationError> {
        if rate.minor_units() < 0 {
            return Err(ConfirmationError::InvalidAmount);
        }
        self.terms_revision = self
            .terms_revision
            .checked_add(1)
            .ok_or(ConfirmationError::Overflow)?;
        self.crate_rate = Some(rate);
        Ok(())
    }

    /// Each crate row's rate (its copied rate, else the authority's crate rate) and every
    /// component's pack, crate rows in order; both empty without crate rows. Refuses crates that
    /// would split a piece of any product in them (DEC-044).
    pub(in crate::confirmation) fn crate_terms(
        &self,
        draft: &crate::ProvisionalDraft,
    ) -> Result<(Vec<Money>, Vec<NonZeroU32>), ConfirmationError> {
        let mut rates = Vec::new();
        let mut packs = Vec::new();
        for row in draft.crate_rows() {
            let rate = self
                .crate_row_rate(row)
                .ok_or(ConfirmationError::InvalidDraft)?;
            if rate.minor_units() < 0 {
                return Err(ConfirmationError::InvalidAmount);
            }
            rates.push(rate);
            for component in row.components() {
                let pack = self.component_pack(component.product, component.unit)?;
                PieceDemand::in_crates(
                    component.product,
                    row.quantity(),
                    component.quantity,
                    component.unit,
                    pack,
                )?;
                packs.push(pack);
            }
        }
        Ok((rates, packs))
    }

    /// Reviews a bill of crate rows only at the authority's loading charge (`sell_crate`).
    pub(super) fn build_crate_review(
        &self,
        id: DraftId,
        received: Money,
    ) -> Result<Review, ConfirmationError> {
        let (revision, draft) = self
            .drafts
            .get(&id)
            .ok_or(ConfirmationError::DraftNotFound)?;
        if draft.crate_rows().is_empty() || !draft.lines().is_empty() {
            return Err(ConfirmationError::InvalidDraft);
        }
        let (prices, packs) = self.crate_terms(draft)?;
        Ok(Review {
            draft: draft.clone(),
            draft_revision: *revision,
            terms_revision: self.terms_revision,
            prices,
            payment: ProposedPayment::Named(received),
            payment_mode: super::super::PaymentMode::Cash,
            checkout: Some(CheckoutTerms {
                lines: Vec::new(),
                loading_rate: self.loading_rate,
            }),
            crate_packs: Some(packs),
            line_packs: None,
        })
    }

    /// The rate a crate row is billed at: its own, else the authority's crate rate.
    pub fn crate_row_rate(&self, row: &crate::CrateRow) -> Option<Money> {
        row.rate().or(self.crate_rate)
    }

    /// New Bill's crate line totals before posting: crates times the rate, and the authority's
    /// loading charge per packet of its components, as `sell_crate` will charge them.
    ///
    /// # Errors
    /// Denies Managers; rejects unknown components and components not dividing into whole
    /// packs, and overflow.
    pub fn crate_line_amounts(
        &self,
        role: crate::Role,
        row: &crate::CrateRow,
    ) -> Result<CheckoutAmounts, ConfirmationError> {
        crate::permissions::require(role, crate::permissions::Capability::NewBill)
            .map_err(|_| ConfirmationError::AccessDenied)?;
        let mut draft = crate::ProvisionalDraft::new(DraftId::new(0), Vec::new());
        draft.add_crate_row(row.clone());
        let (prices, packs) = self.crate_terms(&draft)?;
        let review = Review {
            draft,
            draft_revision: 0,
            terms_revision: self.terms_revision,
            prices,
            payment: ProposedPayment::Named(Money::from_minor_units(0)),
            payment_mode: super::super::PaymentMode::Cash,
            checkout: Some(CheckoutTerms {
                lines: Vec::new(),
                loading_rate: self.loading_rate,
            }),
            crate_packs: Some(packs),
            line_packs: None,
        };
        review.amounts()
    }

    pub(in crate::confirmation) fn component_pack(
        &self,
        product: ProductId,
        _unit: SaleUnit,
    ) -> Result<NonZeroU32, ConfirmationError> {
        if self.catalog.stock(product).is_none() {
            return Err(ConfirmationError::InvalidDraft);
        }
        Ok(self
            .checkout_products
            .get(&product.value())
            .map_or(NonZeroU32::MIN, |terms| terms.pack))
    }
}
