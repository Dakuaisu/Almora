//! Generated outputs: the bill image (PNG) and opening a WhatsApp link. Files go to the app's
//! output folder; desktop reveals them, Android hands the path to the share bridge.
use alm_core::DraftId;
use alm_core::confirmation::bill_image::BillImageParty;
use alm_core::confirmation::{
    BillImageDetails, EstimateDisplay, EstimateLineDisplay, EstimateRequest,
};
use alm_core::synthetic_read_model::BusinessProfile;

use crate::{Trial, refusal};

pub mod export;
pub mod platform;
pub(crate) mod purchase;
#[cfg(test)]
mod regen;

#[cfg(test)]
pub(crate) use export::Export;
#[cfg(test)]
pub(crate) use regen::{bill_png, regenerate};

impl Trial {
    /// The bill image PNG for an Owner-visible bill, with its file name.
    pub(crate) fn bill_image_png(&self, id: DraftId) -> Result<(String, Vec<u8>), String> {
        let (name, image) = self.bill_image(id)?;
        Ok((name, crate::image::render_png(&image)?))
    }

    /// The bill image's display list for a posted bill (DEC-034: the Owner's and a Manager's),
    /// with its file name.
    pub(crate) fn bill_image(
        &self,
        id: DraftId,
    ) -> Result<(String, alm_core::confirmation::bill_image::BillImage), String> {
        let role = self.require(alm_core::permissions::Capability::ShareBill)?;
        // The image the HTML shares (`waInvoice`: `invoiceHTML(s, true)` through `htmlToPNG`).
        let (invoice, image) = self.invoice_parts(role, id, |request, party, rate| {
            self.posted
                .invoice_image(request, party, rate, true, &crate::image::measure)
                .map_err(refusal)
        })?;
        Ok((format!("Estimate-{invoice}.png"), image))
    }

    /// What the bill's picture is shared with where the platform's share sheet takes words
    /// (`waInvoice` L4776-4780): "Estimate #N" and the shop's name before it.
    pub(crate) fn bill_share_words(&self, id: DraftId) -> Result<(String, String), String> {
        let role = self.require(alm_core::permissions::Capability::ShareBill)?;
        let invoice = self
            .posted
            .bill_preview(role, id, alm_core::confirmation::BalanceMode::AsOnBillDate)
            .map_err(refusal)?
            .invoice;
        let details = BillImageDetails::default();
        let shop = party(
            Some(self.shop.business_profile(role).map_err(refusal)?),
            &details,
        )
        .business;
        let title = format!("Estimate #{invoice}");
        Ok((title.clone(), format!("{shop} — {title}")))
    }

    /// What a posted bill's estimate is drawn from, for the saved bill page and the picture
    /// alike so the two cannot disagree: the request at the device's balance preference, the
    /// shop's and customer's details, each line's Pack and MRP and the bill's loading rate.
    fn invoice_parts<T>(
        &self,
        role: alm_core::Role,
        id: DraftId,
        draw: impl FnOnce(
            EstimateRequest<'_>,
            &BillImageParty<'_>,
            Option<alm_core::Money>,
        ) -> Result<T, String>,
    ) -> Result<(u64, T), String> {
        let mode = self.prefs.balance_mode();
        let bill = self.posted.bill_preview(role, id, mode).map_err(refusal)?;
        let labels: Vec<String> = bill
            .lines
            .iter()
            .map(|line| {
                line.label
                    .clone()
                    .unwrap_or_else(|| line.product.to_string())
            })
            .collect();
        let lines: Vec<_> = bill
            .lines
            .iter()
            .zip(&labels)
            .map(|(line, label)| EstimateLineDisplay {
                product: line.product,
                label,
            })
            .collect();
        let request = EstimateRequest {
            role,
            draft_id: id,
            balance_mode: mode,
            display: EstimateDisplay {
                today: self.today()?,
                lines: &lines,
            },
        };
        let mut details = self.directory.bill_image_details(
            &bill.customer,
            self.bill_customer_id(role, id).as_deref(),
            bill.lines.iter().map(|line| line.product),
        );
        // DEC-039: each line's Pack, MRP and pack as it was sold; a bill posted before these
        // were recorded shows none.
        details.lines = self
            .posted
            .posted_bill_image_lines(role, id)
            .map_err(refusal)?;
        self.posted
            .bill_image_extras(role, id, &mut details)
            .map_err(refusal)?;
        let party = party(
            Some(self.shop.business_profile(role).map_err(refusal)?),
            &details,
        );
        Ok((bill.invoice, draw(request, &party, details.loading_rate)?))
    }

