use std::collections::BTreeMap;
use std::num::NonZeroU32;

use super::{ConfirmationError, DraftId, Money, ProductId, ProvisionalDraft, Review};

mod bill_edit;
mod book;
mod cancellation;
mod daily_movement;
mod daily_piece_movement;
mod edit;
mod line_edit;
mod physical_count;
mod piece_accounting;
#[cfg(feature = "demo-fixture")]
use piece_accounting::default_pack;
mod receiving;

mod order_delete;
mod pricing;
mod product_costs;
mod product_delete;
mod product_entry;
mod product_list;
mod reorder;
mod returns;
mod shortage;
mod stock_counts;
mod stock_list;
mod stock_lots;

#[cfg(test)]
mod lot_layer_replay;

pub(super) use bill_edit::{EditedBill, EditedDemand};
pub use daily_movement::{DailyMovementError, DailyMovementRow};
pub use daily_piece_movement::{DailyPieceMovementRow, MovementRange, PieceMovementError};
use physical_count::PhysicalCountState;
pub use physical_count::{
    PhysicalCount, PhysicalCountError, PhysicalCountInput, StockCountMovement, StockCountReason,
};
pub use piece_accounting::StockQuantity;
pub use pricing::{ProductPriceInput, ProductPricing};
pub use product_costs::{ProductCosts, parse_percent, percent_text};
use product_entry::ProductDetails;
pub use product_entry::{
    MRP_INVALID, PACKET_QUANTITY_INVALID, PACKET_QUANTITY_WITH_STOCK, ProductEntry,
    ProductEntryError, ProductLabel, ProductTaxOverrides, ResolvedProductTax,
};
pub use product_list::{PriceField, ProductList, ProductListRow, ProductText};
pub use reorder::{ReorderError, ReorderRow, ReorderStatus};
pub use stock_counts::StockCounts;
pub use stock_list::{StockList, StockListRow, StockStatus};
pub use stock_lots::{StockLotOrigin, StockLotRow, StockLots, StockLotsError};

/// Where a lot came from (DEC-042): the opening stock, a purchase order's receipt (the order, its
/// line and that line's receipt, each counted from 0), a stock count that found more, or goods a
/// customer returned (DEC-044).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub enum LotSource {
    Opening,
    Receipt { order: u64, line: u32, receipt: u32 },
    Count,
    Return,
}

#[derive(Clone)]
#[cfg_attr(any(test, feature = "test-support"), derive(Debug, Eq, PartialEq))]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
struct Product {
    /// Pieces on hand: what the lots hold less what was sold or counted beyond them (DEC-041).
    /// Below zero, the lots are empty; above zero, nothing is short.
    stock: i64,
    #[cfg_attr(feature = "demo-fixture", serde(default = "default_pack"))]
    pack: NonZeroU32,
    seeded_opening: u32,
    pricing: ProductPricing,
    details: Option<ProductDetails>,
    lots: Vec<Lot>,
    physical_count: PhysicalCountState,
    /// Pieces a stock count found missing beyond the lots, owed by no bill; the next receipt
    /// or count covers them first.
    #[cfg_attr(feature = "demo-fixture", serde(default))]
    count_short: u32,
}

impl Product {
    fn item_name(&self) -> Option<&str> {
        self.details.as_ref().map(|details| details.item.as_str())
    }

    fn new(stock: u32, pricing: ProductPricing) -> Self {
        Self {
            stock: i64::from(stock),
            pack: NonZeroU32::MIN,
            seeded_opening: stock,
            pricing,
            details: None,
            lots: vec![Lot {
                remaining: stock,
                pack: NonZeroU32::MIN,
                unit_cost: None,
                date: None,
                first: Some(stock),
                source: Some(LotSource::Opening),
            }],
            physical_count: PhysicalCountState::default(),
            count_short: 0,
        }
    }

    fn fifo_lot_indices(&self) -> Vec<usize> {
        // Sort indices, never storage: allocations refer to the original indices.
        let mut indices: Vec<_> = (0..self.lots.len()).collect();
        indices.sort_by_key(|&index| self.lots[index].date.map(crate::BillDate::parts));
        indices
    }
}

