use std::collections::BTreeMap;

use crate::{
    CrateComponent, CrateRow, Money, ProductId, ProvisionalDraft, Quantity, Role, SaleUnit,
};

use super::{ConfirmationError, ConfirmationFixture, PieceDemand};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub struct CrateTemplateId(u64);

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub struct CrateTemplate {
    pub name: String,
    pub components: Vec<CrateComponent>,
    pub price: Money,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CrateTemplateError {
    AccessDenied,
    NotFound,
    Empty,
    InvalidPrice,
    Overflow,
    /// DEC-044: a component that does not come to whole pieces.
    Quantity(ConfirmationError),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "demo-fixture", derive(serde::Serialize, serde::Deserialize))]
pub(super) struct CrateTemplateBook {
    last_id: u64,
    saved: BTreeMap<CrateTemplateId, CrateTemplate>,
    piece_mrps: BTreeMap<u64, Money>,
}

impl CrateTemplateId {
    /// Fixture-local template number, for carrying a selection across IPC.
    pub const fn value(self) -> u64 {
        self.0
    }
}

impl CrateTemplateBook {
    pub(super) fn saved_templates(
        &self,
    ) -> impl Iterator<Item = (CrateTemplateId, &CrateTemplate)> {
        self.saved.iter().map(|(id, template)| (*id, template))
    }
}

fn gate(role: Role, capability: crate::permissions::Capability) -> Result<(), CrateTemplateError> {
    crate::permissions::require(role, capability).map_err(|_| CrateTemplateError::AccessDenied)
}

impl CrateTemplate {
    fn checked(mut self) -> Result<Self, CrateTemplateError> {
        if self.components.is_empty() {
            return Err(CrateTemplateError::Empty);
        }
        if self.price.minor_units() < 0 {
            return Err(CrateTemplateError::InvalidPrice);
        }
        self.name = crate_name(&self.name).to_owned();
        Ok(self)
    }
}

/// The name a crate is saved under: as typed, else "Crate" (HTML L10316).
pub fn crate_name(typed: &str) -> &str {
    match typed.trim() {
        "" => "Crate",
        name => name,
    }
}

impl ConfirmationFixture {
    /// Seeds synthetic Piece MRP, independent of the product's checkout price.
    pub fn set_crate_piece_mrp(
        &mut self,
        product: ProductId,
        mrp: Money,
    ) -> Result<(), ConfirmationError> {
        if self.catalog.stock(product).is_none() {
            return Err(ConfirmationError::InvalidDraft);
        }
        if mrp.minor_units() < 0 {
            return Err(ConfirmationError::InvalidAmount);
        }
        self.crate_templates.piece_mrps.insert(product.value(), mrp);
        Ok(())
    }

    /// Computes the current suggestion for one crate without changing the stored price.
    pub fn suggest_crate_price(
        &self,
        role: Role,
        components: &[CrateComponent],
    ) -> Result<Money, CrateTemplateError> {
        gate(role, crate::permissions::Capability::Crates)?;
        components
            .iter()
            .try_fold(0_i64, |sum, component| {
                let Some(sell) = self.catalog.sell_rate(component.product) else {
                    return Ok(sum);
                };
                // `comp.unit === "Packet" ? p.sellRate : p.mrp` (DEC-039: the product's MRP,
                // else the earlier crate-only piece MRP). A piece without one counts as nothing.
                let rate = match component.unit {
                    SaleUnit::Piece => self
                        .catalog
                        .label(component.product)
                        .and_then(super::ProductLabel::piece_rate)
                        .or_else(|| {
                            self.crate_templates
                                .piece_mrps
                                .get(&component.product.value())
                                .copied()
                        })
                        .unwrap_or(Money::from_minor_units(0)),
                    SaleUnit::Case => sell,
                };
                component
                    .quantity
                    .amount(rate)
                    .and_then(|amount| sum.checked_add(amount.minor_units()))
                    .ok_or(CrateTemplateError::Overflow)
            })
            .map(Money::from_minor_units)
    }

    pub fn save_crate_template(
        &mut self,
        role: Role,
        template: CrateTemplate,
    ) -> Result<CrateTemplateId, CrateTemplateError> {
        gate(role, crate::permissions::Capability::SaveCrate)?;
        let template = template.checked()?;
        self.check_crate_pieces(&template.components)?;
        let next = self
            .crate_templates
            .last_id
            .checked_add(1)
            .ok_or(CrateTemplateError::Overflow)?;
        let id = CrateTemplateId(next);
        self.crate_templates.saved.insert(id, template);
        self.crate_templates.last_id = next;
        Ok(id)
    }

