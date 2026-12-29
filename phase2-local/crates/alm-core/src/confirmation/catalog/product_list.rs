//! Products screen (legacy VIEWS.products): price list rows, brand chips and the edit form text.
use std::collections::{BTreeMap, BTreeSet};

use crate::confirmation::{ConfirmationError, ConfirmationFixture, ProductPriceInput};
use crate::{Money, ProductId, Role};

use super::product_entry::owner;
use super::{ProductEntry, ProductEntryError, StockStatus};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProductListRow {
    pub product: ProductId,
    pub item: String,
    pub brand: String,
    pub buy: Money,
    pub sell: Money,
    /// `((sell - buy) / buy * 100).toFixed(1) + "%"`, or `None` when buy is 0 (shown "—").
    pub margin_percent: Option<String>,
    pub on_hand: i64,
    pub stock: super::StockQuantity,
    pub status: StockStatus,
    /// Pack Size, Unit and MRP (DEC-039).
    pub label: super::ProductLabel,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProductList {
    pub rows: Vec<ProductListRow>,
    /// Distinct non-empty brands, sorted, for the filter chips.
    pub brands: Vec<String>,
}

/// The edit form as typed; blank prices keep the current value, blank reorder uses the default.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ProductText<'a> {
    pub item: &'a str,
    pub brand: &'a str,
    pub buy: &'a str,
    pub sell: &'a str,
    pub reorder_level: &'a str,
}

/// One decimal of a percent, rounded half away from zero on exact integers.
fn margin_percent(buy: Money, sell: Money) -> Option<String> {
    let buy = i128::from(buy.minor_units());
    if buy == 0 {
        return None;
    }
    let tenths_x2 = (i128::from(sell.minor_units()) - buy) * 2_000 / buy;
    let tenths = (tenths_x2 + tenths_x2.signum()) / 2;
    if tenths == 0 {
        return None;
    }
    let sign = if tenths < 0 { "-" } else { "" };
    let abs = tenths.unsigned_abs();
    Some(format!("{sign}{}.{}%", abs / 10, abs % 10))
}

/// Which price box the user last typed in (`buy` / `marg` / `sell` input listeners).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PriceField {
    Buy,
    Margin,
    Sell,
}

/// `+input.value || 0` for a price box; the margin may be negative when sell is below buy.
fn price_text(text: &str, signed: bool) -> Result<Money, ProductEntryError> {
    let invalid = || ProductEntryError::Catalog(ConfirmationError::InvalidAmount);
    let text = text.trim();
    if text.is_empty() {
        return Ok(Money::from_minor_units(0));
    }
    match text.strip_prefix('-') {
        Some(rest) if signed => Money::parse_rupees(rest)
            .ok()
            .and_then(|m| m.minor_units().checked_neg())
            .map(Money::from_minor_units)
            .ok_or_else(invalid),
        _ => Money::parse_rupees(text).map_err(|_| invalid()),
    }
}

impl ProductEntry {
    /// The live price recalculation (`recalc`): applies each changed price field in the order
    /// typed, on the entry's current prices (HTML L7690-7694: typing buy or margin sets sell,
    /// typing sell sets margin). The entry's prices are replaced; nothing is saved.
    ///
    /// # Errors
    /// Rejects inexact or negative buy/sell text and arithmetic overflow, leaving prices unchanged.
    pub fn preview_prices(
        &mut self,
        buy: &str,
        margin: &str,
        sell: &str,
        changed: &[PriceField],
    ) -> Result<(), ProductEntryError> {
        let mut next = self.clone();
        for &field in changed {
            let input = match field {
                PriceField::Buy => ProductPriceInput::Buy(price_text(buy, false)?),
                PriceField::Margin => ProductPriceInput::Margin(price_text(margin, true)?),
                PriceField::Sell => ProductPriceInput::Sell(price_text(sell, false)?),
            };
            next.apply_price(input)
                .map_err(ProductEntryError::Catalog)?;
        }
        *self = next;
        Ok(())
    }

