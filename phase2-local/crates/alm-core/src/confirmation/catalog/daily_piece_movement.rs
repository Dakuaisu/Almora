use std::collections::BTreeMap;
use std::num::NonZeroU32;

use crate::confirmation::ConfirmationFixture;
use crate::confirmation::purchase_orders::ReceiptInventory;
use crate::{BillDate, ProductId, Role};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DailyPieceMovementRow<'a> {
    pub product: ProductId,
    pub item: Option<&'a str>,
    pub pack: NonZeroU32,
    pub opening: i64,
    pub received: i64,
    pub dispatched: i64,
    pub adjustment: i64,
    pub display_received: i64,
    pub display_dispatched: i64,
    pub closing: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PieceMovementError {
    AccessDenied,
    InvalidRange,
    MissingSaleDate,
    MissingSaleSnapshot,
    MissingReceiptSnapshot,
    MissingCountSnapshot,
    MissingOpeningPack,
    Overflow,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MovementRange {
    start: BillDate,
    end: BillDate,
}

impl MovementRange {
    pub fn new(start: BillDate, end: BillDate) -> Result<Self, PieceMovementError> {
        if start.parts() > end.parts() {
            return Err(PieceMovementError::InvalidRange);
        }
        Ok(Self { start, end })
    }
}

#[derive(Default)]
struct Movement {
    received: i64,
    dispatched: i64,
    adjustment: i64,
}

#[derive(Default)]
struct Periods {
    before: Movement,
    on: Movement,
}

enum Kind {
    Receipt,
    Dispatch,
    Adjustment,
}

fn record(
    totals: &mut BTreeMap<u64, Periods>,
    range: MovementRange,
    event: (u64, BillDate, Kind, i64),
) -> Result<(), PieceMovementError> {
    let (product, date, kind, amount) = event;
    let periods = totals.entry(product).or_default();
    let movement = if date.parts() < range.start.parts() {
        &mut periods.before
    } else if date.parts() <= range.end.parts() {
        &mut periods.on
    } else {
        return Ok(());
    };
    let field = match kind {
        Kind::Receipt => &mut movement.received,
        Kind::Dispatch => &mut movement.dispatched,
        Kind::Adjustment => &mut movement.adjustment,
    };
    *field = field
        .checked_add(amount)
        .ok_or(PieceMovementError::Overflow)?;
    Ok(())
}

impl ConfirmationFixture {
    /// Dated billing movements in actual pieces; `pack` is the current display basis.
    pub fn open_daily_piece_movement_register(
        &self,
        role: Role,
        day: BillDate,
    ) -> Result<Vec<DailyPieceMovementRow<'_>>, PieceMovementError> {
        self.open_piece_movement_range(
            role,
            MovementRange {
                start: day,
                end: day,
            },
        )
    }

    /// Inclusive period movements in pieces, using the same frozen events as the daily register.
    pub fn open_piece_movement_range(
        &self,
        role: Role,
        range: MovementRange,
    ) -> Result<Vec<DailyPieceMovementRow<'_>>, PieceMovementError> {
        if role != Role::Owner {
            return Err(PieceMovementError::AccessDenied);
        }
        let mut totals = BTreeMap::new();
        for line in self.purchases.receipt_lines() {
            for (index, receipt) in line.receipts().iter().enumerate() {
                if receipt.date.parts() > range.end.parts() {
                    continue;
                }
                let (product, pack) = match line
                    .receipt_inventory(index)
                    .ok_or(PieceMovementError::MissingReceiptSnapshot)?
                {
                    ReceiptInventory::Unmatched => continue,
                    ReceiptInventory::Applied(product, pack) => (product, pack),
                };
                if !self.catalog.products.contains_key(&product.value()) {
                    continue;
                }
                let pieces = receipt
                    .quantity
                    .pieces(pack)
                    .and_then(|pieces| i64::try_from(pieces).ok())
                    .ok_or(PieceMovementError::Overflow)?;
                record(
                    &mut totals,
                    range,
                    (product.value(), receipt.date, Kind::Receipt, pieces),
                )?;
            }
        }
        for (&sale, (review, _, _)) in &self.current_sales {
            if self
                .lifecycle
                .get(&sale)
                .is_some_and(|(cancelled, _)| *cancelled)
            {
                continue;
            }
            let date = review
                .draft
                .bill_date()
                .ok_or(PieceMovementError::MissingSaleDate)?;
            if date.parts() > range.end.parts() {
                continue;
            }
            let count = review.draft.lines().len()
                + review
                    .draft
                    .crate_rows()
                    .iter()
                    .map(|row| row.components().len())
                    .sum::<usize>();
            self.catalog
                .sale_packs(sale, count)
                .map_err(|_| PieceMovementError::MissingSaleSnapshot)?;
            let keys = (sale, 0, 0, 0)..=(sale, usize::MAX, u64::MAX, usize::MAX);
            let lots = self
                .catalog
                .allocations
                .records
                .range(keys)
                .map(|(&(_, _, product, _), &(pieces, _))| (product, pieces));
            let short = self
                .catalog
                .sale_shorts(sale)
                .into_iter()
                .map(|((_, _, product), short)| (product, short.pieces));
            for (product, pieces) in lots.chain(short) {
                record(
                    &mut totals,
                    range,
                    (product, date, Kind::Dispatch, i64::from(pieces)),
                )?;
            }
        }
        let mut rows = Vec::new();
        for (&id, product) in &self.catalog.products {
            for (index, movement) in product.physical_count.movements.iter().enumerate() {
                if movement.date.parts() > range.end.parts() {
                    continue;
                }
                let (from, to, _) = product
                    .physical_count
                    .piece_movement(index)
                    .ok_or(PieceMovementError::MissingCountSnapshot)?;
                record(
                    &mut totals,
                    range,
                    (id, movement.date, Kind::Adjustment, to - from),
                )?;
            }
            let initial_pack = if product.seeded_opening == 0 {
                1
            } else {
                product
                    .lots
                    .first()
                    .ok_or(PieceMovementError::MissingOpeningPack)?
                    .pack
                    .get()
            };
            let initial =
                i64::try_from(u64::from(product.seeded_opening) * u64::from(initial_pack))
                    .map_err(|_| PieceMovementError::Overflow)?;
            let Periods { before, on } = totals.remove(&id).unwrap_or_default();
            let opening = initial
                .checked_add(before.received)
                .and_then(|n| n.checked_sub(before.dispatched))
                .and_then(|n| n.checked_add(before.adjustment))
                .ok_or(PieceMovementError::Overflow)?;
            let display_received = on
                .received
                .checked_add(on.adjustment.max(0))
                .ok_or(PieceMovementError::Overflow)?;
            let display_dispatched = on
                .dispatched
                .checked_sub(on.adjustment.min(0))
                .ok_or(PieceMovementError::Overflow)?;
            let closing = opening
                .checked_add(display_received)
                .and_then(|n| n.checked_sub(display_dispatched))
                .ok_or(PieceMovementError::Overflow)?;
            if opening == 0 && display_received == 0 && display_dispatched == 0 {
                continue;
            }
            rows.push(DailyPieceMovementRow {
                product: ProductId::new(id),
                item: product.item_name(),
                pack: product.pack,
                opening,
                received: on.received,
                dispatched: on.dispatched,
                adjustment: on.adjustment,
                display_received,
                display_dispatched,
                closing,
            });
        }
        Ok(rows)
    }
}
