use crate::provisional_preview::{self, ProvisionalBillPreview, ProvisionalPreviewError};
use crate::{
    DraftCustomer, DraftCustomerId, DraftLine, Money, ProductId, ProvisionalDraft, Quantity,
};

use super::{ConfirmationFixture, OwnerBillingError};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DirectoryCustomer {
    pub id: String,
    pub name: String,
    pub mobile: String,
    pub addr1: String,
    pub addr2: String,
    /// GSTIN (optional), shown on GST invoices; the Owner's (DEC-042).
    pub gstin: String,
}

impl DirectoryCustomer {
    /// The bill's customer address: `addr1` then `", " + addr2`, blank without `addr1`.
    pub fn address(&self) -> String {
        if self.addr1.is_empty() {
            String::new()
        } else if self.addr2.is_empty() {
            self.addr1.to_owned()
        } else {
            format!("{}, {}", self.addr1, self.addr2)
        }
    }

    /// See [`customer_added`].
    pub fn added(&self) -> u64 {
        customer_added(&self.id)
    }
}

/// A customer's place in the order they were added, which `DB.customers` keeps: the authority
/// numbers a new one `cust-<n>`; one without a number is from before them all.
pub fn customer_added(id: &str) -> u64 {
    id.strip_prefix("cust-")
        .and_then(|number| number.parse().ok())
        .unwrap_or(0)
}

/// A product offered on New Bill with its provisional (Manager-visible) GST-inclusive rate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DirectoryProduct {
    pub id: ProductId,
    pub name: &'static str,
    pub provisional_rate: Money,
    pub gst_basis_points: u32,
    pub pack_size: &'static str,
    pub uom: &'static str,
    /// Pieces per packet (`packetQty`), at least 1.
    pub packet_quantity: u32,
    /// Per-piece MRP; `None` when the product has none.
    pub mrp: Option<Money>,
}

impl DirectoryProduct {
    /// The PACK column: `(packSize + " " + uom).trim()`.
    pub fn pack(&self) -> String {
        format!("{} {}", self.pack_size, self.uom).trim().to_owned()
    }
}

/// The Customers form (`editCustomer`) as one request: no ID adds a customer; an ID changes
/// that customer's mobile and address, and, the Owner's (DEC-042), its name (`was`), GSTIN and
/// opening balance, each present only when the form changed it.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CustomerContact {
    pub id: Option<String>,
    pub name: String,
    pub mobile: String,
    pub addr1: String,
    pub addr2: String,
    /// The name the form opened with, sent when the name was changed: a stored name that is
    /// neither this nor `name` is a stale review. Without it an edit never renames.
    pub was: Option<String>,
    pub gstin: Option<String>,
    /// The opening balance (negative for an advance); a date already stored is kept.
    pub opening: Option<Money>,
}

/// Why the Customers form was refused.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CustomerFormError {
    AccessDenied,
    UnknownCustomer,
    NameRequired,
    /// Another customer has this name (as it is saved).
    Duplicate(String),
    /// The customer was renamed since the form opened.
    Stale,
    /// Delete is refused while the whole-rupee balance is not zero: the name and the balance.
    Balance(String, i64),
    Overflow,
}

impl CustomerFormError {
    /// The HTML's toast for a refused form, if it has one.
    pub fn warning(&self) -> Option<String> {
        match self {
            Self::NameRequired => Some("Enter name".into()),
            Self::Duplicate(name) => Some(format!(
                "A customer called “{name}” already exists — add a surname or area to tell them apart"
            )),
            // L7273-7276.
            Self::Balance(name, rupees) => {
                let money = |r: i64| format!("₹{}", crate::projection::book::indian_number(r));
                Some(if *rupees > 0 {
                    format!(
                        "{name} still owes {} — settle it first (Receive Payment or a bill), then delete",
                        money(*rupees)
                    )
                } else {
                    format!(
                        "{name} has an advance of {} — settle it first (Receive Payment or a bill), then delete",
                        money(-*rupees)
                    )
                })
            }
            Self::AccessDenied | Self::UnknownCustomer | Self::Stale | Self::Overflow => None,
        }
    }
}

