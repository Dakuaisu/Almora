//! DEC-035 quantity display. Counts stay exact; rounding is only for reports.
use std::num::NonZeroU64;

pub(crate) fn indian_digits(whole: u64) -> String {
    group_digits(&whole.to_string())
}

fn group_digits(digits: &str) -> String {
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

/// HTML `fmtN`: en-IN grouping and at most two rounded decimal places.
#[cfg(test)]
pub(crate) fn packet_quantity(numerator: u64, denominator: NonZeroU64) -> String {
    packet_parts(i128::from(numerator), i128::from(denominator.get()))
}

pub(crate) fn packet_ratio(quantity: alm_core::confirmation::PacketRatio) -> String {
    packet_parts(quantity.numerator(), quantity.denominator())
}

/// `Math.round(n * 100) / 100`, so a half rounds up below zero too.
fn packet_parts(numerator: i128, denominator: i128) -> String {
    if denominator == 1 {
        let sign = if numerator < 0 { "-" } else { "" };
        return sign.to_owned() + &group_digits(&numerator.unsigned_abs().to_string());
    }
    // HTML fmtN rounds IEEE-754 values; these conversions are for display only.
    let scaled = (numerator as f64 / denominator as f64) * 100.0;
    let hundredths = if scaled < 0.0 {
        (scaled + 0.5).floor()
    } else {
        scaled.round()
    };
    let rounded = hundredths.abs() / 100.0;
    let text = rounded.to_string();
    let text = match text.split_once('.') {
        Some((_, fraction)) => format!("{rounded:.precision$}", precision = fraction.len()),
        None => text,
    };
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let sign = if hundredths < 0.0 { "-" } else { "" };
    let whole = sign.to_owned() + &group_digits(whole);
    if fraction.is_empty() {
        whole
    } else {
        format!("{whole}.{fraction}")
    }
}

/// HTML `fmtN` of pieces as packets.
pub(crate) fn signed_packets(pieces: i64, pieces_per_packet: NonZeroU64) -> String {
    packet_parts(i128::from(pieces), i128::from(pieces_per_packet.get()))
}

/// HTML `fmtN` of a whole number of packets.
pub(crate) fn whole_packets(packets: i64) -> String {
    packet_parts(i128::from(packets), 1)
}

/// A count of pieces, not below zero, displayed as whole packets and loose pieces.
pub(crate) fn magnitude_label(pieces: u64, pieces_per_packet: NonZeroU64) -> String {
    let size = pieces_per_packet.get();
    let whole = indian_digits(pieces / size);
    let loose = pieces % size;
    if loose == 0 {
        whole
    } else {
        format!("{whole} + {loose}pc")
    }
}

/// Stock on hand as whole packets and loose pieces. Below zero (DEC-041) the packets round
/// down, as the HTML's `stockLabel`: −15 pieces of a 6-pack read "-3 + 3pc".
pub(crate) fn stock_label(pieces: i64, pieces_per_packet: NonZeroU64) -> String {
    if let Ok(pieces) = u64::try_from(pieces) {
        return magnitude_label(pieces, pieces_per_packet);
    }
    let size = i128::from(pieces_per_packet.get());
    let pieces = i128::from(pieces);
    let whole = indian_digits(u64::try_from(-pieces.div_euclid(size)).unwrap_or(u64::MAX));
    match pieces.rem_euclid(size) {
        0 => format!("-{whole}"),
        loose => format!("-{whole} + {loose}pc"),
    }
}

#[cfg(test)]
mod tests {
    use super::{indian_digits, packet_quantity, signed_packets, stock_label, whole_packets};
    use std::num::NonZeroU64;

    fn pack(size: u64) -> NonZeroU64 {
        NonZeroU64::new(size).unwrap()
    }

    #[test]
    fn whole_quantities_keep_indian_grouping() {
        for (whole, expected) in [
            (0, "0"),
            (999, "999"),
            (1_000, "1,000"),
            (99_999, "99,999"),
            (100_000, "1,00,000"),
            (1_000_000, "10,00,000"),
        ] {
            assert_eq!(indian_digits(whole), expected);
        }
        assert_eq!(packet_quantity(12_345_678, pack(1)), "1,23,45,678");
        assert_eq!(stock_label(12_345_678, pack(1)), "1,23,45,678");
        assert_eq!(packet_quantity(u64::MAX, pack(1)), indian_digits(u64::MAX));
    }

    #[test]
    fn packet_reports_round_like_fmt_n_without_trailing_zeroes() {
        for (pieces, size, expected) in [
            (0, 3, "0"),
            (1, 3, "0.33"),
            (2, 3, "0.67"),
            (1, 8, "0.13"),
            (1, 200, "0.01"),
            (201, 200, "1"),
            (3, 2, "1.5"),
            (1_999, 200, "9.99"),
            (24_691_357, 2, "1,23,45,678.5"),
            (147_874_875_111_265_110, 72, "2,05,38,17,70,98,78,682.2"),
            (142_022_082_583_216_542, 78, "1,82,07,95,93,05,54,058.2"),
            (u64::MAX, 2, "92,23,37,20,36,85,47,76,000"),
            (u64::MAX, u64::MAX, "1"),
        ] {
            assert_eq!(packet_quantity(pieces, pack(size)), expected);
        }
    }

    #[test]
    fn stock_labels_show_whole_packets_and_loose_pieces() {
        for (pieces, size, expected) in [
            (0, 10, "0"),
            (3, 10, "0 + 3pc"),
            (93, 10, "9 + 3pc"),
            (100, 10, "10"),
            (123_453, 10, "12,345 + 3pc"),
        ] {
            assert_eq!(stock_label(pieces, pack(size)), expected);
        }
    }

    /// DEC-041, as the HTML's `stockLabel` (`Math.floor`): whole packets below the figure and
    /// the loose pieces above them.
    #[test]
    fn stock_below_zero_rounds_packets_down_as_stock_label() {
        for (pieces, size, expected) in [
            (-1, 1, "-1"),
            (-15, 6, "-3 + 3pc"),
            (-12, 6, "-2"),
            (-3, 6, "-1 + 3pc"),
            (-1, 6, "-1 + 5pc"),
            (-1_234_560, 10, "-1,23,456"),
            (i64::MIN, 1, "-92,23,37,20,36,85,47,75,808"),
        ] {
            assert_eq!(stock_label(pieces, pack(size)), expected);
        }
    }

    #[test]
    fn signed_packets_round_as_fmtn() {
        let pack = |n| NonZeroU64::new(n).unwrap();
        assert_eq!(signed_packets(-15, pack(6)), "-2.5");
        assert_eq!(signed_packets(26, pack(6)), "4.33");
        assert_eq!(signed_packets(11, pack(6)), "1.83");
        // `Math.round` takes a half up: -12.5 hundredths is -12.
        assert_eq!(signed_packets(-1, pack(8)), "-0.12");
        assert_eq!(signed_packets(1, pack(8)), "0.13");
        assert_eq!(signed_packets(150_000, pack(1)), "1,50,000");
        assert_eq!(signed_packets(-3, pack(1)), "-3");
        assert_eq!(signed_packets(-1, pack(1_000)), "0");
        assert_eq!(whole_packets(-150_000), "-1,50,000");
        assert_eq!(whole_packets(2), "2");
    }
}
