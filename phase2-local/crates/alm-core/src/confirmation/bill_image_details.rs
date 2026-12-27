//! Per-line PACK/MRP details and the customer's contact for the bill image, from the live
//! directory or from a reopened archive. Both read the same directory-derived values.
use super::bill_image::BillImageLine;
use super::owner_billing::BillingDirectory;
use crate::synthetic_read_model::Records;
use crate::{Money, ProductId};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BillImageDetails {
    pub lines: Vec<BillImageLine>,
    pub customer_mobile: String,
    pub customer_address: String,
    /// The bill's loading charge per packet (`s.loadingRate`); `None` when unknown.
    pub loading_rate: Option<Money>,
}

impl BillingDirectory {
    /// Details for a bill to `customer` over `products`: the contact of the listed customer
    /// `customer_id` (by id, as the HTML's `cid`, so a namesake's number is never used), else of
    /// the first customer of that name.
    pub fn bill_image_details(
        &self,
        customer: &str,
        customer_id: Option<&str>,
        products: impl IntoIterator<Item = ProductId>,
    ) -> BillImageDetails {
        let lines = products
            .into_iter()
            .map(|id| {
                self.products
                    .iter()
                    .find(|product| product.id == id)
                    .map_or_else(BillImageLine::default, |product| BillImageLine {
                        pack: product.pack(),
                        packet_quantity: product.packet_quantity.max(1),
                        mrp: product.mrp,
                        contents: String::new(),
                        crate_mrp: None,
                    })
            })
            .collect();
        let contact = match customer_id {
            Some(id) => self.customers.iter().find(|c| c.id == id),
            None => self.customers.iter().find(|c| c.name == customer),
        };
        BillImageDetails {
            lines,
            customer_mobile: contact.map_or_else(String::new, |c| c.mobile.to_owned()),
            customer_address: contact.map_or_else(String::new, |c| c.address()),
            loading_rate: None,
        }
    }
}

impl Records {
    /// Details for archived sale `sale_id`; the MRP comes from the product of the same item
    /// name (`prodOfLine`). `None` when the sale is not archived.
    pub fn bill_image_details(&self, sale_id: &str) -> Option<BillImageDetails> {
        let sale = self.sales.iter().find(|sale| sale.id == sale_id)?;
        let lines = sale
            .lines
            .iter()
            .map(|line| {
                let product = self.products.iter().find(|p| p.item == line.item);
                // DEC-039 archives copy each line's MRP; older ones take the product's.
                let mrp = if sale.line_labels {
                    line.mrp_minor.map(Money::from_minor_units)
                } else {
                    product.map(|p| Money::from_minor_units(p.mrp_minor))
                };
                let (contents, crate_mrp) = match &line.kind {
                    crate::synthetic_read_model::LineKind::Item => (String::new(), None),
                    crate::synthetic_read_model::LineKind::Crate { components } => (
                        super::bill_image::crate_contents(
                            components
                                .iter()
                                .map(|c| (c.item.as_str(), c.quantity, c.piece)),
                        ),
                        // `prodOfLine`: an archived item's MRP and pack are its product's.
                        super::bill_image::crate_worth(components.iter().map(|c| {
                            let product = self.products.iter().find(|p| p.item == c.item);
                            (
                                c.quantity,
                                c.piece,
                                product.map(|p| Money::from_minor_units(p.mrp_minor)),
                                product.map_or(1, |p| p.packet_quantity),
                            )
                        })),
                    ),
                };
                BillImageLine {
                    pack: format!("{} {}", line.pack, line.uom).trim().to_owned(),
                    packet_quantity: line.packet_quantity.max(1),
                    mrp: mrp.filter(|mrp| mrp.minor_units() > 0),
                    contents,
                    crate_mrp,
                }
            })
            .collect();
        let contact = self.customers.iter().find(|c| c.name == sale.customer);
        Some(BillImageDetails {
            lines,
            customer_mobile: contact.map_or_else(String::new, |c| c.mobile.clone()),
            customer_address: contact.map_or_else(String::new, |c| c.address.clone()),
            loading_rate: sale.loading_rate_minor.map(Money::from_minor_units),
        })
    }
}

