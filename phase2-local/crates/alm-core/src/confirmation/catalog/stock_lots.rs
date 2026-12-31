use std::num::NonZeroU32;

use crate::confirmation::ConfirmationFixture;
use crate::{BillDate, Money, ProductId, Role};

/// One active FIFO layer. The catalog does not retain original quantities or source references.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StockLotRow {
    /// Undated layers have no receipt date.
    pub date: Option<BillDate>,
    pub remaining: NonZeroU32,
    pub unit_cost: Option<Money>,
    /// Remaining quantity times unit cost, or `None` if the cost is unknown.
    pub value: Option<Money>,
}

/// Read-only snapshot of stock on hand and active lot values for a product.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StockLots {
    /// Catalog on-hand whole packets, independent of valuation (below zero when short).
    pub on_hand: i64,
    /// FIFO order: undated layers first, then oldest date first, with stored order on ties.
    pub rows: Vec<StockLotRow>,
    /// Sum of active lot values; `None` if any active cost is unknown. Empty stock is worth zero.
    pub total_value: Option<Money>,
}

/// Where an active lot came from and what was first put in it (`lotsFor`, `lotsMapAll`
/// L1185-1237); `None` for what a lot from before them does not hold.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StockLotOrigin {
    pub bought: Option<super::StockQuantity>,
    /// "Opening stock", "PO-003 · Supplier", "Stock count" or "Returned goods".
    pub from: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StockLotsError {
    AccessDenied,
    ProductNotFound,
    Overflow,
}

impl ConfirmationFixture {
    /// Exact remaining quantities in the same FIFO order as `open_stock_lots`.
    pub fn stock_lot_quantities(
        &self,
        role: Role,
        id: ProductId,
    ) -> Result<Vec<super::StockQuantity>, StockLotsError> {
        if role != Role::Owner {
            return Err(StockLotsError::AccessDenied);
        }
        let product = self
            .catalog
            .products
            .get(&id.value())
            .ok_or(StockLotsError::ProductNotFound)?;
        Ok(product
            .fifo_lot_indices()
            .into_iter()
            .filter_map(|index| {
                let lot = &product.lots[index];
                (lot.remaining > 0).then_some(super::StockQuantity {
                    pieces: i64::from(lot.remaining),
                    pack: lot.pack,
                })
            })
            .collect())
    }

    /// Each active lot's origin, in the same FIFO order as `open_stock_lots`.
    ///
    /// # Errors
    /// Denies a Manager; rejects a missing product.
    pub fn stock_lot_origins(
        &self,
        role: Role,
        id: ProductId,
    ) -> Result<Vec<StockLotOrigin>, StockLotsError> {
        if role != Role::Owner {
            return Err(StockLotsError::AccessDenied);
        }
        let product = self
            .catalog
            .products
            .get(&id.value())
            .ok_or(StockLotsError::ProductNotFound)?;
        Ok(product
            .fifo_lot_indices()
            .into_iter()
            .map(|index| &product.lots[index])
            .filter(|lot| lot.remaining > 0)
            .map(|lot| StockLotOrigin {
                bought: lot.first.map(|pieces| super::StockQuantity {
                    pieces: i64::from(pieces),
                    pack: lot.pack,
                }),
                from: lot.source.and_then(|source| match source {
                    super::LotSource::Opening => Some("Opening stock".to_owned()),
                    super::LotSource::Count => Some("Stock count".to_owned()),
                    super::LotSource::Return => Some("Returned goods".to_owned()),
                    super::LotSource::Receipt { order, .. } => self.purchases.order_name(order),
                }),
            })
            .collect())
    }

    /// Opens the synthetic Stock Lots projection without changing the fixture.
    ///
    /// # Errors
    /// Denies Manager before checking product existence. For Owner, returns an error if the
    /// product is missing or a known lot value or sum of known values overflows.
    pub fn open_stock_lots(&self, role: Role, id: ProductId) -> Result<StockLots, StockLotsError> {
        match role {
            Role::Owner => (),
            Role::Manager => return Err(StockLotsError::AccessDenied),
        }
        let product = self
            .catalog
            .products
            .get(&id.value())
            .ok_or(StockLotsError::ProductNotFound)?;
        let mut rows = Vec::new();
        let mut total = 0_i64;
        let mut all_costs_known = true;
        for index in product.fifo_lot_indices() {
            let lot = &product.lots[index];
            let Some(pieces) = NonZeroU32::new(lot.remaining) else {
                continue;
            };
            let remaining = NonZeroU32::new(pieces.get().div_ceil(lot.pack.get()))
                .ok_or(StockLotsError::Overflow)?;
            let value = match lot.unit_cost {
                Some(cost) => {
                    let numerator = i128::from(cost) * i128::from(pieces.get());
                    let value = i64::try_from(
                        (numerator + i128::from(lot.pack.get()) / 2) / i128::from(lot.pack.get()),
                    )
                    .map_err(|_| StockLotsError::Overflow)?;
                    total = total.checked_add(value).ok_or(StockLotsError::Overflow)?;
                    Some(Money::from_minor_units(value))
                }
                None => {
                    all_costs_known = false;
                    None
                }
            };
            rows.push(StockLotRow {
                date: lot.date,
                remaining,
                unit_cost: lot.unit_cost.map(Money::from_minor_units),
                value,
            });
        }
        Ok(StockLots {
            on_hand: product.packets(),
            rows,
            total_value: all_costs_known.then_some(Money::from_minor_units(total)),
        })
    }
}
