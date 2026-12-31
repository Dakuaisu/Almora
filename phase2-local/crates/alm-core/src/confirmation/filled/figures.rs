//! The figures of a filled shop that follow from others, worked out again: what each bill's lines
//! come to, cost and took from stock, and each customer's balance.
use std::collections::BTreeMap;
use std::num::NonZeroU32;

use super::FillError;
use crate::confirmation::{ConfirmationFixture, ProposedPayment, RequestId, Review};
use crate::projection::book::{BookSale, OwnerBook};
use crate::{DraftCustomer, Money};

/// The pack each line (ordinary lines, then each crate's contents) was sold in: as the bill
/// froze it, else the pack its pieces are held in.
fn sold_packs(review: &Review, held: &[Option<NonZeroU32>]) -> Option<Vec<NonZeroU32>> {
    let lines = review.draft.lines().len();
    held.iter()
        .enumerate()
        .map(|(index, held)| {
            if index >= lines {
                return review.crate_packs.as_ref()?.get(index - lines).copied();
            }
            match (&review.checkout, &review.line_packs) {
                (Some(terms), _) => terms.lines.get(index).map(|line| line.product.pack),
                (None, Some(packs)) => packs.get(index).copied(),
                (None, None) => *held,
            }
        })
        .collect()
}

/// Each line's pieces and pack as the bill's lots and short pieces hold them, when they are what
/// the line says was sold: a first Pcs/Packet declaration multiplied both alike.
fn held_pieces(sale: &BookSale, review: &Review, book: &OwnerBook) -> Option<Vec<i64>> {
    let crates = review.draft.crate_rows().iter();
    let count =
        review.draft.lines().len() + crates.map(|row| row.components().len()).sum::<usize>();
    let mut lines: Vec<(i64, Option<(u64, NonZeroU32)>)> = vec![(0, None); count];
    let mut add = |line: u64, product: u64, pieces: i64, pack: u32| {
        let entry = lines.get_mut(usize::try_from(line).ok()?)?;
        let of = (product, NonZeroU32::new(pack)?);
        if pieces == 0 || entry.1.is_some_and(|held| held != of) {
            return None;
        }
        *entry = (entry.0.checked_add(pieces)?, Some(of));
        Some(())
    };
    for a in &sale.allocations {
        let lots = &book.products.iter().find(|p| p.id == a.product)?.lots;
        lots.get(usize::try_from(a.lot).ok()?)?;
        add(a.line, a.product, a.piece_qty, a.pack_size)?;
    }
    for s in &sale.shorts {
        add(s.line, s.product, i64::from(s.piece_qty), s.pack_size)?;
    }
    let packs: Vec<_> = lines
        .iter()
        .map(|(_, of)| of.map(|(_, pack)| pack))
        .collect();
    let sold = review
        .piece_demands_with_packs(&sold_packs(review, &packs)?)
        .ok()?;
    lines
        .iter()
        .zip(sold)
        .map(|(&(pieces, of), sold)| {
            let (product, pack) = of?;
            let same = i128::from(pieces) * i128::from(sold.pack().get())
                == i128::from(sold.pieces()) * i128::from(pack.get());
            (same && product == sold.product().value()).then_some(pieces)
        })
        .collect()
}

impl ConfirmationFixture {
    /// Works out what each bill's lines come to and keeps the bill as posted, so its draft posts
    /// no second time.
    pub(super) fn work_out_bills(&mut self, book: &OwnerBook) -> Result<(), FillError> {
        let (mut ledger, mut received) = (0_i64, 0_i64);
        for sale in &book.sales {
            let wrong = || FillError::Bill(sale.invoice);
            let (review, receipt, _) = self
                .current_sales
                .get_mut(&sale.draft)
                .ok_or(FillError::Unreadable)?;
            let amounts = review.amounts().map_err(|_| wrong())?;
            if amounts.total != receipt.total || sale.date.is_none() {
                return Err(wrong());
            }
            let pieces = held_pieces(sale, review, book).ok_or_else(wrong)?;
            if self.catalog.cost_of_lines(sale.draft, &pieces) != sale.cost.map(Money::minor_units)
            {
                return Err(wrong());
            }
            let total = receipt.total.minor_units();
            let paid = match review.payment {
                ProposedPayment::Named(paid) | ProposedPayment::WalkIn(paid) => Some(paid),
                ProposedPayment::Legacy => None,
            };
            receipt.quantity = amounts.packets;
            receipt.received = paid;
            receipt.due = paid
                .map(|paid| total.checked_sub(paid.minor_units()).ok_or_else(wrong))
                .transpose()?
                .map(Money::from_minor_units);
            if !sale.cancelled {
                ledger = ledger.checked_add(total).ok_or_else(wrong)?;
                received = received
                    .checked_add(paid.map_or(0, Money::minor_units))
                    .ok_or_else(wrong)?;
            }
            self.posted
                .insert(sale.draft, RequestId::for_draft(sale.draft));
        }
        self.ledger = ledger;
        self.received_ledger = received;
        Ok(())
    }

    /// Each customer's balance: the opening, what live bills left unpaid, less the payments.
    pub(super) fn work_out_balances(&mut self, book: &OwnerBook) -> Result<(), FillError> {
        let mut balances: BTreeMap<String, i64> = book
            .customers
            .iter()
            .filter(|customer| customer.balance.is_some())
            .map(|customer| {
                let opening = customer
                    .opening
                    .map_or(0, |(amount, _)| amount.minor_units());
                (customer.id.clone(), opening)
            })
            .collect();
        let mut add = |id: &str, amount: i64| {
            let balance = (balances.get_mut(id)).ok_or(FillError::Unknown("a customer"))?;
            *balance = balance.checked_add(amount).ok_or(FillError::Unreadable)?;
            Ok(())
        };
        for sale in book.sales.iter().filter(|sale| !sale.cancelled) {
            let Some((review, receipt, _)) = self.current_sales.get(&sale.draft) else {
                continue;
            };
            if let (DraftCustomer::Selected { id, .. }, Some(due)) =
                (review.draft.customer(), receipt.due)
            {
                add(id.value(), due.minor_units())?;
            }
        }
        for receipt in &book.receipts {
            let amount = receipt.amount.minor_units();
            add(
                &receipt.customer,
                amount.checked_neg().ok_or(FillError::Unreadable)?,
            )?;
        }
        self.customer_balances = balances;
        Ok(())
    }
}
