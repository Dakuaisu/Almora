//! The catalog as Owner book rows, and back.
use std::collections::BTreeMap;

use crate::DraftId;

use super::physical_count::PhysicalCountState;
use super::product_entry::ProductDetails;
use super::{AllocationState, Catalog, Lot, Product, ProductPricing, Short};
use crate::confirmation::{ConfirmationError, ProductTaxOverrides};
use crate::projection::book::{
    BookAllocation, BookLot, BookProduct, BookProductDetails, BookSale, BookShort,
};
use crate::{Money, ProductId};

fn money(value: Option<i64>) -> Option<Money> {
    value.map(Money::from_minor_units)
}

fn index(value: usize) -> Result<u64, ConfirmationError> {
    u64::try_from(value).map_err(|_| ConfirmationError::Overflow)
}

/// The packets `pieces` are of, a begun one counted whole, with the sign of the pieces.
fn packets_touched(pieces: i64, pack: std::num::NonZeroU32) -> i64 {
    let pack = i64::from(pack.get());
    pieces.signum() * ((pieces.abs() + pack - 1) / pack)
}

fn position(value: u64) -> Result<usize, ConfirmationError> {
    usize::try_from(value).map_err(|_| ConfirmationError::Overflow)
}

/// A sale's frozen cost, frozen line unit costs, lot allocations and short entries.
pub(in crate::confirmation) type SaleCosts = (
    Option<Money>,
    Vec<(u64, Option<Money>)>,
    Vec<BookAllocation>,
    Vec<BookShort>,
);

impl Catalog {
    pub(in crate::confirmation) fn book_products(&self) -> Vec<BookProduct> {
        self.product_order
            .iter()
            .filter_map(|id| Some((id.value(), self.products.get(&id.value())?)))
            .map(|(id, p)| BookProduct {
                id,
                details: p.details.as_ref().map(|d| BookProductDetails {
                    item: d.item.clone(),
                    brand: d.brand.clone(),
                    reorder_level: d.reorder_level,
                    gst_rate: d.tax.gst_rate,
                    cess: d.tax.cess,
                    hsn: d.tax.hsn.clone(),
                    label: d.label.clone(),
                }),
                buy: p.pricing.buy(),
                margin: p.pricing.margin(),
                sell: p.pricing.sell(),
                stock: p.packets(),
                piece_qty: p.stock,
                pack_size: p.pack.get(),
                seeded_opening: p.seeded_opening,
                fridge: p.physical_count.fridge,
                lots: p
                    .lots
                    .iter()
                    .map(|lot| BookLot {
                        date: lot.date,
                        remaining: lot.remaining / lot.pack.get(),
                        unit_cost: money(lot.unit_cost),
                        piece_qty: lot.remaining,
                        pack_size: lot.pack.get(),
                        first: lot.first,
                        source: lot.source,
                    })
                    .collect(),
                counts: p.physical_count.movements.clone(),
                count_pieces: p
                    .physical_count
                    .movements
                    .iter()
                    .enumerate()
                    .map(|(index, _)| p.physical_count.piece_movement(index))
                    .collect(),
                count_short: p.count_short,
            })
            .collect()
    }

    pub(in crate::confirmation) const fn next_short(&self) -> u64 {
        self.allocations.next_short
    }

