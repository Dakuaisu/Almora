use std::num::NonZeroU32;

use super::{Product, ProductPriceInput, ProductPricing};
use crate::confirmation::{ConfirmationError, ConfirmationFixture, ProductTerms, gst_defaults};
use crate::{Money, ProductId, Role};

mod settings;
mod supplier_prices;

use supplier_prices::SupplierPriceDraft;

pub const PACKET_QUANTITY_INVALID: &str = "Pcs/Packet must be a whole number.";
/// DEC-035: stock on hand keeps the pack it came in, so a declared pack changes only at zero.
pub const PACKET_QUANTITY_WITH_STOCK: &str = "Pcs/Packet can only change when this product has no stock on hand (stock keeps the pack size it came in).";
pub const MRP_INVALID: &str = "MRP must be an amount in rupees (0 or more), or blank.";

/// Pack Size (text), Unit and MRP (DEC-039: the HTML's `packSize`, `uom`, `mrp`), shown on
/// Products, bills, POs and the Rate List. None is a cost; Pcs/Packet alone drives pieces.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub struct ProductLabel {
    pub pack_size: String,
    pub uom: String,
    /// Per piece, in exact paise; `None` when not set.
    pub mrp: Option<Money>,
}

impl ProductLabel {
    /// The HTML's Pack text: `(packSize + " " + uom).trim()`.
    pub fn pack(&self) -> String {
        format!("{} {}", self.pack_size, self.uom).trim().to_owned()
    }

    /// The MRP a Piece line defaults to: a set, non-zero MRP (`p.mrp` is falsy at 0).
    pub fn piece_rate(&self) -> Option<Money> {
        self.mrp.filter(|mrp| mrp.minor_units() > 0)
    }

    fn trimmed(&self) -> Self {
        Self {
            pack_size: self.pack_size.trim().to_owned(),
            uom: self.uom.trim().to_owned(),
            mrp: self.mrp,
        }
    }
}

/// Overrides in basis points; `None` means automatic, not zero.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub struct ProductTaxOverrides {
    pub gst_rate: Option<u32>,
    pub cess: Option<u32>,
    pub hsn: Option<String>,
}

impl ProductTaxOverrides {
    fn hsn(&self) -> Option<&str> {
        self.hsn.as_deref().map(str::trim).filter(|s| !s.is_empty())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ResolvedProductTax<'a> {
    pub gst_rate: u32,
    pub cess: u32,
    pub hsn: &'a str,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProductEntryError {
    AccessDenied,
    ProductNotFound,
    ProductIdInUse,
    /// The product is on a posted bill and cannot be deleted.
    ProductInUse,
    ItemNameRequired,
    DuplicateName {
        existing: String,
    },
    InvalidPacketQuantity,
    PackChangeWithStock,
    InvalidMrp,
    Catalog(ConfirmationError),
}

impl ProductEntryError {
    pub fn duplicate_warning_text(&self) -> Option<String> {
        match self {
            Self::DuplicateName { existing } => Some(format!(
                "A product called “{existing}” already exists — use a different name (e.g. add the pack size)"
            )),
            Self::AccessDenied
            | Self::ProductNotFound
            | Self::ProductIdInUse
            | Self::ProductInUse
            | Self::ItemNameRequired
            | Self::InvalidPacketQuantity
            | Self::PackChangeWithStock
            | Self::InvalidMrp
            | Self::Catalog(_) => None,
        }
    }

