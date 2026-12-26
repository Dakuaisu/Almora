use std::num::NonZeroU32;

use super::{ConfirmationError, Review};
use crate::{ProductId, SaleUnit};

/// A stock demand with its original pack size, independent of later product changes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PieceDemand {
    product: ProductId,
    pieces: u32,
    pack: NonZeroU32,
}

impl PieceDemand {
    /// Converts a positive quantity into integer pieces.
    ///
    /// # Errors
    /// Returns overflow when a case quantity cannot be represented as pieces.
    pub fn new(
        product: ProductId,
        quantity: NonZeroU32,
        unit: SaleUnit,
        pack: NonZeroU32,
    ) -> Result<Self, ConfirmationError> {
        let pieces = match unit {
            SaleUnit::Piece => quantity.get(),
            SaleUnit::Case => quantity
                .get()
                .checked_mul(pack.get())
                .ok_or(ConfirmationError::Overflow)?,
        };
        Ok(Self {
            product,
            pieces,
            pack,
        })
    }

    pub const fn product(self) -> ProductId {
        self.product
    }
    pub const fn pieces(self) -> u32 {
        self.pieces
    }
    pub const fn pack(self) -> NonZeroU32 {
        self.pack
    }
    pub const fn whole_packets(self) -> u32 {
        self.pieces / self.pack.get()
    }
    pub const fn loose_pieces(self) -> u32 {
        self.pieces % self.pack.get()
    }
}

/// A kept line's pieces after an edit: what it holds now, scaled from `was` (its posted quantity
/// as pieces at its current pack) to `now`. A first Pcs/Packet declaration multiplied what bills
/// hold, so counting the quantity alone would give pieces back (DEC-035). As the authority's
/// `alm_private.kept_pieces`.
pub(in crate::confirmation) fn kept_pieces(held: u32, was: u32, now: u32) -> u32 {
    let scaled = u64::from(held) * u64::from(now);
    if held == 0 || was == 0 || scaled % u64::from(was) != 0 {
        return now;
    }
    u32::try_from(scaled / u64::from(was)).unwrap_or(now)
}

impl Review {
    /// Converts ordinary lines followed by crate components to piece demands.
    ///
    /// `packs` supplies the pack frozen for each demand in that order. Callers must
    /// persist those packs with the sale; current product terms are not historical data.
    ///
    /// # Errors
    /// Rejects a mismatched pack list, malformed checkout, or piece-count overflow.
    pub fn piece_demands_with_packs(
        &self,
        packs: &[NonZeroU32],
    ) -> Result<Vec<PieceDemand>, ConfirmationError> {
        let count = self.draft.lines().len()
            + self
                .draft
                .crate_rows()
                .iter()
                .map(|row| row.components().len())
                .sum::<usize>();
        if packs.len() != count {
            return Err(ConfirmationError::InvalidDraft);
        }
        if self
            .checkout
            .as_ref()
            .is_some_and(|terms| terms.lines.len() != self.draft.lines().len())
        {
            return Err(ConfirmationError::InvalidDraft);
        }
        let mut demands = Vec::with_capacity(count);
        for (index, line) in self.draft.lines().iter().enumerate() {
            let unit = match &self.checkout {
                Some(terms) => {
                    if terms.lines[index].product.pack != packs[index] {
                        return Err(ConfirmationError::InvalidDraft);
                    }
                    terms.lines[index].unit
                }
                None => line.unit(),
            };
            demands.push(PieceDemand::new(
                line.product_id(),
                line.quantity(),
                unit,
                packs[index],
            )?);
        }
        let mut index = self.draft.lines().len();
        for row in self.draft.crate_rows() {
            if row.components().is_empty() {
                return Err(ConfirmationError::InvalidDraft);
            }
            for component in row.components() {
                let quantity = component
                    .quantity
                    .get()
                    .checked_mul(row.quantity().get())
                    .and_then(NonZeroU32::new)
                    .ok_or(ConfirmationError::Overflow)?;
                demands.push(PieceDemand::new(
                    component.product,
                    quantity,
                    component.unit,
                    packs[index],
                )?);
                index += 1;
            }
        }
        Ok(demands)
    }
}
