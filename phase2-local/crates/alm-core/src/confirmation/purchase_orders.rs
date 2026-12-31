mod book;
mod delete;
mod fresh_form;
mod note_edit;
mod order_list;
pub mod order_planner;
pub(crate) mod output;
mod paste;
mod receive_form;
mod receiving;
mod supplier_book;
pub(super) mod supplier_prices;
#[cfg(test)]
mod tests;

use std::{fmt, num::NonZeroU32};

use crate::{BillDate, Money, ProductId, Quantity, Role, SaleUnit};

use super::{ConfirmationError, ConfirmationFixture};

pub use fresh_form::{FreshPurchaseOrderForm, FreshPurchaseOrderLine};
pub use note_edit::PurchaseOrderNoteEdit;
pub use order_list::{PurchaseOrderList, PurchaseOrderRow, cases_from_text, rate_from_text};
pub use output::{
    PurchaseBusiness, PurchaseOrderHandoff, PurchaseOrderSelection, PurchaseOrderStatus,
    PurchaseOrderView, PurchaseOutputRequest, PurchaseProductDisplay, PurchaseProgressLine,
    PurchaseSupplierContact, PurchaseWhatsAppRequest,
};
pub use paste::PurchasePasteWarnings;
pub use receive_form::{ReceiveForm, ReceiveFormError, ReceiveFormRow};
pub use receiving::{ReceiveLine, ReceiveRequest, ReceiveResult};
pub use supplier_book::{SupplierBookRow, parse_quote};
pub use supplier_prices::{
    SupplierContact, SupplierContactError, SupplierPrice, SupplierPriceComparison,
    SupplierPriceEdit, SupplierPriceError, SupplierPriceRow,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub struct PurchaseSupplierId(usize);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub struct PurchaseOrderId(usize);

/// Fixture metadata for a product already present in inventory.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub struct PurchaseProduct {
    pub id: ProductId,
    pub item: String,
    pub buy_rate: Money,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PurchaseSupplier {
    pub id: Option<PurchaseSupplierId>,
    pub name: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub struct PurchaseLine {
    pub item: String,
    pub product_id: Option<ProductId>,
    /// Cases, above zero: whole pieces of a product on file, else as typed (DEC-044).
    #[cfg_attr(
        feature = "demo-fixture",
        serde(deserialize_with = "crate::quantity::positive")
    )]
    pub ordered: Quantity,
    pub rate: Money,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PurchaseDraft {
    pub supplier: Option<PurchaseSupplier>,
    pub date: Option<BillDate>,
    pub note: String,
    pub items: Vec<PurchaseLine>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub struct SavedPurchaseSupplier {
    pub id: PurchaseSupplierId,
    pub name: String,
    /// Mobile and Note / Area as typed on Suppliers (HTML `editSupplier`), trimmed.
    #[cfg_attr(feature = "demo-fixture", serde(default))]
    pub mobile: String,
    #[cfg_attr(feature = "demo-fixture", serde(default))]
    pub note: String,
    /// Deleted from Suppliers: kept so its orders and quotes keep their supplier, never listed.
    #[cfg_attr(feature = "demo-fixture", serde(default))]
    pub deleted: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub struct SavedPurchaseLine {
    pub line: PurchaseLine,
    pub received: Quantity,
    cancelled: Quantity,
    receipts: Vec<PurchaseReceipt>,
    #[cfg_attr(feature = "demo-fixture", serde(default))]
    receipt_inventory: Vec<Option<ReceiptInventory>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub(super) enum ReceiptInventory {
    Unmatched,
    Applied(ProductId, NonZeroU32),
}

impl SavedPurchaseLine {
    pub const fn receipts(&self) -> &[PurchaseReceipt] {
        self.receipts.as_slice()
    }

    pub(in crate::confirmation) fn receipt_inventory(
        &self,
        index: usize,
    ) -> Option<ReceiptInventory> {
        self.receipt_inventory.get(index).copied().flatten()
    }

    /// What is still to come: nothing when more than the order has come.
    pub fn remaining(&self) -> Quantity {
        self.line
            .ordered
            .checked_sub(self.received)
            .and_then(|rest| rest.checked_sub(self.cancelled))
            .and_then(Quantity::positive)
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub struct PurchaseReceipt {
    pub date: BillDate,
    #[cfg_attr(
        feature = "demo-fixture",
        serde(deserialize_with = "crate::quantity::positive")
    )]
    pub quantity: Quantity,
    pub rate: Money,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub struct PurchaseOrder {
    pub id: PurchaseOrderId,
    pub supplier_id: PurchaseSupplierId,
    pub supplier_name: String,
    pub date: BillDate,
    pub note: String,
    pub items: Vec<SavedPurchaseLine>,
    cancelled: bool,
    /// Raised by every change (an edit, a receipt, a close, a supplier rename); an edit is saved
    /// only with the count its form opened with.
    #[cfg_attr(feature = "demo-fixture", serde(default))]
    edits: u64,
    /// Deleted (E5): kept, so orders keep their ids, and skipped by every list, count and total.
    #[cfg_attr(feature = "demo-fixture", serde(default))]
    deleted: bool,
}

impl PurchaseOrder {
    pub const fn edits(&self) -> u64 {
        self.edits
    }

    pub const fn deleted(&self) -> bool {
        self.deleted
    }

    pub(in crate::confirmation) fn changed(&mut self) {
        self.edits = self.edits.saturating_add(1);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PurchaseError {
    AccessDenied,
    OrderNotFound,
    OrderNotPending,
    StaleOrderNote,
    /// The order changed, or is no longer Pending, since its form opened.
    StaleOrder,
    /// A receipt of the order made a lot that names no source (D1).
    Untraceable,
    NoUsableRows,
    MissingSupplier,
    MissingItems,
    MissingDate,
    InvalidReceipt,
    ReceiptOverflow,
    /// A typed number of cases that is no quantity.
    InvalidQuantity,
    InvalidRate,
    /// DEC-044: cases of a product that do not come to whole pieces.
    Quantity(ConfirmationError),
}

impl fmt::Display for PurchaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::AccessDenied => "Only Owner can access purchase orders",
            Self::OrderNotFound => "Purchase order not found",
            Self::OrderNotPending => "Only pending purchase orders can be edited",
            Self::StaleOrderNote => "Purchase order changed; reopen it to edit the note",
            Self::StaleOrder => "This purchase order changed — open it again.",
            Self::Untraceable => {
                "This order's goods can't be traced in stock, so it can't be deleted."
            }
            Self::NoUsableRows => "Nothing usable found — select the rows in the sheet, copy, and paste them here unchanged.",
            Self::MissingSupplier => "Enter supplier",
            Self::MissingItems => "Add at least one item with an order quantity",
            Self::MissingDate => "Pick the order date",
            Self::InvalidReceipt => "Invalid receipt",
            Self::ReceiptOverflow => "Receipt amount or quantity overflow",
            Self::InvalidQuantity => "Quantity must be a number with up to three decimals.",
            Self::InvalidRate => "Enter the rate in rupees (0 or more).",
            Self::Quantity(_) => {
                "A quantity here would split a piece: enter one that comes to whole pieces."
            }
        })
    }
}

impl std::error::Error for PurchaseError {}

#[derive(Clone, Default)]
#[cfg_attr(any(test, feature = "test-support"), derive(Debug, Eq, PartialEq))]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub(super) struct PurchaseBook {
    products: Vec<PurchaseProduct>,
    suppliers: Vec<SavedPurchaseSupplier>,
    orders: Vec<PurchaseOrder>,
    costs: Vec<receiving::PurchaseCost>,
    quotes: supplier_prices::ProductQuotes,
    price_suppliers: Vec<PurchaseSupplierId>,
}

/// A PO form as it is saved.
struct OrderTerms {
    supplier: String,
    date: BillDate,
    note: String,
    items: Vec<SavedPurchaseLine>,
}

const fn owner(role: Role) -> Result<(), PurchaseError> {
    match role {
        Role::Owner => Ok(()),
        Role::Manager => Err(PurchaseError::AccessDenied),
    }
}

impl ConfirmationFixture {
    pub fn begin_fresh_purchase_order(
        &self,
        role: Role,
        bill_date: BillDate,
    ) -> Result<FreshPurchaseOrderForm, PurchaseError> {
        owner(role)?;
        Ok(fresh_form::begin(&self.purchases, bill_date))
    }

    /// Seeds item and buy-rate metadata from the trusted fixture without changing inventory.
    pub fn register_purchase_product(
        &mut self,
        product: PurchaseProduct,
    ) -> Result<(), ConfirmationError> {
        if product.buy_rate.minor_units() < 0 {
            return Err(ConfirmationError::InvalidAmount);
        }
        if product.item.trim().is_empty()
            || self.catalog.stock(product.id).is_none()
            || self.purchases.products.iter().any(|p| p.id == product.id)
        {
            return Err(ConfirmationError::InvalidDraft);
        }
        self.purchases.products.push(product);
        Ok(())
    }

    /// Fills the owner's editable draft and returns warnings without saving.
    pub fn parse_purchase_paste(
        &self,
        role: Role,
        draft: &mut PurchaseDraft,
        text: &str,
    ) -> Result<PurchasePasteWarnings, PurchaseError> {
        owner(role)?;
        paste::fill(&self.purchases, draft, text)
    }

    /// Saves one new local order; no receiving or stock mutations are performed.
    pub fn save_purchase_order(
        &mut self,
        role: Role,
        draft: &PurchaseDraft,
    ) -> Result<PurchaseOrderId, PurchaseError> {
        owner(role)?;
        let terms = self.purchases.order_terms(draft)?;
        self.check_ordered(&terms)?;
        Ok(self.purchases.save(terms))
    }

    /// E3: saves the PO form over a Pending order (supplier, date, note and lines), refusing as a
    /// new order is refused.
    ///
    /// # Errors
    /// Denies Managers; refuses the form as `save_purchase_order` does; an order changed since
    /// `edits`, or no longer Pending, is stale and nothing is saved.
    pub fn edit_purchase_order(
        &mut self,
        role: Role,
        id: PurchaseOrderId,
        edits: u64,
        draft: &PurchaseDraft,
    ) -> Result<(), PurchaseError> {
        owner(role)?;
        let terms = self.purchases.order_terms(draft)?;
        self.check_ordered(&terms)?;
        self.purchases.edit(id, edits, terms)
    }

    fn check_ordered(&self, terms: &OrderTerms) -> Result<(), PurchaseError> {
        terms.items.iter().try_for_each(|saved| {
            let line = &saved.line;
            line.ordered
                .positive()
                .ok_or(PurchaseError::InvalidQuantity)?;
            line.product_id
                .map_or(Ok(()), |id| self.check_cases(id, line.ordered))
        })
    }

    /// Refuses cases of a product that do not come to whole pieces at its pack now (DEC-044). An
    /// item the shop does not have has no pack: its cases are kept as typed.
    ///
    /// # Errors
    /// [`PurchaseError::Quantity`], whose words are [`Self::quantity_refusal`]'s.
    pub fn check_cases(&self, product: ProductId, cases: Quantity) -> Result<(), PurchaseError> {
        if self.catalog.stock(product).is_none() {
            return Ok(());
        }
        self.check_pieces(product, cases, SaleUnit::Case)
            .map_err(PurchaseError::Quantity)
    }

    pub fn purchase_suppliers(
        &self,
        role: Role,
    ) -> Result<&[SavedPurchaseSupplier], PurchaseError> {
        owner(role)?;
        Ok(&self.purchases.suppliers)
    }

    /// Full order records, including buying costs. Managers use the quantity views.
    pub fn purchase_orders(&self, role: Role) -> Result<&[PurchaseOrder], PurchaseError> {
        owner(role)?;
        Ok(&self.purchases.orders)
    }
}

impl PurchaseBook {
    pub(in crate::confirmation) fn configure_first_pack(
        &mut self,
        id: ProductId,
        pack: NonZeroU32,
    ) {
        for line in self.orders.iter_mut().flat_map(|order| &mut order.items) {
            for saved in line.receipt_inventory.iter_mut().flatten() {
                match saved {
                    ReceiptInventory::Applied(product, saved_pack) if *product == id => {
                        *saved_pack = pack;
                    }
                    ReceiptInventory::Applied(..) | ReceiptInventory::Unmatched => {}
                }
            }
        }
    }

    /// Drops a deleted product's purchase metadata and quotes; saved orders keep their lines.
    pub(super) fn forget_product(&mut self, id: ProductId) {
        self.products.retain(|product| product.id != id);
        self.costs.retain(|cost| cost.product() != id);
        self.quotes.remove(&id.value());
    }

    pub(super) fn receivable_count(&self) -> usize {
        self.orders
            .iter()
            .filter(|order| !order.deleted && order.status().can_receive())
            .count()
    }

    /// A receipt lot's From (`poNoStr(po) + " · " + po.supplier`, L1203).
    pub(in crate::confirmation) fn order_name(&self, order: u64) -> Option<String> {
        let saved = self.orders.get(usize::try_from(order).ok()?)?;
        let number = output::supplier_html::purchase_order_number(saved.id.number()?);
        Some(if saved.supplier_name.is_empty() {
            number
        } else {
            format!("{number} · {}", saved.supplier_name)
        })
    }

    pub(super) fn receipt_lines(&self) -> impl Iterator<Item = &SavedPurchaseLine> {
        self.orders
            .iter()
            .filter(|order| !order.deleted)
            .flat_map(|order| &order.items)
            .filter(|line| !line.receipts().is_empty())
    }

    fn save(&mut self, terms: OrderTerms) -> PurchaseOrderId {
        let supplier_id = self.supplier_id_or_insert(&terms.supplier);
        let id = PurchaseOrderId(self.orders.len());
        let order = PurchaseOrder {
            id,
            supplier_id,
            supplier_name: terms.supplier,
            date: terms.date,
            note: terms.note,
            items: terms.items,
            cancelled: false,
            edits: 0,
            deleted: false,
        };

        self.orders.push(order);
        id
    }

    fn edit(
        &mut self,
        id: PurchaseOrderId,
        edits: u64,
        terms: OrderTerms,
    ) -> Result<(), PurchaseError> {
        let order = (self.orders.get(id.0))
            .filter(|order| !order.deleted)
            .ok_or(PurchaseError::OrderNotFound)?;
        if !order.status().can_edit() || order.edits != edits {
            return Err(PurchaseError::StaleOrder);
        }
        let supplier_id = self.supplier_id_or_insert(&terms.supplier);
        let order = &mut self.orders[id.0];
        order.supplier_id = supplier_id;
        order.supplier_name = terms.supplier;
        order.date = terms.date;
        order.note = terms.note;
        order.items = terms.items;
        order.changed();
        Ok(())
    }

    /// What a PO form saves, refused in `poForm`'s order (L6521).
    fn order_terms(&self, draft: &PurchaseDraft) -> Result<OrderTerms, PurchaseError> {
        let name = draft
            .supplier
            .as_ref()
            .map(|supplier| supplier.name.trim())
            .filter(|name| !name.is_empty())
            .ok_or(PurchaseError::MissingSupplier)?;
        let mut lines = draft
            .items
            .iter()
            .filter(|line| !line.item.trim().is_empty())
            .peekable();
        if lines.peek().is_none() {
            return Err(PurchaseError::MissingItems);
        }
        let date = draft.date.ok_or(PurchaseError::MissingDate)?;
        let items = lines
            .cloned()
            .map(|mut line| {
                if line.product_id.is_none() {
                    line.product_id = self
                        .products
                        .iter()
                        .find(|p| p.item == line.item)
                        .map(|p| p.id);
                }
                SavedPurchaseLine {
                    line,
                    received: Quantity::ZERO,
                    cancelled: Quantity::ZERO,
                    receipts: Vec::new(),
                    receipt_inventory: Vec::new(),
                }
            })
            .collect();
        Ok(OrderTerms {
            supplier: name.to_owned(),
            date,
            note: draft.note.clone(),
            items,
        })
    }
}
