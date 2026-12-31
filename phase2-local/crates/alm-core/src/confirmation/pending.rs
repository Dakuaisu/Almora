use std::fmt;
use std::num::NonZeroU32;

use super::{ProposedPayment, RequestId, Review};
use crate::{
    DraftCustomer, DraftCustomerId, DraftId, DraftLine, DraftStore, DraftStoreFailure,
    InvalidStoredText, Money, ProductId, ProvisionalDraft, Quantity, Role, SalesSession,
};

/// Local precondition, authorization or persistence failure, not an authority outcome.
#[derive(Debug)]
pub enum PendingError {
    AccessDenied,
    ActiveDraftMismatch,
    DurableStoreRequired,
    NotFound,
    Storage(DraftStoreFailure),
    /// The stored approval text does not decode.
    InvalidSnapshot,
}

impl fmt::Display for PendingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AccessDenied => f.write_str("Owner access required"),
            Self::ActiveDraftMismatch => f.write_str("approved draft is not the active snapshot"),
            Self::DurableStoreRequired => f.write_str("SQLite store required"),
            Self::NotFound => f.write_str("pending approval not found"),
            Self::Storage(error) => write!(f, "pending approval storage: {error}"),
            Self::InvalidSnapshot => write!(f, "pending approval storage: {InvalidStoredText}"),
        }
    }
}

impl std::error::Error for PendingError {}

impl From<DraftStoreFailure> for PendingError {
    fn from(value: DraftStoreFailure) -> Self {
        Self::Storage(value)
    }
}

impl From<InvalidStoredText> for PendingError {
    fn from(_: InvalidStoredText) -> Self {
        Self::InvalidSnapshot
    }
}

impl SalesSession<'_> {
    /// Commits the immutable approval before invoking the sender. Duplicate IDs fail.
    /// Pending approvals are retained after a response; no receipt is stored.
    ///
    /// # Errors
    /// Denies Manager and fails without calling the sender if persistence fails.
    pub fn confirm_pending<T>(
        &mut self,
        id: RequestId,
        review: &Review,
        send: impl FnOnce(RequestId, &Review) -> T,
    ) -> Result<T, PendingError> {
        if self.role != Role::Owner {
            return Err(PendingError::AccessDenied);
        }
        let DraftStore::Durable(store) = &mut self.sales.drafts else {
            return Err(PendingError::DurableStoreRequired);
        };
        store.save_pending(&id.0.to_string(), &encode(review))?;
        Ok(send(id, review))
    }

    /// Explicitly sends the original stored approval; opening a store never sends.
    ///
    /// # Errors
    /// Denies Manager, missing approvals, and invalid or unavailable storage.
    pub fn retry_pending<T>(
        &self,
        id: RequestId,
        send: impl FnOnce(RequestId, &Review) -> T,
    ) -> Result<T, PendingError> {
        if self.role != Role::Owner {
            return Err(PendingError::AccessDenied);
        }
        let DraftStore::Durable(store) = &self.sales.drafts else {
            return Err(PendingError::DurableStoreRequired);
        };
        let snapshot = store
            .load_pending(&id.0.to_string())?
            .ok_or(PendingError::NotFound)?;
        let review = decode(&snapshot)?;
        Ok(send(id, &review))
    }
}

mod cash_snapshot;
mod checkout_snapshot;
mod crate_snapshot;
mod online_snapshot;

fn hex(text: &str) -> String {
    use std::fmt::Write;
    let mut result = String::new();
    for byte in text.bytes() {
        let _ = write!(result, "{byte:02X}");
    }
    result
}

fn unhex(text: &str) -> Result<String, InvalidStoredText> {
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return Err(InvalidStoredText);
    }
    let mut result = Vec::new();
    for pair in bytes.as_chunks::<2>().0 {
        let digits = std::str::from_utf8(pair).map_err(|_| InvalidStoredText)?;
        result.push(u8::from_str_radix(digits, 16).map_err(|_| InvalidStoredText)?);
    }
    String::from_utf8(result).map_err(|_| InvalidStoredText)
}

fn encode_customer(customer: &DraftCustomer) -> String {
    match customer {
        DraftCustomer::Unassigned => "0,,".to_owned(),
        DraftCustomer::Typed(name) => format!("1,,{}", hex(name)),
        DraftCustomer::Selected { id, name } => format!("2,{},{}", hex(id.value()), hex(name)),
    }
}

fn decode_customer(customer: &str) -> Result<DraftCustomer, InvalidStoredText> {
    let parts: Vec<_> = customer.split(',').collect();
    Ok(match parts.as_slice() {
        ["0", "", ""] => DraftCustomer::Unassigned,
        ["1", "", name] => DraftCustomer::Typed(unhex(name)?),
        ["2", id, name] => DraftCustomer::Selected {
            id: DraftCustomerId::new(unhex(id)?),
            name: unhex(name)?,
        },
        _ => return Err(InvalidStoredText),
    })
}