#[derive(Clone)]
#[cfg_attr(any(test, feature = "test-support"), derive(Debug, Eq, PartialEq))]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
struct Lot {
    remaining: u32,
    #[cfg_attr(feature = "demo-fixture", serde(default = "default_pack"))]
    pack: NonZeroU32,
    unit_cost: Option<i64>,
    date: Option<crate::BillDate>,
    /// The pieces first put in the lot; `None` in lots from before it was kept.
    #[cfg_attr(feature = "demo-fixture", serde(default))]
    first: Option<u32>,
    #[cfg_attr(feature = "demo-fixture", serde(default))]
    source: Option<LotSource>,
}

#[derive(Clone)]
#[cfg_attr(any(test, feature = "test-support"), derive(Debug, Eq, PartialEq))]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
struct AllocationState {
    /// The pieces of each lot a line holds; below zero, what its return put into the lot.
    #[cfg_attr(
        feature = "demo-fixture",
        serde(with = "crate::confirmation::serde_pairs::pairs")
    )]
    records: BTreeMap<(DraftId, usize, u64, usize), Allocation>,
    #[cfg_attr(
        feature = "demo-fixture",
        serde(default, with = "crate::confirmation::serde_pairs::pairs")
    )]
    packs: BTreeMap<(DraftId, usize), NonZeroU32>,
    #[cfg_attr(
        feature = "demo-fixture",
        serde(default, with = "crate::confirmation::serde_pairs::pairs")
    )]
    line_bases: BTreeMap<(DraftId, usize), (i128, i128, u32)>,
    sale_costs: BTreeMap<DraftId, Option<i64>>,
    /// Per-line unit cost frozen by the first in-place edit (`costAtSale`), in paise.
    #[cfg_attr(
        feature = "demo-fixture",
        serde(with = "crate::confirmation::serde_pairs::pairs")
    )]
    line_units: BTreeMap<(DraftId, usize), Option<i64>>,
    /// The pieces each line took beyond the lots (DEC-041) that no receipt or count has covered.
    #[cfg_attr(
        feature = "demo-fixture",
        serde(default, with = "crate::confirmation::serde_pairs::pairs")
    )]
    shorts: BTreeMap<(DraftId, usize, u64), Short>,
    #[cfg_attr(feature = "demo-fixture", serde(default))]
    next_short: u64,
}

/// Pieces a line took beyond the lots, costed per packet as `fifoCostOf` costs a shortfall.
/// A cancelled bill keeps its entries closed, for its restore.
#[derive(Clone, Copy)]
#[cfg_attr(any(test, feature = "test-support"), derive(Debug, Eq, PartialEq))]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
struct Short {
    pieces: u32,
    unit: i64,
    /// Covered oldest first.
    seq: u64,
    open: bool,
}

type Allocation = (i64, Option<i64>);
type LineCostBasis = (i128, i128, u32);
type SaleLine = (DraftId, usize);

/// A bill's stock and lot moves, applied by [`Catalog::commit_sale`].
pub(super) enum StagedSale {
    Added(Box<AddedSale>),
    /// The whole catalog after a bill with goods that come back.
    Moved(Box<Catalog>),
}

/// What a bill without returns adds to the catalog.
pub(super) struct AddedSale {
    products: BTreeMap<u64, Product>,
    records: Vec<((DraftId, usize, u64, usize), Allocation)>,
    shorts: Vec<((DraftId, usize, u64), Short)>,
    next_short: u64,
    packs: Vec<((DraftId, usize), NonZeroU32)>,
    line_bases: Vec<(SaleLine, LineCostBasis)>,
    sale: DraftId,
    cost: Option<i64>,
}

#[derive(Clone)]
#[cfg_attr(any(test, feature = "test-support"), derive(Debug, Eq, PartialEq))]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub struct Catalog {
    products: BTreeMap<u64, Product>,
    product_order: Vec<ProductId>,
    allocations: AllocationState,
}

