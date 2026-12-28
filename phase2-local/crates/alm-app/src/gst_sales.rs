use std::collections::HashMap;

use crate::ipc::State;
use alm_core::confirmation::{
    GstBill, GstBillError, GstBillFields, GstBillId, GstBillInvoice, GstBillNumber,
    GstCustomerContact, GstLineFields,
};

use crate::device::still_unknown;
use crate::views::{GstQuestion, GstTyped};
use crate::{AppState, Trial, ipc::IpcId, refusal, text, with};

fn warn(error: GstBillError) -> String {
    error
        .warning()
        .map_or_else(|| refusal(error), str::to_owned)
}

fn take(terms: &mut HashMap<String, String>, key: &str) -> String {
    terms.remove(key).unwrap_or_default()
}

impl Trial {
    /// GST Sales "Pick customer" options: saved customers by name, filling `pick`; the second
    /// line is the customer's GSTIN, else the mobile (L5371-5377).
    pub(crate) fn gst_customer_options(&self, q: &str) -> Result<String, String> {
        self.require_owner()?;
        let found = self.directory.search_customers(&self.posted, q);
        let fills: Vec<_> = found
            .iter()
            .map(|c| [("pick", c.id.as_str()), ("pick_q", c.name.as_str())])
            .collect();
        let options: Vec<_> = found
            .iter()
            .zip(&fills)
            .map(|(c, fill)| crate::views::SearchOption {
                fill,
                label: &c.name,
                sub: if c.gstin.is_empty() {
                    &c.mobile
                } else {
                    &c.gstin
                },
                submit: Some("pick"),
            })
            .collect();
        Ok(crate::views::search_options(&options))
    }

    /// The saved bill `id` as this shop issues it: taxed against the seller's own state.
    pub(crate) fn gst_invoice(
        &self,
        id: GstBillId,
        seller: &crate::gst_print::Seller<'_>,
    ) -> Result<GstBillInvoice, String> {
        let role = self.require_owner()?;
        let mut found = None;
        self.posted
            .emit_gst_bill(role, id, &mut |invoice| found = Some(invoice.clone()))
            .map_err(warn)?;
        found
            .ok_or("GST bill missing")?
            .sold_by(seller.gstin)
            .map_err(warn)
    }

    /// The customer the bill is linked to, if still on file (`DB.customers.find(… customerId)`).
    pub(crate) fn gst_contact(&self, invoice: &GstBillInvoice) -> Option<GstCustomerContact> {
        let id = invoice.record.customer_id.as_deref()?;
        let customer = self.directory.customer(&self.posted, id).ok()?;
        Some(GstCustomerContact {
            id: customer.id,
            addr1: customer.addr1,
            addr2: customer.addr2,
            mobile: customer.mobile,
            gstin: customer.gstin,
        })
    }

    /// Copies the submitted text into the open form; core reads it on save.
    fn gst_apply(&mut self, mut terms: HashMap<String, String>) -> Result<String, String> {
        let form = self.gst_form.as_mut().ok_or("No GST invoice is open.")?;
        Self::gst_apply_fields(form, &mut terms);
        Ok(take(&mut terms, "intent"))
    }

    /// The form as typed. The GSTIN is upper-cased; one typed since the form was drawn
    /// (`gstin_seen`) sets the state it names, as `applyGstin` does on each keystroke.
    pub(crate) fn gst_apply_fields(form: &mut GstBillFields, terms: &mut HashMap<String, String>) {
        if terms
            .get("customer")
            .is_some_and(|customer| customer.trim() != form.customer.trim())
        {
            form.customer_id.clear();
        }
        let gstin = take(terms, "gstin").to_uppercase();
        let typed = terms
            .remove("gstin_seen")
            .map_or(gstin != form.gstin, |seen| seen != gstin);
        for (field, key) in [
            (&mut form.customer, "customer"),
            (&mut form.cust_addr, "cust_addr"),
            (&mut form.cust_phone, "cust_phone"),
            (&mut form.cust_email, "cust_email"),
            (&mut form.cust_state, "cust_state"),
            (&mut form.cust_state_code, "cust_state_code"),
            (&mut form.pos_state, "pos_state"),
            (&mut form.pos_code, "pos_code"),
            (&mut form.date, "date"),
            (&mut form.pay_mode, "pay_mode"),
            (&mut form.reverse_charge, "reverse_charge"),
            (&mut form.eway_number, "eway_number"),
            (&mut form.transporter, "transporter"),
            (&mut form.vehicle_no, "vehicle_no"),
            (&mut form.lr_no, "lr_no"),
            (&mut form.terms_delivery, "terms_delivery"),
        ] {
            *field = take(terms, key);
        }
        form.gstin = gstin;
        if typed {
            form.apply_gstin();
        }
        for (i, line) in form.lines.iter_mut().enumerate() {
            let item = take(terms, &format!("item_{i}"));
            if item != line.item {
                line.product = None;
            }
            line.item = item;
            line.hsn = take(terms, &format!("hsn_{i}"));
            line.unit = take(terms, &format!("unit_{i}"));
            line.quantity = take(terms, &format!("qty_{i}"));
            line.rate = take(terms, &format!("rate_{i}"));
            line.gst = take(terms, &format!("gst_{i}"));
            line.packet_qty = take(terms, &format!("pack_{i}"));
        }
    }

