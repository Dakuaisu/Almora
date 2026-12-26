//! WhatsApp links as the HTML opens them: payment reminders (`waReminder` L5846-5856), a bill
//! to its customer (`waText` L4459-4480, `waInvoice` L4768-4790) and a purchase order to its
//! supplier (`waPO` L6806-6846). Rust builds every link; `open_url` checks it again.
use crate::ipc::IpcDraft;
use crate::ipc::State;
use alm_core::Money;
use alm_core::confirmation::whatsapp;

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

    /// `waPO`'s text: the order to its supplier, found by ID when the name still matches, else
    /// by name (HTML L6807-6808).
    pub(crate) fn po_whatsapp_url(&self, number: u64) -> Result<String, String> {
        use alm_core::confirmation::{
            PurchaseOrderHandoff, PurchaseOutputRequest, PurchaseSupplierContact,
            PurchaseWhatsAppRequest, TextHandoffIntent,
        };
        struct Text(Option<String>);
        impl alm_core::confirmation::ImageHandoff for Text {
            fn can_share(&mut self, _: &alm_core::confirmation::ImageFile) -> bool {
                false
            }
            fn share(
                &mut self,
                _: &alm_core::confirmation::ImageFile,
                _: &str,
                _: &str,
            ) -> Result<(), alm_core::confirmation::ShareRejected> {
                Ok(())
            }
            fn download(&mut self, _: &alm_core::confirmation::ImageFile) {}
            fn chat(&mut self, _: &str) {}
        }
        impl PurchaseOrderHandoff for Text {
            // The app draws no PO image: the HTML's own text branch (L6838-6843).
            fn render_png(&mut self, _: &str, _: u32) -> Option<Vec<u8>> {
                None
            }
            fn text(&mut self, intent: TextHandoffIntent) {
                self.0 = Some(intent.url);
            }
        }
        let role = self.require_owner()?;
        let row = self
            .posted
            .purchase_order_list(role)
            .map_err(refusal)?
            .rows
            .into_iter()
            .find(|row| row.selection.number == number)
            .ok_or("Purchase order not found")?;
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
        let displays = self.purchase_displays();
        let (business, _) = self.shop_header()?;
        let mut sink = Text(None);
        self.posted
            .handoff_purchase_order(
                PurchaseWhatsAppRequest {
                    output: PurchaseOutputRequest {
                        selection: row.selection,
                        business: alm_core::confirmation::PurchaseBusiness {
                            name: &business,
                            ..crate::outputs::purchase::business()
                        },
                        products: &displays,
                    },
                    contacts: &contacts,
                },
                &mut sink,
            )
            .map_err(refusal)?;
        sink.0.ok_or_else(|| "Purchase order unavailable.".into())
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
pub fn po_whatsapp_url(state: State<'_, AppState>, id: String) -> Result<String, String> {
    let number = id.parse().map_err(|_| "Purchase order not found")?;
    state.lock()?.po_whatsapp_url(number)
}
