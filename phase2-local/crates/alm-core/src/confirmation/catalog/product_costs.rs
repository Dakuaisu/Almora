//! Products' Avg Cost and Opening Stock Cost (HTML `editProduct` L7657-7666, L7805-7806), and
//! the GST %, Cess % and HSN fields read as the HTML reads them. Costs are the Owner's (DEC-034).
use super::ProductId;
use crate::Money;
use crate::Role;
use crate::confirmation::ConfirmationFixture;

/// Avg Cost and Opening Stock Cost as saved on Products.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ProductCosts {
    /// The running average a receipt blends into (`applyReceiptCost`); `None` (blank or 0)
    /// leaves no average, so the buy price stands in for it, as `avgCostOf` does.
    pub average: Option<Money>,
    /// The cost of the opening stock still on hand (the FIFO "Opening stock" layer). 0 is
    /// automatic, as in the HTML (L1234): it costs the average, else the buy price. `None`
    /// leaves it as it is.
    pub opening: Option<Money>,
}

/// Reads a GST % or Cess % box: blank is automatic; otherwise a percentage with at most two
/// decimals, in basis points.
///
/// `None` for text that is not such a percentage, or a negative one.
pub fn parse_percent(text: &str) -> Option<Option<u32>> {
    let text = text.trim();
    if text.is_empty() {
        return Some(None);
    }
    let money = Money::parse_rupees(text).ok()?;
    u32::try_from(money.minor_units()).ok().map(Some)
}

/// A percentage in basis points as the form shows it (`12.5`, `40`).
pub fn percent_text(basis_points: u32) -> String {
    let whole = basis_points / 100;
    match basis_points % 100 {
        0 => whole.to_string(),
        cents if cents % 10 == 0 => format!("{whole}.{}", cents / 10),
        cents => format!("{whole}.{cents:02}"),
    }
}

impl ConfirmationFixture {
    /// The product's Avg Cost as the form shows it (`p.avgCost`, else the buy price) and the
    /// cost of its opening stock on hand, when there is one.
    ///
    /// # Errors
    /// Denies Managers.
    pub fn product_costs(
        &self,
        role: Role,
        id: ProductId,
    ) -> Result<(Money, Option<Money>), super::ProductEntryError> {
        super::product_entry::owner(role)?;
        Ok((self.average_or_buy(id), self.catalog.opening_cost(id)))
    }

    /// `avgCostOf`: an average above 0, else the buy price.
    fn average_or_buy(&self, id: ProductId) -> Money {
        self.purchases
            .average_cost(id)
            .filter(|average| average.minor_units() > 0)
            .or_else(|| self.catalog.product_buy(id))
            .unwrap_or_else(|| Money::from_minor_units(0))
    }

    /// Saves Avg Cost and Opening Stock Cost: the average a later receipt blends from, and the
    /// cost of the opening stock still in its lots. Bills keep the cost they were sold at.
    ///
    /// # Errors
    /// Denies Managers.
    pub fn set_product_costs(
        &mut self,
        role: Role,
        id: ProductId,
        costs: ProductCosts,
    ) -> Result<(), super::ProductEntryError> {
        super::product_entry::owner(role)?;
        match costs.average.filter(|average| average.minor_units() > 0) {
            Some(average) => self.purchases.set_average(id, average),
            None => self.purchases.clear_average(id),
        }
        if let Some(opening) = costs.opening {
            let opening = if opening.minor_units() > 0 {
                opening
            } else {
                self.average_or_buy(id)
            };
            self.catalog.set_opening_cost(id, opening);
        }
        Ok(())
    }
}

impl super::Catalog {
    /// The product's GST %, Cess % and HSN overrides, when it has details.
    pub(in crate::confirmation) fn product_tax(
        &self,
        id: ProductId,
    ) -> Option<super::ProductTaxOverrides> {
        let product = self.products.get(&id.value())?;
        Some(product.details.as_ref()?.tax.clone())
    }

    fn product_buy(&self, id: ProductId) -> Option<Money> {
        self.products.get(&id.value()).map(|p| p.pricing.buy())
    }

    /// The cost per packet of the opening stock on hand, when its lots share one.
    fn opening_cost(&self, id: ProductId) -> Option<Money> {
        let product = self.products.get(&id.value())?;
        let mut costs = product
            .lots
            .iter()
            .filter(|lot| lot.date.is_none() && lot.remaining > 0)
            .map(|lot| lot.unit_cost);
        let first = costs.next()??;
        costs
            .all(|cost| cost == Some(first))
            .then(|| Money::from_minor_units(first))
    }

    fn set_opening_cost(&mut self, id: ProductId, cost: Money) {
        if let Some(product) = self.products.get_mut(&id.value()) {
            for lot in product
                .lots
                .iter_mut()
                .filter(|lot| lot.date.is_none() && lot.remaining > 0)
            {
                lot.unit_cost = Some(cost.minor_units());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_percent, percent_text};

    #[test]
    fn percentages_are_read_and_written_as_the_form_shows_them() {
        assert_eq!(parse_percent(" "), Some(None));
        assert_eq!(parse_percent("12.5"), Some(Some(1_250)));
        assert_eq!(parse_percent("0"), Some(Some(0)));
        assert_eq!(parse_percent("-1"), None);
        assert_eq!(parse_percent("abc"), None);
        assert_eq!(parse_percent("1.234"), None);
        assert_eq!(percent_text(4_000), "40");
        assert_eq!(percent_text(1_250), "12.5");
        assert_eq!(percent_text(1_205), "12.05");
    }
}