    pub fn warning_text(&self) -> Option<String> {
        match self {
            Self::InvalidPacketQuantity => Some(PACKET_QUANTITY_INVALID.to_owned()),
            Self::PackChangeWithStock => Some(PACKET_QUANTITY_WITH_STOCK.to_owned()),
            Self::InvalidMrp => Some(MRP_INVALID.to_owned()),
            other => other.duplicate_warning_text(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Target {
    New(ProductId),
    Existing(ProductId),
}

/// Detached Owner form. Pricing edits do not touch the catalog until save.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProductEntry {
    target: Target,
    pub item: String,
    pub brand: String,
    pricing: ProductPricing,
    buy_edited: bool,
    pub reorder_level: Option<u32>,
    pub tax: ProductTaxOverrides,
    supplier_prices: SupplierPriceDraft,
    /// Pcs/Packet to save; `None` (a request from before the field) leaves the pack alone.
    pub packet_quantity: Option<NonZeroU32>,
    /// Pack Size, Unit and MRP to save; `None` (a request from before DEC-039) leaves them.
    pub label: Option<ProductLabel>,
}

impl ProductEntry {
    /// `+pq.value || 1` for blank and 0; other non-whole text is refused, not stored as a pack.
    ///
    /// # Errors
    /// [`ProductEntryError::InvalidPacketQuantity`], leaving the entry unchanged.
    pub fn apply_packet_quantity(&mut self, text: &str) -> Result<(), ProductEntryError> {
        // The authority keeps the pack in a Postgres integer.
        const LARGEST: u32 = 2_147_483_647;
        let text = text.trim();
        let pieces = if text.is_empty() {
            1
        } else if text.bytes().all(|b| b.is_ascii_digit()) {
            text.parse::<u32>()
                .ok()
                .filter(|&pieces| pieces <= LARGEST)
                .ok_or(ProductEntryError::InvalidPacketQuantity)?
                .max(1)
        } else {
            return Err(ProductEntryError::InvalidPacketQuantity);
        };
        self.packet_quantity = NonZeroU32::new(pieces);
        Ok(())
    }

    /// Reads the MRP field (`+mrp.value`): blank and 0, which the HTML shows for a product without
    /// one, are "not set"; otherwise exact rupees, never negative.
    ///
    /// # Errors
    /// [`ProductEntryError::InvalidMrp`], leaving the entry unchanged.
    pub fn apply_mrp(&mut self, text: &str) -> Result<(), ProductEntryError> {
        let text = text.trim();
        let mrp = if text.is_empty() {
            None
        } else {
            Some(Money::parse_rupees(text).map_err(|_| ProductEntryError::InvalidMrp)?)
        };
        self.label.get_or_insert_with(ProductLabel::default).mrp = mrp.filter(|mrp| !mrp.is_zero());
        Ok(())
    }

    /// The product this form edits, and whether it is new.
    pub const fn target(&self) -> (ProductId, bool) {
        match self.target {
            Target::New(id) => (id, true),
            Target::Existing(id) => (id, false),
        }
    }

    pub const fn pricing(&self) -> ProductPricing {
        self.pricing
    }

    pub fn apply_price(&mut self, input: ProductPriceInput) -> Result<(), ConfirmationError> {
        self.pricing.apply(input)?;
        self.buy_edited |= matches!(input, ProductPriceInput::Buy(_));
        Ok(())
    }

    pub fn effective_tax(&self) -> ResolvedProductTax<'_> {
        let (rate, hsn) = gst_defaults::defaults(self.item.trim());
        ResolvedProductTax {
            gst_rate: self.tax.gst_rate.unwrap_or(rate),
            cess: self.tax.cess.unwrap_or(0),
            hsn: self.tax.hsn().unwrap_or(hsn),
        }
    }
}

#[derive(Clone)]
#[cfg_attr(any(test, feature = "test-support"), derive(Debug, Eq, PartialEq))]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub(super) struct ProductDetails {
    pub(super) item: String,
    pub(super) brand: String,
    pub(super) reorder_level: u32,
    pub(super) tax: ProductTaxOverrides,
    #[cfg_attr(feature = "demo-fixture", serde(default))]
    pub(super) label: ProductLabel,
}

impl super::Catalog {
    /// `gstInfo(item)`: the keyword defaults, then the same-named product's overrides.
    /// Returns the total rate (GST plus cess) in basis points and the HSN.
    pub(in crate::confirmation) fn gst_info(&self, item: &str) -> (u32, String) {
        let (rate, hsn) = gst_defaults::defaults(item);
        let tax = self
            .product_id_by_exact_name(item)
            .and_then(|id| self.products.get(&id.value()))
            .and_then(|product| product.details.as_ref())
            .map(|details| &details.tax);
        match tax {
            None => (rate, hsn.to_owned()),
            Some(tax) => (
                tax.gst_rate.unwrap_or(rate) + tax.cess.unwrap_or(0),
                tax.hsn().unwrap_or(hsn).to_owned(),
            ),
        }
    }
}

pub(super) const fn owner(role: Role) -> Result<(), ProductEntryError> {
    match role {
        Role::Owner => Ok(()),
        Role::Manager => Err(ProductEntryError::AccessDenied),
    }
}

impl ConfirmationFixture {
    pub fn begin_product_entry(
        &self,
        role: Role,
        id: ProductId,
    ) -> Result<ProductEntry, ProductEntryError> {
        owner(role)?;
        if self.catalog.products.contains_key(&id.value()) {
            return Err(ProductEntryError::ProductIdInUse);
        }
        Ok(ProductEntry::blank(
            Target::New(id),
            ProductPricing::at_sell(Money::from_minor_units(0)),
            self.product_quote_draft(id),
        ))
    }