    pub fn crate_template(
        &self,
        role: Role,
        id: CrateTemplateId,
    ) -> Result<&CrateTemplate, CrateTemplateError> {
        gate(role, crate::permissions::Capability::Crates)?;
        self.crate_templates
            .saved
            .get(&id)
            .ok_or(CrateTemplateError::NotFound)
    }

    pub fn edit_crate_template(
        &mut self,
        role: Role,
        id: CrateTemplateId,
        template: CrateTemplate,
    ) -> Result<(), CrateTemplateError> {
        gate(role, crate::permissions::Capability::SaveCrate)?;
        if !self.crate_templates.saved.contains_key(&id) {
            return Err(CrateTemplateError::NotFound);
        }
        let template = template.checked()?;
        self.check_crate_pieces(&template.components)?;
        self.crate_templates.saved.insert(id, template);
        Ok(())
    }

    /// Each component of one crate must come to whole pieces (DEC-044).
    ///
    /// # Errors
    /// [`CrateTemplateError::Quantity`] for the first one that does not.
    pub fn check_crate_pieces(
        &self,
        components: &[CrateComponent],
    ) -> Result<(), CrateTemplateError> {
        components
            .iter()
            .try_for_each(|c| self.check_pieces(c.product, c.quantity, c.unit))
            .map_err(CrateTemplateError::Quantity)
    }

    /// A bill's crate row must come to whole pieces for every product in it (DEC-044), at the
    /// packs of now.
    ///
    /// # Errors
    /// The first refusal, whose words are [`Self::quantity_refusal`]'s; an unknown product.
    pub fn check_crate_row(&self, row: &CrateRow) -> Result<(), ConfirmationError> {
        row.components().iter().try_for_each(|c| {
            let pack = self.component_pack(c.product, c.unit)?;
            PieceDemand::in_crates(c.product, row.quantity(), c.quantity, c.unit, pack).map(|_| ())
        })
    }

    pub fn delete_crate_template(
        &mut self,
        role: Role,
        id: CrateTemplateId,
    ) -> Result<(), CrateTemplateError> {
        gate(role, crate::permissions::Capability::DeleteCrate)?;
        self.crate_templates
            .saved
            .remove(&id)
            .map(|_| ())
            .ok_or(CrateTemplateError::NotFound)
    }

    /// Copies the template as a crate row after the draft's rows (`draft.items.push`); does not
    /// retain a template reference.
    pub fn load_crate_template(
        &self,
        role: Role,
        id: CrateTemplateId,
        quantity: impl Into<Quantity>,
        draft: &mut ProvisionalDraft,
    ) -> Result<(), CrateTemplateError> {
        let template = self.crate_template(role, id)?;
        let row = CrateRow::new(quantity, template.components.clone())
            .with_price(template.name.clone(), template.price);
        draft.add_crate_row(row);
        Ok(())
    }
}

impl CrateTemplateBook {
    pub(super) fn book(&self) -> crate::projection::book::BookCrates {
        use crate::projection::book::{BookCrate, BookCrates};
        BookCrates {
            last_id: self.last_id,
            templates: self
                .saved
                .iter()
                .map(|(id, t)| BookCrate {
                    id: id.0,
                    name: t.name.clone(),
                    price: t.price,
                    components: t
                        .components
                        .iter()
                        .map(|c| (c.product.value(), c.quantity, c.unit == SaleUnit::Piece))
                        .collect(),
                })
                .collect(),
            piece_mrps: self.piece_mrps.iter().map(|(p, m)| (*p, *m)).collect(),
        }
    }

    pub(super) fn from_book(
        book: &crate::projection::book::BookCrates,
    ) -> Result<Self, ConfirmationError> {
        let mut saved = BTreeMap::new();
        for t in &book.templates {
            let components = t
                .components
                .iter()
                .map(|&(product, quantity, piece)| {
                    Ok(CrateComponent::new(
                        ProductId::new(product),
                        quantity.positive().ok_or(ConfirmationError::InvalidDraft)?,
                        if piece {
                            SaleUnit::Piece
                        } else {
                            SaleUnit::Case
                        },
                    ))
                })
                .collect::<Result<_, ConfirmationError>>()?;
            saved.insert(
                CrateTemplateId(t.id),
                CrateTemplate {
                    name: t.name.clone(),
                    components,
                    price: t.price,
                },
            );
        }
        Ok(Self {
            last_id: book.last_id,
            saved,
            piece_mrps: book.piece_mrps.iter().copied().collect(),
        })
    }
}
