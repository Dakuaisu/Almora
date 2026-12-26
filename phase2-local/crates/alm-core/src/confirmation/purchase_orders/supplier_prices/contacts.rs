//! Suppliers' Add, Edit and Delete (HTML `editSupplier` L10433-10512): name, Mobile and
//! Note / Area; a rename moves the supplier's orders and quotes (`renameSupplierRefs` L757);
//! a delete keeps its orders and, when it has quotes, its price column.
use super::{ConfirmationFixture, PurchaseBook, PurchaseSupplierId, Role, SavedPurchaseSupplier};

/// The Add / Edit Supplier form as saved; `id` is `None` for Add.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SupplierContact {
    pub id: Option<PurchaseSupplierId>,
    pub name: String,
    pub mobile: String,
    pub note: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SupplierContactError {
    AccessDenied,
    /// The HTML's "Enter name".
    NameRequired,
    /// Another supplier has this name (the authority keeps names unique, ignoring case).
    NameTaken,
    SupplierNotFound,
}

fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

impl PurchaseBook {
    /// Adds a supplier, or lists a deleted one of the same name again with this mobile and
    /// note; `None` for a blank name or one already listed.
    pub(in crate::confirmation) fn add_supplier_contact(
        &mut self,
        name: &str,
        mobile: &str,
        note: &str,
    ) -> Option<SavedPurchaseSupplier> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        let id = match self.suppliers.iter().find(|s| same_name(&s.name, name)) {
            Some(existing) if !existing.deleted => return None,
            Some(existing) => existing.id,
            None => self.supplier_id_or_insert(name),
        };
        let supplier = &mut self.suppliers[id.0];
        supplier.deleted = false;
        mobile.trim().clone_into(&mut supplier.mobile);
        note.trim().clone_into(&mut supplier.note);
        let added = supplier.clone();
        self.show_price_column(id);
        Some(added)
    }

    fn listed(
        &self,
        id: PurchaseSupplierId,
    ) -> Result<&SavedPurchaseSupplier, SupplierContactError> {
        self.suppliers
            .get(id.0)
            .filter(|s| !s.deleted)
            .ok_or(SupplierContactError::SupplierNotFound)
    }

    fn quoted(&self, name: &str) -> bool {
        self.quotes
            .values()
            .any(|quotes| quotes.rate(name).is_some())
    }
}

impl ConfirmationFixture {
    /// Saves the Add / Edit Supplier form. Add refuses a name already listed; an edit renames
    /// the supplier's orders and quotes with it.
    ///
    /// # Errors
    /// Denies Managers; refuses a blank name, a name another supplier has, or a supplier that
    /// is not listed.
    pub fn save_supplier_contact(
        &mut self,
        role: Role,
        form: &SupplierContact,
    ) -> Result<SavedPurchaseSupplier, SupplierContactError> {
        super::owner(role).map_err(|_| SupplierContactError::AccessDenied)?;
        let name = form.name.trim();
        if name.is_empty() {
            return Err(SupplierContactError::NameRequired);
        }
        let Some(id) = form.id else {
            return self
                .purchases
                .add_supplier_contact(name, &form.mobile, &form.note)
                .ok_or(SupplierContactError::NameTaken);
        };
        self.purchases.listed(id)?;
        if self
            .purchases
            .suppliers
            .iter()
            .any(|s| s.id != id && same_name(&s.name, name))
        {
            return Err(SupplierContactError::NameTaken);
        }
        self.rename_purchase_supplier(role, id, name)
            .map_err(|_| SupplierContactError::SupplierNotFound)?;
        let supplier = &mut self.purchases.suppliers[id.0];
        form.mobile.trim().clone_into(&mut supplier.mobile);
        form.note.trim().clone_into(&mut supplier.note);
        Ok(supplier.clone())
    }

    /// Deletes a supplier from the list. Its orders keep its name; a supplier with quotes keeps
    /// its price column, one without loses it (HTML L10454-10461).
    ///
    /// # Errors
    /// Denies Managers and refuses a supplier that is not listed.
    pub fn delete_supplier(
        &mut self,
        role: Role,
        id: PurchaseSupplierId,
    ) -> Result<(), SupplierContactError> {
        super::owner(role).map_err(|_| SupplierContactError::AccessDenied)?;
        let name = self.purchases.listed(id)?.name.clone();
        if self.purchases.quoted(&name) {
            self.purchases.show_price_column(id);
        } else {
            self.purchases.price_suppliers.retain(|s| *s != id);
        }
        let supplier = &mut self.purchases.suppliers[id.0];
        supplier.deleted = true;
        supplier.mobile.clear();
        supplier.note.clear();
        Ok(())
    }

    /// The listed suppliers (not deleted), in stored order.
    ///
    /// # Errors
    /// Denies Managers.
    pub fn listed_suppliers(
        &self,
        role: Role,
    ) -> Result<Vec<&SavedPurchaseSupplier>, SupplierContactError> {
        super::owner(role).map_err(|_| SupplierContactError::AccessDenied)?;
        Ok(self
            .purchases
            .suppliers
            .iter()
            .filter(|s| !s.deleted)
            .collect())
    }
}
