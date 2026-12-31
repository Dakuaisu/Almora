//! A quantity as typed (DEC-044): packets, cases and crates may be part ones, with up to three
//! decimals. It is held exactly, in thousandths, and never passes through a float.
use std::num::NonZeroU32;

use crate::Money;

const SCALE: i64 = 1_000;

/// Below zero only on a bill line, a crate row and a GST line: goods that come back (DEC-044).
/// Those read it through the `signed` functions; every other reader refuses the sign.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Quantity(i64);

/// Text that is not a quantity: digits with at most three decimals, no exponent, and no sign
/// where nothing may come back.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidQuantity;

impl Quantity {
    pub const ZERO: Self = Self(0);
    pub const ONE: Self = Self(SCALE);

    /// Reads typed text ("2", "0.5", ".5", "2.25"). Nothing is rounded.
    ///
    /// # Errors
    /// Rejects a sign, an exponent, a fourth decimal and any other text.
    pub fn parse(text: &str) -> Result<Self, InvalidQuantity> {
        let text = text.trim();
        let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
        if (whole.is_empty() && fraction.is_empty())
            || fraction.len() > 3
            || !whole
                .bytes()
                .chain(fraction.bytes())
                .all(|b| b.is_ascii_digit())
        {
            return Err(InvalidQuantity);
        }
        let whole = if whole.is_empty() {
            0
        } else {
            whole.parse::<u32>().map_err(|_| InvalidQuantity)?
        };
        let thousandths = fraction
            .bytes()
            .chain(std::iter::repeat(b'0'))
            .take(3)
            .fold(0, |sum, digit| sum * 10 + i64::from(digit - b'0'));
        Ok(Self(i64::from(whole) * SCALE + thousandths))
    }

    /// As [`Self::parse`], with one leading `-` for goods that come back.
    ///
    /// # Errors
    /// As [`Self::parse`] for what follows the sign.
    pub fn parse_signed(text: &str) -> Result<Self, InvalidQuantity> {
        let text = text.trim();
        match text.strip_prefix('-') {
            Some(size) if size.starts_with(char::is_whitespace) => Err(InvalidQuantity),
            Some(size) => Self::parse(size).map(|quantity| Self(-quantity.0)),
            None => Self::parse(text),
        }
    }

    /// Reads back what [`Display`](std::fmt::Display) writes, and nothing else, for a line whose
    /// goods may come back.
    pub fn read_signed(text: &str) -> Option<Self> {
        Self::parse_signed(text)
            .ok()
            .filter(|quantity| quantity.to_string() == text)
    }

    /// As [`Self::parse`], above zero.
    ///
    /// # Errors
    /// As [`Self::parse`], and zero.
    pub fn parse_positive(text: &str) -> Result<Self, InvalidQuantity> {
        Self::parse(text)?.positive().ok_or(InvalidQuantity)
    }

    pub const fn from_thousandths(thousandths: i64) -> Self {
        Self(thousandths)
    }

    pub const fn thousandths(self) -> i64 {
        self.0
    }

    pub const fn is_zero(self) -> bool {
        self.0 == 0
    }

    /// The quantity when it is above zero.
    pub fn positive(self) -> Option<Self> {
        (self.0 > 0).then_some(self)
    }

    /// The quantity when it is not zero.
    pub fn nonzero(self) -> Option<Self> {
        (self.0 != 0).then_some(self)
    }

    /// The count when nothing of a unit is left over; `None` below zero.
    pub fn whole(self) -> Option<u32> {
        self.whole_signed()
            .and_then(|whole| u32::try_from(whole).ok())
    }

    /// As [`Self::whole`], with its sign.
    pub fn whole_signed(self) -> Option<i64> {
        (self.0 % SCALE == 0).then_some(self.0 / SCALE)
    }

    #[must_use]
    pub const fn checked_add(self, other: Self) -> Option<Self> {
        match self.0.checked_add(other.0) {
            Some(sum) => Some(Self(sum)),
            None => None,
        }
    }

    #[must_use]
    pub const fn checked_sub(self, other: Self) -> Option<Self> {
        match self.0.checked_sub(other.0) {
            Some(rest) => Some(Self(rest)),
            None => None,
        }
    }

    /// The sum of `quantities`; `None` on overflow.
    pub fn sum(quantities: impl IntoIterator<Item = Self>) -> Option<Self> {
        quantities
            .into_iter()
            .try_fold(Self::ZERO, Self::checked_add)
    }

