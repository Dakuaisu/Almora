use std::num::NonZeroU32;

use super::{Catalog, ConfirmationError, DraftId, Product, ProductId};
use crate::Role;
use crate::confirmation::ConfirmationFixture;

/// Current inventory in pieces, below zero when bills took more than the lots held (DEC-041),
/// together with the product's current packet size.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StockQuantity {
    pub pieces: i64,
    pub pack: NonZeroU32,
}

impl StockQuantity {
    /// `onHand <= reorder`: stock below zero is low too.
    pub fn is_low(self, reorder_level: u32) -> bool {
        i128::from(self.pieces) <= i128::from(reorder_level) * i128::from(self.pack.get())
    }

    /// `onHand <= 0`.
    pub const fn is_out(self) -> bool {
        self.pieces <= 0
    }

    /// Whole packets rounded down, as `stockLabel` (−15 pieces of a 6-pack: −3 and 3 pieces).
    pub const fn packets(self) -> i64 {
        self.pieces.div_euclid(self.pack.get() as i64)
    }

    /// The pieces beyond [`Self::packets`], 0 up to one less than the pack.
    pub const fn loose(self) -> i64 {
        self.pieces.rem_euclid(self.pack.get() as i64)
    }

    /// Compares by packets on hand, exactly (packs may differ).
    pub fn cmp_packets(self, other: Self) -> std::cmp::Ordering {
        (i128::from(self.pieces) * i128::from(other.pack.get()))
            .cmp(&(i128::from(other.pieces) * i128::from(self.pack.get())))
    }
}

impl ConfirmationFixture {
    /// Reads only quantities, never FIFO layers or prices.
    pub fn product_stock_quantity(&self, role: Role, id: ProductId) -> Option<StockQuantity> {
        if !crate::permissions::allows(role, crate::permissions::Capability::Stock) {
            return None;
        }
        self.catalog
            .products
            .get(&id.value())
            .map(Product::quantity)
    }
}

/// What `pieces` cost, to the paisa with halves up; below zero for pieces that came back.
pub(super) fn piece_cost(
    unit: i64,
    pieces: i64,
    pack: NonZeroU32,
) -> Result<i64, ConfirmationError> {
    let numerator = i128::from(unit) * i128::from(pieces);
    let pack = i128::from(pack.get());
    i64::try_from((numerator + pack / 2).div_euclid(pack)).map_err(|_| ConfirmationError::Overflow)
}

pub(super) struct CostFraction {
    numerator: i128,
    denominator: i128,
}

impl CostFraction {
    pub(super) const fn zero() -> Self {
        Self {
            numerator: 0,
            denominator: 1,
        }
    }

    pub(super) fn add(
        &mut self,
        unit: i64,
        pieces: i64,
        pack: NonZeroU32,
    ) -> Result<(), ConfirmationError> {
        let divisor = i128::from(pack.get());
        let mut a = self.denominator;
        let mut b = divisor;
        while b != 0 {
            (a, b) = (b, a % b);
        }
        let left = divisor / a;
        let right = self.denominator / a;
        self.numerator = self
            .numerator
            .checked_mul(left)
            .and_then(|n| {
                i128::from(unit)
                    .checked_mul(i128::from(pieces))
                    .and_then(|v| v.checked_mul(right))
                    .and_then(|v| n.checked_add(v))
            })
            .ok_or(ConfirmationError::Overflow)?;
        self.denominator = self
            .denominator
            .checked_mul(left)
            .ok_or(ConfirmationError::Overflow)?;
        Ok(())
    }

    pub(super) fn rounded(&self) -> Result<i64, ConfirmationError> {
        let value = self
            .numerator
            .checked_add(self.denominator / 2)
            .ok_or(ConfirmationError::Overflow)?
            .div_euclid(self.denominator);
        i64::try_from(value).map_err(|_| ConfirmationError::Overflow)
    }

    pub(super) fn whole(&self) -> Result<i64, ConfirmationError> {
        i64::try_from(self.numerator / self.denominator).map_err(|_| ConfirmationError::Overflow)
    }

    /// The exact cost of `pieces` moved, whichever way they went.
    pub(super) const fn basis(&self, pieces: u32) -> (i128, i128, u32) {
        (self.numerator, self.denominator, pieces)
    }
}

/// The cost of `pieces` at the line's exact unit cost, to the paisa with halves up; below zero
/// for a line whose pieces came back.
pub(super) fn scaled_basis(
    basis: (i128, i128, u32),
    pieces: i64,
) -> Result<i64, ConfirmationError> {
    let (numerator, denominator, original) = basis;
    let denominator = denominator
        .checked_mul(i128::from(original))
        .ok_or(ConfirmationError::Overflow)?;
    if denominator <= 0 || numerator < 0 {
        return Err(ConfirmationError::InvalidDraft);
    }
    let numerator = numerator
        .checked_mul(i128::from(pieces))
        .and_then(|value| value.checked_add(denominator / 2))
        .ok_or(ConfirmationError::Overflow)?;
    i64::try_from(numerator.div_euclid(denominator)).map_err(|_| ConfirmationError::Overflow)
}

#[cfg(feature = "demo-fixture")]
pub(super) const fn default_pack() -> NonZeroU32 {
    NonZeroU32::MIN
}

impl Product {
    pub(super) const fn quantity(&self) -> StockQuantity {
        StockQuantity {
            pieces: self.stock,
            pack: self.pack,
        }
    }

    pub(super) const fn packets(&self) -> i64 {
        self.quantity().packets()
    }
}