impl super::ConfirmationFixture {
    /// The Pack Size, Unit and MRP an ordinary line of a posted bill was sold with (DEC-039);
    /// `None` for a line posted before they were recorded.
    pub(in crate::confirmation) fn posted_line_label(
        &self,
        id: super::DraftId,
        index: usize,
    ) -> Option<&super::ProductLabel> {
        self.posted_sale_items
            .get(&id)
            .and_then(|lines| lines.get(index))
            .and_then(|line| line.label.as_ref())
    }

    /// The pieces per packet an ordinary line of a posted bill was sold with.
    pub(in crate::confirmation) fn posted_line_pack(
        &self,
        id: super::DraftId,
        index: usize,
    ) -> std::num::NonZeroU32 {
        let review = self.current_sales.get(&id).map(|sale| &sale.0);
        review
            .and_then(|review| review.line_packs.as_ref()?.get(index).copied())
            .or_else(|| self.catalog.sale_line_pack(id, index))
            .unwrap_or(std::num::NonZeroU32::MIN)
    }

    /// Bill image details for a posted bill's lines, from what each line was sold with: its
    /// pack text, MRP and pack (the HTML's `li.packSize`, `li.uom`, `li.mrp`, `li.packetQty`).
    /// A line posted before these were recorded shows none (no current product data).
    ///
    /// # Errors
    /// As [`Self::bill_image_extras`].
    pub fn posted_bill_image_lines(
        &self,
        role: crate::Role,
        id: super::DraftId,
    ) -> Result<Vec<BillImageLine>, super::ConfirmationError> {
        let (review, _) = self.current_sale(role, id)?;
        let draft = review.draft();
        let mut lines: Vec<BillImageLine> = (0..draft.lines().len())
            .map(|index| {
                let label = self.posted_line_label(id, index);
                BillImageLine {
                    pack: label.map_or_else(String::new, super::ProductLabel::pack),
                    packet_quantity: self.posted_line_pack(id, index).get(),
                    mrp: label.and_then(|label| label.mrp),
                    contents: String::new(),
                    crate_mrp: None,
                }
            })
            .collect();
        // A crate's items follow the bill's item lines, each with the MRP and pack it was sold
        // with, as the HTML's components carry theirs.
        let mut component = draft.lines().len();
        for row in draft.crate_rows() {
            let items: Vec<_> = row
                .components()
                .iter()
                .map(|c| {
                    let item = (
                        c.quantity.get(),
                        c.unit == crate::SaleUnit::Piece,
                        self.posted_line_label(id, component)
                            .and_then(|label| label.mrp),
                        self.posted_line_pack(id, component).get(),
                    );
                    component += 1;
                    item
                })
                .collect();
            lines.push(BillImageLine {
                packet_quantity: 1,
                crate_mrp: super::bill_image::crate_worth(items),
                ..BillImageLine::default()
            });
        }
        Ok(lines)
    }

    /// Fills a posted bill's loading charge per packet and its crate lines' contents into
    /// `details` (lines in bill order: item lines, then crate rows).
    ///
    /// # Errors
    /// Denies Managers; rejects unknown bills.
    pub fn bill_image_extras(
        &self,
        role: crate::Role,
        id: super::DraftId,
        details: &mut BillImageDetails,
    ) -> Result<(), super::ConfirmationError> {
        let (review, _) = self.current_sale(role, id)?;
        let draft = review.draft();
        details.loading_rate = Some(review.loading_rate());
        let ordinary = draft.lines().len();
        let mut component_index = ordinary;
        for (index, row) in draft.crate_rows().iter().enumerate() {
            let contents = super::bill_image::crate_contents(row.components().iter().map(|c| {
                let name = self.frozen_item_name(id, component_index);
                component_index += 1;
                (name, c.quantity.get(), c.unit == crate::SaleUnit::Piece)
            }));
            if let Some(line) = details.lines.get_mut(ordinary + index) {
                line.contents = contents;
            }
        }
        Ok(())
    }
}