    /// The form's buttons. Saving returns the saved bill, which opens (L5841-5843).
    pub(crate) fn gst_submit(
        &mut self,
        terms: HashMap<String, String>,
        now: u64,
    ) -> Result<Option<GstBillId>, String> {
        let role = self.require_owner()?;
        let pick = terms.get("pick").cloned().unwrap_or_default();
        let typed = GstTyped::read(&terms);
        let prev_form = self.gst_form.clone();
        let prev_save_now = self.gst_typed.save_now;
        let intent = self.gst_apply(terms)?;
        let form = self.gst_form.as_mut().ok_or("No GST invoice is open.")?;
        let unchanged = prev_form.as_ref() == Some(form);
        self.gst_typed = typed;
        self.gst_typed.save_now = (intent == "save" && unchanged)
            .then_some(prev_save_now)
            .flatten();
        match intent.as_str() {
            "add" => form.lines.push(GstLineFields::blank()),
            "pick" => {
                self.directory
                    .fill_gst_customer(&self.posted, form, &pick)
                    .map_err(|_| "Select a saved customer.".to_owned())?;
                // gstBillForm() draws the whole form again, with its own notes.
                self.gst_typed = GstTyped::default();
            }
            "fill" => self.posted.fill_gst_lines(role, form).map_err(warn)?,
            fill if fill.starts_with("fill:") => {
                let index = fill["fill:".len()..]
                    .parse()
                    .map_err(|_| "Unknown line.".to_owned())?;
                self.posted.fill_gst_line(role, form, index).map_err(warn)?;
            }
            "save" => {
                let save_now = self.gst_typed.save_now.unwrap_or(now);
                self.gst_typed.save_now = Some(save_now);
                let lines = form
                    .lines
                    .iter()
                    .map(|line| self.posted.gst_line_input(role, line))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(warn)?;
                let draft = self
                    .posted
                    .gst_bill_draft(role, form, &lines, save_now)
                    .map_err(warn)?;
                let id = draft.id;
                let previous = form.reviewed_version;
                // Validate printable totals before reserving a number or queueing a new bill.
                let mut record = self.posted.gst_bill_record(role, &draft).map_err(warn)?;
                record.number = match previous {
                    Some(_) => form.number,
                    // The authority numbers a new bill, as the hosted function will.
                    None => {
                        // The bill gets its number before it can be compared with one waiting.
                        let asked = self.gst_save_waits(id)?;
                        self.session_token()
                            .map_err(|error| still_unknown(asked, error))?;
                        match crate::dev_authority::allocate_gst(
                            &mut self.rest,
                            &mut self.authority,
                            id.0,
                        ) {
                            Ok(number) => GstBillNumber(number),
                            Err(error) => {
                                if matches!(
                                    error,
                                    alm_sync::AuthorityError::NotSent
                                        | alm_sync::AuthorityError::Unavailable
                                ) {
                                    self.mark_offline();
                                }
                                return Err(still_unknown(asked, crate::device::refused(&error)));
                            }
                        }
                    }
                };
                let bill = record.to_record_text().map_err(refusal)?;
                self.send(&alm_sync::Intent::SaveReviewedGstBill { bill, previous })?;
                self.message = "GST invoice saved ✓  (stock & dues unchanged)".into();
                self.gst_form = None;
                self.gst_typed = GstTyped::default();
                // `deliver` already pulled once; until this device holds the saved version (that
                // pull got no answer), the list shows and the invoice is not opened.
                let saved = previous.unwrap_or_default().saturating_add(1);
                let held = self.posted.gst_bill_ledger(role).is_ok_and(|ledger| {
                    ledger
                        .bills
                        .iter()
                        .any(|bill| bill.id == id && bill.edit_version >= saved)
                });
                if !held {
                    self.message
                        .push_str(" The invoice appears here when the connection is back.");
                    return Ok(None);
                }
                self.gst_view = id;
                return Ok(Some(id));
            }
            remove => {
                let index: usize = remove
                    .strip_prefix("remove:")
                    .and_then(|i| i.parse().ok())
                    .ok_or("Unknown action.")?;
                if index < form.lines.len() {
                    form.lines.remove(index);
                }
                if form.lines.is_empty() {
                    form.lines.push(GstLineFields::blank());
                }
            }
        }
        Ok(None)
    }
}

