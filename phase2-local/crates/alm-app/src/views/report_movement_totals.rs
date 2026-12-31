use alm_core::confirmation::{ConfirmationError, DailyPieceMovementRow, PacketRatio};

use crate::quantity_display::packet_ratio;

pub(super) fn totals(
    rows: &[DailyPieceMovementRow<'_>],
    register: bool,
) -> Result<[String; 5], ConfirmationError> {
    let mut sums = [PacketRatio::ZERO; 5];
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
            *sum = sum.checked_add(PacketRatio::from_pieces(pieces, row.pack))?;
        }
    }
    Ok(sums.map(packet_ratio))
}
