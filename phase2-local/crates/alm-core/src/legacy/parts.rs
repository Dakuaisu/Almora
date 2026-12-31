//! Part quantities in an old backup (DEC-044): packets, cases and crates with up to three
//! decimals are taken when they come to whole pieces for every product in them, below zero on a
//! line whose goods came back, as the authority's `alm_private.legacy_splits`.
use std::collections::BTreeMap;

use serde_json::Value;

use super::import::ImportedRecord;
use super::js::{field, string};
use crate::Quantity;

/// `x` as a part quantity; `None` when it is whole, below zero unless `returned`, or has a fourth
/// decimal. The file holds floats: 0.1 + 0.2 reads as 0.3, as an amount of it reads to the paisa.
pub(super) fn part(x: f64, returned: bool) -> Option<Quantity> {
    let thousandths = x * 1_000.0;
    (x.fract() != 0.0
        && (x > 0.0 || returned)
        && x.abs() < 4_294_967_296.0
        && (thousandths - thousandths.round()).abs() <= 1e-6)
        .then(|| Quantity::from_thousandths(thousandths.round() as i64))
}

/// The pieces in each product's packet, by its ID and by its name, as the HTML finds a line's
/// product (L1046, L1056): the first of an ID or a name, and 1 for a product that has none.
#[derive(Default)]
pub(super) struct Packs {
    ids: BTreeMap<String, i128>,
    names: BTreeMap<String, i128>,
}

impl Packs {
    /// From a backup's products.
    pub(super) fn of_file(products: &[Value]) -> Self {
        let mut packs = Self::default();
        for product in products.iter().filter(|product| product.is_object()) {
            packs.add(product.get("id").map(string), product);
        }
        packs
    }

    /// From the products imported before.
    pub(super) fn of_imports(records: &[ImportedRecord]) -> Self {
        let mut packs = Self::default();
        for product in records.iter().filter(|record| record.kind == "product") {
            packs.add(Some(product.legacy_id.clone()), &product.body);
        }
        packs
    }

    fn add(&mut self, id: Option<String>, product: &Value) {
        let size = field(product, "packetQty");
        let pack = if size.fract() == 0.0 && (1.0..=4_294_967_295.0).contains(&size) {
            size as i128
        } else {
            1
        };
        if let Some(id) = id {
            self.ids.entry(id).or_insert(pack);
        }
        if let Some(name) = product.get("item").map(string) {
            self.names.entry(name).or_insert(pack);
        }
    }

    fn of(&self, line: &Value) -> Option<i128> {
        let find = |map: &BTreeMap<String, i128>, key: &str| map.get(line[key].as_str()?).copied();
        find(&self.ids, "pid").or_else(|| find(&self.names, "item"))
    }

    /// Why a mapped record's part quantities cannot be taken, one reason for each.
    pub(super) fn splits(&self, kind: &str, body: &Value) -> Vec<String> {
        let one = Value::from(1);
        let mut issues = Vec::new();
        match kind {
            "crate" => self.component_splits(body, &one, &mut issues),
            "sale" | "purchase" => {
                for line in rows(&body["items"]) {
                    if line["isCrate"] == true {
                        self.component_splits(line, &line["qty"], &mut issues);
                    } else {
                        let own = line["packetQty"].as_i64().filter(|pack| *pack > 0);
                        let pack = own.map_or_else(|| self.of(line).unwrap_or(1), i128::from);
                        issues.extend(split("qty", line, &one, &line["qty"], pack));
                    }
                }
            }
            "purchase_order" => {
                for line in rows(&body["items"]) {
                    // A line without a product has no pack size.
                    let Some(pack) = self.of(line) else { continue };
                    for name in ["ordered", "received", "cancelled"] {
                        issues.extend(split(name, line, &one, &line[name], pack));
                    }
                    for receipt in rows(&line["receipts"]) {
                        issues.extend(split("qty", line, &one, &receipt["qty"], pack));
                    }
                }
            }
            "gst_bill" => {
                // Its cases are kept as typed.
                for line in rows(&body["items"]).filter(|line| line["unit"] == "Piece") {
                    issues.extend(split("qty", line, &one, &line["qty"], 1));
                }
            }
            _ => {}
        }
        issues
    }

    fn component_splits(&self, of: &Value, crates: &Value, issues: &mut Vec<String>) {
        for part in rows(&of["components"]) {
            let pack = self.of(part).unwrap_or(1);
            issues.extend(split("qty", part, crates, &part["qty"], pack));
        }
    }
}

fn rows(list: &Value) -> impl Iterator<Item = &Value> {
    list.as_array().into_iter().flatten()
}

/// Why `crates` times `each` of `line`'s item cannot be taken.
fn split(name: &str, line: &Value, crates: &Value, each: &Value, pack: i128) -> Option<String> {
    // Only what is left over of a thousandth of a thousandth tells a split, so nothing overflows.
    const WHOLE: i128 = 1_000_000;
    let item = line["item"].as_str().unwrap_or_default();
    let piece = line["unit"] == "Piece";
    if piece && each.is_string() {
        return Some(format!(
            "{name} {} of {item} is a part of a piece",
            string(each)
        ));
    }
    let size = if piece { 1 } else { pack };
    let pieces =
        thousandths(crates) % WHOLE * (thousandths(each) % WHOLE) % WHOLE * (size % WHOLE) % WHOLE;
    let times = if *crates == 1 {
        String::new()
    } else {
        format!("{} x ", string(crates))
    };
    (pieces != 0).then(|| {
        format!(
            "{name} {times}{} of {item} would split a piece: {pack} in a packet",
            string(each)
        )
    })
}

/// A mapped quantity: a whole number, or a part one as text.
fn thousandths(value: &Value) -> i128 {
    let part = || Quantity::parse_signed(value.as_str()?).ok();
    value.as_i64().map_or_else(
        || part().map_or(0, |quantity| quantity.thousandths().into()),
        |whole| i128::from(whole) * 1_000,
    )
}