/// Customers and products a bill may select; only entries the authority knows are offered.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BillingDirectory {
    pub customers: Vec<DirectoryCustomer>,
    pub products: Vec<DirectoryProduct>,
}

impl BillingDirectory {
    pub fn customers<'a>(
        &'a self,
        authority: &'a ConfirmationFixture,
    ) -> impl Iterator<Item = DirectoryCustomer> + 'a {
        self.customers
            .iter()
            .filter(|&customer| authority.registered_customers.contains(&customer.id))
            .cloned()
    }

    pub fn products<'a>(
        &'a self,
        authority: &'a ConfirmationFixture,
    ) -> impl Iterator<Item = (ProductId, &'a str)> + 'a {
        authority
            .catalog
            .product_ids()
            .filter_map(|id| authority.catalog.item_name(id).map(|name| (id, name)))
    }

    /// Adds a customer or changes one, as the HTML's `editCustomer` saves it: fields trimmed, a
    /// name required and not another customer's (case-insensitive). The authority numbers a new
    /// customer `cust-<n>` and registers it; the number is returned. A rename follows
    /// `syncCustomerName` (L776): the customer's bills and payments take the new name. A
    /// Manager adds customers and changes mobile and address only (DEC-034, DEC-042).
    ///
    /// # Errors
    /// See [`CustomerFormError`]; nothing changes on any of them.
    pub fn save_customer(
        &mut self,
        authority: &mut ConfirmationFixture,
        role: crate::Role,
        contact: &CustomerContact,
    ) -> Result<Option<u64>, CustomerFormError> {
        crate::permissions::require(role, crate::permissions::Capability::SaveCustomer)
            .map_err(|_| CustomerFormError::AccessDenied)?;
        if contact.was.is_some() || contact.gstin.is_some() || contact.opening.is_some() {
            crate::permissions::require(role, crate::permissions::Capability::EditCustomer)
                .map_err(|_| CustomerFormError::AccessDenied)?;
        }
        let name = contact.name.trim();
        let (mobile, addr1, addr2) = (
            contact.mobile.trim().to_owned(),
            contact.addr1.trim().to_owned(),
            contact.addr2.trim().to_owned(),
        );
        let gstin = contact.gstin.as_deref().map(|g| g.trim().to_owned());
        if let Some(id) = &contact.id {
            let index = self
                .customers
                .iter()
                .position(|c| c.id == *id && authority.registered_customers.contains(id))
                .ok_or(CustomerFormError::UnknownCustomer)?;
            let rename = match &contact.was {
                Some(was) => {
                    let stored = self.customers[index].name.as_str();
                    if stored != was.trim() && stored != name {
                        return Err(CustomerFormError::Stale);
                    }
                    if name.is_empty() {
                        return Err(CustomerFormError::NameRequired);
                    }
                    if let Some(twin) = self.customers(authority).find(|c| {
                        c.id != *id && c.name.trim().to_lowercase() == name.to_lowercase()
                    }) {
                        return Err(CustomerFormError::Duplicate(twin.name));
                    }
                    (stored != name).then(|| name.to_owned())
                }
                None => None,
            };
            if let Some(amount) = contact.opening {
                authority
                    .set_customer_opening(id, amount)
                    .map_err(|_| CustomerFormError::Overflow)?;
            }
            let customer = &mut self.customers[index];
            (customer.mobile, customer.addr1, customer.addr2) = (mobile, addr1, addr2);
            if let Some(gstin) = gstin {
                customer.gstin = gstin;
            }
            if let Some(name) = rename {
                customer.name.clone_from(&name);
                authority.rename_customer(id, &name);
            }
            return Ok(None);
        }
        if name.is_empty() {
            return Err(CustomerFormError::NameRequired);
        }
        if let Some(twin) = self
            .customers(authority)
            .find(|c| c.name.trim().to_lowercase() == name.to_lowercase())
        {
            return Err(CustomerFormError::Duplicate(twin.name));
        }
        let number = authority.next_customer.max(1);
        let id = format!("cust-{number}");
        let next = number.checked_add(1).ok_or(CustomerFormError::Overflow)?;
        authority.registered_customers.insert(id.clone());
        if let Some(amount) = contact.opening
            && authority.set_customer_opening(&id, amount).is_err()
        {
            authority.registered_customers.remove(&id);
            return Err(CustomerFormError::Overflow);
        }
        authority.next_customer = next;
        self.customers.push(DirectoryCustomer {
            id,
            name: name.to_owned(),
            mobile,
            addr1,
            addr2,
            gstin: gstin.unwrap_or_default(),
        });
        Ok(Some(number))
    }

    /// Deletes a customer (`editCustomer`'s Delete, L7269-7286; the Owner's, DEC-042): refused
    /// while the whole-rupee balance is not zero. The customer is no longer registered and its
    /// mobile, address and GSTIN are cleared; its bills stay, read as someone not on file.
    ///
    /// # Errors
    /// `AccessDenied` for a Manager, `UnknownCustomer`, or `Balance` while one is owed.
    pub fn delete_customer(
        &mut self,
        authority: &mut ConfirmationFixture,
        role: crate::Role,
        id: &str,
    ) -> Result<(), CustomerFormError> {
        crate::permissions::require(role, crate::permissions::Capability::DeleteCustomer)
            .map_err(|_| CustomerFormError::AccessDenied)?;
        let index = self
            .customers
            .iter()
            .position(|c| c.id == id && authority.registered_customers.contains(id))
            .ok_or(CustomerFormError::UnknownCustomer)?;
        let balance = authority
            .customer_ledger(crate::Role::Owner, &DraftCustomerId::new(id.to_owned()))
            .map_err(|_| CustomerFormError::Overflow)?
            .closing
            .rounded_rupees();
        if balance != 0 {
            return Err(CustomerFormError::Balance(
                self.customers[index].name.clone(),
                balance,
            ));
        }
        authority.registered_customers.remove(id);
        let customer = &mut self.customers[index];
        customer.mobile.clear();
        customer.addr1.clear();
        customer.addr2.clear();
        customer.gstin.clear();
        Ok(())
    }

    /// The autocomplete list: names containing `query` (case-insensitive), by name, at most 40.
    pub fn search_customers<'a>(
        &'a self,
        authority: &'a ConfirmationFixture,
        query: &str,
    ) -> Vec<DirectoryCustomer> {
        let query = query.trim().to_lowercase();
        let mut found: Vec<_> = self
            .customers(authority)
            .filter(|customer| customer.name.to_lowercase().contains(&query))
            .collect();
        found.sort_by(|a, b| crate::compare_names(&a.name, &b.name));
        found.truncate(40);
        found
    }

    /// The item autocomplete: names containing `query` (case-insensitive), catalog order, ≤ 40.
    pub fn search_products<'a>(
        &'a self,
        authority: &'a ConfirmationFixture,
        query: &str,
    ) -> Vec<(ProductId, &'a str)> {
        let query = query.trim().to_lowercase();
        self.products(authority)
            .filter(|(_, name)| name.to_lowercase().contains(&query))
            .take(40)
            .collect()
    }

    /// GST Sales "Pick customer" (L5371-5393): fills name, GSTIN, address and phone from the
    /// saved customer; a GSTIN naming a state sets the buyer state and Place of Supply.
    ///
    /// # Errors
    /// Rejects a customer the authority does not know, without changing the form.
    pub fn fill_gst_customer(
        &self,
        authority: &ConfirmationFixture,
        fields: &mut super::super::GstBillFields,
        choice: &str,
    ) -> Result<(), OwnerBillingError> {
        let customer = self.customer(authority, choice)?;
        fields.customer_id.clone_from(&customer.id);
        fields.customer = customer.name.to_owned();
        fields.gstin.clone_from(&customer.gstin);
        fields.cust_addr = customer.address();
        fields.cust_phone = customer.mobile.to_owned();
        fields.apply_gstin();
        Ok(())
    }

    pub fn customer(
        &self,
        authority: &ConfirmationFixture,
        choice: &str,
    ) -> Result<DirectoryCustomer, OwnerBillingError> {
        self.customers(authority)
            .find(|customer| customer.id == choice)
            .ok_or(OwnerBillingError::Customer)
    }

    pub fn select_customer(
        &self,
        authority: &ConfirmationFixture,
        choice: &str,
    ) -> Result<DraftCustomer, OwnerBillingError> {
        let customer = self.customer(authority, choice)?;
        Ok(DraftCustomer::Selected {
            id: DraftCustomerId::new(customer.id),
            name: customer.name,
        })
    }

    /// A selected identity must still match its directory label; typed names never bind. A
    /// listed customer under another name was renamed since the bill was read: a stale review.
    pub(super) fn check_customer(
        &self,
        authority: &ConfirmationFixture,
        choice: &DraftCustomer,
    ) -> Result<(), OwnerBillingError> {
        match choice {
            DraftCustomer::Selected { id, .. } => {
                if &self.select_customer(authority, id.value())? == choice {
                    Ok(())
                } else {
                    Err(OwnerBillingError::Confirmation(
                        crate::confirmation::ConfirmationError::StaleReview,
                    ))
                }
            }
            DraftCustomer::Typed(_) | DraftCustomer::Unassigned => Err(OwnerBillingError::Customer),
        }
    }

    pub fn select_line(
        &self,
        authority: &ConfirmationFixture,
        id: ProductId,
        qty: impl Into<Quantity>,
    ) -> Result<DraftLine, ProvisionalPreviewError> {
        authority
            .catalog
            .sell_rate(id)
            .ok_or(ProvisionalPreviewError::UnknownProduct(id))?;
        Ok(DraftLine::new(id, qty))
    }

    pub(in crate::confirmation) fn provisional_terms<'a>(
        &self,
        authority: &'a ConfirmationFixture,
        id: ProductId,
    ) -> Option<(&'a str, Money, u32)> {
        let name = authority.catalog.item_name(id)?;
        if let Some(record) = self.products.iter().find(|record| record.id == id) {
            return Some((name, record.provisional_rate, record.gst_basis_points));
        }
        Some((
            name,
            authority.catalog.sell_rate(id)?,
            crate::confirmation::gst_defaults::defaults(name).0,
        ))
    }

    /// A product as a bill sells it: its name, its sell rate (not the directory's provisional
    /// one: the bill posts at what New Bill shows) and its GST rate.
    pub(super) fn bill_terms<'a>(
        &self,
        authority: &'a ConfirmationFixture,
        id: ProductId,
    ) -> Option<(&'a str, Money, u32)> {
        let (name, _, gst) = self.provisional_terms(authority, id)?;
        Some((name, authority.catalog.sell_rate(id)?, gst))
    }

    pub fn preview(
        &self,
        authority: &ConfirmationFixture,
        draft: &ProvisionalDraft,
    ) -> Result<ProvisionalBillPreview, ProvisionalPreviewError> {
        provisional_preview::with_catalog(draft, |id| {
            let (name, rate, gst) = self.bill_terms(authority, id)?;
            Some((name.to_owned(), rate, gst))
        })
    }

    /// A Manager's item autocomplete over the catalog its device pulled (names and sale
    /// prices only): names containing `query` (case-insensitive), catalog order, at most 40.
    pub fn search_catalog<'a>(
        catalog: &'a [crate::projection::ProjectedProduct],
        query: &str,
    ) -> Vec<(ProductId, &'a str)> {
        let query = query.trim().to_lowercase();
        catalog
            .iter()
            .filter(|row| row.name.to_lowercase().contains(&query))
            .take(40)
            .map(|row| (ProductId::new(row.id), row.name.as_str()))
            .collect()
    }

    /// The Manager's customer autocomplete from its pulled names: names containing `query`
    /// (case-insensitive), by name, at most 40.
    pub fn search_customer_names<'a>(
        names: &'a [crate::projection::ProjectedCustomerName],
        query: &str,
    ) -> Vec<&'a crate::projection::ProjectedCustomerName> {
        let query = query.trim().to_lowercase();
        let mut found: Vec<_> = names
            .iter()
            .filter(|row| row.name.to_lowercase().contains(&query))
            .collect();
        found.sort_by(|a, b| crate::compare_names(&a.name, &b.name));
        found.truncate(40);
        found
    }

    /// A customer the Manager picked from its pulled names.
    ///
    /// # Errors
    /// `Customer` for an ID not among the names.
    pub fn select_listed_customer(
        names: &[crate::projection::ProjectedCustomerName],
        choice: &str,
    ) -> Result<DraftCustomer, OwnerBillingError> {
        let customer = names
            .iter()
            .find(|row| row.id == choice)
            .ok_or(OwnerBillingError::Customer)?;
        Ok(DraftCustomer::Selected {
            id: DraftCustomerId::new(customer.id.clone()),
            name: customer.name.clone(),
        })
    }

    /// A line for a product in the pulled catalog.
    ///
    /// # Errors
    /// Rejects a product the catalog does not hold.
    pub fn select_catalog_line(
        catalog: &[crate::projection::ProjectedProduct],
        id: ProductId,
        qty: impl Into<Quantity>,
    ) -> Result<DraftLine, ProvisionalPreviewError> {
        catalog
            .iter()
            .find(|row| row.id == id.value())
            .ok_or(ProvisionalPreviewError::UnknownProduct(id))?;
        Ok(DraftLine::new(id, qty))
    }

    /// New Bill's provisional preview at the pulled catalog's sale prices. The GST rate is the
    /// directory's for a directory product, otherwise `gstInfo`'s keyword default for the name
    /// (a Manager holds no product tax overrides; OPEN-012 keeps the HTML's rule).
    ///
    /// # Errors
    /// Rejects products the catalog does not hold, crate rows and overflow.
    pub fn catalog_preview(
        &self,
        catalog: &[crate::projection::ProjectedProduct],
        draft: &ProvisionalDraft,
    ) -> Result<ProvisionalBillPreview, ProvisionalPreviewError> {
        provisional_preview::with_catalog(draft, |id| {
            let row = catalog.iter().find(|row| row.id == id.value())?;
            let gst = self
                .products
                .iter()
                .find(|record| record.id == id)
                .map_or_else(
                    || super::super::gst_defaults::defaults(&row.name).0,
                    |record| record.gst_basis_points,
                );
            Some((row.name.clone(), row.rate, gst))
        })
    }
}

#[cfg(test)]
mod search_tests {
    use crate::ProductId;
    use crate::confirmation::demo_fixture::{directory, fixture};

    #[test]
    fn searches_match_case_insensitively_in_core_order() {
        let authority = fixture().unwrap();
        let directory = directory();
        let names: Vec<_> = directory
            .search_customers(&authority, " SYNTH")
            .iter()
            .map(|c| c.name.clone())
            .collect();
        assert_eq!(names, ["Synthetic Customer", "Synthetic Market"]);
        assert_eq!(directory.search_customers(&authority, "market").len(), 1);
        assert_eq!(
            directory.search_products(&authority, "soda"),
            [(ProductId::new(2), "Synthetic Soda")]
        );
        assert_eq!(directory.search_products(&authority, "").len(), 2);
    }
}
