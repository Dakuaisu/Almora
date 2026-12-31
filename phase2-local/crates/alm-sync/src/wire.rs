//! The hosted authority's wire format: the SQL function and JSON terms for each intent, the
//! outcome and error each call returns, and the per-screen projection rows of
//! `pull_projection`. Every authority transport (dev Postgres, REST) and the local simulation
//! read and write projections through this one format, so the device code is the same for all.
use alm_core::confirmation::PaymentMode;
use alm_core::{DraftCustomer, Money, Role};
use serde_json::{Value, json};

use crate::{AuthorityError, Intent, Outcome, SaleReceipt};

mod rows;
pub use rows::{decode_batch, encode_batch};

fn day(date: alm_core::BillDate) -> Value {
    json!(date.to_string())
}

fn number(value: &Value) -> u64 {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|t| t.parse().ok()))
        .unwrap_or(0)
}

/// The `payment_mode` of a bill's terms (DEC-040); none for cash, so earlier requests and
/// their stored terms stay as they were.
pub const fn payment_mode(mode: PaymentMode) -> Option<&'static str> {
    match mode {
        PaymentMode::Cash => None,
        PaymentMode::Online => Some("online"),
        PaymentMode::Credit => Some("credit"),
    }
}

/// The SQL function and its JSON terms for an intent.
pub fn command(intent: &Intent) -> (&'static str, Value) {
    match intent {
        Intent::PostSale(sale) => {
            let lines: Vec<Value> = sale
                .draft
                .lines()
                .iter()
                .zip(&sale.prices)
                .map(|(line, price)| {
                    let mut terms = json!({"product_id": line.product_id().value(),
                        "quantity": line.quantity(), "unit_price_minor": price.minor_units()});
                    // DEC-039, named only when set so earlier requests send the same terms.
                    if line.unit() == alm_core::SaleUnit::Piece {
                        terms["piece"] = json!(true);
                    }
                    if line.rate().is_some() {
                        terms["typed"] = json!(true);
                    }
                    terms
                })
                .collect();
            let mut terms = json!({"draft_id": sale.draft.id().to_string(), "lines": lines});
            let load = sale.draft.loading_rate().minor_units();
            if load != 0 {
                terms["loading_minor"] = json!(load);
            }
            if !sale.draft.crate_rows().is_empty() {
                terms["crates"] = sale
                    .draft
                    .crate_rows()
                    .iter()
                    .map(|row| {
                        json!({"name": row.name().unwrap_or_default(),
                            "rate_minor": row.rate().map(Money::minor_units),
                            "quantity": row.quantity(),
                            "components": row.components().iter().map(|c| json!({
                                "product_id": c.product.value(), "quantity": c.quantity,
                                "piece": c.unit == alm_core::SaleUnit::Piece}))
                                .collect::<Vec<_>>()})
                    })
                    .collect();
            }
            match sale.draft.customer() {
                DraftCustomer::Selected { id, name } => {
                    terms["customer_id"] = json!(id.value());
                    terms["customer"] = json!(name);
                }
                DraftCustomer::Typed(name) => terms["customer"] = json!(name),
                DraftCustomer::Unassigned => {}
            }
            terms["date"] = day(sale.date);
            terms["paid_minor"] = json!(sale.paid.minor_units());
            if let Some(mode) = payment_mode(sale.mode) {
                terms["payment_mode"] = json!(mode);
            }
            if !sale.draft.note().is_empty() {
                terms["note"] = json!(sale.draft.note());
            }
            ("post_sale", terms)
        }
        Intent::SellCrate(c) => {
            let mut terms = json!({"draft_id": c.draft.to_string(), "template": c.template,
                "quantity": c.quantity, "customer_id": c.customer.0, "customer": c.customer.1,
                "date": day(c.date), "paid_minor": c.paid.minor_units(),
                "rate_minor": c.rate.minor_units(),
                "components": c.components.iter().map(|(p, q, piece)|
                    json!({"product_id": p, "quantity": q, "piece": piece}))
                    .collect::<Vec<_>>()});
            if let Some(mode) = payment_mode(c.mode) {
                terms["payment_mode"] = json!(mode);
            }
            if !c.note.is_empty() {
                terms["note"] = json!(c.note);
            }
            ("sell_crate", terms)
        }
        Intent::CancelSale { draft, reason } => {
            let mut terms = json!({"draft_id": draft.to_string(), "cancel": true});
            if let Some(reason) = reason {
                terms["reason"] = json!(reason);
            }
            ("set_sale_cancelled", terms)
        }
        Intent::RestoreSale { draft } => (
            "set_sale_cancelled",
            json!({"draft_id": draft.to_string(), "cancel": false}),
        ),
        Intent::EditSale { draft, lines } => (
            "edit_sale",
            json!({"draft_id": draft.to_string(), "lines": lines.iter()
                .map(|(q, r)| json!({"quantity": q, "rate_minor": r})).collect::<Vec<_>>()}),
        ),
        Intent::EditBill { draft, edit } => ("edit_sale", bill_edit_terms(*draft, edit)),
        Intent::RecordReceipt {
            customer,
            date,
            amount,
            online,
            note,
        } => {
            let mut terms = json!({"customer_id": customer, "date": day(*date),
                "amount_minor": amount.minor_units(), "online": online});
            if !note.is_empty() {
                terms["note"] = json!(note);
            }
            ("record_receipt", terms)
        }
        Intent::SaveCashDay {
            id,
            date,
            amounts,
            notes,
        } => {
            let mut terms = json!({"id": id, "date": day(*date), "amounts": {
                "cash": amounts.cash.minor_units(), "paytm": amounts.paytm.minor_units(),
                "phonepe": amounts.phonepe.minor_units(), "goods": amounts.goods.minor_units(),
                "misc": amounts.misc.minor_units(), "salary": amounts.salary.minor_units(),
                "debt": amounts.debt.minor_units()}});
            if let Some(notes) = notes {
                terms["notes"] = json!({"goods": notes.goods, "misc": notes.misc});
            }
            ("save_cash_day", terms)
        }
        Intent::DeleteCashDay { id } => ("save_cash_day", json!({"id": id, "delete": true})),
        Intent::SaveProduct(p) => {
            let mut terms = json!({"id": p.id, "new": p.new, "item": p.item, "brand": p.brand,
                "buy_minor": p.buy.minor_units(), "sell_minor": p.sell.minor_units(),
                "reorder": p.reorder, "reviewed": p.reviewed.map(|(b, s)|
                    json!({"buy_minor": b.minor_units(), "sell_minor": s.minor_units()}))});
            if let Some(pack) = p.pack {
                terms["pack"] = json!(pack.get());
            }
            // DEC-039: only a save that carries them names Pack Size, Unit and MRP.
            if let Some(label) = &p.label {
                terms["label"] = json!({"pack_size": label.pack_size, "uom": label.uom,
                    "mrp_minor": label.mrp.map(Money::minor_units)});
            }
            // Only a save that carries them names GST %, Cess %, HSN and the costs.
            if let Some(tax) = &p.tax {
                terms["tax"] = json!({"gst_rate": tax.gst_rate, "cess": tax.cess, "hsn": tax.hsn});
            }
            if let Some(costs) = p.costs {
                terms["costs"] = json!({"avg_minor": costs.average.map(Money::minor_units),
                    "opening_minor": costs.opening.map(Money::minor_units)});
            }
            ("save_product", terms)
        }
        Intent::DeleteProduct { id } => ("delete_product", json!({"id": id})),
        Intent::AddSupplier { name, mobile, note } => {
            let mut terms = json!({"name": name});
            if !mobile.is_empty() || !note.is_empty() {
                terms["mobile"] = json!(mobile);
                terms["note"] = json!(note);
            }
            ("add_supplier", terms)
        }
        // Edit and Delete go through `add_supplier` with the supplier's `id`, as an Edit Bill
        // goes through `edit_sale`, so the permission matrix's SQL rows are unchanged.
        Intent::EditSupplier {
            id,
            name,
            mobile,
            note,
        } => (
            "add_supplier",
            json!({"id": id, "name": name, "mobile": mobile, "note": note}),
        ),
        Intent::DeleteSupplier { id } => ("add_supplier", json!({"id": id, "delete": true})),
        Intent::SetSupplierPrices { product, rates } => (
            "set_supplier_prices",
            json!({"product_id": product, "rates": rates.iter().map(|(s, r)|
                json!({"supplier_id": s, "rate_minor": r.map(Money::minor_units)}))
                .collect::<Vec<_>>()}),
        ),
        Intent::SavePurchaseOrder(po) => ("save_purchase_order", po_terms(po)),
        Intent::DeletePurchaseOrder { po, edits } => {
            ("delete_purchase_order", json!({"po": po, "edits": edits}))
        }
        Intent::EditPurchaseOrder { po, edits, terms } => {
            let mut body = po_terms(terms);
            body["po"] = json!(po);
            body["edits"] = json!(edits);
            ("save_purchase_order", body)
        }
        Intent::ReceivePurchaseOrder {
            po,
            date,
            today,
            lines,
            remaining,
        } => (
            "receive_purchase_order",
            json!({"po": po, "date": date.map(day), "today": day(*today),
                "lines": lines.iter().map(|(q, r)| json!({"quantity": q,
                    "rate_minor": r.minor_units()})).collect::<Vec<_>>(),
                "remaining": remaining}),
        ),
        Intent::ReceiveGoods {
            po,
            date,
            today,
            lines,
            remaining,
        } => (
            "receive_purchase_order",
            json!({"po": po, "date": date.map(day), "today": day(*today),
                "lines": lines.iter().map(|q| json!({"quantity": q})).collect::<Vec<_>>(),
                "remaining": remaining}),
        ),
        Intent::ClosePurchaseOrder { po, remaining } => (
            "close_purchase_order",
            json!({"po": po, "remaining": remaining}),
        ),
        Intent::SaveCrate(c) => (
            "save_crate",
            json!({"id": c.id, "name": c.name, "price_minor": c.price.minor_units(),
                "components": c.components.iter().map(|(p, q, piece)|
                    json!({"product_id": p, "quantity": q, "piece": piece}))
                    .collect::<Vec<_>>()}),
        ),
        Intent::DeleteCrate { id } => ("delete_crate", json!({"id": id})),
        Intent::SetReorderDefault { level } => ("set_reorder_default", json!({"level": level})),
        Intent::SetLoadingDefault { rate } => (
            "set_loading_default",
            json!({"rate_minor": rate.minor_units()}),
        ),
        Intent::SaveShopDetails(d) => (
            "save_shop_details",
            json!({"version": d.version, "name": d.name, "tagline": d.tagline, "owner": d.owner,
                "mobile": d.mobile, "address": d.address, "gstin": d.gstin, "fssai": d.fssai,
                "show_fssai": d.show_fssai, "show_gstin": d.show_gstin,
                "loading_minor": d.loading.minor_units(), "reorder_level": d.reorder}),
        ),
        Intent::RecordRestore => ("record_restore", json!({})),
        Intent::FillFromBackup(fill) => {
            let (function, mut terms) = lookup_terms(intent);
            terms["rows"] = json!(fill.rows);
            (function, terms)
        }
        Intent::ImportLegacy(plan) => (
            "import_legacy",
            serde_json::to_value(plan.as_ref()).unwrap_or(Value::Null),
        ),
        Intent::ResolveLegacyQuarantine(decision) => (
            "resolve_legacy_quarantine",
            serde_json::to_value(decision.as_ref()).unwrap_or(Value::Null),
        ),
        Intent::SaveOpening {
            customer,
            amount,
            date,
        } => (
            "save_opening",
            json!({"customer_id": customer, "amount_minor": amount.map(Money::minor_units),
                "date": date.map(day)}),
        ),
        Intent::SaveCustomer(c) => {
            let mut terms = json!({"id": c.id, "name": c.name, "mobile": c.mobile,
                "addr1": c.addr1, "addr2": c.addr2});
            if let Some(was) = &c.was {
                terms["was"] = json!(was);
            }
            if let Some(gstin) = &c.gstin {
                terms["gstin"] = json!(gstin);
            }
            if let Some(opening) = c.opening {
                terms["opening_minor"] = json!(opening.minor_units());
            }
            ("save_customer", terms)
        }
        Intent::DeleteCustomer { id } => ("delete_customer", json!({"id": id})),
        Intent::SaveGodown { item, cases, note } => (
            "save_godown",
            json!({"item": item, "cases": cases, "note": note}),
        ),
        Intent::DeleteGodown { item } => ("delete_godown", json!({"item": item})),
        Intent::CountStock {
            product,
            counted,
            fridge,
            date,
            reason,
            note,
            on_hand,
            loose,
            on_hand_pieces,
            pack,
        } => {
            let mut terms = json!({"product_id": product, "counted": counted, "fridge": fridge,
                "date": day(*date), "reason": reason, "note": note, "on_hand": on_hand});
            for (key, value) in [
                ("loose_piece_qty", loose.map(i64::from)),
                ("on_hand_piece_qty", *on_hand_pieces),
                ("pack_size", pack.map(i64::from)),
            ] {
                if let Some(value) = value {
                    terms[key] = json!(value);
                }
            }
            ("count_stock", terms)
        }
        Intent::SaveGstBill { bill } => (
            "save_gst_bill",
            json!({"bill": serde_json::from_str::<Value>(bill).unwrap_or(Value::Null)}),
        ),
        Intent::SaveReviewedGstBill { bill, previous } => (
            "save_gst_bill",
            json!({"bill": serde_json::from_str::<Value>(bill).unwrap_or(Value::Null),
                "previous": previous}),
        ),
        Intent::CancelGstBill { id } => ("set_gst_bill_state", json!({"id": id, "delete": false})),
        Intent::DeleteGstBill { id } => ("set_gst_bill_state", json!({"id": id, "delete": true})),
        Intent::ImportGstBill { bill, deleted } => (
            "import_gst_bill",
            json!({"bill": bill.as_deref().map(|b| serde_json::from_str::<Value>(b)
                .unwrap_or(Value::Null)), "deleted": deleted}),
        ),
    }
}

