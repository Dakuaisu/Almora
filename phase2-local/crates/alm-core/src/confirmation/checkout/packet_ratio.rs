use super::ConfirmationError;
use crate::Quantity;
use std::num::NonZeroU32;

/// Exact packet count, reduced to lowest terms; below zero when more packets come back than go
/// out. The denominator is above zero.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PacketRatio {
    numerator: i128,
    denominator: i128,
}

impl PacketRatio {
    pub const ZERO: Self = Self {
        numerator: 0,
        denominator: 1,
    };

    pub const fn numerator(self) -> i128 {
        self.numerator
    }
    pub const fn denominator(self) -> i128 {
        self.denominator
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, ConfirmationError> {
        self.add(rhs)
    }

    /// Converts exact pieces to packets using the supplied nonzero display pack.
    pub fn from_pieces(pieces: i64, pack: NonZeroU32) -> Self {
        Self::new(i128::from(pieces), i128::from(pack.get()))
    }

    /// Subtracts a packet ratio without rounding.
    pub fn checked_sub(self, rhs: Self) -> Result<Self, ConfirmationError> {
        self.add(Self {
            numerator: rhs
                .numerator
                .checked_neg()
                .ok_or(ConfirmationError::Overflow)?,
            ..rhs
        })
    }

    /// `linePackets`: the packets in `crates` (one for an ordinary line) times `each`, which
    /// counts packets, or pieces of `pack`.
    pub(in crate::confirmation) fn of(
        crates: Quantity,
        each: Quantity,
        pieces_of: Option<NonZeroU32>,
    ) -> Self {
        let one = i128::from(Quantity::ONE.thousandths());
        Self::new(
            i128::from(crates.thousandths()) * i128::from(each.thousandths()),
            one * one * i128::from(pieces_of.map_or(1, NonZeroU32::get)),
        )
    }

    pub(in crate::confirmation) fn new(numerator: i128, denominator: i128) -> Self {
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

    /// The whole packets, the part left out (as the authority's `piece_packet_count`).
    pub(super) fn whole(self) -> Result<i64, ConfirmationError> {
        let whole = self.numerator / self.denominator;
        u32::try_from(whole.unsigned_abs()).map_err(|_| ConfirmationError::Overflow)?;
        i64::try_from(whole).map_err(|_| ConfirmationError::Overflow)
    }

    /// The charge at `rate`, to the paisa with halves up, as `Math.round`.
    pub(super) fn charge(self, rate: i64) -> Result<i64, ConfirmationError> {
        if rate < 0 {
            return Err(ConfirmationError::InvalidAmount);
        }
        let amount = self
            .numerator
            .checked_mul(i128::from(rate))
            .ok_or(ConfirmationError::Overflow)?;
        let remainder = amount.rem_euclid(self.denominator);
        let rounded = amount
            .div_euclid(self.denominator)
            .checked_add(i128::from(remainder >= self.denominator - remainder))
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
            let order = a.0.div_euclid(a.1).cmp(&b.0.div_euclid(b.1));
            if order != std::cmp::Ordering::Equal {
                return if reversed { order.reverse() } else { order };
            }
            let (left, right) = (a.0.rem_euclid(a.1), b.0.rem_euclid(b.1));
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

/// Above zero: `b` is a denominator.
const fn gcd(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        (a, b) = (b, a.rem_euclid(b));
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
        let half = PacketRatio::of(Quantity::ONE, q("0.5"), None);
        assert_eq!((half.numerator(), half.denominator()), (1, 2));
        assert_eq!(half.charge(149).unwrap(), 75);
        let crates = PacketRatio::of(q("0.5"), q("2.25"), None);
        assert_eq!((crates.numerator(), crates.denominator()), (9, 8));
        let pieces = PacketRatio::of(q("0.5"), q("6"), NonZeroU32::new(24));
        assert_eq!((pieces.numerator(), pieces.denominator()), (1, 8));
        assert_eq!(
            PacketRatio::of(q("7"), q("3"), None),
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
            PacketRatio::new(i128::MAX, 1)
                .add(PacketRatio::new(1, 1))
                .is_err()
        );
        assert!(PacketRatio::new(i128::MAX, 1).charge(2).is_err());
    }

    #[test]
    fn packets_that_come_back_are_counted_charged_and_ordered_below_zero() {
        let half = PacketRatio::of(Quantity::ONE, Quantity::from_thousandths(-500), None);
        assert_eq!((half.numerator(), half.denominator()), (-1, 2));
        assert_eq!(half.charge(150).unwrap(), -75);
        // Math.round(-74.5) is -74.
        assert_eq!(half.charge(149).unwrap(), -74);
        assert_eq!(half.whole().unwrap(), 0);
        let net = PacketRatio::new(5, 6).add(PacketRatio::new(-7, 3)).unwrap();
        assert_eq!((net.numerator(), net.denominator()), (-3, 2));
        assert_eq!(net.whole().unwrap(), -1);
        assert_eq!(
            PacketRatio::new(5, 6)
                .checked_sub(PacketRatio::new(7, 3))
                .unwrap(),
            net
        );
        let mut rows = [
            PacketRatio::new(1, 3),
            PacketRatio::new(-1, 2),
            PacketRatio::ZERO,
            PacketRatio::new(-5, 3),
            PacketRatio::new(-1, 3),
        ];
        rows.sort();
        assert_eq!(
            rows.map(|row| (row.numerator(), row.denominator())),
            [(-5, 3), (-1, 2), (-1, 3), (0, 1), (1, 3)]
        );
    }
}