impl Catalog {
    pub(super) fn product_ids(&self) -> impl Iterator<Item = ProductId> + '_ {
        self.product_order.iter().copied()
    }

    pub(super) fn dead_stock_catalog(
        &self,
    ) -> impl Iterator<Item = (ProductId, StockQuantity, Option<&str>, Money)> + '_ {
        self.product_order.iter().filter_map(|&id| {
            let product = self.products.get(&id.value())?;
            Some((
                id,
                product.quantity(),
                product.item_name(),
                product.pricing.buy(),
            ))
        })
    }

    pub(super) fn new(id: ProductId, stock: u32, price: Money) -> Self {
        Self {
            products: BTreeMap::from([(
                id.value(),
                Product::new(stock, ProductPricing::at_sell(price)),
            )]),
            product_order: vec![id],
            allocations: AllocationState {
                records: BTreeMap::new(),
                packs: BTreeMap::new(),
                line_bases: BTreeMap::new(),
                sale_costs: BTreeMap::new(),
                line_units: BTreeMap::new(),
                shorts: BTreeMap::new(),
                next_short: 0,
            },
        }
    }

    fn add(&mut self, id: ProductId, product: Product) -> Result<(), ConfirmationError> {
        if product.pricing.sell().minor_units() < 0 {
            return Err(ConfirmationError::InvalidAmount);
        }
        if self.products.contains_key(&id.value()) {
            return Err(ConfirmationError::InvalidDraft);
        }
        self.products.insert(id.value(), product);
        self.product_order.push(id);
        Ok(())
    }

    pub(super) fn set_price(
        &mut self,
        id: ProductId,
        price: Money,
    ) -> Result<(), ConfirmationError> {
        if price.minor_units() < 0 {
            return Err(ConfirmationError::InvalidAmount);
        }
        self.products
            .get_mut(&id.value())
            .ok_or(ConfirmationError::InvalidDraft)?
            .pricing
            .apply(ProductPriceInput::Sell(price))
    }

    pub(super) fn stock(&self, id: ProductId) -> Option<i64> {
        self.products.get(&id.value()).map(Product::packets)
    }

    pub(super) fn sell_rate(&self, id: ProductId) -> Option<Money> {
        self.products
            .get(&id.value())
            .map(|product| product.pricing.sell())
    }

    pub(super) fn item_name(&self, id: ProductId) -> Option<&str> {
        self.products.get(&id.value()).and_then(Product::item_name)
    }

    /// The product's Pack Size, Unit and MRP (DEC-039); `None` for an unknown or anonymous one.
    pub(super) fn label(&self, id: ProductId) -> Option<&ProductLabel> {
        self.products
            .get(&id.value())
            .and_then(|product| product.details.as_ref())
            .map(|details| &details.label)
    }

    pub(super) fn has_product(&self, id: ProductId) -> bool {
        self.products.contains_key(&id.value())
    }

    /// The product's current sell price, as `fillGstItem` reads `p.sellRate`.
    pub(super) fn sell_price(&self, id: ProductId) -> Money {
        self.products
            .get(&id.value())
            .map_or(Money::from_minor_units(0), |product| product.pricing.sell())
    }

    pub(super) fn product_id_by_exact_name(&self, item: &str) -> Option<ProductId> {
        self.products.iter().find_map(|(&id, product)| {
            (product.item_name() == Some(item)).then_some(ProductId::new(id))
        })
    }

    pub(super) fn prices(&self, draft: &ProvisionalDraft) -> Result<Vec<Money>, ConfirmationError> {
        if draft.lines().is_empty() {
            return Err(ConfirmationError::InvalidDraft);
        }
        draft
            .lines()
            .iter()
            .map(|&line| self.line_rate(line))
            .collect()
    }

    /// DEC-039: a line's rate per unit. A typed rate posts as typed; otherwise a Packet line
    /// sells at the current sell rate and a Piece line at the product's MRP, which must be set.
    pub(super) fn line_rate(&self, line: crate::DraftLine) -> Result<Money, ConfirmationError> {
        let id = line.product_id();
        if !self.has_product(id) {
            return Err(ConfirmationError::InvalidDraft);
        }
        match (line.rate(), line.unit()) {
            (Some(rate), _) if rate.minor_units() < 0 => Err(ConfirmationError::InvalidAmount),
            (Some(rate), _) => Ok(rate),
            (None, crate::SaleUnit::Case) => {
                self.sell_rate(id).ok_or(ConfirmationError::InvalidDraft)
            }
            (None, crate::SaleUnit::Piece) => self
                .label(id)
                .and_then(ProductLabel::piece_rate)
                .ok_or(ConfirmationError::PieceRateRequired),
        }
    }

    /// A bill's stock and lot moves, made on a copy of the products only; the allocation records
    /// are not copied (they grow with every bill), only added on commit. Pieces come from the
    /// lots oldest first; the rest are short (DEC-041), never refused. Goods that come back go
    /// through [`Self::stage_returns`]. Also the bill's whole packets and its total.
    pub(super) fn stage_sale(
        &self,
        review: &Review,
    ) -> Result<(StagedSale, i64, i64), ConfirmationError> {
        let amounts = review.amounts()?;
        let mut packs = Vec::new();
        for (index, line) in review.draft.lines().iter().enumerate() {
            let pack = match &review.checkout {
                Some(checkout) => {
                    checkout
                        .lines
                        .get(index)
                        .ok_or(ConfirmationError::InvalidDraft)?
                        .product
                        .pack
                }
                None => match &review.line_packs {
                    Some(line_packs) => *line_packs
                        .get(index)
                        .ok_or(ConfirmationError::InvalidDraft)?,
                    None => {
                        self.products
                            .get(&line.product_id().value())
                            .ok_or(ConfirmationError::InvalidDraft)?
                            .pack
                    }
                },
            };
            packs.push(pack);
        }
        if !review.draft.crate_rows().is_empty() {
            packs.extend_from_slice(
                review
                    .crate_packs
                    .as_deref()
                    .ok_or(ConfirmationError::InvalidDraft)?,
            );
        }
        let demands = review.piece_demands_with_packs(&packs)?;
        let staged = if demands.iter().any(|line| line.pieces() < 0) {
            StagedSale::Moved(Box::new(self.stage_returns(review, &demands)?))
        } else {
            StagedSale::Added(Box::new(self.stage_added(review, &demands)?))
        };
        Ok((staged, amounts.packets, amounts.total.minor_units()))
    }

    fn stage_added(
        &self,
        review: &Review,
        demands: &[super::PieceDemand],
    ) -> Result<AddedSale, ConfirmationError> {
        let mut products = self.products.clone();
        let mut records = Vec::new();
        let mut shorts = Vec::new();
        let mut next_short = self.allocations.next_short;
        let mut line_bases = Vec::new();
        let mut sale_cost = 0_i64;
        let mut cost_known = true;
        for (line_index, line) in demands.iter().enumerate() {
            let mut line_cost = piece_accounting::CostFraction::zero();
            let mut line_known = true;
            let product = products
                .get_mut(&line.product().value())
                .ok_or(ConfirmationError::InvalidDraft)?;
            product.stock = product
                .stock
                .checked_sub(line.pieces())
                .ok_or(ConfirmationError::Overflow)?;
            let pieces = u32::try_from(line.pieces()).map_err(|_| ConfirmationError::Overflow)?;
            let mut remaining = pieces;
            for lot_index in product.fifo_lot_indices() {
                let lot = &mut product.lots[lot_index];
                let taken = remaining.min(lot.remaining);
                if taken == 0 {
                    continue;
                }
                let cost = match lot.unit_cost {
                    Some(unit_cost) => {
                        let taken = i64::from(taken);
                        let cost = piece_accounting::piece_cost(unit_cost, taken, lot.pack)?;
                        line_cost.add(unit_cost, taken, lot.pack)?;
                        Some(cost)
                    }
                    None => {
                        cost_known = false;
                        line_known = false;
                        None
                    }
                };
                lot.remaining = lot
                    .remaining
                    .checked_sub(taken)
                    .ok_or(ConfirmationError::Overflow)?;
                remaining = remaining
                    .checked_sub(taken)
                    .ok_or(ConfirmationError::Overflow)?;
                records.push((
                    (
                        review.draft.id(),
                        line_index,
                        line.product().value(),
                        lot_index,
                    ),
                    (i64::from(taken), cost),
                ));
                if remaining == 0 {
                    break;
                }
            }
            if remaining != 0 {
                let unit = product.short_unit();
                line_cost.add(unit, i64::from(remaining), line.pack())?;
                shorts.push((
                    (review.draft.id(), line_index, line.product().value()),
                    Short {
                        pieces: remaining,
                        unit,
                        seq: next_short,
                        open: true,
                    },
                ));
                next_short = next_short
                    .checked_add(1)
                    .ok_or(ConfirmationError::Overflow)?;
            }
            if line_known {
                sale_cost = sale_cost
                    .checked_add(line_cost.rounded()?)
                    .ok_or(ConfirmationError::Overflow)?;
                line_bases.push(((review.draft.id(), line_index), line_cost.basis(pieces)));
            }
        }
        Ok(AddedSale {
            products,
            records,
            shorts,
            next_short,
            line_bases,
            packs: demands
                .iter()
                .enumerate()
                .map(|(line, demand)| ((review.draft.id(), line), demand.pack()))
                .collect(),
            sale: review.draft.id(),
            cost: cost_known.then_some(sale_cost),
        })
    }

    /// Applies a staged bill.
    pub(super) fn commit_sale(&mut self, staged: StagedSale) {
        let staged = match staged {
            StagedSale::Added(staged) => *staged,
            StagedSale::Moved(catalog) => {
                *self = *catalog;
                return;
            }
        };
        self.products = staged.products;
        self.allocations.records.extend(staged.records);
        self.allocations.shorts.extend(staged.shorts);
        self.allocations.next_short = staged.next_short;
        self.allocations.packs.extend(staged.packs);
        self.allocations.line_bases.extend(staged.line_bases);
        self.allocations.sale_costs.insert(staged.sale, staged.cost);
    }

    /// [`Self::stage_sale`] applied to a copy of the whole catalog.
    pub(super) fn stage(&self, review: &Review) -> Result<(Self, i64, i64), ConfirmationError> {
        let (sale, quantity, total) = self.stage_sale(review)?;
        let mut staged = self.clone();
        staged.commit_sale(sale);
        Ok((staged, quantity, total))
    }

    pub fn seed_lots(
        &mut self,
        id: ProductId,
        lots: &[(u32, Money)],
    ) -> Result<(), ConfirmationError> {
        let pack = self
            .products
            .get(&id.value())
            .ok_or(ConfirmationError::InvalidDraft)?
            .pack;
        let mut stock = 0_u32;
        let mut ordered = Vec::new();
        for &(quantity, cost) in lots {
            let unit_cost = cost.minor_units();
            if unit_cost < 0 {
                return Err(ConfirmationError::InvalidAmount);
            }
            stock = stock
                .checked_add(quantity)
                .ok_or(ConfirmationError::Overflow)?;
            let pieces = quantity
                .checked_mul(pack.get())
                .ok_or(ConfirmationError::Overflow)?;
            ordered.push(Lot {
                remaining: pieces,
                pack,
                unit_cost: Some(unit_cost),
                date: None,
                first: Some(pieces),
                source: Some(LotSource::Opening),
            });
        }
        let product = self
            .products
            .get_mut(&id.value())
            .ok_or(ConfirmationError::InvalidDraft)?;
        product.stock = i64::from(
            stock
                .checked_mul(pack.get())
                .ok_or(ConfirmationError::Overflow)?,
        );
        product.seeded_opening = stock;
        product.lots = ordered;
        Ok(())
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn lot_snapshot(&self, id: ProductId) -> Vec<u32> {
        self.products[&id.value()]
            .lots
            .iter()
            .map(|lot| lot.remaining / lot.pack.get())
            .collect()
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn allocation_snapshot(&self) -> Vec<(u64, usize, usize, i64, Option<i64>)> {
        self.allocations
            .records
            .iter()
            .map(|(&(draft, line, _, lot), &(quantity, cost))| {
                let pack = self
                    .allocations
                    .packs
                    .get(&(draft, line))
                    .copied()
                    .unwrap_or(NonZeroU32::MIN);
                let packets = quantity / i64::from(pack.get());
                (draft.value(), line, lot, packets, cost)
            })
            .collect()
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn allocated_cost(&self, id: super::DraftId) -> Option<Option<i64>> {
        self.allocations.sale_costs.get(&id).copied()
    }

    /// `(draft, line, product, pieces, unit cost per packet, open)` per short entry, by bill.
    #[cfg(any(test, feature = "test-support"))]
    pub fn short_snapshot(&self) -> Vec<(u64, usize, u64, u32, i64, bool)> {
        self.allocations
            .shorts
            .iter()
            .map(|(&(draft, line, product), short)| {
                (
                    draft.value(),
                    line,
                    product,
                    short.pieces,
                    short.unit,
                    short.open,
                )
            })
            .collect()
    }

    /// A product's lots' pieces and its count's own shortage.
    #[cfg(any(test, feature = "test-support"))]
    pub fn held_and_count_short(&self, id: ProductId) -> (u64, u32) {
        let product = &self.products[&id.value()];
        (
            product
                .lots
                .iter()
                .map(|lot| u64::from(lot.remaining))
                .sum(),
            product.count_short,
        )
    }
}

impl super::ConfirmationFixture {
    /// Looks up the current catalog name without case folding or trimming the query.
    pub fn find_product_by_exact_name(
        &self,
        role: crate::Role,
        item: &str,
    ) -> Result<Option<ProductId>, ProductEntryError> {
        product_entry::owner(role)?;
        Ok(self.catalog.product_id_by_exact_name(item))
    }
}
