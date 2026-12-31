//! The PO form (HTML `poForm` L6521-6776): a new purchase order, or a Pending one edited, over
//! the screen it was opened from. The Owner's. What is typed is kept here, so that every time it
//! is drawn again it shows it.
use std::collections::HashMap;

use alm_core::confirmation::{
    PurchaseDraft, PurchaseError, PurchaseLine, PurchaseOrderId, PurchasePasteWarnings,
    cases_from_text, rate_from_text,
};
use alm_core::permissions::Capability;
use alm_core::{BillDate, Money, ProductId, Quantity};
use alm_sync::{Intent, Outcome, PurchaseLineTerms, PurchaseOrderTerms};

use crate::gst_print::fmt_rupees;
use crate::ipc::State;
use crate::quantity_display::stock_label;
use crate::views::{self, SearchOption, plain_rupees};
use crate::{AppState, Trial, ipc::IpcId, refusal, with, with_screen};

/// The screens with "＋ New Purchase Order" (L6301, L8057, L8324); Edit and the Order Planner's
/// "→ Create Purchase" open the form over Purchases.
const SCREENS: [&str; 3] = ["purchases", "stock", "reorder"];
const CLOSED: &str = "No purchase order is open.";

/// One row as typed, and the product its item was picked or typed as.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PoRow {
    pub product: Option<u64>,
    pub item: String,
    pub rate: String,
    pub ordered: String,
}

/// What the paste box says (`impStatus`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Pasted {
    Nothing,
    Filled {
        items: usize,
        date: Option<BillDate>,
        party: Option<String>,
        warnings: PurchasePasteWarnings,
    },
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PoForm {
    /// The screen it is open over.
    pub from: &'static str,
    /// The order being edited, and its edits count when the form opened; none for a new one.
    pub order: Option<(PurchaseOrderId, u64)>,
    pub supplier: String,
    pub date: String,
    pub note: String,
    pub rows: Vec<PoRow>,
    /// Opened with the Order Planner's cart, whose lines leave it once the order is saved.
    pub cart: bool,
    pub paste_open: bool,
    pub paste: String,
    pub pasted: Option<Pasted>,
}

fn rows_of<'a>(lines: impl IntoIterator<Item = &'a PurchaseLine>) -> Vec<PoRow> {
    (lines.into_iter())
        .map(|line| PoRow {
            product: line.product_id.map(ProductId::value),
            item: line.item.clone(),
            rate: plain_rupees(line.rate),
            ordered: line.ordered.to_string(),
        })
        .collect()
}

/// `li.item && (+li.ordered)`: a row without an item or a quantity is no line of the order.
fn is_line(row: &PoRow) -> bool {
    !row.item.trim().is_empty() && cases_from_text(&row.ordered) != Ok(Quantity::ZERO)
}

impl Trial {
    /// "＋ New Purchase Order" on `from`.
    pub(crate) fn po_new(&mut self, from: &str) -> Result<(), String> {
        self.require(Capability::SavePurchaseOrder)?;
        let from = (SCREENS.into_iter())
            .find(|screen| *screen == from)
            .ok_or("Unknown screen.")?;
        let date = self.today()?.to_string();
        self.close_order_dialogs();
        self.po_form = Some(PoForm {
            from,
            date,
            rows: vec![PoRow::default()],
            ..PoForm::default()
        });
        Ok(())
    }

    /// Edit, on a Pending order (L6340).
    pub(crate) fn po_edit(&mut self, index: u64) -> Result<(), String> {
        let role = self.require(Capability::SavePurchaseOrder)?;
        let id = self.purchase_id(index)?;
        let order = (self.posted.purchase_orders(role).map_err(refusal)?.iter())
            .find(|order| order.id == id)
            .ok_or("Purchase order not found")?;
        if !order.status().can_edit() {
            return Err(crate::purchases::CHANGED.into());
        }
        let form = PoForm {
            from: "purchases",
            order: Some((id, order.edits())),
            supplier: order.supplier_name.clone(),
            date: order.date.to_string(),
            note: order.note.clone(),
            rows: rows_of(order.items.iter().map(|saved| &saved.line)),
            ..PoForm::default()
        };
        self.close_order_dialogs();
        self.po_form = Some(form);
        Ok(())
    }