impl Trial {
    pub(crate) fn gst_new_form(&mut self) -> Result<(), String> {
        let role = self.require_owner()?;
        let mut form = self
            .posted
            .new_gst_bill_fields(role, self.today()?)
            .map_err(warn)?;
        // Independent devices need distinct drafts even before they have seen one another's
        // saves. Use a high, positive ID; the authority separately issues the invoice number.
        form.id = GstBillId((crate::dev_authority::random_u64() & ((1 << 62) - 1)) | (1 << 62));
        self.gst_form = Some(form);
        self.gst_typed = GstTyped::default();
        self.gst_question = None;
        Ok(())
    }

    /// Whether a save of new bill `id` waits in the outbox, its outcome unknown.
    fn gst_save_waits(&self, id: GstBillId) -> Result<bool, String> {
        let waiting = self.outbox.unresolved().map_err(text)?;
        Ok(waiting.iter().any(|entry| {
            matches!(
                alm_sync::Intent::parse(&entry.intent),
                Some(alm_sync::Intent::SaveReviewedGstBill { bill, previous: None })
                    if GstBill::from_record_text(&bill).is_ok_and(|bill| bill.id == id)
            )
        }))
    }

    pub(crate) fn gst_cancel_bill(&mut self, id: GstBillId) -> Result<(), String> {
        self.gst_answer(&alm_sync::Intent::CancelGstBill { id: id.0 })
    }

    pub(crate) fn gst_delete_bill(&mut self, id: GstBillId) -> Result<(), String> {
        self.gst_answer(&alm_sync::Intent::DeleteGstBill { id: id.0 })
    }

    /// "Yes" to the open question. Without a token nothing is sent and the question stays.
    fn gst_answer(&mut self, intent: &alm_sync::Intent) -> Result<(), String> {
        self.require_owner()?;
        let asked = self.unanswered(intent)?;
        self.session_token()
            .map_err(|error| still_unknown(asked, error))?;
        self.gst_question = None;
        self.send(intent).map(drop)
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

#[tauri::command(async)]
pub fn gst_new(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "gstsales", Trial::gst_new_form)
}

#[tauri::command(async)]
pub fn gst_edit(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    let id = GstBillId(id.value());
    with(&state, "gstsales", |trial| {
        let role = trial.require_owner()?;
        trial.gst_form = Some(trial.posted.edit_gst_bill_fields(role, id).map_err(warn)?);
        trial.gst_typed = GstTyped::default();
        Ok(())
    })
}

#[tauri::command(async)]
pub fn gst_submit(
    state: State<'_, AppState>,
    terms: HashMap<String, String>,
) -> Result<String, String> {
    crate::with_screen(&state, |trial| {
        Ok(match trial.gst_submit(terms, now())? {
            Some(_) => "gst",
            None => "gstsales",
        })
    })
}

/// What typing in the form draws again; the form itself is kept as the last button left it.
#[tauri::command(async)]
pub fn gst_live(
    state: State<'_, AppState>,
    mut terms: HashMap<String, String>,
) -> Result<String, String> {
    crate::with_html(&state, |trial| {
        let role = trial.require_owner()?;
        let mut form = trial.gst_form.clone().ok_or("No GST invoice is open.")?;
        let typed = GstTyped::read(&terms);
        Trial::gst_apply_fields(&mut form, &mut terms);
        Ok(crate::views::gst_parts(&trial.posted, role, &form, typed))
    })
}

#[tauri::command(async)]
pub fn gst_back(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "gstsales", |trial| {
        trial.gst_form = None;
        trial.gst_typed = GstTyped::default();
        Ok(())
    })
}

#[tauri::command(async)]
pub fn gst_cancel_open(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    let id = GstBillId(id.value());
    with(&state, "gstsales", |trial| {
        trial.require_owner()?;
        trial.gst_question = Some(GstQuestion::Cancel(id));
        Ok(())
    })
}

#[tauri::command(async)]
pub fn gst_delete_open(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    let id = GstBillId(id.value());
    with(&state, "gstsales", |trial| {
        trial.require_owner()?;
        trial.gst_question = Some(GstQuestion::Delete(id));
        Ok(())
    })
}

#[tauri::command(async)]
pub fn gst_ask_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "gstsales", |trial| {
        trial.gst_question = None;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn gst_cancel(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    let id = GstBillId(id.value());
    with(&state, "gstsales", |trial| trial.gst_cancel_bill(id))
}

#[tauri::command(async)]
pub fn gst_delete(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    let id = GstBillId(id.value());
    with(&state, "gstsales", |trial| trial.gst_delete_bill(id))
}

#[tauri::command(async)]
pub fn gst_view(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    let id = GstBillId(id.value());
    with(&state, "gst", |trial| {
        let role = trial.require_owner()?;
        trial
            .posted
            .emit_gst_bill(role, id, &mut |_| {})
            .map_err(warn)?;
        trial.gst_view = id;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn gst_customer_search(state: State<'_, AppState>, q: String) -> Result<String, String> {
    let trial = state.lock()?;
    trial.gst_customer_options(&q)
}

#[cfg(test)]
mod tests;
