//! Purchase-order outputs: the archived capture and the supplier print.
use alm_core::confirmation::{
    PurchaseBusiness, PurchaseError, PurchaseOutputRequest, PurchaseProductDisplay,
};
use alm_core::synthetic_read_model::{ArchivedPurchaseOrder, PurchaseCapture};

use crate::{Trial, refusal};

impl Trial {
    pub(crate) fn purchase_displays(&self) -> Vec<PurchaseProductDisplay<'_>> {
        // DEC-039: each product's stored Pack Size, Unit and MRP.
        self.directory
            .products(&self.posted)
            .map(|(id, item)| {
                let label = self.posted.product_label(id);
                PurchaseProductDisplay {
                    id,
                    item,
                    pack_size: label.map_or("", |l| l.pack_size.as_str()),
                    uom: label.map_or("", |l| l.uom.as_str()),
                    mrp: label.and_then(|l| l.mrp),
                }
            })
            .collect()
    }

    /// Every live purchase order as the archive stores it (`ArchivedPurchaseOrder::capture`).
    pub(crate) fn archived_orders(&self) -> Result<Vec<ArchivedPurchaseOrder>, String> {
        let role = self.require_owner()?;
        let displays = self.purchase_displays();
        let orders = self.posted.purchase_orders(role).map_err(refusal)?;
        let mut archived = Vec::new();
        for row in self.posted.purchase_order_list(role).map_err(refusal)?.rows {
            let order = orders
                .iter()
                .find(|order| order.id == row.id)
                .ok_or("Purchase order not found")?;
            let view = self
                .posted
                .view_purchase_order(row.selection, &displays)
                .map_err(refusal)?;
            archived.push(
                ArchivedPurchaseOrder::capture(
                    role,
                    PurchaseCapture {
                        order,
                        number: row.selection.number,
                        view: &view,
                        business: business(),
                        products: &displays,
                    },
                )
                .map_err(refusal)?,
            );
        }
        archived.sort_by_key(|order| order.number);
        Ok(archived)
    }

    /// What order `number` is printed and drawn from, for its page and its picture alike.
    pub(crate) fn po_output<T>(
        &self,
        number: u64,
        draw: impl FnOnce(PurchaseOutputRequest<'_>) -> Result<T, String>,
    ) -> Result<T, String> {
        let role = self.require_owner()?;
        let selection = (self.posted.purchase_order_list(role).map_err(refusal)?.rows)
            .iter()
            .map(|row| row.selection)
            .find(|selection| selection.number == number)
            .ok_or("Purchase order not found")?;
        draw(PurchaseOutputRequest {
            selection,
            business: business_of(self.shop.business_profile(role).map_err(refusal)?),
            products: &self.purchase_displays(),
        })
    }

    /// Order `number` for its supplier, and the title its print and PDF are named by (L6905).
    pub(crate) fn po_print(&self, number: u64) -> Result<(String, String), String> {
        self.po_output(number, |output| {
            let said = |error: PurchaseError| error.to_string();
            let order = (self.posted)
                .view_purchase_order(output.selection, output.products)
                .map_err(said)?;
            let html = self.posted.purchase_order_html(output).map_err(said)?;
            Ok((format!("Order-{}-{}", order.number, order.supplier), html))
        })
    }
}

/// The printed order's shop details from Settings' Business Profile (`DB.meta`), each blank
/// field falling back to the synthetic seller.
pub(crate) fn business_of(
    profile: &alm_core::synthetic_read_model::BusinessProfile,
) -> PurchaseBusiness<'_> {
    let [name, _, address, mobile] =
        profile.header([crate::SELLER.name, "", crate::SELLER.address, ""]);
    PurchaseBusiness {
        name,
        address,
        mobile,
    }
}

pub(crate) const fn business() -> PurchaseBusiness<'static> {
    PurchaseBusiness {
        name: crate::SELLER.name,
        address: crate::SELLER.address,
        mobile: "",
    }
}