    /// `orderCheckout` (L10546): the Order Planner's cart as a new order.
    pub(crate) fn po_from_cart(&mut self, cart: &PurchaseDraft) {
        self.close_order_dialogs();
        self.po_form = Some(PoForm {
            from: "purchases",
            supplier: (cart.supplier.as_ref()).map_or_else(String::new, |s| s.name.clone()),
            date: cart.date.map_or_else(String::new, |date| date.to_string()),
            rows: rows_of(&cart.items),
            cart: true,
            ..PoForm::default()
        });
    }

    /// The form over the screen it is open on, if any.
    pub(crate) fn po_form_modal(&self, tab: &str) -> String {
        match &self.po_form {
            Some(form) if form.from == tab => views::po_form(form),
            _ => String::new(),
        }
    }

    /// The products an order can name: id, item and buy price.
    fn po_products(&self) -> Result<Vec<(u64, String, Money)>, String> {
        let role = self.require(Capability::SavePurchaseOrder)?;
        let products = self.posted.orderable_products(role).map_err(refusal)?;
        Ok((products.into_iter())
            .map(|(id, item, buy)| (id.value(), item.to_owned(), buy))
            .collect())
    }

    /// Keeps what the page sent. A row keeps its product while its item is as it was drawn: an
    /// order can still name a product as it was called before a rename. Typing over the item
    /// drops the product (L6680-6683); a name typed whole is the product of that name.
    fn read_po_form(&mut self, terms: &mut HashMap<String, String>) -> Result<(), String> {
        let products = self.po_products()?;
        let form = self.po_form.as_mut().ok_or(CLOSED)?;
        for (name, kept) in [
            ("supplier", &mut form.supplier),
            ("date", &mut form.date),
            ("note", &mut form.note),
            ("paste", &mut form.paste),
        ] {
            if let Some(text) = terms.remove(name) {
                *kept = text;
            }
        }
        for (i, row) in form.rows.iter_mut().enumerate() {
            if let Some(text) = terms.remove(&format!("rate_{i}")) {
                row.rate = text;
            }
            if let Some(text) = terms.remove(&format!("ordered_{i}")) {
                row.ordered = text;
            }
            let picked = terms.remove(&format!("product_{i}"));
            let Some(item) = terms.remove(&format!("item_{i}")) else {
                continue;
            };
            if item != row.item {
                let mut named = products.iter().filter(|(_, name, _)| name == item.trim());
                let picked = picked.and_then(|id| id.parse().ok());
                row.product = (named.clone())
                    .find(|(id, ..)| Some(*id) == picked)
                    .or_else(|| named.next())
                    .map(|(id, ..)| *id);
                row.item = item;
            }
        }
        Ok(())
    }

