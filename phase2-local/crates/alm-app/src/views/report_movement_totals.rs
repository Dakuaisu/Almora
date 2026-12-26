use std::num::NonZeroU32;

use alm_core::confirmation::{ConfirmationError, DailyPieceMovementRow, PacketRatio};

use crate::quantity_display::packet_ratio;

#[derive(Default)]
struct SignedTotal {
    positive: PacketRatio,
    negative: PacketRatio,
}

impl SignedTotal {
    fn add(&mut self, pieces: i64, pack: NonZeroU32) -> Result<(), ConfirmationError> {
        let value = PacketRatio::from_pieces(pieces.unsigned_abs(), pack);
        let target = if pieces < 0 {
            &mut self.negative
        } else {
            &mut self.positive
        };
        *target = target.checked_add(value)?;
        Ok(())
    }

    fn display(&self) -> Result<String, ConfirmationError> {
        match self.positive.cmp(&self.negative) {
            // `fmtN` of a negative total: "-3.5", as the HTML writes it.
            std::cmp::Ordering::Less => Ok(format!(
                "-{}",
                packet_ratio(self.negative.checked_sub(self.positive)?)
            )),
            std::cmp::Ordering::Equal | std::cmp::Ordering::Greater => {
                Ok(packet_ratio(self.positive.checked_sub(self.negative)?))
            }
        }
    }
}

pub(super) fn totals(
    rows: &[DailyPieceMovementRow<'_>],
    register: bool,
) -> Result<[String; 5], ConfirmationError> {
    let mut sums: [SignedTotal; 5] = std::array::from_fn(|_| SignedTotal::default());
    for row in rows {
        let received = if register {
            row.display_received
        } else {
            row.received
        };
        let dispatched = if register {
            row.display_dispatched
        } else {
            row.dispatched
        };
        for (sum, pieces) in sums.iter_mut().zip([
            row.opening,
            received,
            dispatched,
            row.adjustment,
            row.closing,
        ]) {
            sum.add(pieces, row.pack)?;
        }
    }
    let [opening, received, dispatched, adjustment, closing] = sums;
    Ok([
        opening.display()?,
        received.display()?,
        dispatched.display()?,
        adjustment.display()?,
        closing.display()?,
    ])
}