    pub(in crate::confirmation) fn book_sale_costs(
        &self,
        sale: DraftId,
    ) -> Result<SaleCosts, ConfirmationError> {
        let a = &self.allocations;
        let cost = money(a.sale_costs.get(&sale).copied().flatten());
        // The sale's own entries only (keys start with the sale): a range, not a full scan.
        let units = a
            .line_units
            .range((sale, 0)..)
            .take_while(|((s, _), _)| *s == sale)
            .map(|(&(_, line), unit)| Ok((index(line)?, money(*unit))))
            .collect::<Result<_, ConfirmationError>>()?;
        let allocations = a
            .records
            .range((sale, 0, 0, 0)..)
            .take_while(|((s, ..), _)| *s == sale)
            .map(|(&(_, line, product, lot), &(quantity, cost))| {
                let pack = a
                    .packs
                    .get(&(sale, line))
                    .copied()
                    .unwrap_or(std::num::NonZeroU32::MIN);
                Ok(BookAllocation {
                    line: index(line)?,
                    product,
                    lot: index(lot)?,
                    quantity: packets_touched(quantity, pack),
                    cost: money(cost),
                    piece_qty: quantity,
                    pack_size: pack.get(),
                    cost_basis: a.line_bases.get(&(sale, line)).copied(),
                })
            })
            .collect::<Result<_, ConfirmationError>>()?;
        let shorts = self
            .sale_shorts(sale)
            .into_iter()
            .map(|((_, line, product), short)| {
                Ok(BookShort {
                    line: index(line)?,
                    product,
                    piece_qty: short.pieces,
                    pack_size: self.line_pack(sale, line).get(),
                    unit_cost: Money::from_minor_units(short.unit),
                    seq: short.seq,
                    cost_basis: a.line_bases.get(&(sale, line)).copied(),
                })
            })
            .collect::<Result<_, ConfirmationError>>()?;
        Ok((cost, units, allocations, shorts))
    }

    /// What a bill's lines cost, each of `pieces` at the cost it is held at: its own exact one,
    /// else the unit its first edit froze, else that of its lots; `None` when one is unknown.
    pub(in crate::confirmation) fn cost_of_lines(
        &self,
        sale: DraftId,
        pieces: &[i64],
    ) -> Option<i64> {
        let a = &self.allocations;
        pieces.iter().enumerate().try_fold(0_i64, |sum, (n, &of)| {
            let cost = match (a.line_bases.get(&(sale, n)), a.line_units.get(&(sale, n))) {
                (Some(basis), _) => super::piece_accounting::scaled_basis(*basis, of).ok()?,
                (None, Some(unit)) => (*unit)?.checked_mul(of)?,
                (None, None) => self.line_cost(sale, n)?,
            };
            sum.checked_add(cost)
        })
    }

