use crate::{Money, Quantity};

use super::{
    PurchaseBook, PurchaseDraft, PurchaseError, PurchaseLine, PurchaseProduct, PurchaseSupplier,
    SavedPurchaseSupplier,
};

mod fields;

/// The draft has already been filled when these notices are returned.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PurchasePasteWarnings {
    pub unmatched: Vec<String>,
    pub total_mismatches: Vec<String>,
    /// Empty means no party was found; more than one means the paste mixed parties.
    pub parties: Vec<String>,
    pub skipped_rows: usize,
}

impl PurchasePasteWarnings {
    pub fn unmatched_warning_text(&self) -> Option<String> {
        (!self.unmatched.is_empty()).then(|| {
            format!(
                "⚠ Not in your product list: {} — pick the right name from suggestions before saving",
                self.unmatched.join(", ")
            )
        })
    }

    pub fn mixed_party_warning_text(&self) -> Option<String> {
        let count = self.parties.len();
        (count > 1).then(|| format!("⚠ Paste had {count} parties — all rows went into this one PO"))
    }
}

#[derive(Default)]
struct Columns {
    date: Option<usize>,
    party: Option<usize>,
    item: Option<usize>,
    qty: Option<usize>,
    rate: Option<usize>,
    total: Option<usize>,
}

impl Columns {
    // The intervening columns are pack size, UOM, packet quantity, and MRP.
    const POSITIONAL: Self = Self {
        date: Some(0),
        party: Some(1),
        item: Some(2),
        rate: Some(7),
        qty: Some(8),
        total: Some(9),
    };

    fn from_header(header: &str) -> Option<Self> {
        let mut cols = Self::default();
        let mut has_item = false;
        let mut has_rate_or_date = false;
        for (index, heading) in fields::cells(header).into_iter().enumerate() {
            let heading = heading.to_ascii_lowercase();
            let item = heading.contains("item");
            let rate = heading.contains("rate");
            let date = heading.contains("date");
            has_item |= item;
            has_rate_or_date |= rate || date;
            if date {
                cols.date = Some(index);
            } else if heading.contains("party") || heading.contains("supplier") {
                cols.party = Some(index);
            } else if item {
                cols.item = Some(index);
            } else if heading.contains("packet") && heading.contains("qty") {
                // Packet Qty is pack metadata, not the ordered case count.
            } else if rate {
                cols.rate = Some(index);
            } else if heading.contains("total") {
                cols.total = Some(index);
            } else if heading == "qty" || heading.contains("packet") || heading.contains("case") {
                cols.qty = Some(index);
            }
        }
        (has_item && has_rate_or_date).then_some(cols)
    }
}

pub(super) fn fill(
    book: &PurchaseBook,
    draft: &mut PurchaseDraft,
    text: &str,
) -> Result<PurchasePasteWarnings, PurchaseError> {
    let text = text.replace('\u{a0}', " ");
    let mut rows = text.lines().filter(|row| !row.trim().is_empty()).peekable();
    let cols = match rows.peek().and_then(|row| Columns::from_header(row)) {
        Some(header) => {
            rows.next();
            header
        }
        None => Columns::POSITIONAL,
    };
    let mut date = None;
    let mut items = Vec::new();
    let mut warnings = PurchasePasteWarnings::default();
    for row in rows {
        let cells = fields::cells(row);
        let cell = |index: Option<usize>| index.and_then(|i| cells.get(i).copied()).unwrap_or("");
        let party = cell(cols.party);
        if !party.is_empty() && !warnings.parties.iter().any(|name| name == party) {
            warnings.parties.push(party.to_owned());
        }
        date = date.or_else(|| fields::date(cell(cols.date)));

        let item = cell(cols.item);
        let (Some(ordered), Ok(rate), Ok(total)) = (
            fields::cases(cell(cols.qty)),
            fields::money(cell(cols.rate)),
            fields::money(cell(cols.total)),
        ) else {
            warnings.skipped_rows += 1;
            continue;
        };
        if item.is_empty() {
            warnings.skipped_rows += 1;
            continue;
        }
        let product = product_match(&book.products, item);
        let item = product.map_or(item, |p| p.item.as_str());
        if product.is_none() {
            warnings.unmatched.push(item.to_owned());
        }
        if let (Some(rate), Some(total)) = (rate, total)
            && total_mismatch(ordered, rate, total)
        {
            warnings.total_mismatches.push(item.to_owned());
        }
        items.push(PurchaseLine {
            item: item.to_owned(),
            product_id: product.map(|p| p.id),
            ordered,
            rate: rate
                .or_else(|| product.map(|p| p.buy_rate))
                .unwrap_or(Money::from_minor_units(0)),
        });
    }
    if items.is_empty() {
        return Err(PurchaseError::NoUsableRows);
    }

    if let Some(name) = warnings.parties.first() {
        let existing = supplier_match(&book.suppliers, name);
        draft.supplier = Some(PurchaseSupplier {
            id: existing.map(|s| s.id),
            name: existing.map_or_else(|| name.clone(), |s| s.name.clone()),
        });
    }
    if let Some(date) = date {
        draft.date = Some(date);
    }
    draft.items = items;
    Ok(warnings)
}

fn product_match<'a>(products: &'a [PurchaseProduct], name: &str) -> Option<&'a PurchaseProduct> {
    products
        .iter()
        .find(|p| p.item.eq_ignore_ascii_case(name))
        .or_else(|| {
            let key = ascii_name_key(name);
            if key.is_empty() {
                return None;
            }
            products.iter().find(|p| ascii_name_key(&p.item) == key)
        })
        .or_else(|| {
            let name = name.to_ascii_lowercase();
            let mut candidates = products.iter().filter(|p| {
                let item = p.item.to_ascii_lowercase();
                item.contains(&name) || name.contains(&item)
            });
            let first = candidates.next()?;
            candidates.next().is_none().then_some(first)
        })
}

/// "M/s Penta Ent." is the supplier on file as "Penta Enterprises" (L6511-6515): the same name
/// without its "M/s" and punctuation, else the first that holds it or is held in it.
fn supplier_match<'a>(
    suppliers: &'a [SavedPurchaseSupplier],
    name: &str,
) -> Option<&'a SavedPurchaseSupplier> {
    let listed = || suppliers.iter().filter(|supplier| !supplier.deleted);
    let key = supplier_key(name);
    listed().find(|s| s.name == name).or_else(|| {
        if key.is_empty() {
            return None;
        }
        listed().find(|s| supplier_key(&s.name) == key).or_else(|| {
            listed().find(|s| {
                let other = supplier_key(&s.name);
                !other.is_empty() && (other.contains(&key) || key.contains(&other))
            })
        })
    })
}

fn ascii_name_key(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn supplier_key(name: &str) -> String {
    let name = name.to_ascii_lowercase();
    let name = name
        .strip_prefix("m/s")
        .or_else(|| name.strip_prefix("ms"))
        .unwrap_or(&name);
    ascii_name_key(name)
}

fn total_mismatch(quantity: Quantity, rate: Money, pasted_total: Money) -> bool {
    let total = i128::from(pasted_total.minor_units()) * 1_000;
    let actual = i128::from(rate.minor_units()) * i128::from(quantity.thousandths());
    // Compare in hundredths of a thousandth of a paisa, so neither side is rounded.
    (actual - total).abs() * 100 > 20_000_000.max(total)
}
