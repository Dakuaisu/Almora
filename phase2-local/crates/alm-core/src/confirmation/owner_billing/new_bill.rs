//! New Bill's one pricing result (`lineAmt` per row, `subtotal`, `totalPkts × loadingRate`):
//! every row amount, the loading charge and the bill amount New Bill shows come from here.

use crate::provisional_preview::{ProvisionalBillPreview, ProvisionalPreviewError};
use crate::{Money, ProductId, ProvisionalDraft};
use std::num::NonZeroU32;

use super::super::{ConfirmationError, ConfirmationFixture, ProposedPayment, Review};
use super::BillingDirectory;

/// One crate row as New Bill shows it: its rate and `rate × crates`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NewBillCrate {
    pub rate: Money,
    pub amount: Money,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NewBillItem {
    pub product_id: ProductId,
    pub name: String,
    /// In the line's unit: pieces for a Piece line.
    pub quantity: NonZeroU32,
    /// The rate per unit the line is billed at: the typed rate, else the unit's default.
    pub inclusive_unit_price: Money,
    pub amount: Money,
    /// Packet or Piece (DEC-039).
    pub unit: crate::SaleUnit,
    /// The rate was typed on the line rather than following the current price.
    pub typed: bool,
    /// Pieces per packet, for loading and the Pcs/Pkt column.
    pub pack: NonZeroU32,
}