pub fn encode(review: &Review) -> String {
    let encoded = encode_unloaded(review);
    let encoded = match review.draft.loading_rate().minor_units() {
        0 => encoded,
        rate => format!("9|{rate}|{encoded}"),
    };
    match line_terms(review) {
        None => encoded,
        Some(terms) => format!("12|{terms}|{encoded}"),
    }
}

/// DEC-039: each ordinary line's unit, frozen pack and typed rate (`c|p:pack|-:rate|-`, `;`
/// between lines); `None` when every line is a Packet line at the current price, so earlier
/// snapshots are unchanged.
fn line_terms(review: &Review) -> Option<String> {
    let lines = review.draft.lines();
    if review.line_packs.is_none() && !lines.iter().any(|line| line.has_terms()) {
        return None;
    }
    Some(
        lines
            .iter()
            .enumerate()
            .map(|(index, line)| {
                format!(
                    "{}:{}:{}",
                    match line.unit() {
                        crate::SaleUnit::Case => "c",
                        crate::SaleUnit::Piece => "p",
                    },
                    review
                        .line_packs
                        .as_ref()
                        .and_then(|packs| packs.get(index))
                        .map_or_else(|| "-".to_owned(), ToString::to_string),
                    line.rate()
                        .map_or_else(|| "-".to_owned(), |rate| rate.minor_units().to_string())
                )
            })
            .collect::<Vec<_>>()
            .join(";"),
    )
}

fn apply_line_terms(mut review: Review, terms: &str) -> Result<Review, InvalidStoredText> {
    let parts: Vec<_> = terms.split(';').collect();
    if parts.len() != review.draft.lines().len() {
        return Err(InvalidStoredText);
    }
    let mut packs = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        let [unit, pack, rate] = part.split(':').collect::<Vec<_>>()[..] else {
            return Err(InvalidStoredText);
        };
        let unit = match unit {
            "c" => crate::SaleUnit::Case,
            "p" => crate::SaleUnit::Piece,
            _ => return Err(InvalidStoredText),
        };
        if pack != "-" {
            packs.push(pack.parse::<NonZeroU32>().map_err(|_| InvalidStoredText)?);
        }
        let rate = match rate {
            "-" => None,
            text => Some(Money::from_minor_units(
                text.parse::<i64>()
                    .ok()
                    .filter(|r| *r >= 0)
                    .ok_or(InvalidStoredText)?,
            )),
        };
        let number = std::num::NonZeroUsize::new(index + 1).ok_or(InvalidStoredText)?;
        let line = review.draft.lines()[index].with_unit(unit).with_rate(rate);
        review.draft.replace_line(number, line);
    }
    review.line_packs = match packs.len() {
        0 => None,
        n if n == parts.len() => Some(packs),
        _ => return Err(InvalidStoredText),
    };
    if review.draft.has_piece_lines() && review.line_packs.is_none() {
        return Err(InvalidStoredText);
    }
    Ok(review)
}

fn encode_unloaded(review: &Review) -> String {
    let payload = encode_undated(review);
    let dated = match review.draft.bill_date() {
        Some(date) => format!("6|{date}|{payload}"),
        None => payload,
    };
    let encoded = match review.payment {
        ProposedPayment::WalkIn(received) => format!("7|{}|{dated}", received.minor_units()),
        ProposedPayment::Legacy | ProposedPayment::Named(_) => dated,
    };
    match review.payment_mode {
        super::PaymentMode::Cash => encoded,
        super::PaymentMode::Online => format!("8|{encoded}"),
        super::PaymentMode::Credit => format!("13|{encoded}"),
    }
}

fn encode_undated(review: &Review) -> String {
    if let Some(snapshot) = crate_snapshot::encode(review) {
        return snapshot;
    }
    if let Some(snapshot) = crate_snapshot::encode_mixed(review, encode_undated) {
        return snapshot;
    }
    let customer = encode_customer(review.draft.customer());
    let lines = review
        .draft
        .lines()
        .iter()
        .map(|line| format!("{},{}", line.product_id().value(), line.quantity()))
        .collect::<Vec<_>>()
        .join(";");
    let prices = review
        .prices
        .iter()
        .map(|price| price.minor_units().to_string())
        .collect::<Vec<_>>()
        .join(",");
    let base = format!(
        "2|{}|{}|{}|{}|{}|{}",
        review.draft.id(),
        review.draft_revision,
        review.terms_revision,
        prices,
        customer,
        lines
    );
    let base = match review.payment {
        ProposedPayment::Legacy | ProposedPayment::WalkIn(_) => base,
        ProposedPayment::Named(amount) => format!("3{}|{}", &base[1..], amount.minor_units()),
    };
    match &review.checkout {
        None => base,
        Some(terms) => checkout_snapshot::encode(&base, terms, review),
    }
}