impl Catalog {
    /// The pack a posted bill's line `line` (ordinary lines first) was taken in.
    pub(in crate::confirmation) fn sale_line_pack(
        &self,
        sale: DraftId,
        line: usize,
    ) -> Option<NonZeroU32> {
        self.allocations.packs.get(&(sale, line)).copied()
    }

    pub(in crate::confirmation) fn sale_packs(
        &self,
        sale: DraftId,
        count: usize,
    ) -> Result<Vec<NonZeroU32>, ConfirmationError> {
        (0..count)
            .map(|line| {
                self.allocations
                    .packs
                    .get(&(sale, line))
                    .copied()
                    .ok_or(ConfirmationError::InvalidDraft)
            })
            .collect()
    }
    pub(in crate::confirmation) fn configure_pack(
        &mut self,
        id: ProductId,
        pack: NonZeroU32,
        first: bool,
    ) -> Result<(), ConfirmationError> {
        let mut staged = self.clone();
        let product = staged
            .products
            .get_mut(&id.value())
            .ok_or(ConfirmationError::InvalidDraft)?;
        if first {
            product.stock = product
                .stock
                .checked_mul(i64::from(pack.get()))
                .ok_or(ConfirmationError::Overflow)?;
            product.count_short = product
                .count_short
                .checked_mul(pack.get())
                .ok_or(ConfirmationError::Overflow)?;
            for lot in &mut product.lots {
                lot.remaining = lot
                    .remaining
                    .checked_mul(pack.get())
                    .ok_or(ConfirmationError::Overflow)?;
                lot.first = lot
                    .first
                    .map(|first| first.checked_mul(pack.get()))
                    .map(|first| first.ok_or(ConfirmationError::Overflow))
                    .transpose()?;
                lot.pack = pack;
            }
            if product.physical_count.piece_movements.is_empty() {
                product.physical_count.piece_movements = product
                    .physical_count
                    .movements
                    .iter()
                    .map(|movement| {
                        Ok((
                            movement
                                .from
                                .checked_mul(i64::from(pack.get()))
                                .ok_or(ConfirmationError::Overflow)?,
                            movement
                                .to
                                .checked_mul(i64::from(pack.get()))
                                .ok_or(ConfirmationError::Overflow)?,
                            pack.get(),
                        ))
                    })
                    .collect::<Result<_, ConfirmationError>>()?;
            } else {
                for (from, to, old_pack) in &mut product.physical_count.piece_movements {
                    *from = from
                        .checked_mul(i64::from(pack.get()))
                        .ok_or(ConfirmationError::Overflow)?;
                    *to = to
                        .checked_mul(i64::from(pack.get()))
                        .ok_or(ConfirmationError::Overflow)?;
                    *old_pack = pack.get();
                }
            }
            for (&(_, _, product_id, _), allocation) in &mut staged.allocations.records {
                if product_id == id.value() {
                    allocation.0 = allocation
                        .0
                        .checked_mul(i64::from(pack.get()))
                        .ok_or(ConfirmationError::Overflow)?;
                }
            }
            for (&(_, _, product_id), short) in &mut staged.allocations.shorts {
                if product_id == id.value() {
                    short.pieces = short
                        .pieces
                        .checked_mul(pack.get())
                        .ok_or(ConfirmationError::Overflow)?;
                }
            }
            let affected: std::collections::BTreeSet<_> = staged
                .allocations
                .records
                .keys()
                .filter_map(|&(sale, line, product, _)| {
                    (product == id.value()).then_some((sale, line))
                })
                .chain(
                    staged
                        .allocations
                        .shorts
                        .keys()
                        .filter_map(|&(sale, line, product)| {
                            (product == id.value()).then_some((sale, line))
                        }),
                )
                .collect();
            for line in affected {
                staged.allocations.packs.insert(line, pack);
                if let Some((_, _, pieces)) = staged.allocations.line_bases.get_mut(&line) {
                    *pieces = pieces
                        .checked_mul(pack.get())
                        .ok_or(ConfirmationError::Overflow)?;
                }
            }
        }
        product.pack = pack;
        *self = staged;
        Ok(())
    }

    pub(in crate::confirmation) fn stock_pieces(&self, id: ProductId) -> Option<i64> {
        self.products.get(&id.value()).map(|product| product.stock)
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use super::{CostFraction, piece_cost, scaled_basis};

    #[test]
    fn fifo_fraction_rounds_after_lot_costs_are_summed() {
        let mut fraction = CostFraction::zero();
        let pack = NonZeroU32::new(3).unwrap();
        for _ in 0..3 {
            fraction.add(1, 1, pack).unwrap();
        }
        assert_eq!(fraction.rounded().unwrap(), 1);
    }

    #[test]
    fn frozen_fraction_scales_before_rounding() {
        let mut fraction = CostFraction::zero();
        fraction.add(100, 1, NonZeroU32::new(3).unwrap()).unwrap();
        assert_eq!(scaled_basis(fraction.basis(1), 2).unwrap(), 67);
        assert_eq!(scaled_basis(fraction.basis(1), 3).unwrap(), 100);
    }

    #[test]
    fn a_cost_below_zero_rounds_halves_up() {
        let two = NonZeroU32::new(2).unwrap();
        assert_eq!(piece_cost(3, 1, two).unwrap(), 2);
        assert_eq!(piece_cost(3, -1, two).unwrap(), -1);
        assert_eq!(piece_cost(100, -1, NonZeroU32::new(3).unwrap()), Ok(-33));
        let mut fraction = CostFraction::zero();
        fraction.add(3, 1, two).unwrap();
        assert_eq!(scaled_basis(fraction.basis(1), -1).unwrap(), -1);
        assert_eq!(scaled_basis(fraction.basis(1), -2).unwrap(), -3);
    }
}