/// What a lookup asks for: the terms the authority keeps with the request. They are the ones the
/// command was sent with, but for the rows of a backup, which their SHA-256 stands for.
pub fn lookup_terms(intent: &Intent) -> (&'static str, Value) {
    match intent {
        Intent::FillFromBackup(fill) => (
            "fill_from_backup",
            json!({"checkpoint": fill.checkpoint, "digest": fill.digest()}),
        ),
        _ => command(intent),
    }
}

/// A whole-bill edit's `edit_sale` terms: the bill's `revision` marks them apart from the
/// line-only edit queued before them. `keep` names the posted line or crate row kept.
fn bill_edit_terms(draft: alm_core::DraftId, edit: &alm_core::confirmation::BillEdit) -> Value {
    let lines: Vec<Value> = edit
        .lines
        .iter()
        .map(|edited| {
            let line = edited.line;
            let mut terms = json!({"product_id": line.product_id().value(),
                "quantity": line.quantity(), "unit_price_minor": edited.price.minor_units()});
            if line.unit() == alm_core::SaleUnit::Piece {
                terms["piece"] = json!(true);
            }
            if line.rate().is_some() {
                terms["typed"] = json!(true);
            }
            if let Some(keep) = edited.keep {
                terms["keep"] = json!(keep);
            }
            terms
        })
        .collect();
    let mut terms = json!({"draft_id": draft.to_string(), "revision": edit.revision,
        "date": day(edit.date), "paid_minor": edit.paid.minor_units(), "lines": lines});
    match &edit.customer {
        DraftCustomer::Selected { id, name } => {
            terms["customer_id"] = json!(id.value());
            terms["customer"] = json!(name);
        }
        DraftCustomer::Typed(name) => terms["customer"] = json!(name),
        DraftCustomer::Unassigned => {}
    }
    let load = edit.loading_rate.minor_units();
    if load != 0 {
        terms["loading_minor"] = json!(load);
    }
    if !edit.crates.is_empty() {
        terms["crates"] = edit
            .crates
            .iter()
            .map(|edited| {
                let row = &edited.row;
                let mut terms = json!({"name": row.name().unwrap_or_default(),
                    "rate_minor": row.rate().map(Money::minor_units),
                    "quantity": row.quantity(),
                    "components": row.components().iter().map(|c| json!({
                        "product_id": c.product.value(), "quantity": c.quantity,
                        "piece": c.unit == alm_core::SaleUnit::Piece}))
                        .collect::<Vec<_>>()});
                if let Some(keep) = edited.keep {
                    terms["keep"] = json!(keep);
                }
                terms
            })
            .collect();
    }
    if let Some(mode) = payment_mode(edit.mode) {
        terms["payment_mode"] = json!(mode);
    }
    // Sent when the form has it, blank to clear; a request from before it leaves the note.
    if let Some(note) = &edit.note {
        terms["note"] = json!(note);
    }
    terms
}