    /// `rate` for this many, to the paisa with halves up, as `Math.round`.
    pub fn amount(self, rate: Money) -> Option<Money> {
        let exact = i128::from(self.0) * i128::from(rate.minor_units());
        let paise = (exact + i128::from(SCALE / 2)).div_euclid(i128::from(SCALE));
        i64::try_from(paise).ok().map(Money::from_minor_units)
    }

    /// The whole pieces this many packets of `pack` hold; `None` when a piece would be split.
    pub fn pieces(self, pack: NonZeroU32) -> Option<i128> {
        exact_quotient(
            i128::from(self.0) * i128::from(pack.get()),
            i128::from(SCALE),
        )
    }

    /// The whole pieces in this many crates, each holding `each` packets of `pack`.
    pub fn crate_pieces(self, each: Self, pack: NonZeroU32) -> Option<i128> {
        exact_quotient(
            i128::from(self.0) * i128::from(each.0) * i128::from(pack.get()),
            i128::from(SCALE) * i128::from(SCALE),
        )
    }

    /// As a person reads it on a bill: en-IN grouping, every decimal kept as entered.
    pub fn grouped(self) -> String {
        let text = self.to_string();
        let size = text.trim_start_matches('-');
        let whole = group_indian_digits(self.0.unsigned_abs() / 1_000);
        let part = size.split_once('.').map(|(_, part)| part);
        format!(
            "{}{whole}{}{}",
            if self.0 < 0 { "-" } else { "" },
            if part.is_some() { "." } else { "" },
            part.unwrap_or_default()
        )
    }

    /// Row form: a whole quantity stays the number it always was, a part one is its text, so no
    /// reader turns it into a float.
    pub fn to_json(self) -> serde_json::Value {
        match self.whole_signed() {
            Some(whole) => serde_json::Value::from(whole),
            None => serde_json::Value::from(self.to_string()),
        }
    }

    /// Reads [`Self::to_json`], or a whole quantity written as text; nothing below zero.
    pub fn from_json(value: &serde_json::Value) -> Option<Self> {
        Self::from_signed_json(value).filter(|quantity| quantity.0 >= 0)
    }

    /// As [`Self::from_json`], for a line whose goods may come back.
    pub fn from_signed_json(value: &serde_json::Value) -> Option<Self> {
        match value {
            serde_json::Value::Number(n) => Self::from_whole(n.as_i64()?),
            serde_json::Value::String(text) => Self::parse_signed(text).ok(),
            _ => None,
        }
    }

    /// A whole count with its sign; `None` beyond what a lot counts.
    pub(crate) fn from_whole(whole: i64) -> Option<Self> {
        u32::try_from(whole.unsigned_abs())
            .ok()
            .map(|_| Self(whole * SCALE))
    }
}

/// en-IN grouping: 12,34,567.
pub(crate) fn group_indian_digits(value: u64) -> String {
    let digits = value.to_string();
    let prefix = digits.len().saturating_sub(3);
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index != 0 && index <= prefix && (prefix - index).is_multiple_of(2) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

fn exact_quotient(value: i128, divisor: i128) -> Option<i128> {
    (value % divisor == 0).then(|| value / divisor)
}

impl From<u32> for Quantity {
    fn from(whole: u32) -> Self {
        Self(i64::from(whole) * SCALE)
    }
}

impl From<NonZeroU32> for Quantity {
    fn from(whole: NonZeroU32) -> Self {
        Self::from(whole.get())
    }
}

/// A whole quantity equals its count.
impl PartialEq<u32> for Quantity {
    fn eq(&self, other: &u32) -> bool {
        *self == Self::from(*other)
    }
}

impl PartialEq<NonZeroU32> for Quantity {
    fn eq(&self, other: &NonZeroU32) -> bool {
        *self == Self::from(*other)
    }
}

impl std::fmt::Display for Quantity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let size = self.0.unsigned_abs();
        let (whole, part) = (size / 1_000, size % 1_000);
        if part == 0 {
            return f.pad(&format!("{sign}{whole}"));
        }
        let text = format!("{sign}{whole}.{part:03}");
        f.pad(text.trim_end_matches('0'))
    }
}

/// Reads back what [`Display`](std::fmt::Display) writes, and nothing else; nothing below zero.
impl std::str::FromStr for Quantity {
    type Err = InvalidQuantity;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::read_signed(text)
            .filter(|quantity| quantity.0 >= 0)
            .ok_or(InvalidQuantity)
    }
}