pub fn decode(snapshot: &str) -> Result<Review, InvalidStoredText> {
    let review = parse_review(snapshot)?;
    if !matches!(review.payment, ProposedPayment::Legacy) {
        let total = review
            .amounts()
            .map_err(|_| InvalidStoredText)?
            .total
            .minor_units();
        super::payment::stage(&review, total, &std::collections::BTreeMap::new())
            .map_err(|_| InvalidStoredText)?;
    }
    Ok(review)
}

fn parse_review(snapshot: &str) -> Result<Review, InvalidStoredText> {
    if let Some(termed) = snapshot.strip_prefix("12|") {
        let (terms, rest) = termed.split_once('|').ok_or(InvalidStoredText)?;
        if rest.starts_with("12|") {
            return Err(InvalidStoredText);
        }
        return apply_line_terms(parse_review(rest)?, terms);
    }
    if let Some(loaded) = snapshot.strip_prefix("9|") {
        let (rate, rest) = loaded.split_once('|').ok_or(InvalidStoredText)?;
        let rate: i64 = rate.parse().map_err(|_| InvalidStoredText)?;
        if rate <= 0 || rest.starts_with("9|") {
            return Err(InvalidStoredText);
        }
        let mut review = parse_review(rest)?;
        review.draft = review
            .draft
            .with_loading_rate(Money::from_minor_units(rate));
        return Ok(review);
    }
    if let Some(payload) = snapshot.strip_prefix("8|") {
        return online_snapshot::decode(payload, super::PaymentMode::Online);
    }
    if let Some(payload) = snapshot.strip_prefix("13|") {
        return online_snapshot::decode(payload, super::PaymentMode::Credit);
    }
    if let Some(cash) = snapshot.strip_prefix("7|") {
        return cash_snapshot::decode(cash);
    }
    let Some(dated) = snapshot.strip_prefix("6|") else {
        return decode_undated(snapshot);
    };
    online_snapshot::decode_dated(dated)
}

fn decode_undated(snapshot: &str) -> Result<Review, InvalidStoredText> {
    decode_payload(snapshot, false)
}

fn decode_payload(snapshot: &str, crate_only: bool) -> Result<Review, InvalidStoredText> {
    let invalid = || InvalidStoredText;
    if snapshot.starts_with("4|") || snapshot.starts_with("11|") {
        return checkout_snapshot::decode(snapshot);
    }
    if snapshot.starts_with("5|") {
        return crate_snapshot::decode(snapshot);
    }
    if let Some(mixed) = snapshot.strip_prefix("10|") {
        if crate_only {
            return Err(invalid());
        }
        return crate_snapshot::decode_mixed(mixed, |ordinary| decode_payload(ordinary, true));
    }
    let mut fields: Vec<_> = snapshot.split('|').collect();
    let payment = if fields.first() == Some(&"3") {
        let value = fields
            .pop()
            .ok_or_else(invalid)?
            .parse()
            .map_err(|_| invalid())?;
        ProposedPayment::Named(Money::from_minor_units(value))
    } else {
        ProposedPayment::Legacy
    };
    let [
        version,
        id,
        draft_revision,
        terms_revision,
        price,
        customer,
        lines,
    ] = fields.as_slice()
    else {
        return Err(invalid());
    };
    if *version != "1" && *version != "2" && *version != "3" {
        return Err(invalid());
    }
    let customer = decode_customer(customer)?;
    let mut decoded = Vec::new();
    if !lines.is_empty() {
        for line in lines.split(';') {
            let (product, quantity) = line.split_once(',').ok_or_else(invalid)?;
            decoded.push(DraftLine::new(
                ProductId::new(product.parse().map_err(|_| invalid())?),
                quantity
                    .parse::<Quantity>()
                    .ok()
                    .and_then(Quantity::positive)
                    .ok_or_else(invalid)?,
            ));
        }
    }
    let prices = if *version == "1" {
        let value = Money::from_minor_units(price.parse().map_err(|_| invalid())?);
        vec![value; decoded.len()]
    } else if price.is_empty() && decoded.is_empty() && crate_only {
        Vec::new()
    } else {
        price
            .split(',')
            .map(|value| {
                value
                    .parse()
                    .map(Money::from_minor_units)
                    .map_err(|_| invalid())
            })
            .collect::<Result<Vec<_>, _>>()?
    };
    if (decoded.is_empty() && !crate_only)
        || prices.len() != decoded.len()
        || prices.iter().any(|price| price.minor_units() < 0)
    {
        return Err(invalid());
    }
    Ok(Review {
        draft: ProvisionalDraft::new(DraftId::parse(id).map_err(|_| invalid())?, decoded)
            .with_customer(customer),
        draft_revision: draft_revision.parse().map_err(|_| invalid())?,
        terms_revision: terms_revision.parse().map_err(|_| invalid())?,
        prices,
        payment,
        payment_mode: super::PaymentMode::Cash,
        checkout: None,
        crate_packs: None,
        line_packs: None,
    })
}

#[cfg(test)]
mod tests;