/// The rate a New Bill line starts at for its unit (`fillItem`: `p.sellRate` for a Packet,
/// `p.mrp` for a Piece); `None` for a Piece of a product with no MRP.
pub(crate) fn default_rate(
    unit: crate::SaleUnit,
    sell: Money,
    label: Option<&crate::confirmation::ProductLabel>,
) -> Option<Money> {
    match unit {
        crate::SaleUnit::Case => Some(sell),
        crate::SaleUnit::Piece => label.and_then(crate::confirmation::ProductLabel::piece_rate),
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NewBillPricing {
    /// Ordinary gross lines in draft order.
    pub items: Vec<NewBillItem>,
    /// Exact GST breakdown, when representable; never required for ordinary billing.
    pub gst: Option<ProvisionalBillPreview>,
    /// The crate rows in draft order.
    pub crates: Vec<NewBillCrate>,
    /// Packets charged for loading: the lines' quantities and the crates' component packets.
    pub packets: u32,
    pub exact_packets: super::super::PacketRatio,
    /// Every row's amount added up (`subtotal`).
    pub items_total: Money,
    pub loading: Money,
    pub total: Money,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NewBillPricingError {
    Items(ProvisionalPreviewError),
    Crates(ConfirmationError),
    /// A Piece line with no typed rate whose product has no MRP (DEC-039).
    PieceRateRequired(ProductId),
}

impl From<ProvisionalPreviewError> for NewBillPricingError {
    fn from(error: ProvisionalPreviewError) -> Self {
        Self::Items(error)
    }
}

impl From<ConfirmationError> for NewBillPricingError {
    fn from(error: ConfirmationError) -> Self {
        Self::Crates(error)
    }
}

impl BillingDirectory {
    /// Prices a New Bill draft as it posts: ordinary lines at the authority's sell rates (or a
    /// pulled catalog's), crate rows at their copied rate (else the authority's crate rate),
    /// loading at the draft's rate per packet; the total is the rows plus loading.
    ///
    /// # Errors
    /// Rejects unknown products, invalid crate components, and overflow.
    pub fn new_bill_pricing(
        &self,
        authority: &ConfirmationFixture,
        catalog: Option<&[crate::projection::ProjectedProduct]>,
        draft: &ProvisionalDraft,
    ) -> Result<NewBillPricing, NewBillPricingError> {
        let ordinary = ProvisionalDraft::new(draft.id(), draft.lines().to_vec());
        // The GST split prices every line of a product alike, so it is left out once a line
        // carries its own unit or rate.
        let gst = if draft.lines().iter().any(|line| line.has_terms()) {
            None
        } else {
            match catalog {
                Some(catalog) => self.catalog_preview(catalog, &ordinary).ok(),
                None => self.preview(authority, &ordinary).ok(),
            }
        };
        let mut items = Vec::with_capacity(draft.lines().len());
        for line in draft.lines() {
            let id = line.product_id();
            let (name, default, pack) = match catalog {
                Some(catalog) => catalog.iter().find(|row| row.id == id.value()).map(|row| {
                    (
                        row.name.clone(),
                        default_rate(line.unit(), row.rate, Some(&row.label)),
                        NonZeroU32::new(row.pack).unwrap_or(NonZeroU32::MIN),
                    )
                }),
                None => self.bill_terms(authority, id).map(|(name, rate, _)| {
                    (
                        name.to_owned(),
                        default_rate(line.unit(), rate, authority.catalog.label(id)),
                        authority
                            .component_pack(id, crate::SaleUnit::Piece)
                            .unwrap_or(NonZeroU32::MIN),
                    )
                }),
            }
            .ok_or(ProvisionalPreviewError::UnknownProduct(id))?;
            let rate = line
                .rate()
                .or(default)
                .ok_or(NewBillPricingError::PieceRateRequired(id))?;
            if rate.minor_units() < 0 {
                return Err(NewBillPricingError::Crates(
                    ConfirmationError::InvalidAmount,
                ));
            }
            let quantity = line.quantity();
            let amount = rate
                .minor_units()
                .checked_mul(i64::from(quantity.get()))
                .ok_or(ProvisionalPreviewError::Overflow)?;
            items.push(NewBillItem {
                product_id: id,
                name,
                quantity,
                inclusive_unit_price: rate,
                amount: Money::from_minor_units(amount),
                unit: line.unit(),
                typed: line.rate().is_some(),
                pack,
            });
        }
        let mut crates_only = ProvisionalDraft::new(draft.id(), Vec::new());
        for row in draft.crate_rows() {
            crates_only.add_crate_row(row.clone());
        }
        let (rates, packs) = authority.crate_terms(&crates_only)?;
        let mut prices: Vec<_> = items.iter().map(|line| line.inclusive_unit_price).collect();
        prices.extend(rates.iter().copied());
        let review = Review {
            draft: draft.clone(),
            draft_revision: 0,
            terms_revision: 0,
            prices,
            payment: ProposedPayment::Legacy,
            payment_mode: super::super::PaymentMode::Cash,
            checkout: None,
            crate_packs: (!rates.is_empty()).then_some(packs),
            line_packs: draft
                .has_piece_lines()
                .then(|| items.iter().map(|item| item.pack).collect()),
        };
        let amounts = review.amounts()?;
        let mut crates = Vec::with_capacity(rates.len());
        for (row, rate) in draft.crate_rows().iter().zip(rates) {
            let amount = rate
                .minor_units()
                .checked_mul(i64::from(row.quantity().get()))
                .ok_or(ConfirmationError::Overflow)?;
            crates.push(NewBillCrate {
                rate,
                amount: Money::from_minor_units(amount),
            });
        }
        let ordinary_total = items.iter().try_fold(0_i64, |sum, row| {
            sum.checked_add(row.amount.minor_units())
                .ok_or(ConfirmationError::Overflow)
        })?;
        let items_total = crates.iter().try_fold(ordinary_total, |sum, row| {
            sum.checked_add(row.amount.minor_units())
                .ok_or(ConfirmationError::Overflow)
        })?;
        let loading = amounts.loading.minor_units();
        let total = items_total
            .checked_add(loading)
            .ok_or(ConfirmationError::Overflow)?;
        Ok(NewBillPricing {
            items,
            gst,
            crates,
            packets: amounts.packets,
            exact_packets: amounts.exact_packets,
            items_total: Money::from_minor_units(items_total),
            loading: Money::from_minor_units(loading),
            total: Money::from_minor_units(total),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::confirmation::{ProductTerms, Role};
    use crate::{CrateComponent, CrateRow, DraftId, ProductId, SaleUnit};
    use std::num::NonZeroU32;

    #[test]
    fn ordinary_gross_pricing_accepts_a_non_exact_gst_split() {
        let id = ProductId::new(2);
        let mut authority =
            ConfirmationFixture::new(ProductId::new(1), 0, Money::from_minor_units(0)).unwrap();
        let mut form = authority.begin_product_entry(Role::Owner, id).unwrap();
        form.item = "Synthetic product".into();
        form.apply_price(crate::confirmation::ProductPriceInput::Buy(
            Money::from_minor_units(70_000),
        ))
        .unwrap();
        form.apply_price(crate::confirmation::ProductPriceInput::Sell(
            Money::from_minor_units(100_000),
        ))
        .unwrap();
        authority.save_product_entry(Role::Owner, &form).unwrap();
        let directory = BillingDirectory {
            customers: vec![],
            products: vec![super::super::DirectoryProduct {
                id,
                name: "Synthetic product",
                provisional_rate: Money::from_minor_units(100_000),
                gst_basis_points: 1800,
                pack_size: "",
                uom: "",
                packet_quantity: 1,
                mrp: Some(Money::from_minor_units(120_000)),
            }],
        };
        let draft = ProvisionalDraft::new(
            DraftId::new(1),
            vec![crate::DraftLine::new(id, NonZeroU32::MIN)],
        );
        let pricing = directory
            .new_bill_pricing(&authority, None, &draft)
            .unwrap();
        assert_eq!(pricing.total, Money::from_minor_units(100_000));
        assert_eq!(pricing.gst, None);
        assert_eq!(
            directory.preview(&authority, &draft),
            Err(ProvisionalPreviewError::UnsupportedRounding)
        );
        let catalog = [crate::projection::ProjectedProduct {
            id: id.value(),
            name: "Synthetic product".into(),
            rate: Money::from_minor_units(100_000),
            label: crate::confirmation::ProductLabel::default(),
            pack: 1,
        }];
        let manager = directory
            .new_bill_pricing(&authority, Some(&catalog), &draft)
            .unwrap();
        assert_eq!(manager.total, Money::from_minor_units(100_000));
        assert_eq!(manager.gst, None);
    }

    #[test]
    fn new_bill_shows_the_rate_the_bill_posts_at_and_not_the_directorys_own() {
        use crate::confirmation::demo_fixture::{directory, fixture};
        use crate::confirmation::owner_billing::priced_draft;
        let (authority, directory) = (fixture().unwrap(), directory());
        let line = |id| crate::DraftLine::new(ProductId::new(id), NonZeroU32::MIN);
        let draft = ProvisionalDraft::new(DraftId::new(1), vec![line(1), line(2)]);
        let shown = directory
            .new_bill_pricing(&authority, None, &draft)
            .unwrap();
        let posts = priced_draft(&authority, Role::Manager, &draft).unwrap();
        assert_eq!(shown.total, posts.total);
        for (item, line) in shown.items.iter().zip(&posts.lines) {
            assert_eq!(item.inclusive_unit_price, line.unit_price);
            let own = directory
                .products
                .iter()
                .find(|product| product.id == item.product_id)
                .unwrap()
                .provisional_rate;
            assert_ne!(own, line.unit_price, "the directory's own rate differs");
        }
    }

    #[test]
    fn fractional_crates_use_the_same_bill_rounding_in_review_and_new_bill() {
        let product = ProductId::new(1);
        let mut authority =
            ConfirmationFixture::new(product, 10, Money::from_minor_units(5000)).unwrap();
        authority
            .set_checkout_product(
                product,
                ProductTerms {
                    pack: NonZeroU32::new(3).unwrap(),
                    piece_price: Money::from_minor_units(100),
                    case_price: Money::from_minor_units(300),
                },
            )
            .unwrap();
        authority
            .set_crate_rate(Money::from_minor_units(5000))
            .unwrap();
        let mut draft = ProvisionalDraft::new(DraftId::new(1), vec![])
            .with_loading_rate(Money::from_minor_units(149));
        draft.add_crate_row(CrateRow::new(
            NonZeroU32::MIN,
            vec![CrateComponent::new(
                product,
                NonZeroU32::MIN,
                SaleUnit::Piece,
            )],
        ));
        authority.register_draft(draft.clone()).unwrap();

        let review = authority
            .review(Role::Owner, draft.id())
            .unwrap()
            .amounts()
            .unwrap();
        let new_bill = BillingDirectory::default()
            .new_bill_pricing(&authority, None, &draft)
            .unwrap();

        assert_eq!(
            (
                review.exact_packets.numerator(),
                review.exact_packets.denominator()
            ),
            (1, 3)
        );
        assert_eq!(review.loading.minor_units(), 50);
        assert_eq!(review.total.minor_units(), 5050);
        assert_eq!(new_bill.exact_packets, review.exact_packets);
        assert_eq!(new_bill.total, review.total);
    }
}