impl serde::Serialize for Quantity {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.whole_signed() {
            Some(whole) => serializer.serialize_i64(whole),
            None => serializer.collect_str(self),
        }
    }
}

impl<'de> serde::Deserialize<'de> for Quantity {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        signed(deserializer).and_then(|quantity| {
            if quantity.0 < 0 {
                Err(serde::de::Error::custom("quantity is below zero"))
            } else {
                Ok(quantity)
            }
        })
    }
}

/// Reads a stored quantity of any sign.
pub(crate) fn signed<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Quantity, D::Error> {
    struct Visitor;
    impl serde::de::Visitor<'_> for Visitor {
        type Value = Quantity;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a whole number or a decimal text of up to three places")
        }
        fn visit_i64<E: serde::de::Error>(self, value: i64) -> Result<Quantity, E> {
            Quantity::from_whole(value).ok_or_else(|| E::custom("invalid quantity"))
        }
        fn visit_u64<E: serde::de::Error>(self, value: u64) -> Result<Quantity, E> {
            u32::try_from(value)
                .map(Quantity::from)
                .map_err(|_| E::custom("invalid quantity"))
        }
        fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Quantity, E> {
            Quantity::parse_signed(text).map_err(|_| E::custom("invalid quantity"))
        }
    }
    deserializer.deserialize_any(Visitor)
}

/// Reads a stored quantity that must be above zero.
pub(crate) fn positive<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Quantity, D::Error> {
    signed(deserializer)?
        .positive()
        .ok_or_else(|| serde::de::Error::custom("quantity must be above zero"))
}

/// Reads a stored quantity whose goods may come back: anything but zero.
pub(crate) fn nonzero<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Quantity, D::Error> {
    signed(deserializer)?
        .nonzero()
        .ok_or_else(|| serde::de::Error::custom("quantity must not be zero"))
}

#[cfg(test)]
mod tests {
    use super::{InvalidQuantity, Quantity};
    use crate::Money;
    use std::num::NonZeroU32;

    fn q(text: &str) -> Quantity {
        Quantity::parse(text).unwrap()
    }

    fn pack(size: u32) -> NonZeroU32 {
        NonZeroU32::new(size).unwrap()
    }

    #[test]
    fn typed_text_is_kept_exactly() {
        for (text, thousandths, shown) in [
            ("0", 0, "0"),
            (" 2 ", 2_000, "2"),
            ("0.5", 500, "0.5"),
            (".5", 500, "0.5"),
            ("1.", 1_000, "1"),
            ("2.250", 2_250, "2.25"),
            ("0.001", 1, "0.001"),
            ("10.010", 10_010, "10.01"),
            ("4294967295.999", 4_294_967_295_999, "4294967295.999"),
        ] {
            assert_eq!(q(text).thousandths(), thousandths, "{text}");
            assert_eq!(q(text).to_string(), shown);
            assert_eq!(shown.parse(), Ok(q(text)));
        }
        for text in [" 2", "2.0", "0.50", ".5", "02", "+2"] {
            assert_eq!(text.parse::<Quantity>(), Err(InvalidQuantity), "{text}");
        }
        for text in [
            "",
            " ",
            ".",
            "-1",
            "+1",
            "1e2",
            "0.0001",
            "1.2.3",
            "1,000",
            "0,5",
            "½",
            "١",
            "4294967296",
        ] {
            assert_eq!(Quantity::parse(text), Err(InvalidQuantity), "{text}");
        }
        assert_eq!(Quantity::parse_positive("0.000"), Err(InvalidQuantity));
        assert_eq!(Quantity::parse_positive("0.5"), Ok(q("0.5")));
        assert_eq!(Quantity::from_thousandths(-2_500).to_string(), "-2.5");
        assert_eq!(q("1234567.125").grouped(), "12,34,567.125");
        assert_eq!(q("0.5").grouped(), "0.5");
        assert_eq!(q("1200").grouped(), "1,200");
    }