    /// Applies typed text with the HTML's order (buy first, then sell; margin follows).
    ///
    /// # Errors
    /// Rejects amounts that are not exact non-negative rupees and non-numeric reorder levels.
    pub fn apply_text(&mut self, text: &ProductText<'_>) -> Result<(), ProductEntryError> {
        let invalid = ProductEntryError::Catalog(ConfirmationError::InvalidAmount);
        self.item = text.item.trim().to_owned();
        self.brand = text.brand.trim().to_owned();
        for (value, input) in [
            (
                text.buy,
                ProductPriceInput::Buy as fn(Money) -> ProductPriceInput,
            ),
            (text.sell, ProductPriceInput::Sell),
        ] {
            if !value.trim().is_empty() {
                let money = Money::parse_rupees(value).map_err(|_| invalid.clone())?;
                self.apply_price(input(money))
                    .map_err(ProductEntryError::Catalog)?;
            }
        }
        let reorder = text.reorder_level.trim();
        self.reorder_level = if reorder.is_empty() {
            None
        } else if reorder.bytes().all(|b| b.is_ascii_digit()) {
            Some(reorder.parse().map_err(|_| invalid.clone())?)
        } else {
            return Err(invalid);
        };
        Ok(())
    }
}

impl ConfirmationFixture {
    /// Owner-only price list in catalog order, filtered by brand and a case-insensitive name.
    pub fn product_list(
        &self,
        role: Role,
        query: &str,
        brand: Option<&str>,
    ) -> Result<ProductList, ProductEntryError> {
        owner(role)?;
        let needle = query.to_lowercase();
        let mut brands = BTreeSet::new();
        let mut rows = Vec::new();
        for (id, on_hand, reorder) in self
            .catalog
            .order_planner_stock(self.product_reorder_default)
        {
            let Some(product) = self.catalog.products.get(&id.value()) else {
                continue;
            };
            let Some(details) = product.details.as_ref() else {
                continue;
            };
            if !details.brand.is_empty() {
                brands.insert(details.brand.clone());
            }
            if brand.is_some_and(|b| b != details.brand)
                || !details.item.to_lowercase().contains(&needle)
            {
                continue;
            }
            let pricing = product.pricing;
            rows.push(ProductListRow {
                product: id,
                item: details.item.clone(),
                brand: details.brand.clone(),
                buy: pricing.buy(),
                sell: pricing.sell(),
                margin_percent: margin_percent(pricing.buy(), pricing.sell()),
                on_hand,
                stock: product.quantity(),
                label: details.label.clone(),
                status: if product.quantity().is_out() {
                    StockStatus::Out
                } else if product.quantity().is_low(reorder) {
                    StockStatus::Low
                } else {
                    StockStatus::Ok
                },
            });
        }
        Ok(ProductList {
            rows,
            brands: brands.into_iter().collect(),
        })
    }

    /// Names that more than one product has, ignoring case and the spaces around them, once each as
    /// the second product spells them. A save refuses such a name, but two devices can each send
    /// one at the same moment, and the shop's old books may hold one.
    pub fn duplicate_product_names(&self) -> Vec<&str> {
        let mut seen = BTreeMap::new();
        let mut twice = Vec::new();
        let details = self
            .catalog
            .products
            .values()
            .filter_map(|p| p.details.as_ref());
        for details in details {
            let count = seen
                .entry(details.item.trim().to_lowercase())
                .and_modify(|count| *count += 1_u32)
                .or_insert(1);
            if *count == 2 {
                twice.push(details.item.as_str());
            }
        }
        twice
    }

    /// The Owner item autocomplete: item or brand containing `query`, catalog order, at most 40.
    pub fn product_suggestions(
        &self,
        role: Role,
        query: &str,
    ) -> Result<Vec<ProductListRow>, ProductEntryError> {
        self.suggestions(role, query, true)
    }

    /// As [`Self::product_suggestions`], by the item's name alone: the Godown's box (L10965).
    pub fn item_suggestions(
        &self,
        role: Role,
        query: &str,
    ) -> Result<Vec<ProductListRow>, ProductEntryError> {
        self.suggestions(role, query, false)
    }

    fn suggestions(
        &self,
        role: Role,
        query: &str,
        brands: bool,
    ) -> Result<Vec<ProductListRow>, ProductEntryError> {
        let needle = query.trim().to_lowercase();
        let mut rows = self.product_list(role, "", None)?.rows;
        rows.retain(|row| {
            row.item.to_lowercase().contains(&needle)
                || (brands && row.brand.to_lowercase().contains(&needle))
        });
        rows.truncate(40);
        Ok(rows)
    }

