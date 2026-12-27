//! L11-02, traced to `ALM_Business_Manager.html` `adjustStock` (8184–8264) and `stockOf`
//! (1129–1148). Legacy counts accept finite signed/fractional values, round the delta to
//! hundredths, and use a modal snapshot of stock. This fixture counts exact pieces, signed as
//! the HTML's (DEC-041: stock may be below zero), and optionally checks the reviewed stock and
//! pack size. Fridge is display-only in both paths. The local FIFO layer for an increase is not
//! a receipt or transfer and makes no claim about legacy valuation; it covers the product's
//! shortage first.

use std::cmp::Ordering;

use super::{Catalog, ConfirmationError, Lot};
use crate::confirmation::ConfirmationFixture;
use crate::{BillDate, ProductId, Role};

/// The largest counted stock either way, in pieces (it and the change must fit the lots).
const COUNT_LIMIT: i64 = u32::MAX as i64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub enum StockCountReason {
    CountCorrection,
    DamageOrLeakage,
    Expired,
    TheftOrUnknown,
    OwnUseOrSample,
    Other,
}

/// Physical count submission. Blank loose pieces leave an unchanged packet count uncounted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PhysicalCountInput<'a> {
    pub product: ProductId,
    pub counted: &'a str,
    pub loose: Option<&'a str>,
    pub on_hand_pieces: Option<i64>,
    pub pack: Option<u32>,
    pub fridge: Option<&'a str>,
    pub date: BillDate,
    pub reason: Option<StockCountReason>,
    pub note: Option<&'a str>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub struct StockCountMovement {
    pub date: BillDate,
    pub from: i64,
    pub to: i64,
    pub delta: i64,
    pub reason: Option<StockCountReason>,
    pub note: Option<String>,
    /// Rises with every count saved, across products (the authority's `stock_counts.id`);
    /// `None` in counts from before it was kept.
    #[cfg_attr(feature = "demo-fixture", serde(default))]
    pub seq: Option<u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PhysicalCount<'a> {
    /// Whole packets, rounded down below zero as `stockLabel` does.
    pub on_hand: i64,
    pub on_hand_pieces: i64,
    pub pack: u32,
    pub fridge: u32,
    pub movements: &'a [StockCountMovement],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PhysicalCountError {
    AccessDenied,
    ProductNotFound,
    InvalidCount,
    InvalidFridgeCount,
    StaleReview,
    MissingLoosePieces,
    InvalidLoosePieces,
    Overflow,
}

#[derive(Clone, Default)]
#[cfg_attr(any(test, feature = "test-support"), derive(Debug, Eq, PartialEq))]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub(super) struct PhysicalCountState {
    pub(super) fridge: u32,
    pub(super) movements: Vec<StockCountMovement>,
    #[cfg_attr(feature = "demo-fixture", serde(default))]
    pub(super) piece_movements: Vec<(i64, i64, u32)>,
    #[cfg_attr(feature = "demo-fixture", serde(default))]
    pub(super) known_piece_movements: Vec<bool>,
}

impl PhysicalCountState {
    pub(super) fn piece_movement(&self, index: usize) -> Option<(i64, i64, u32)> {
        if self.known_piece_movements.get(index) == Some(&false) {
            None
        } else {
            self.piece_movements.get(index).copied()
        }
    }
}

fn require_owner(role: Role) -> Result<(), PhysicalCountError> {
    crate::permissions::require(role, crate::permissions::Capability::CountStock)
        .map_err(|_| PhysicalCountError::AccessDenied)
}