/// Reads a command's JSON outcome.
///
/// # Errors
/// `Invalid` for a shape no command returns.
pub fn outcome(value: &Value) -> Result<Outcome, AuthorityError> {
    if value.get("invoice").is_some() {
        return Ok(Outcome::Sale(SaleReceipt {
            draft: alm_core::DraftId::from_json(&value["draft_id"])
                .ok_or(AuthorityError::Invalid)?,
            invoice: number(&value["invoice"]),
            quantity: value["quantity"].as_i64().unwrap_or(0),
            total: Money::from_minor_units(value["total_minor"].as_i64().unwrap_or(0)),
        }));
    }
    if let Some(id) = value.get("created") {
        return Ok(Outcome::Created(number(id)));
    }
    if let Some(n) = value.get("gst_number") {
        return Ok(Outcome::GstNumber(number(n)));
    }
    if value.get("done").is_some() {
        return Ok(Outcome::Done);
    }
    Err(AuthorityError::Invalid)
}

/// Reads `request_status`: null for no committed outcome.
///
/// # Errors
/// As [`outcome`].
pub fn status(value: &Value) -> Result<Option<Outcome>, AuthorityError> {
    if value.is_null() {
        return Ok(None);
    }
    outcome(&value["outcome"]).map(Some)
}

/// Reads `request_lookup`: `{"state": "committed" | "absent" | "conflict", "outcome"}`, with
/// `"filled": true` beside an absent one on a server filled from a backup.
///
/// # Errors
/// `Invalid` for another shape.
pub fn lookup(value: &Value) -> Result<crate::Lookup, AuthorityError> {
    match value["state"].as_str() {
        Some("committed") => outcome(&value["outcome"]).map(crate::Lookup::Committed),
        Some("absent") if value["filled"] == true => Ok(crate::Lookup::Filled),
        Some("absent") => Ok(crate::Lookup::NotCommitted),
        Some("conflict") => Ok(crate::Lookup::OtherIntent),
        _ => Err(AuthorityError::Invalid),
    }
}

/// The typed error for a SQLSTATE raised by a command (`ALM01` … `ALM08`, `42501`).
pub fn refusal(code: &str, message: &str) -> AuthorityError {
    match code {
        "ALM01" => AuthorityError::Conflict,
        "ALM02" => AuthorityError::AlreadyPosted,
        "ALM03" => AuthorityError::StaleReview,
        "ALM06" | "42501" => AuthorityError::Denied,
        _ => AuthorityError::Rejected(format!("{code} {message}")),
    }
}

/// The role claim the hosted functions read from the JWT `app_metadata`.
pub const fn role_claim(role: Role) -> &'static str {
    match role {
        Role::Owner => "owner",
        Role::Manager => "manager",
    }
}

fn po_terms(po: &crate::intent::PurchaseOrderTerms) -> Value {
    json!({"supplier": po.supplier.as_ref().map(|(id, name)| json!({"id": id, "name": name})),
        "date": po.date.map(day), "note": po.note,
        "lines": po.lines.iter().map(|l| json!({"item": l.item, "product_id": l.product,
            "ordered": l.ordered, "rate_minor": l.rate.minor_units()}))
            .collect::<Vec<_>>()})
}