    /// A product ID above every catalog product, for a new entry.
    pub fn next_product_id(&self, role: Role) -> Result<ProductId, ProductEntryError> {
        owner(role)?;
        // A closed order can still carry frozen stock attribution after its product is gone.
        let history = self
            .purchase_orders(role)
            .map_err(|_| ProductEntryError::AccessDenied)?
            .iter()
            .flat_map(|o| &o.items)
            .flat_map(|line| {
                line.line
                    .product_id
                    .into_iter()
                    .chain((0..line.receipts().len()).filter_map(|index| {
                        if let Some(super::super::purchase_orders::ReceiptInventory::Applied(
                            product,
                            _,
                        )) = line.receipt_inventory(index)
                        {
                            Some(product)
                        } else {
                            None
                        }
                    }))
            });
        self.catalog
            .product_ids()
            .chain(history)
            .map(ProductId::value)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .map(ProductId::new)
            .ok_or(ProductEntryError::Catalog(ConfirmationError::Overflow))
    }
}

#[cfg(test)]
mod tests {
    use super::{ProductText, margin_percent};
    use crate::confirmation::demo_fixture::fixture;
    use crate::confirmation::{ConfirmationError, ProductEntryError, StockStatus};
    use crate::{Money, ProductId, Role};

    #[test]
    fn preview_recalculates_like_the_price_listeners() {
        use super::PriceField;
        let fixture = fixture().unwrap();
        let mut entry = fixture
            .open_product_entry(Role::Owner, ProductId::new(2))
            .unwrap();
        entry
            .preview_prices("38", "", "62.50", &[PriceField::Buy, PriceField::Sell])
            .unwrap();
        let p = entry.pricing();
        assert_eq!(
            (
                p.buy().minor_units(),
                p.margin().minor_units(),
                p.sell().minor_units()
            ),
            (3_800, 2_450, 6_250)
        );
        // Un-named box texts are ignored: only buy is applied, using the entry's own margin.
        entry
            .preview_prices("40", "999", "999", &[PriceField::Buy])
            .unwrap();
        assert_eq!(
            (
                entry.pricing().buy().minor_units(),
                entry.pricing().margin().minor_units(),
                entry.pricing().sell().minor_units()
            ),
            (4_000, 2_450, 6_450)
        );
        // Only margin is applied, using the entry's own buy.
        entry
            .preview_prices("999", "-2", "999", &[PriceField::Margin])
            .unwrap();
        assert_eq!(
            (
                entry.pricing().buy().minor_units(),
                entry.pricing().margin().minor_units(),
                entry.pricing().sell().minor_units()
            ),
            (4_000, -200, 3_800)
        );
        // Only sell is applied, using the entry's own buy.
        entry
            .preview_prices("999", "999", "30", &[PriceField::Sell])
            .unwrap();
        assert_eq!(
            (
                entry.pricing().buy().minor_units(),
                entry.pricing().margin().minor_units(),
                entry.pricing().sell().minor_units()
            ),
            (4_000, -1_000, 3_000)
        );
        // Order matters: Sell then Buy keeps the new margin; Buy then Sell sets margin from the new buy.
        let mut sell_then_buy = entry.clone();
        sell_then_buy
            .preview_prices("50", "", "70", &[PriceField::Sell, PriceField::Buy])
            .unwrap();
        assert_eq!(
            (
                sell_then_buy.pricing().buy().minor_units(),
                sell_then_buy.pricing().margin().minor_units(),
                sell_then_buy.pricing().sell().minor_units()
            ),
            (5_000, 3_000, 8_000)
        );
        let mut buy_then_sell = entry.clone();
        buy_then_sell
            .preview_prices("50", "", "70", &[PriceField::Buy, PriceField::Sell])
            .unwrap();
        assert_eq!(
            (
                buy_then_sell.pricing().buy().minor_units(),
                buy_then_sell.pricing().margin().minor_units(),
                buy_then_sell.pricing().sell().minor_units()
            ),
            (5_000, 2_000, 7_000)
        );
        // Buy then Margin sets sell = new buy + new margin.
        let mut buy_then_margin = entry.clone();
        buy_then_margin
            .preview_prices("50", "15", "999", &[PriceField::Buy, PriceField::Margin])
            .unwrap();
        assert_eq!(
            (
                buy_then_margin.pricing().buy().minor_units(),
                buy_then_margin.pricing().margin().minor_units(),
                buy_then_margin.pricing().sell().minor_units()
            ),
            (5_000, 1_500, 6_500)
        );
        let before = entry.clone();
        assert!(
            entry
                .preview_prices("-1", "", "", &[PriceField::Buy])
                .is_err()
        );
        assert!(
            entry
                .preview_prices("1", "x", "", &[PriceField::Margin])
                .is_err()
        );
        assert!(
            entry
                .preview_prices("1", "", "abc", &[PriceField::Sell])
                .is_err()
        );
        assert_eq!(entry, before);
    }

