use std::num::NonZeroU32;

use super::{ConfirmationError, ConfirmationFixture, Review};
use crate::{ProductId, ProvisionalDraft, Quantity, SaleUnit};

/// What a quantity that would split a piece is refused with (DEC-044), in the authority's words.
pub fn splits_piece(item: &str, pack: NonZeroU32) -> String {
    let pieces = if pack.get() == 1 { "piece" } else { "pieces" };
    format!(
        "{item} has {pack} {pieces} in a packet: this quantity would split a piece. Enter one that comes to whole pieces."
    )
}

/// What a part of a piece is refused with (DEC-044), in the authority's words.
pub fn part_piece(item: &str) -> String {
    format!("Pieces of {item} must be a whole number.")
}

/// A stock demand with its original pack size, independent of later product changes; pieces
/// below zero come back.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PieceDemand {
    product: ProductId,
    pieces: i64,
    pack: NonZeroU32,
}

impl PieceDemand {
    /// Converts a quantity into integer pieces.
    ///
    /// # Errors
    /// Refuses zero and a quantity that splits a piece or is a part of one (DEC-044); returns
    /// overflow when a case quantity cannot be represented as pieces.
    pub fn new(
        product: ProductId,
        quantity: impl Into<Quantity>,
        unit: SaleUnit,
        pack: NonZeroU32,
    ) -> Result<Self, ConfirmationError> {
        Self::in_crates(product, Quantity::ONE, quantity.into(), unit, pack)
    }

    /// As [`Self::new`], for `crates` crates of `each`.
    pub(in crate::confirmation) fn in_crates(
        product: ProductId,
        crates: Quantity,
        each: Quantity,
        unit: SaleUnit,
        pack: NonZeroU32,
    ) -> Result<Self, ConfirmationError> {
        if crates.is_zero() || each.is_zero() {
            return Err(ConfirmationError::InvalidAmount);
        }
        let size = match unit {
            SaleUnit::Piece if each.whole_signed().is_none() => {
                return Err(ConfirmationError::PartPiece(product));
            }
            SaleUnit::Piece => NonZeroU32::MIN,
            SaleUnit::Case => pack,
        };
        let pieces = crates
            .crate_pieces(each, size)
            .ok_or(ConfirmationError::SplitsPiece { product, pack })?;
        // A lot counts its pieces in 32 bits, whichever way they move.
        u32::try_from(pieces.unsigned_abs()).map_err(|_| ConfirmationError::Overflow)?;
        Ok(Self {
            product,
            pieces: i64::try_from(pieces).map_err(|_| ConfirmationError::Overflow)?,
            pack,
        })
    }

    pub const fn product(self) -> ProductId {
        self.product
    }
    pub const fn pieces(self) -> i64 {
        self.pieces
    }
    pub const fn pack(self) -> NonZeroU32 {
        self.pack
    }
    pub const fn whole_packets(self) -> i64 {
        self.pieces / self.pack.get() as i64
    }
    pub const fn loose_pieces(self) -> i64 {
        self.pieces % self.pack.get() as i64
    }
}

/// A kept line's pieces after an edit: what it holds now, scaled from `was` (its posted quantity
/// as pieces at its current pack) to `now`. A first Pcs/Packet declaration multiplied what bills
/// hold, so counting the quantity alone would give pieces back (DEC-035). As the authority's
/// `alm_private.kept_pieces`.
pub(in crate::confirmation) fn kept_pieces(held: i64, was: i64, now: i64) -> i64 {
    let scaled = i128::from(held) * i128::from(now);
    if held == 0 || was == 0 || scaled % i128::from(was) != 0 {
        return now;
    }
    i64::try_from(scaled / i128::from(was)).unwrap_or(now)
}

impl ConfirmationFixture {
    /// Refuses a draft whose ordinary lines do not all come to whole pieces.
    pub(in crate::confirmation) fn check_line_pieces(
        &self,
        draft: &ProvisionalDraft,
    ) -> Result<(), ConfirmationError> {
        draft
            .lines()
            .iter()
            .try_for_each(|line| self.check_pieces(line.product_id(), line.quantity(), line.unit()))
    }

    /// Refuses a quantity of a product that does not come to whole pieces at its pack now; a
    /// whole quantity always does.
    ///
    /// # Errors
    /// [`ConfirmationError::SplitsPiece`] or [`ConfirmationError::PartPiece`], whose words are
    /// [`Self::quantity_refusal`]'s.
    pub fn check_pieces(
        &self,
        product: ProductId,
        quantity: Quantity,
        unit: SaleUnit,
    ) -> Result<(), ConfirmationError> {
        if quantity.whole_signed().is_some() {
            return Ok(());
        }
        let pack = self.component_pack(product, unit)?;
        PieceDemand::new(product, quantity, unit, pack).map(|_| ())
    }

    /// The words of a refused quantity (DEC-044), naming its product; `None` for any other error.
    pub fn quantity_refusal(&self, error: ConfirmationError) -> Option<String> {
        let name = |product: ProductId| {
            self.catalog
                .item_name(product)
                .map_or_else(|| format!("Product {product}"), str::to_owned)
        };
        match error {
            ConfirmationError::SplitsPiece { product, pack } => {
                Some(splits_piece(&name(product), pack))
            }
            ConfirmationError::PartPiece(product) => Some(part_piece(&name(product))),
            _ => None,
        }
    }
}

impl Review {
    /// Converts ordinary lines followed by crate components to piece demands.
    ///
    /// `packs` supplies the pack frozen for each demand in that order. Callers must
    /// persist those packs with the sale; current product terms are not historical data.
    ///
    /// # Errors
    /// Rejects a mismatched pack list, malformed checkout, a split piece, or piece-count
    /// overflow.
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
                demands.push(PieceDemand::in_crates(
                    component.product,
                    row.quantity(),
                    component.quantity,
                    component.unit,
                    packs[index],
                )?);
                index += 1;
            }
        }
        Ok(demands)
    }
}