    pub(in crate::confirmation) fn from_book(
        products: &[BookProduct],
        sales: &[BookSale],
        next_short: u64,
    ) -> Result<Self, ConfirmationError> {
        let mut catalog = Self {
            products: BTreeMap::new(),
            product_order: Vec::new(),
            allocations: AllocationState {
                records: BTreeMap::new(),
                packs: BTreeMap::new(),
                line_bases: BTreeMap::new(),
                sale_costs: BTreeMap::new(),
                line_units: BTreeMap::new(),
                shorts: BTreeMap::new(),
                next_short,
            },
        };
        for p in products {
            let product = Product {
                stock: p.piece_qty,
                pack: std::num::NonZeroU32::new(p.pack_size)
                    .ok_or(ConfirmationError::InvalidDraft)?,
                seeded_opening: p.seeded_opening,
                pricing: ProductPricing::from_parts(p.buy, p.margin, p.sell),
                details: p.details.as_ref().map(|d| ProductDetails {
                    item: d.item.clone(),
                    brand: d.brand.clone(),
                    reorder_level: d.reorder_level,
                    tax: ProductTaxOverrides {
                        gst_rate: d.gst_rate,
                        cess: d.cess,
                        hsn: d.hsn.clone(),
                    },
                    label: d.label.clone(),
                }),
                lots: p
                    .lots
                    .iter()
                    .map(|lot| {
                        Ok(Lot {
                            remaining: lot.piece_qty,
                            pack: std::num::NonZeroU32::new(lot.pack_size)
                                .ok_or(ConfirmationError::InvalidDraft)?,
                            unit_cost: lot.unit_cost.map(Money::minor_units),
                            date: lot.date,
                            first: lot.first,
                            source: lot.source,
                        })
                    })
                    .collect::<Result<Vec<_>, ConfirmationError>>()?,
                physical_count: PhysicalCountState {
                    fridge: p.fridge,
                    movements: p.counts.clone(),
                    piece_movements: p
                        .counts
                        .iter()
                        .enumerate()
                        .map(
                            |(index, count)| match p.count_pieces.get(index).copied().flatten() {
                                Some((from, to, pack)) if pack > 0 => Ok((from, to, pack)),
                                Some(_) => Err(ConfirmationError::InvalidDraft),
                                None => Ok((
                                    count
                                        .from
                                        .checked_mul(i64::from(p.pack_size))
                                        .ok_or(ConfirmationError::Overflow)?,
                                    count
                                        .to
                                        .checked_mul(i64::from(p.pack_size))
                                        .ok_or(ConfirmationError::Overflow)?,
                                    p.pack_size,
                                )),
                            },
                        )
                        .collect::<Result<Vec<_>, ConfirmationError>>()?,
                    known_piece_movements: p
                        .counts
                        .iter()
                        .enumerate()
                        .map(|(index, _)| p.count_pieces.get(index).copied().flatten().is_some())
                        .collect(),
                },
                count_short: p.count_short,
            };
            if catalog.products.insert(p.id, product).is_some() {
                return Err(ConfirmationError::InvalidDraft);
            }
            catalog.product_order.push(ProductId::new(p.id));
        }
        let a = &mut catalog.allocations;
        for sale in sales {
            a.sale_costs
                .insert(sale.draft, sale.cost.map(Money::minor_units));
            for (line, unit) in &sale.line_units {
                a.line_units
                    .insert((sale.draft, position(*line)?), unit.map(Money::minor_units));
            }
            for r in &sale.allocations {
                a.records.insert(
                    (sale.draft, position(r.line)?, r.product, position(r.lot)?),
                    (r.piece_qty, r.cost.map(Money::minor_units)),
                );
                let pack = std::num::NonZeroU32::new(r.pack_size)
                    .ok_or(ConfirmationError::InvalidDraft)?;
                if a.packs
                    .insert((sale.draft, position(r.line)?), pack)
                    .is_some_and(|old| old != pack)
                {
                    return Err(ConfirmationError::InvalidDraft);
                }
                if let Some(basis) = r.cost_basis {
                    if basis.0 < 0 || basis.1 <= 0 || basis.2 == 0 {
                        return Err(ConfirmationError::InvalidDraft);
                    }
                    if a.line_bases
                        .insert((sale.draft, position(r.line)?), basis)
                        .is_some_and(|old| old != basis)
                    {
                        return Err(ConfirmationError::InvalidDraft);
                    }
                }
            }
            for s in &sale.shorts {
                let line = position(s.line)?;
                let pack = std::num::NonZeroU32::new(s.pack_size)
                    .ok_or(ConfirmationError::InvalidDraft)?;
                if s.piece_qty == 0
                    || s.seq >= next_short
                    || a.packs
                        .insert((sale.draft, line), pack)
                        .is_some_and(|old| old != pack)
                {
                    return Err(ConfirmationError::InvalidDraft);
                }
                if let Some(basis) = s.cost_basis
                    && (basis.0 < 0
                        || basis.1 <= 0
                        || basis.2 == 0
                        || a.line_bases
                            .insert((sale.draft, line), basis)
                            .is_some_and(|old| old != basis))
                {
                    return Err(ConfirmationError::InvalidDraft);
                }
                let short = Short {
                    pieces: s.piece_qty,
                    unit: s.unit_cost.minor_units(),
                    seq: s.seq,
                    open: !sale.cancelled,
                };
                if a.shorts
                    .insert((sale.draft, line, s.product), short)
                    .is_some()
                {
                    return Err(ConfirmationError::InvalidDraft);
                }
            }
        }
        Ok(catalog)
    }
}