    /// The form's buttons and a picked item; the screen to draw next.
    pub(crate) fn po_form_submit(
        &mut self,
        mut terms: HashMap<String, String>,
    ) -> Result<&'static str, String> {
        self.read_po_form(&mut terms)?;
        let intent = terms.remove("intent").unwrap_or_default();
        let (step, row) = match intent.split_once(':') {
            Some((step, row)) => (step, row.parse::<usize>().ok()),
            None => (intent.as_str(), None),
        };
        match (step, row) {
            ("save", _) => return self.po_save(),
            ("paste", _) => self.po_paste()?,
            ("pick", Some(row)) => self.po_pick(row)?,
            _ => {}
        }
        let form = self.po_form.as_mut().ok_or(CLOSED)?;
        match (step, row) {
            ("add", _) => form.rows.push(PoRow::default()),
            ("remove", Some(row)) if row < form.rows.len() => {
                form.rows.remove(row);
                if form.rows.is_empty() {
                    form.rows.push(PoRow::default());
                }
            }
            ("paste_box", _) => form.paste_open = !form.paste_open,
            _ => {}
        }
        Ok(form.from)
    }

    /// A picked item brings its buy rate, unless a rate is there already (L6675).
    fn po_pick(&mut self, row: usize) -> Result<(), String> {
        let products = self.po_products()?;
        let form = self.po_form.as_mut().ok_or(CLOSED)?;
        if let Some(row) = form.rows.get_mut(row)
            && rate_from_text(&row.rate).is_ok_and(|rate| rate.is_zero())
            && let Some((.., buy)) = products.iter().find(|(id, ..)| Some(*id) == row.product)
        {
            row.rate = plain_rupees(*buy);
        }
        Ok(())
    }

    /// "→ Parse & Fill" (L6586-6620).
    fn po_paste(&mut self) -> Result<(), String> {
        let role = self.require(Capability::SavePurchaseOrder)?;
        let form = self.po_form.as_mut().ok_or(CLOSED)?;
        let mut draft = PurchaseDraft::default();
        let filled = (self.posted).parse_purchase_paste(role, &mut draft, &form.paste);
        form.pasted = Some(match filled {
            Err(PurchaseError::NoUsableRows) => Pasted::Nothing,
            Err(error) => return Err(error.to_string()),
            Ok(warnings) => {
                form.rows = rows_of(&draft.items);
                if let Some(date) = draft.date {
                    form.date = date.to_string();
                }
                let party = draft.supplier.map(|supplier| supplier.name);
                if let Some(name) = &party {
                    form.supplier.clone_from(name);
                }
                Pasted::Filled {
                    items: form.rows.len(),
                    date: draft.date,
                    party,
                    warnings,
                }
            }
        });
        Ok(())
    }

    /// "Save Purchase Order", refused in the HTML's order and words (L6716-6728).
    fn po_save(&mut self) -> Result<&'static str, String> {
        self.require(Capability::SavePurchaseOrder)?;
        let form = self.po_form.clone().ok_or(CLOSED)?;
        let refused = |error: PurchaseError| error.to_string();
        let supplier = form.supplier.trim();
        if supplier.is_empty() {
            return Err(refused(PurchaseError::MissingSupplier));
        }
        let rows: Vec<_> = form.rows.iter().filter(|row| is_line(row)).collect();
        if rows.is_empty() {
            return Err(refused(PurchaseError::MissingItems));
        }
        let date = (form.date.trim().parse::<BillDate>())
            .map_err(|_| refused(PurchaseError::MissingDate))?;
        let lines = (rows.iter())
            .map(|row| {
                let item = row.item.trim();
                let said = |error: PurchaseError| format!("{item}: {error}");
                let ordered = cases_from_text(&row.ordered).map_err(said)?;
                let rate = rate_from_text(&row.rate).map_err(said)?;
                if let Some(product) = row.product {
                    (self.posted.check_cases(ProductId::new(product), ordered))
                        .map_err(|error| crate::refusals::purchase(&self.posted, error))?;
                }
                Ok(PurchaseLineTerms {
                    item: item.to_owned(),
                    product: row.product,
                    ordered,
                    rate,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let saved: Vec<_> = lines.iter().map(|line| line.item.clone()).collect();
        let terms = PurchaseOrderTerms {
            supplier: Some((None, supplier.to_owned())),
            date: Some(date),
            note: form.note,
            lines,
        };
        let said = |index: u64| {
            format!(
                "Purchase Order PO-{:03} saved ✓ (stock unchanged)",
                index + 1
            )
        };
        match form.order {
            None => {
                let sent = self.send_saying(&Intent::SavePurchaseOrder(terms), |outcome| {
                    if let Outcome::Created(index) = outcome {
                        said(*index)
                    } else {
                        String::new()
                    }
                })?;
                if !matches!(sent, Outcome::Created(_)) {
                    return Err(refusal(sent));
                }
            }
            Some((id, edits)) => {
                let po = u64::try_from(id.index()).map_err(refusal)?;
                self.send_order_change(id, edits, &Intent::EditPurchaseOrder { po, edits, terms })?;
                self.message = said(po);
            }
        }
        if form.cart
            && let Some(planner) = self.order.planner.as_mut()
        {
            planner.remove_items(&saved);
        }
        self.po_form = None;
        Ok("purchases")
    }

    /// The item box's suggestions: "buy ₹480 · stock 12" (L6666-6671).
    pub(crate) fn po_item_options(&self, q: &str, field: &str) -> Result<String, String> {
        let row = (field.strip_prefix("item_"))
            .and_then(|row| row.parse::<usize>().ok())
            .ok_or("Unknown field.")?;
        let role = self.require(Capability::SavePurchaseOrder)?;
        let needle = q.trim().to_lowercase();
        let rows: Vec<_> = (self.po_products()?.into_iter())
            .filter(|(_, item, _)| item.to_lowercase().contains(&needle))
            .take(40)
            .map(|(id, item, buy)| {
                let stock = (self.posted.product_stock_quantity(role, ProductId::new(id)))
                    .map_or_else(String::new, |s| stock_label(s.pieces, s.pack.into()));
                let sub = format!("buy ₹{} · stock {stock}", fmt_rupees(buy));
                (id.to_string(), item, sub)
            })
            .collect();
        let (product, pick) = (format!("product_{row}"), format!("pick:{row}"));
        let fills: Vec<_> = (rows.iter())
            .map(|(id, item, _)| [(product.as_str(), id.as_str()), (field, item.as_str())])
            .collect();
        let options: Vec<_> = (rows.iter().zip(&fills))
            .map(|((_, item, sub), fill)| SearchOption {
                fill,
                label: item,
                sub,
                submit: Some(&pick),
            })
            .collect();
        Ok(views::search_options(&options))
    }

    /// The supplier box's suggestions: the suppliers on file (L6549-6553).
    pub(crate) fn po_supplier_options(&self, q: &str) -> Result<String, String> {
        let role = self.require(Capability::SavePurchaseOrder)?;
        let needle = q.trim().to_lowercase();
        let suppliers = self.posted.purchase_suppliers(role).map_err(refusal)?;
        let fills: Vec<_> = (suppliers.iter())
            .filter(|s| !s.deleted && s.name.to_lowercase().contains(&needle))
            .take(40)
            .map(|s| [("supplier", s.name.as_str())])
            .collect();
        let options: Vec<_> = (fills.iter())
            .map(|fill| SearchOption {
                fill,
                label: fill[0].1,
                sub: "",
                submit: None,
            })
            .collect();
        Ok(views::search_options(&options))
    }
}

#[tauri::command(async)]
pub fn po_new(state: State<'_, AppState>, from: String) -> Result<String, String> {
    with(&state, &from, |trial| trial.po_new(&from))
}

#[tauri::command(async)]
pub fn po_edit(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    with(&state, "purchases", |trial| trial.po_edit(id.value()))
}

#[tauri::command(async)]
pub fn po_form(
    state: State<'_, AppState>,
    terms: HashMap<String, String>,
) -> Result<String, String> {
    with_screen(&state, |trial| trial.po_form_submit(terms))
}

#[tauri::command(async)]
pub fn po_form_close(state: State<'_, AppState>) -> Result<String, String> {
    with_screen(&state, |trial| {
        Ok(trial.po_form.take().map_or("purchases", |form| form.from))
    })
}

#[tauri::command(async)]
pub fn po_item_search(
    state: State<'_, AppState>,
    q: String,
    field: String,
) -> Result<String, String> {
    state.lock()?.po_item_options(&q, &field)
}

#[tauri::command(async)]
pub fn po_supplier_search(state: State<'_, AppState>, q: String) -> Result<String, String> {
    state.lock()?.po_supplier_options(&q)
}

#[cfg(test)]
impl Trial {
    /// Fills the open form's supplier, date and note and saves it.
    pub(crate) fn po_form_save_as(
        &mut self,
        supplier: &str,
        date: &str,
        note: &str,
    ) -> Result<(), String> {
        let terms = [
            ("supplier", supplier),
            ("date", date),
            ("note", note),
            ("intent", "save"),
        ];
        let terms = (terms.iter()).map(|(name, text)| ((*name).to_owned(), (*text).to_owned()));
        self.po_form_submit(terms.collect()).map(drop)
    }
}
