//! WhatsApp links as the HTML opens them: payment reminders (`waReminder` L5846-5856), a bill
//! to its customer (`waText` L4459-4480, `waInvoice` L4768-4790) and a purchase order to its
//! supplier (`waPO` L6806-6846). Rust builds every link; `open_url` checks it again.
use crate::ipc::State;
use crate::ipc::{IpcDraft, IpcId};
use crate::outputs::platform::ShareFile;
use alm_core::Money;
use alm_core::confirmation::{
    ImageFile, ImageHandoff, PurchaseOrderHandoff, PurchaseSupplierContact,
    PurchaseWhatsAppRequest, ShareRejected, TextHandoffIntent, whatsapp,
};

use crate::{AppState, Trial, refusal};

impl Trial {
    /// The shop's name and tagline as the bill prints them (`DB.meta.name`, `DB.meta.tagline`).
    pub(crate) fn shop_header(&self) -> Result<(String, String), String> {
        let role = self.require(alm_core::permissions::Capability::ShareBill)?;
        let profile = self.shop.business_profile(role).map_err(refusal)?;
        let [name, tagline, ..] = profile.header([crate::SELLER.name, "", "", ""]);
        Ok((name.to_owned(), tagline.to_owned()))
    }

    /// `waReminder` for a listed customer: their balance and mobile as this device holds them
    /// (DEC-034: the Owner, and a Manager with its customers' balances).
    pub(crate) fn customer_reminder_url(&self, id: &str) -> Result<String, String> {
        self.require(alm_core::permissions::Capability::Customers)?;
        let stored = self.held_projection()?;
        let customer = self
            .screen_rows(&stored)
            .customers
            .iter()
            .find(|c| c.id == id)
            .ok_or("Unknown customer.")?;
        let (business, _) = self.shop_header()?;
        // `custBalance` is whole rupees (L1172).
        whatsapp::reminder_url(
            &customer.name,
            &customer.mobile,
            &business,
            Money::from_minor_units(customer.balance.rounded_rupees().saturating_mul(100)),
        )
    }

    /// `waInvoice`'s text: the bill to its customer's chat, or a chat to pick when the customer
    /// has no valid mobile (a walk-in or a typed name has none).
    pub(crate) fn bill_whatsapp_url(&self, id: alm_core::DraftId) -> Result<String, String> {
        let (text, mobile) = self.bill_text(id)?;
        Ok(whatsapp::chat_url(&mobile, Some(&text)))
    }

    /// `waInvoice`'s chat (L4770-4772): the customer's, when they have a valid mobile; else none
    /// (`""`).
    pub(crate) fn bill_chat_url(&self, id: alm_core::DraftId) -> Result<String, String> {
        let (_, mobile) = self.bill_text(id)?;
        let number = whatsapp::clean_phone(&mobile);
        Ok(if number.is_empty() {
            String::new()
        } else {
            format!("https://wa.me/91{number}")
        })
    }

    /// `waPO` (L6806): order `number` to its supplier, found by ID when the name still matches,
    /// else by name. `handed` keeps what the HTML would share, save or open.
    fn po_handoff(&self, number: u64, handed: &mut Handed) -> Result<(), String> {
        let role = self.require_owner()?;
        let suppliers = self.posted.purchase_suppliers(role).map_err(refusal)?;
        let contacts: Vec<_> = suppliers
            .iter()
            .filter(|s| !s.deleted)
            .map(|s| PurchaseSupplierContact {
                id: s.id,
                name: &s.name,
                mobile: &s.mobile,
            })
            .collect();
        self.po_output(number, |output| {
            let contacts = &contacts;
            self.posted
                .handoff_purchase_order(PurchaseWhatsAppRequest { output, contacts }, handed)
                .map_err(|error| error.to_string())
        })
    }

    /// The order as text, for when no picture can be made (L6838-6843).
    pub(crate) fn po_whatsapp_url(&self, number: u64) -> Result<String, String> {
        let mut handed = Handed::default();
        self.po_handoff(number, &mut handed)?;
        handed
            .text
            .ok_or_else(|| "Purchase order unavailable.".into())
    }

    /// The chat that opens beside a saved picture: the supplier's, when they have a valid
    /// mobile; else none (`""`).
    pub(crate) fn po_chat_url(&self, number: u64) -> Result<String, String> {
        let mut handed = Handed {
            png: Some(Vec::new()),
            ..Handed::default()
        };
        self.po_handoff(number, &mut handed)?;
        Ok((handed.chat).map_or_else(String::new, |phone| format!("https://wa.me/{phone}")))
    }

    /// The order's picture, and what it is shared with: "Order PO-001" and the shop's name.
    pub(crate) fn po_image_file(&self, number: u64) -> Result<ShareFile, String> {
        let png = self.po_output(number, |output| {
            let image = (self.posted)
                .purchase_order_image(output, &crate::image::measure)
                .map_err(|error| error.to_string())?;
            crate::image::render_png(&image)
        })?;
        let mut handed = Handed {
            png: Some(png),
            sharable: true,
            ..Handed::default()
        };
        self.po_handoff(number, &mut handed)?;
        handed
            .shared
            .ok_or_else(|| "Purchase order unavailable.".into())
    }
}

/// What `waPO` hands over, kept instead of sent.
#[derive(Default)]
struct Handed {
    /// The picture, when one could be made.
    png: Option<Vec<u8>>,
    /// Whether files can be shared here.
    sharable: bool,
    shared: Option<ShareFile>,
    chat: Option<String>,
    text: Option<String>,
}

impl ImageHandoff for Handed {
    fn can_share(&mut self, _: &ImageFile) -> bool {
        self.sharable
    }

    fn share(&mut self, file: &ImageFile, title: &str, text: &str) -> Result<(), ShareRejected> {
        self.shared = Some(ShareFile {
            name: file.name.clone(),
            mime: file.mime,
            bytes: file.bytes.clone(),
            title: Some(title.to_owned()),
            text: Some(text.to_owned()),
        });
        Ok(())
    }

    fn download(&mut self, _: &ImageFile) {}

    fn chat(&mut self, phone: &str) {
        self.chat = Some(phone.to_owned());
    }
}

impl PurchaseOrderHandoff for Handed {
    fn render_png(&mut self, _: &str, _: u32) -> Option<Vec<u8>> {
        self.png.take()
    }

    fn text(&mut self, intent: TextHandoffIntent) {
        self.text = Some(intent.url);
    }
}

#[tauri::command(async)]
pub fn customer_reminder_url(state: State<'_, AppState>, id: String) -> Result<String, String> {
    state.lock()?.customer_reminder_url(&id)
}

#[tauri::command(async)]
pub fn bill_whatsapp_url(state: State<'_, AppState>, id: IpcDraft) -> Result<String, String> {
    state.lock()?.bill_whatsapp_url(id.value())
}

#[tauri::command(async)]
pub fn bill_chat_url(state: State<'_, AppState>, id: IpcDraft) -> Result<String, String> {
    state.lock()?.bill_chat_url(id.value())
}

#[tauri::command(async)]
pub fn po_whatsapp_url(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    state.lock()?.po_whatsapp_url(id.value())
}

#[tauri::command(async)]
pub fn po_chat_url(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    state.lock()?.po_chat_url(id.value())
}
