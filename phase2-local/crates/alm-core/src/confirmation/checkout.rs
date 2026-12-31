use std::collections::BTreeMap;
use std::num::NonZeroU32;

use super::{
    ConfirmationError, ConfirmationFixture, DraftId, Money, ProposedPayment, Review, Role, payment,
};
use crate::{ProductId, Quantity, SaleUnit};

mod crate_checkout;
mod packet_ratio;
pub use packet_ratio::PacketRatio;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub struct ProductTerms {
    pub pack: NonZeroU32,
    pub piece_price: Money,
    pub case_price: Money,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub struct LineTerms {
    pub unit: SaleUnit,
    pub product: ProductTerms,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub struct CheckoutTerms {
    pub lines: Vec<LineTerms>,
    pub loading_rate: Money,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CheckoutAmounts {
    /// Whole packet portion retained for legacy consumers; below zero when more came back.
    pub packets: i64,
    pub exact_packets: PacketRatio,
    pub subtotal: Money,
    pub loading: Money,
    pub total: Money,
}

impl Review {
    pub fn checkout_terms(&self) -> Option<&CheckoutTerms> {
        self.checkout.as_ref()
    }

    /// The loading charge per packet the bill was charged at (`s.loadingRate`): the checkout's
    /// for a crate checkout, else the draft's.
    pub fn loading_rate(&self) -> Money {
        self.checkout
            .as_ref()
            .map_or_else(|| self.draft.loading_rate(), |terms| terms.loading_rate)
    }

    pub fn amounts(&self) -> Result<CheckoutAmounts, ConfirmationError> {
        let (mut packets, mut subtotal) = self.crate_totals()?;
        for (index, line) in self.draft.lines().iter().enumerate() {
            let (pieces_of, price) = match &self.checkout {
                Some(terms) => match terms
                    .lines
                    .get(index)
                    .ok_or(ConfirmationError::InvalidDraft)?
                {
                    LineTerms {
                        unit: SaleUnit::Piece,
                        product,
                    } => (Some(product.pack), product.piece_price),
                    LineTerms {
                        unit: SaleUnit::Case,
                        product,
                    } => (None, product.case_price),
                },
                None => (
                    match line.unit() {
                        SaleUnit::Case => None,
                        SaleUnit::Piece => Some(self.line_pack(index)?),
                    },
                    *self
                        .prices
                        .get(index)
                        .ok_or(ConfirmationError::InvalidDraft)?,
                ),
            };
            packets = packets.add(PacketRatio::of(Quantity::ONE, line.quantity(), pieces_of))?;
            subtotal = line
                .quantity()
                .amount(price)
                .and_then(|amount| subtotal.checked_add(amount.minor_units()))
                .ok_or(ConfirmationError::Overflow)?;
        }
        self.calculate_amounts(packets, subtotal)
    }

    /// The pack an ordinary line was reviewed with (DEC-039 Piece lines).
    pub(super) fn line_pack(&self, index: usize) -> Result<NonZeroU32, ConfirmationError> {
        self.line_packs
            .as_ref()
            .and_then(|packs| packs.get(index))
            .copied()
            .ok_or(ConfirmationError::InvalidDraft)
    }

    /// The packs frozen for each ordinary line when any is sold by Piece.
    pub fn line_packs(&self) -> Option<&[NonZeroU32]> {
        self.line_packs.as_deref()
    }

    fn calculate_amounts(
        &self,
        packets: PacketRatio,
        subtotal: i64,
    ) -> Result<CheckoutAmounts, ConfirmationError> {
        let rate = self.loading_rate().minor_units();
        let loading = packets.charge(rate)?;
        let total = subtotal
            .checked_add(loading)
            .ok_or(ConfirmationError::Overflow)?;
        Ok(CheckoutAmounts {
            packets: packets.whole()?,
            exact_packets: packets,
            subtotal: Money::from_minor_units(subtotal),
            loading: Money::from_minor_units(loading),
            total: Money::from_minor_units(total),
        })
    }

    /// An ordinary line's rate for each unit it was sold in.
    pub(super) fn line_price(&self, index: usize) -> Result<Money, ConfirmationError> {
        let price = match &self.checkout {
            Some(terms) => terms.lines.get(index).map(|line| match line.unit {
                SaleUnit::Case => line.product.case_price,
                SaleUnit::Piece => line.product.piece_price,
            }),
            None => self.prices.get(index).copied(),
        };
        price.ok_or(ConfirmationError::InvalidDraft)
    }

    pub(super) fn line_values(&self, index: usize) -> Result<(Quantity, Money), ConfirmationError> {
        let line = self
            .draft
            .lines()
            .get(index)
            .ok_or(ConfirmationError::InvalidDraft)?;
        let qty = line.quantity();
        match &self.checkout {
            None => Ok((
                qty,
                *self
                    .prices
                    .get(index)
                    .ok_or(ConfirmationError::InvalidDraft)?,
            )),
            Some(checkout) => {
                let terms = checkout
                    .lines
                    .get(index)
                    .ok_or(ConfirmationError::InvalidDraft)?;
                match terms.unit {
                    SaleUnit::Case => Ok((qty, terms.product.case_price)),
                    SaleUnit::Piece => {
                        let pack = i64::from(terms.product.pack.get());
                        let packets = qty
                            .whole_signed()
                            .filter(|pieces| pieces % pack == 0)
                            .and_then(|pieces| Quantity::from_whole(pieces / pack))
                            .ok_or(ConfirmationError::InvalidAmount)?;
                        Ok((packets, terms.product.piece_price))
                    }
                }
            }
        }
    }
}

impl ConfirmationFixture {
    /// A posted sale's packet quantity using its frozen checkout and crate pack sizes.
    pub fn sale_packet_quantity(
        &self,
        role: Role,
        id: DraftId,
    ) -> Result<Option<PacketRatio>, ConfirmationError> {
        crate::permissions::require(role, crate::permissions::Capability::Sales)
            .map_err(|_| ConfirmationError::AccessDenied)?;
        self.current_sales
            .get(&id)
            .map(|(review, _, _)| review.amounts().map(|amounts| amounts.exact_packets))
            .transpose()
    }

    pub fn stock(&self) -> i64 {
        self.catalog.stock(self.product).unwrap_or_default()
    }

    pub fn product_stock(&self, product: ProductId) -> Option<i64> {
        self.catalog.stock(product)
    }

    pub fn product_stock_pieces(&self, product: ProductId) -> Option<i64> {
        self.catalog.stock_pieces(product)
    }

    /// Replaces fixture terms and invalidates all prior reviews, even if the price is unchanged.
    pub fn set_unit_price(&mut self, unit_price: Money) -> Result<(), ConfirmationError> {
        self.set_product_price(self.product, unit_price)
    }

    /// Configure synthetic authority-owned terms; changing any terms invalidates reviews.
    pub fn set_checkout_product(
        &mut self,
        product: ProductId,
        terms: ProductTerms,
    ) -> Result<(), ConfirmationError> {
        if self.catalog.stock(product).is_none() {
            return Err(ConfirmationError::InvalidDraft);
        }
        if terms.piece_price.minor_units() < 0 || terms.case_price.minor_units() < 0 {
            return Err(ConfirmationError::InvalidAmount);
        }
        let revision = self
            .terms_revision
            .checked_add(1)
            .ok_or(ConfirmationError::Overflow)?;
        let first = !self.checkout_products.contains_key(&product.value());
        // DEC-035: a sale keeps the pack it was made with. A first declaration converts the
        // pieces bills hold; a bill of Packet lines records each line's pack as sold, as the
        // authority's `sale_lines.sold_pack` (Piece bills froze theirs at review).
        let sold: Vec<_> = if first {
            self.current_sales
                .iter()
                .filter(|(_, (review, ..))| review.line_packs.is_none())
                .filter_map(|(&id, (review, ..))| {
                    let lines = review.draft.lines();
                    let packs: Vec<_> = (0..lines.len())
                        .map(|i| {
                            self.catalog
                                .sale_line_pack(id, i)
                                .unwrap_or(NonZeroU32::MIN)
                        })
                        .collect();
                    lines
                        .iter()
                        .zip(&packs)
                        .any(|(line, pack)| line.product_id() == product && *pack != terms.pack)
                        .then_some((id, packs))
                })
                .collect()
        } else {
            Vec::new()
        };
        self.catalog.configure_pack(product, terms.pack, first)?;
        if first {
            self.purchases.configure_first_pack(product, terms.pack);
            for (id, packs) in sold {
                if let Some((review, ..)) = self.current_sales.get_mut(&id) {
                    review.line_packs = Some(packs);
                }
            }
        }
        self.checkout_products.insert(product.value(), terms);
        self.terms_revision = revision;
        Ok(())
    }

    pub fn set_loading_rate(&mut self, rate: Money) -> Result<(), ConfirmationError> {
        if rate.minor_units() < 0 {
            return Err(ConfirmationError::InvalidAmount);
        }
        let revision = self
            .terms_revision
            .checked_add(1)
            .ok_or(ConfirmationError::Overflow)?;
        self.loading_rate = rate;
        self.terms_revision = revision;
        Ok(())
    }

    /// Reviews regular lines with their requested units beside any crate rows, or crate rows
    /// alone with an empty `units` slice.
    pub fn review_checkout(
        &mut self,
        role: Role,
        id: DraftId,
        units: &[SaleUnit],
        received: Money,
    ) -> Result<Review, ConfirmationError> {
        self.review_checkout_with_mode(role, id, units, received, super::PaymentMode::Cash)
    }

    pub fn review_checkout_with_mode(
        &mut self,
        role: Role,
        id: DraftId,
        units: &[SaleUnit],
        received: Money,
        mode: super::PaymentMode,
    ) -> Result<Review, ConfirmationError> {
        if role != Role::Owner {
            return Err(ConfirmationError::AccessDenied);
        }
        let (_, draft) = self
            .drafts
            .get(&id)
            .ok_or(ConfirmationError::DraftNotFound)?;
        super::posting::validate_bill(draft)?;
        if draft.lines().is_empty() && !draft.crate_rows().is_empty() {
            if !units.is_empty() {
                return Err(ConfirmationError::InvalidDraft);
            }
            let review = self.build_crate_review(id, received)?;
            return self.approve_checkout(review.with_mode(mode));
        }
        let mut review = self.review(role, id)?;
        // Lines carrying their own unit or rate (DEC-039) post through the ordinary review.
        if units.len() != review.draft.lines().len()
            || review.draft.lines().iter().any(|line| line.has_terms())
        {
            return Err(ConfirmationError::InvalidDraft);
        }
        let lines = review
            .draft
            .lines()
            .iter()
            .zip(units)
            .map(|(line, &unit)| {
                let product = *self
                    .checkout_products
                    .get(&line.product_id().value())
                    .ok_or(ConfirmationError::InvalidDraft)?;
                Ok(LineTerms { unit, product })
            })
            .collect::<Result<Vec<_>, ConfirmationError>>()?;
        review.checkout = Some(CheckoutTerms {
            lines,
            loading_rate: self.loading_rate,
        });
        review.payment = ProposedPayment::Named(received);
        self.approve_checkout(review.with_mode(mode))
    }

    fn approve_checkout(&mut self, review: Review) -> Result<Review, ConfirmationError> {
        payment::stage(
            &review,
            review.amounts()?.total.minor_units(),
            &BTreeMap::new(),
        )?;
        self.checkout_approvals
            .insert(review.draft.id(), review.clone());
        Ok(review)
    }

    pub(super) fn checkout_approved(&self, review: &Review) -> bool {
        match (
            self.checkout_approvals.get(&review.draft.id()),
            &review.checkout,
        ) {
            (None, None) => true,
            (Some(approved), Some(_)) => approved == review,
            (None, Some(_)) | (Some(_), None) => false,
        }
    }

    pub(super) fn checkout_current(&self, review: &Review) -> bool {
        if review.checkout.is_some()
            && review.draft.lines().is_empty()
            && !review.draft.crate_rows().is_empty()
        {
            let ProposedPayment::Named(received) = review.payment else {
                return false;
            };
            return self
                .build_crate_review(review.draft.id(), received)
                .map(|current| current.with_mode(review.payment_mode))
                .as_ref()
                == Ok(review);
        }
        if self.sale_terms(&review.draft).as_ref()
            != Ok(&(review.prices.clone(), review.crate_packs.clone()))
            || self.line_packs(&review.draft).as_ref() != Ok(&review.line_packs)
        {
            return false;
        }
        review.checkout.as_ref().is_none_or(|checkout| {
            checkout.loading_rate == self.loading_rate
                && checkout.lines.len() == review.draft.lines().len()
                && checkout
                    .lines
                    .iter()
                    .zip(review.draft.lines())
                    .all(|(terms, line)| {
                        self.checkout_products.get(&line.product_id().value())
                            == Some(&terms.product)
                    })
        })
    }
}
