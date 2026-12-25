use super::{InvalidStoredText, ProposedPayment, Review, decode_undated};
use crate::confirmation::{PaymentMode, posting};

/// `8|` (Online) or `13|` (Credit) before a dated named review, or `8|` before a walk-in's
/// `7|` (DEC-040: a walk-in may pay online, never on Credit).
pub(super) fn decode(snapshot: &str, mode: PaymentMode) -> Result<Review, InvalidStoredText> {
    let invalid = || InvalidStoredText;
    let mut review = match snapshot.strip_prefix("7|") {
        Some(walk_in) if mode == PaymentMode::Online => super::cash_snapshot::decode(walk_in)?,
        _ => {
            let dated = snapshot.strip_prefix("6|").ok_or_else(invalid)?;
            let review = decode_dated(dated)?;
            if !matches!(review.payment, ProposedPayment::Named(_)) {
                return Err(invalid());
            }
            review
        }
    };
    posting::validate_bill(&review.draft).map_err(|_| invalid())?;
    review.payment_mode = mode;
    Ok(review)
}

pub(super) fn decode_dated(dated: &str) -> Result<Review, InvalidStoredText> {
    let (date, payload) = dated.split_once('|').ok_or(InvalidStoredText)?;
    let date = date.parse().map_err(|_| InvalidStoredText)?;
    let mut review = decode_undated(payload)?;
    review.draft = review.draft.with_bill_date(Some(date));
    Ok(review)
}
