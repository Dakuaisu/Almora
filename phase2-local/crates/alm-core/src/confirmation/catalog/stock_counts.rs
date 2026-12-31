//! The Stock table's Purchased, Sold and Fridge (HTML VIEWS.stock L8125-8131): packets as
//! `qtyMaps` (L1090) counts them, and the fridge display count. No cost, so both roles.
use std::collections::BTreeMap;
use std::num::NonZeroU32;

use crate::confirmation::purchase_orders::ReceiptInventory;
use crate::confirmation::{ConfirmationError, ConfirmationFixture, PacketRatio};
use crate::{ProductId, Quantity, Role, SaleUnit};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct StockCounts {
    /// Packets received on purchase orders.
    pub purchased: PacketRatio,
    /// Packets on bills not cancelled, a crate opened into its items, less what came back.
    pub sold: PacketRatio,
    /// In Fridge (display), in packets.
    pub fridge: u32,
}

impl ConfirmationFixture {
    /// Every product's Stock table counts, by product id.
    ///
    /// # Errors
    /// Denies a role without the Stock screen; rejects a posted piece with no frozen pack, and
    /// overflow.
    pub fn stock_counts(
        &self,
        role: Role,
    ) -> Result<BTreeMap<u64, StockCounts>, ConfirmationError> {
        if !crate::permissions::allows(role, crate::permissions::Capability::Stock) {
            return Err(ConfirmationError::AccessDenied);
        }
        let mut counts: BTreeMap<_, _> = self
            .catalog
            .products
            .iter()
            .map(|(&id, product)| {
                let fridge = product.physical_count.fridge;
                (
                    id,
                    StockCounts {
                        fridge,
                        ..StockCounts::default()
                    },
                )
            })
            .collect();
        let mut add = |product: ProductId, packets, sold: bool| -> Result<(), ConfirmationError> {
            if let Some(row) = counts.get_mut(&product.value()) {
                let total: &mut PacketRatio = if sold {
                    &mut row.sold
                } else {
                    &mut row.purchased
                };
                *total = total.checked_add(packets)?;
            }
            Ok(())
        };
        for line in self.purchases.receipt_lines() {
            for (index, receipt) in line.receipts().iter().enumerate() {
                // A receipt from before its stock was recorded counts for its line's item.
                let product = match line.receipt_inventory(index) {
                    Some(ReceiptInventory::Applied(product, _)) => Some(product),
                    Some(ReceiptInventory::Unmatched) => None,
                    None => line.line.product_id,
                };
                if let Some(product) = product {
                    let packets = PacketRatio::of(Quantity::ONE, receipt.quantity, None);
                    add(product, packets, false)?;
                }
            }
        }
        for (sale, (review, _, _)) in &self.current_sales {
            if self
                .lifecycle
                .get(sale)
                .is_some_and(|(cancelled, _)| *cancelled)
            {
                continue;
            }
            for (index, line) in review.draft.lines().iter().enumerate() {
                let terms = review.checkout.as_ref().and_then(|t| t.lines.get(index));
                let pack = terms
                    .map(|t| t.product.pack)
                    .or_else(|| review.line_packs.as_ref()?.get(index).copied());
                let unit = terms.map_or_else(|| line.unit(), |t| t.unit);
                add(
                    line.product_id(),
                    packets(Quantity::ONE, line.quantity(), unit, pack)?,
                    true,
                )?;
            }
            let mut packs = review.crate_packs.iter().flatten().copied();
            for row in review.draft.crate_rows() {
                for component in row.components() {
                    let packets = packets(
                        row.quantity(),
                        component.quantity,
                        component.unit,
                        packs.next(),
                    )?;
                    add(component.product, packets, true)?;
                }
            }
        }
        Ok(counts)
    }
}

/// `linePackets` (L1040): a packet's quantity, or pieces over the pack they were sold with.
fn packets(
    crates: Quantity,
    each: Quantity,
    unit: SaleUnit,
    pack: Option<NonZeroU32>,
) -> Result<PacketRatio, ConfirmationError> {
    let pieces_of = match unit {
        SaleUnit::Case => None,
        SaleUnit::Piece => Some(pack.ok_or(ConfirmationError::InvalidDraft)?),
    };
    Ok(PacketRatio::of(crates, each, pieces_of))
}