    #[test]
    fn a_sign_is_read_only_where_goods_may_come_back() {
        for (text, thousandths, shown) in [
            ("-2", -2_000, "-2"),
            (" -0.5 ", -500, "-0.5"),
            ("-.25", -250, "-0.25"),
            ("-0", 0, "0"),
            ("3", 3_000, "3"),
            ("-4294967295.999", -4_294_967_295_999, "-4294967295.999"),
        ] {
            let read = Quantity::parse_signed(text).unwrap();
            assert_eq!(read.thousandths(), thousandths, "{text}");
            assert_eq!(read.to_string(), shown);
            assert_eq!(Quantity::read_signed(shown), Some(read));
        }
        for text in [
            "-",
            "--1",
            "- 1",
            "+1",
            "-1e2",
            "-0.0001",
            "−1",
            "-4294967296",
        ] {
            assert_eq!(Quantity::parse_signed(text), Err(InvalidQuantity), "{text}");
        }
        for text in ["-0", "-2.0", "-02"] {
            assert_eq!(Quantity::read_signed(text), None, "{text}");
        }
        assert_eq!("-2".parse::<Quantity>(), Err(InvalidQuantity));
        let back = Quantity::parse_signed("-1234567.5").unwrap();
        assert_eq!(back.grouped(), "-12,34,567.5");
        assert_eq!((back.whole(), back.whole_signed()), (None, None));
        let back = Quantity::parse_signed("-3").unwrap();
        assert_eq!((back.whole(), back.whole_signed()), (None, Some(-3)));
        assert_eq!((back.positive(), back.nonzero()), (None, Some(back)));
        assert_eq!(Quantity::ZERO.nonzero(), None);
        assert_eq!(back.pieces(pack(24)), Some(-72));
        assert_eq!(back.crate_pieces(q("0.5"), pack(24)), Some(-36));
        for text in ["-3", "\"-0.5\""] {
            let value: serde_json::Value = serde_json::from_str(text).unwrap();
            let read = Quantity::from_signed_json(&value).unwrap();
            assert_eq!(read.to_json(), value);
            assert_eq!(serde_json::to_string(&read).unwrap(), text);
        }
        for text in ["-4294967296", "-0.5", "\"-\"", "null"] {
            let value: serde_json::Value = serde_json::from_str(text).unwrap();
            assert_eq!(Quantity::from_signed_json(&value), None, "{text}");
        }
    }

    #[test]
    fn a_part_packet_is_whole_pieces_or_nothing() {
        assert_eq!(q("0.5").pieces(pack(24)), Some(12));
        assert_eq!(q("2.25").pieces(pack(24)), Some(54));
        assert_eq!(q("0.125").pieces(pack(8)), Some(1));
        assert_eq!(q("0.5").pieces(pack(5)), None);
        assert_eq!(q("0.333").pieces(pack(3)), None);
        assert_eq!(q("7").pieces(pack(5)), Some(35));
        assert_eq!(q("0.5").crate_pieces(q("3"), pack(24)), Some(36));
        assert_eq!(q("0.5").crate_pieces(q("0.5"), pack(24)), Some(6));
        assert_eq!(q("0.5").crate_pieces(q("3"), pack(5)), None);
        assert_eq!(q("0.125").crate_pieces(q("0.125"), pack(64)), Some(1));
        assert_eq!(q("0.125").crate_pieces(q("0.125"), pack(32)), None);
    }

    #[test]
    fn an_amount_is_rounded_to_the_paisa_with_halves_up() {
        let amount = |quantity, rate| {
            Quantity::amount(quantity, Money::from_minor_units(rate)).map(Money::minor_units)
        };
        assert_eq!(amount(q("0.5"), 101), Some(51));
        assert_eq!(amount(q("0.5"), 100), Some(50));
        assert_eq!(amount(q("0.333"), 100), Some(33));
        assert_eq!(amount(q("2.25"), 9_999), Some(22_498));
        assert_eq!(amount(q("3"), 12_050), Some(36_150));
        assert_eq!(amount(Quantity::from_thousandths(-500), 101), Some(-50));
        assert_eq!(amount(q("2"), i64::MAX), None);
    }

    #[test]
    fn rows_keep_a_whole_quantity_as_the_number_it_was() {
        assert_eq!(q("2").to_json().to_string(), "2");
        assert_eq!(q("0.5").to_json().to_string(), "\"0.5\"");
        for text in ["2", "0", "\"0.5\"", "\"2.25\""] {
            let value: serde_json::Value = serde_json::from_str(text).unwrap();
            assert_eq!(Quantity::from_json(&value).unwrap().to_json(), value);
            let read: Quantity = serde_json::from_str(text).unwrap();
            assert_eq!(serde_json::to_string(&read).unwrap(), text);
        }
        for text in ["0.5", "-1", "null", "\"\"", "\"-0.5\"", "4294967296"] {
            let value: serde_json::Value = serde_json::from_str(text).unwrap();
            assert_eq!(Quantity::from_json(&value), None, "{text}");
            assert!(serde_json::from_str::<Quantity>(text).is_err(), "{text}");
        }
    }
}