    #[test]
    fn suggestions_match_item_or_brand_for_the_owner_only() {
        let mut fixture = fixture().unwrap();
        let mut form = fixture
            .open_product_entry(Role::Owner, ProductId::new(2))
            .unwrap();
        form.brand = "Fizz Co".into();
        fixture.save_product_entry(Role::Owner, &form).unwrap();
        let names = |q| -> Vec<String> {
            fixture
                .product_suggestions(Role::Owner, q)
                .unwrap()
                .into_iter()
                .map(|r| r.item)
                .collect()
        };
        assert_eq!(names("fizz"), ["Synthetic Soda"]);
        // The Godown's box looks in the names alone.
        let named = |q| fixture.item_suggestions(Role::Owner, q).unwrap().len();
        assert_eq!([named("fizz"), named("SODA"), named("")], [0, 1, 2]);
        assert_eq!(
            fixture.item_suggestions(Role::Manager, ""),
            Err(ProductEntryError::AccessDenied)
        );
        assert_eq!(names("LIME"), ["Synthetic Lime"]);
        assert_eq!(names("").len(), 2);
        assert_eq!(
            fixture.product_suggestions(Role::Manager, ""),
            Err(ProductEntryError::AccessDenied)
        );
    }

    #[test]
    fn names_two_products_share_are_listed_once() {
        let mut fixture = fixture().unwrap();
        assert!(fixture.duplicate_product_names().is_empty());
        for (id, item) in [
            (7, " synthetic SODA"),
            (8, "Synthetic Soda"),
            (9, "Another"),
        ] {
            fixture
                .add_product(ProductId::new(id), 0, Money::from_minor_units(100))
                .unwrap();
            fixture.catalog.products.get_mut(&id).unwrap().details =
                Some(super::super::product_entry::ProductDetails {
                    item: item.into(),
                    brand: String::new(),
                    reorder_level: 0,
                    tax: crate::confirmation::ProductTaxOverrides::default(),
                    label: super::super::ProductLabel::default(),
                });
        }
        assert_eq!(fixture.duplicate_product_names(), [" synthetic SODA"]);
    }

    #[test]
    fn margin_percent_follows_to_fixed_one() {
        let m = |b, s| margin_percent(Money::from_minor_units(b), Money::from_minor_units(s));
        assert_eq!(m(7_000, 12_050), Some("72.1%".into()));
        assert_eq!(m(3_000, 3_100), Some("3.3%".into()));
        assert_eq!(m(0, 100), None);
        assert_eq!(m(100, 100), None);
        assert_eq!(m(1_000, 900), Some("-10.0%".into()));
    }

    #[test]
    fn product_list_and_text_form_follow_core_pricing() {
        let mut fixture = fixture().unwrap();
        let id = fixture.next_product_id(Role::Owner).unwrap();
        assert_eq!(id, ProductId::new(3));
        let mut entry = fixture.begin_product_entry(Role::Owner, id).unwrap();
        let text = ProductText {
            item: " Synthetic Tonic ",
            brand: "Synthetic Co",
            buy: "30",
            sell: "31",
            reorder_level: "4",
        };
        entry.apply_text(&text).unwrap();
        assert_eq!(entry.pricing().margin().minor_units(), 100);
        fixture.save_product_entry(Role::Owner, &entry).unwrap();
        let list = fixture.product_list(Role::Owner, "", None).unwrap();
        let tonic = list.rows.iter().find(|r| r.product == id).unwrap();
        assert_eq!(
            (
                tonic.item.as_str(),
                tonic.buy.minor_units(),
                tonic.sell.minor_units()
            ),
            ("Synthetic Tonic", 3_000, 3_100)
        );
        assert_eq!(tonic.margin_percent.as_deref(), Some("3.3%"));
        assert_eq!(tonic.status, StockStatus::Out);
        assert_eq!(list.brands, ["Synthetic Co"]);
        let only = fixture
            .product_list(Role::Owner, "", Some("Synthetic Co"))
            .unwrap();
        assert_eq!(only.rows.len(), 1);
        assert_eq!(
            fixture
                .product_list(Role::Owner, "LIME", None)
                .unwrap()
                .rows
                .len(),
            1
        );
        let mut bad = fixture.open_product_entry(Role::Owner, id).unwrap();
        assert_eq!(
            bad.apply_text(&ProductText {
                buy: "-1",
                ..text.clone()
            }),
            Err(ProductEntryError::Catalog(ConfirmationError::InvalidAmount))
        );
        assert_eq!(
            fixture.product_list(Role::Manager, "", None),
            Err(ProductEntryError::AccessDenied)
        );
    }
}