impl ConfirmationFixture {
    /// Reads the current on-hand and fridge counts and the product's correction history.
    ///
    /// # Errors
    /// Denies unauthorized roles before lookup; returns `ProductNotFound` for an unknown product.
    pub fn open_physical_count(
        &self,
        role: Role,
        id: ProductId,
    ) -> Result<PhysicalCount<'_>, PhysicalCountError> {
        require_owner(role)?;
        let product = self
            .catalog
            .products
            .get(&id.value())
            .ok_or(PhysicalCountError::ProductNotFound)?;
        Ok(PhysicalCount {
            on_hand: product.packets(),
            on_hand_pieces: product.stock,
            pack: product.pack.get(),
            fridge: product.physical_count.fridge,
            movements: &product.physical_count.movements,
        })
    }

    /// Saves a physical count against current stock. An equal count can update the fridge
    /// display independently and does not record a movement.
    ///
    /// # Errors
    /// Rejects stale snapshots, invalid quantities, unknown products, and overflow atomically.
    pub fn submit_physical_count(
        &mut self,
        role: Role,
        input: PhysicalCountInput<'_>,
    ) -> Result<(), PhysicalCountError> {
        require_owner(role)?;
        let product = self
            .catalog
            .products
            .get(&input.product.value())
            .ok_or(PhysicalCountError::ProductNotFound)?;
        if input
            .on_hand_pieces
            .is_some_and(|stock| stock != product.stock)
            || input.pack.is_some_and(|pack| pack != product.pack.get())
        {
            return Err(PhysicalCountError::StaleReview);
        }
        let target = input
            .counted
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|target| target.abs() <= COUNT_LIMIT)
            .ok_or(PhysicalCountError::InvalidCount)?;
        let pack = i64::from(product.pack.get());
        let from = product.packets();
        let loose = input.loose.map(str::trim).filter(|value| !value.is_empty());
        let pieces = match loose {
            None if pack > 1 && target == from => product.stock,
            None if pack > 1 => return Err(PhysicalCountError::MissingLoosePieces),
            value => {
                let loose = match value {
                    Some(text) if text.bytes().all(|byte| byte.is_ascii_digit()) => text
                        .parse::<u32>()
                        .map_err(|_| PhysicalCountError::InvalidLoosePieces)?,
                    Some(_) => return Err(PhysicalCountError::InvalidLoosePieces),
                    None => 0,
                };
                target
                    .checked_mul(pack)
                    .and_then(|pieces| pieces.checked_add(i64::from(loose)))
                    .filter(|pieces| pieces.abs() <= COUNT_LIMIT)
                    .ok_or(PhysicalCountError::Overflow)?
            }
        };
        let fridge = input
            .fridge
            .map(|value| value.trim().parse::<u32>())
            .transpose()
            .map_err(|_| PhysicalCountError::InvalidFridgeCount)?;
        if pieces != product.stock {
            let target = pieces.div_euclid(pack);
            let mut history = product.physical_count.piece_movements.clone();
            let mut known = (0..history.len())
                .map(|index| {
                    product
                        .physical_count
                        .known_piece_movements
                        .get(index)
                        .copied()
                        .unwrap_or(true)
                })
                .collect::<Vec<_>>();
            for movement in product.physical_count.movements.iter().skip(history.len()) {
                history.push((
                    movement
                        .from
                        .checked_mul(pack)
                        .ok_or(PhysicalCountError::Overflow)?,
                    movement
                        .to
                        .checked_mul(pack)
                        .ok_or(PhysicalCountError::Overflow)?,
                    product.pack.get(),
                ));
                known.push(false);
            }
            let epoch = self
                .movement_epoch
                .checked_add(1)
                .ok_or(PhysicalCountError::Overflow)?;
            let seq = self
                .catalog
                .products
                .values()
                .flat_map(|p| &p.physical_count.movements)
                .filter_map(|movement| movement.seq)
                .max()
                .unwrap_or(0)
                .checked_add(1)
                .ok_or(PhysicalCountError::Overflow)?;
            let movement = StockCountMovement {
                date: input.date,
                from,
                to: target,
                delta: target - from,
                reason: input.reason,
                note: input
                    .note
                    .map(str::trim)
                    .filter(|note| !note.is_empty())
                    .map(str::to_owned),
                seq: Some(seq),
            };
            history.push((product.stock, pieces, product.pack.get()));
            known.push(true);
            let mut catalog = self.catalog.clone();
            catalog
                .correct_on_hand(input.product, pieces, input.date)
                .map_err(|_| PhysicalCountError::Overflow)?;
            let product = catalog
                .products
                .get_mut(&input.product.value())
                .ok_or(PhysicalCountError::ProductNotFound)?;
            product.physical_count.movements.push(movement);
            product.physical_count.piece_movements = history;
            product.physical_count.known_piece_movements = known;
            self.catalog = catalog;
            self.movement_epoch = epoch;
        }
        if let Some(fridge) = fridge {
            self.catalog
                .products
                .get_mut(&input.product.value())
                .ok_or(PhysicalCountError::ProductNotFound)?
                .physical_count
                .fridge = fridge;
        }
        Ok(())
    }
}

impl Catalog {
    /// Sets the product's stock to `target` pieces. A rise is a new lot that covers the shortage
    /// first, at the shortage's cost that day (DEC-042); a fall takes the oldest lots, and what
    /// they do not hold is the count's own shortage (DEC-041).
    fn correct_on_hand(
        &mut self,
        id: ProductId,
        target: i64,
        date: BillDate,
    ) -> Result<(), ConfirmationError> {
        let product = self
            .products
            .get_mut(&id.value())
            .ok_or(ConfirmationError::InvalidDraft)?;
        match target.cmp(&product.stock) {
            Ordering::Greater => {
                let added = u32::try_from(target - product.stock)
                    .map_err(|_| ConfirmationError::Overflow)?;
                let unit_cost = product.short_unit();
                product.lots.push(Lot {
                    remaining: added,
                    pack: product.pack,
                    unit_cost: Some(unit_cost),
                    date: Some(date),
                    first: Some(added),
                    source: Some(super::LotSource::Count),
                });
                product.stock = target;
                self.settle(id.value())
            }
            Ordering::Less => {
                let mut remaining = product.stock.abs_diff(target);
                // Keep exhausted slots in place: past sales refer to lot indices.
                for index in product.fifo_lot_indices() {
                    let lot = &mut product.lots[index];
                    let taken = lot
                        .remaining
                        .min(u32::try_from(remaining).unwrap_or(u32::MAX));
                    lot.remaining -= taken;
                    remaining -= u64::from(taken);
                    if remaining == 0 {
                        break;
                    }
                }
                product.count_short = u32::try_from(u64::from(product.count_short) + remaining)
                    .map_err(|_| ConfirmationError::Overflow)?;
                product.stock = target;
                Ok(())
            }
            Ordering::Equal => Ok(()),
        }
    }
}
