use super::ConfirmationError;
use crate::Quantity;
use std::num::NonZeroU32;

/// Exact non-negative packet count, reduced to lowest terms.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PacketRatio {
    numerator: u128,
    denominator: u128,
}

impl PacketRatio {
    pub const ZERO: Self = Self {
        numerator: 0,
        denominator: 1,
    };

    pub const fn numerator(self) -> u128 {
        self.numerator
    }
    pub const fn denominator(self) -> u128 {
        self.denominator
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, ConfirmationError> {
        self.add(rhs)
    }

    /// Converts exact pieces to packets using the supplied nonzero display pack.
    pub fn from_pieces(pieces: u64, pack: NonZeroU32) -> Self {
        Self::new(u128::from(pieces), u128::from(pack.get()))
    }

    /// Subtracts a no-larger packet ratio without rounding.
    pub fn checked_sub(self, rhs: Self) -> Result<Self, ConfirmationError> {
        let common = gcd(self.denominator, rhs.denominator);
        let left = rhs.denominator / common;
        let right = self.denominator / common;
        let numerator = self
            .numerator
            .checked_mul(left)
            .ok_or(ConfirmationError::Overflow)?
            .checked_sub(
                rhs.numerator
                    .checked_mul(right)
                    .ok_or(ConfirmationError::Overflow)?,
            )
            .ok_or(ConfirmationError::InvalidAmount)?;
        let denominator = self
            .denominator
            .checked_mul(left)
            .ok_or(ConfirmationError::Overflow)?;
        Ok(Self::new(numerator, denominator))
    }

    /// `linePackets`: the packets in `crates` (one for an ordinary line) times `each`, which
    /// counts packets, or pieces of `pack`.
    pub(in crate::confirmation) fn of(
        crates: Quantity,
        each: Quantity,
        pieces_of: Option<NonZeroU32>,
    ) -> Result<Self, ConfirmationError> {
        let scale = |quantity: Quantity| {
            u128::try_from(quantity.thousandths()).map_err(|_| ConfirmationError::InvalidAmount)
        };
        let one = u128::from(Quantity::ONE.thousandths().unsigned_abs());
        Ok(Self::new(
            scale(crates)? * scale(each)?,
            one * one * u128::from(pieces_of.map_or(1, NonZeroU32::get)),
        ))
    }

    pub(in crate::confirmation) fn new(numerator: u128, denominator: u128) -> Self {
        let divisor = gcd(numerator, denominator);
        Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        }
    }

    pub(in crate::confirmation) fn add(self, rhs: Self) -> Result<Self, ConfirmationError> {
        let common = gcd(self.denominator, rhs.denominator);
        let left = rhs.denominator / common;
        let right = self.denominator / common;
        let numerator = self
            .numerator
            .checked_mul(left)
            .and_then(|n| n.checked_add(rhs.numerator.checked_mul(right)?))
            .ok_or(ConfirmationError::Overflow)?;
        let denominator = self
            .denominator
            .checked_mul(left)
            .ok_or(ConfirmationError::Overflow)?;
        Ok(Self::new(numerator, denominator))
    }

    pub(super) fn whole(self) -> Result<u32, ConfirmationError> {
        u32::try_from(self.numerator / self.denominator).map_err(|_| ConfirmationError::Overflow)
    }

    pub(super) fn charge(self, rate: i64) -> Result<i64, ConfirmationError> {
        let rate = u128::try_from(rate).map_err(|_| ConfirmationError::InvalidAmount)?;
        let amount = self
            .numerator
            .checked_mul(rate)
            .ok_or(ConfirmationError::Overflow)?;
        let remainder = amount % self.denominator;
        let rounded = (amount / self.denominator)
            .checked_add(u128::from(remainder >= self.denominator - remainder))
            .ok_or(ConfirmationError::Overflow)?;
        i64::try_from(rounded).map_err(|_| ConfirmationError::Overflow)
    }
}

impl Default for PacketRatio {
    fn default() -> Self {
        Self::ZERO
    }
}

impl Ord for PacketRatio {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let (mut a, mut b) = (
            (self.numerator, self.denominator),
            (other.numerator, other.denominator),
        );
        let mut reversed = false;
        loop {
            let order = (a.0 / a.1).cmp(&(b.0 / b.1));
            if order != std::cmp::Ordering::Equal {
                return if reversed { order.reverse() } else { order };
            }
            let (left, right) = (a.0 % a.1, b.0 % b.1);
            if left == 0 || right == 0 {
                let order = left.cmp(&right);
                return if reversed { order.reverse() } else { order };
            }
            a = (a.1, left);
            b = (b.1, right);
            reversed = !reversed;
        }
    }
}

impl PartialOrd for PacketRatio {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

const fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

#[cfg(test)]
mod tests {
    use super::{NonZeroU32, PacketRatio, Quantity};

    #[test]
    fn sums_fractions_before_rounding_loading() {
        let total = PacketRatio::new(1, 3).add(PacketRatio::new(1, 6)).unwrap();
        assert_eq!((total.numerator(), total.denominator()), (1, 2));
        assert_eq!(total.charge(149).unwrap(), 75);
    }

    #[test]
    fn a_part_packet_and_a_part_crate_are_exact_packets() {
        let q = |text| Quantity::parse(text).unwrap();
        let half = PacketRatio::of(Quantity::ONE, q("0.5"), None).unwrap();
        assert_eq!((half.numerator(), half.denominator()), (1, 2));
        assert_eq!(half.charge(149).unwrap(), 75);
        let crates = PacketRatio::of(q("0.5"), q("2.25"), None).unwrap();
        assert_eq!((crates.numerator(), crates.denominator()), (9, 8));
        let pieces = PacketRatio::of(q("0.5"), q("6"), NonZeroU32::new(24)).unwrap();
        assert_eq!((pieces.numerator(), pieces.denominator()), (1, 8));
        assert_eq!(
            PacketRatio::of(q("7"), q("3"), None).unwrap(),
            PacketRatio::new(21, 1)
        );
    }

    #[test]
    fn third_packet_rounds_to_nearest_paise() {
        assert_eq!(PacketRatio::new(1, 3).charge(149).unwrap(), 50);
    }

    #[test]
    fn two_thirds_round_only_after_adding_contributions() {
        let packets = PacketRatio::new(1, 3).add(PacketRatio::new(1, 3)).unwrap();
        assert_eq!(packets.charge(149).unwrap(), 99);
    }

    #[test]
    fn checked_overflow_is_reported() {
        assert!(
            PacketRatio::new(u128::MAX, 1)
                .add(PacketRatio::new(1, 1))
                .is_err()
        );
        assert!(PacketRatio::new(u128::MAX, 1).charge(2).is_err());
    }
}