    /// The listed customer a posted bill is to, if any.
    fn bill_customer_id(&self, role: alm_core::Role, id: DraftId) -> Option<String> {
        match self
            .posted
            .current_sale(role, id)
            .ok()?
            .0
            .draft()
            .customer()
        {
            alm_core::DraftCustomer::Selected { id, .. } => Some(id.value().to_owned()),
            _ => None,
        }
    }

    /// The bill as WhatsApp text (`waText`) at the device's balance preference, with the
    /// customer's mobile as the directory holds it (`""` for a walk-in or a typed name).
    pub(crate) fn bill_text(&self, id: DraftId) -> Result<(String, String), String> {
        let role = self.require(alm_core::permissions::Capability::ShareBill)?;
        let mode = self.prefs.balance_mode();
        let bill = self.posted.bill_preview(role, id, mode).map_err(refusal)?;
        let labels: Vec<String> = bill
            .lines
            .iter()
            .map(|line| {
                line.label
                    .clone()
                    .unwrap_or_else(|| line.product.to_string())
            })
            .collect();
        let lines: Vec<_> = bill
            .lines
            .iter()
            .zip(&labels)
            .map(|(line, label)| EstimateLineDisplay {
                product: line.product,
                label,
            })
            .collect();
        let request = EstimateRequest {
            role,
            draft_id: id,
            balance_mode: mode,
            display: EstimateDisplay {
                today: self.today()?,
                lines: &lines,
            },
        };
        let mut details = self.directory.bill_image_details(
            &bill.customer,
            self.bill_customer_id(role, id).as_deref(),
            bill.lines.iter().map(|line| line.product),
        );
        details.lines = self
            .posted
            .posted_bill_image_lines(role, id)
            .map_err(refusal)?;
        self.posted
            .bill_image_extras(role, id, &mut details)
            .map_err(refusal)?;
        let party = party(
            Some(self.shop.business_profile(role).map_err(refusal)?),
            &details,
        );
        let text = self
            .posted
            .bill_whatsapp_text(request, &party, details.loading_rate)
            .map_err(refusal)?;
        Ok((text, details.customer_mobile.clone()))
    }

    /// The saved bill as the page, Print and PDF show it (`invoiceHTML(s)`), at the device's
    /// balance preference.
    pub(crate) fn estimate_html(&self, id: DraftId) -> Result<String, String> {
        let role = self.require(alm_core::permissions::Capability::PrintEstimate)?;
        let (_, html) = self.invoice_parts(role, id, |request, party, rate| {
            self.posted
                .invoice_html(request, party, rate, false)
                .map_err(refusal)
        })?;
        Ok(html)
    }

    /// The live standalone GST invoice HTML.
    #[cfg(test)]
    pub(crate) fn gst_invoice_html(
        &self,
        id: alm_core::confirmation::GstBillId,
    ) -> Result<String, String> {
        let role = self.require_owner()?;
        let profile = self.shop.business_profile(role).map_err(refusal)?.clone();
        let seller = crate::gst_print::Seller::of(&profile);
        let invoice = self.gst_invoice(id, &seller)?;
        crate::gst_print::invoice_html(&invoice, &seller, self.gst_contact(&invoice).as_ref())
    }

    pub(crate) fn save_output(
        &self,
        name: &str,
        bytes: &[u8],
    ) -> Result<std::path::PathBuf, String> {
        std::fs::create_dir_all(&self.outputs).map_err(|e| e.to_string())?;
        let path = self.outputs.join(name);
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        Ok(path)
    }
}

/// The shop header the bill image prints (trial seller; the profile adds FSSAI/GSTIN lines).
pub(crate) fn party<'a>(
    profile: Option<&'a BusinessProfile>,
    details: &'a BillImageDetails,
) -> BillImageParty<'a> {
    let fallback = [crate::SELLER.name, "", crate::SELLER.address, ""];
    let [business, tagline, address, mobile] =
        profile.map_or(fallback, |profile| profile.header(fallback));
    BillImageParty {
        business,
        tagline,
        address,
        mobile,
        profile,
        customer_mobile: &details.customer_mobile,
        customer_address: &details.customer_address,
        lines: &details.lines,
    }
}