    /// Returns IDs of entered products without modifying the catalog.
    pub fn filter_products_by_brand(
        &self,
        role: Role,
        brand: Option<&str>,
    ) -> Result<Vec<ProductId>, ProductEntryError> {
        owner(role)?;
        Ok(self
            .catalog
            .products
            .iter()
            .filter_map(|(&id, product)| {
                let details = product.details.as_ref()?;
                brand
                    .is_none_or(|name| name == details.brand)
                    .then_some(ProductId::new(id))
            })
            .collect())
    }

    pub fn open_product_entry(
        &self,
        role: Role,
        id: ProductId,
    ) -> Result<ProductEntry, ProductEntryError> {
        owner(role)?;
        let product = self
            .catalog
            .products
            .get(&id.value())
            .ok_or(ProductEntryError::ProductNotFound)?;
        let target = Target::Existing(id);
        let supplier_prices = self.product_quote_draft(id);
        let mut entry = match &product.details {
            Some(details) => ProductEntry {
                target,
                item: details.item.clone(),
                brand: details.brand.clone(),
                pricing: product.pricing,
                buy_edited: false,
                reorder_level: Some(details.reorder_level),
                tax: details.tax.clone(),
                supplier_prices,
                packet_quantity: None,
                label: Some(details.label.clone()),
            },
            None => ProductEntry::blank(target, product.pricing, supplier_prices),
        };
        entry.packet_quantity = Some(product.pack);
        Ok(entry)
    }

    /// DEC-035: a first declaration converts the packets on hand; later, only zero stock changes.
    fn packet_terms(&self, form: &ProductEntry) -> Result<Option<ProductTerms>, ProductEntryError> {
        let Some(pack) = form.packet_quantity else {
            return Ok(None);
        };
        let (id, current, pieces) = match form.target {
            Target::New(id) => (id, NonZeroU32::MIN, 0),
            Target::Existing(id) => {
                let product = self
                    .catalog
                    .products
                    .get(&id.value())
                    .ok_or(ProductEntryError::ProductNotFound)?;
                (id, product.pack, product.stock)
            }
        };
        if pack == current {
            return Ok(None);
        }
        if pieces != 0 && self.checkout_products.contains_key(&id.value()) {
            return Err(ProductEntryError::PackChangeWithStock);
        }
        let sell = form.pricing.sell();
        if sell.minor_units() < 0 {
            return Err(ProductEntryError::Catalog(ConfirmationError::InvalidAmount));
        }
        Ok(Some(ProductTerms {
            pack,
            piece_price: self.form_piece_price(form, id),
            case_price: sell,
        }))
    }

    /// DEC-039: a piece sells at the MRP; with none set the piece price is zero ("not set").
    fn form_piece_price(&self, form: &ProductEntry, id: ProductId) -> Money {
        let label = form.label.as_ref().or_else(|| {
            self.catalog
                .products
                .get(&id.value())
                .and_then(|product| product.details.as_ref())
                .map(|details| &details.label)
        });
        label
            .and_then(ProductLabel::piece_rate)
            .unwrap_or(Money::from_minor_units(0))
    }

    pub fn save_product_entry(
        &mut self,
        role: Role,
        form: &ProductEntry,
    ) -> Result<(), ProductEntryError> {
        owner(role)?;
        let id = match form.target {
            Target::New(id) | Target::Existing(id) => id,
        };
        let item = form.item.trim();
        if item.is_empty() {
            return Err(ProductEntryError::ItemNameRequired);
        }
        let name = item.to_lowercase();
        for (&other, product) in &self.catalog.products {
            if other != id.value()
                && let Some(details) = &product.details
                && details.item.to_lowercase() == name
            {
                return Err(ProductEntryError::DuplicateName {
                    existing: details.item.clone(),
                });
            }
        }
        if form
            .label
            .as_ref()
            .and_then(|label| label.mrp)
            .is_some_and(|mrp| mrp.minor_units() < 0)
        {
            return Err(ProductEntryError::InvalidMrp);
        }
        let label = match &form.label {
            Some(label) => label.trimmed(),
            None => self
                .catalog
                .products
                .get(&id.value())
                .and_then(|product| product.details.as_ref())
                .map(|details| details.label.clone())
                .unwrap_or_default(),
        };
        let details = ProductDetails {
            item: item.to_owned(),
            brand: form.brand.trim().to_owned(),
            reorder_level: form.reorder_level.unwrap_or(self.product_reorder_default),
            tax: ProductTaxOverrides {
                gst_rate: form.tax.gst_rate,
                cess: form.tax.cess,
                hsn: form.tax.hsn().map(str::to_owned),
            },
            label,
        };
        let terms = self.packet_terms(form)?;
        // The HTML keeps one buy price: the purchasing one follows only a changed Buy price,
        // as the authority's `purchase_buy_minor` does.
        let buy_changed = match form.target {
            Target::New(_) => true,
            Target::Existing(id) => self
                .catalog
                .products
                .get(&id.value())
                .is_none_or(|product| product.pricing.buy() != form.pricing.buy()),
        };
        match form.target {
            Target::New(id) => {
                if self.catalog.products.contains_key(&id.value()) {
                    return Err(ProductEntryError::ProductIdInUse);
                }
                self.add_catalog_product(
                    id,
                    Product {
                        details: Some(details),
                        ..Product::new(0, form.pricing)
                    },
                )
                .map_err(ProductEntryError::Catalog)?;
                // A new product can be ordered and received like the seeded ones.
                self.register_purchase_product(crate::confirmation::PurchaseProduct {
                    id,
                    item: item.to_owned(),
                    buy_rate: form.pricing.buy(),
                })
                .map_err(ProductEntryError::Catalog)?;
                terms.map_or(Ok(()), |terms| {
                    self.set_checkout_product(id, terms)
                        .map_err(ProductEntryError::Catalog)
                })
            }
            Target::Existing(id) => {
                if form.pricing.sell().minor_units() < 0 {
                    return Err(ProductEntryError::Catalog(ConfirmationError::InvalidAmount));
                }
                if let Some(terms) = terms {
                    self.set_checkout_product(id, terms)
                        .map_err(ProductEntryError::Catalog)?;
                } else if form.label.is_some() {
                    // DEC-039: declared checkout terms follow the MRP as the piece price.
                    let piece = self.form_piece_price(form, id);
                    if let Some(current) = self.checkout_products.get_mut(&id.value()) {
                        current.piece_price = piece;
                    }
                }
                let revision = self
                    .terms_revision
                    .checked_add(1)
                    .ok_or(ProductEntryError::Catalog(ConfirmationError::Overflow))?;
                let product = self
                    .catalog
                    .products
                    .get_mut(&id.value())
                    .ok_or(ProductEntryError::ProductNotFound)?;
                let renamed = product.details.replace(details).map(|old| old.item);
                product.pricing = form.pricing;
                self.terms_revision = revision;
                if let Some(old) = renamed.filter(|old| old != item)
                    // Another product still of the old name keeps the row (L740).
                    && self.catalog.product_id_by_exact_name(&old).is_none()
                {
                    self.rename_manual_godown(&old, item);
                }
                Ok(())
            }
        }?;
        self.save_product_entry_prices(id, form, buy_changed);
        Ok(())
    }

    /// Adds a distinct synthetic product to the fixture catalog.
    pub fn add_product(
        &mut self,
        product: ProductId,
        stock: u32,
        price: Money,
    ) -> Result<(), ConfirmationError> {
        self.add_catalog_product(product, Product::new(stock, ProductPricing::at_sell(price)))
    }

    fn add_catalog_product(
        &mut self,
        id: ProductId,
        product: Product,
    ) -> Result<(), ConfirmationError> {
        let revision = self
            .terms_revision
            .checked_add(1)
            .ok_or(ConfirmationError::Overflow)?;
        let movement = self
            .movement_epoch
            .checked_add(1)
            .ok_or(ConfirmationError::Overflow)?;
        self.catalog.add(id, product)?;
        self.movement_epoch = movement;
        self.terms_revision = revision;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
