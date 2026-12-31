//! Reads the canonical text of the intents `encode` writes.
use alm_core::{BillDate, Money, Quantity};

use super::super::{
    CrateSale, CrateTerms, Intent, ProductTerms, PurchaseLineTerms, PurchaseOrderTerms,
    ShopDetailsTerms, ShopFill,
};
use super::{NONE, unescape};

struct Fields<'a>(Vec<(&'a str, &'a str)>);

impl<'a> Fields<'a> {
    fn get(&self, key: &str) -> Option<&'a str> {
        self.0.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
    }

    fn text(&self, key: &str) -> Option<String> {
        unescape(self.get(key)?)
    }

    fn num<T: std::str::FromStr>(&self, key: &str) -> Option<T> {
        self.get(key)?.parse().ok()
    }

    fn money(&self, key: &str) -> Option<Money> {
        Some(Money::from_minor_units(self.num(key)?))
    }

    fn date(&self, key: &str) -> Option<BillDate> {
        self.num(key)
    }

    fn flag(&self, key: &str) -> Option<bool> {
        match self.get(key)? {
            "1" => Some(true),
            "0" => Some(false),
            _ => None,
        }
    }

    /// `Some(None)` for `~`.
    fn opt<T>(&self, key: &str, read: impl FnOnce(&'a str) -> Option<T>) -> Option<Option<T>> {
        match self.get(key)? {
            NONE => Some(None),
            text => read(text).map(Some),
        }
    }

    fn list<T>(&self, key: &str, item: impl Fn(&[&str]) -> Option<T>) -> Option<Vec<T>> {
        let text = self.get(key)?;
        if text.is_empty() {
            return Some(Vec::new());
        }
        text.split(',')
            .map(|part| item(&part.split(':').collect::<Vec<_>>()))
            .collect()
    }
}

fn component(p: &[&str]) -> Option<(u64, Quantity, bool)> {
    match p {
        [product, qty, unit] => Some((
            product.parse().ok()?,
            qty.parse().ok()?,
            match *unit {
                "piece" => true,
                "case" => false,
                _ => return None,
            },
        )),
        _ => None,
    }
}

fn po_terms(f: &Fields<'_>) -> Option<PurchaseOrderTerms> {
    let name = f.opt("supplier", unescape)?;
    let id = f.opt("supplierid", |t| t.parse().ok())?;
    Some(PurchaseOrderTerms {
        supplier: match (name, id) {
            (Some(name), id) => Some((id, name)),
            (None, None) => None,
            (None, Some(_)) => return None,
        },
        date: f.opt("date", |t| t.parse().ok())?,
        note: f.text("note")?,
        lines: f.list("lines", |p| match p {
            [item, product, ordered, rate] => Some(PurchaseLineTerms {
                item: unescape(item)?,
                product: match *product {
                    NONE => None,
                    id => Some(id.parse().ok()?),
                },
                ordered: ordered.parse().ok()?,
                rate: parse_money(rate)?,
            }),
            _ => None,
        })?,
    })
}

fn parse_money(text: &str) -> Option<Money> {
    text.parse().ok().map(Money::from_minor_units)
}

/// Reads the intents [`encode`] writes; the caller checks the round trip.
pub(in crate::intent) fn parse(kind: &str, fields: Vec<(&str, &str)>) -> Option<Intent> {
    let f = Fields(fields);
    Some(match kind {
        "product" => Intent::SaveProduct(ProductTerms {
            id: f.num("id")?,
            new: f.flag("new")?,
            item: f.text("item")?,
            brand: f.text("brand")?,
            buy: f.money("buy")?,
            sell: f.money("sell")?,
            reorder: f.opt("reorder", |t| t.parse().ok())?,
            reviewed: f.opt("was", |t| {
                let (b, s) = t.split_once(':')?;
                Some((parse_money(b)?, parse_money(s)?))
            })?,
            pack: match f.get("pack") {
                Some(pack) => Some(pack.parse().ok()?),
                None => None,
            },
            label: match f.get("label") {
                Some(label) => {
                    let [pack, uom, mrp] = label.split(':').collect::<Vec<_>>()[..] else {
                        return None;
                    };
                    Some(alm_core::confirmation::ProductLabel {
                        pack_size: unescape(pack)?,
                        uom: unescape(uom)?,
                        mrp: match mrp {
                            NONE => None,
                            mrp => Some(parse_money(mrp).filter(|m| m.minor_units() >= 0)?),
                        },
                    })
                }
                None => None,
            },
            tax: match f.get("tax") {
                Some(tax) => {
                    let [gst, cess, hsn] = tax.split(':').collect::<Vec<_>>()[..] else {
                        return None;
                    };
                    let rate = |t: &str| match t {
                        NONE => Some(None),
                        t => t.parse().ok().map(Some),
                    };
                    Some(alm_core::confirmation::ProductTaxOverrides {
                        gst_rate: rate(gst)?,
                        cess: rate(cess)?,
                        hsn: match hsn {
                            NONE => None,
                            hsn => Some(unescape(hsn)?),
                        },
                    })
                }
                None => None,
            },
            costs: match f.get("costs") {
                Some(costs) => {
                    let [average, opening] = costs.split(':').collect::<Vec<_>>()[..] else {
                        return None;
                    };
                    let cost = |t: &str| match t {
                        NONE => Some(None),
                        t => Some(Some(parse_money(t).filter(|m| m.minor_units() >= 0)?)),
                    };
                    Some(alm_core::confirmation::ProductCosts {
                        average: cost(average)?,
                        opening: cost(opening)?,
                    })
                }
                None => None,
            },
        }),
        "productdel" => Intent::DeleteProduct { id: f.num("id")? },
        "supplier" => Intent::AddSupplier {
            name: f.text("name")?,
            mobile: f.get("mobile").map_or(Some(String::new()), unescape)?,
            note: f.get("note").map_or(Some(String::new()), unescape)?,
        },
        "supplieredit" => Intent::EditSupplier {
            id: f.num("id")?,
            name: f.text("name")?,
            mobile: f.text("mobile")?,
            note: f.text("note")?,
        },
        "supplierdel" => Intent::DeleteSupplier { id: f.num("id")? },
        "quotes" => Intent::SetSupplierPrices {
            product: f.num("product")?,
            rates: f.list("rates", |p| match p {
                [s, NONE] => Some((s.parse().ok()?, None)),
                [s, r] => Some((s.parse().ok()?, Some(parse_money(r)?))),
                _ => None,
            })?,
        },
        "po" => Intent::SavePurchaseOrder(po_terms(&f)?),
        "podelete" => Intent::DeletePurchaseOrder {
            po: f.num("po")?,
            edits: f.num("edits")?,
        },
        "poedit" => Intent::EditPurchaseOrder {
            po: f.num("po")?,
            edits: f.num("edits")?,
            terms: po_terms(&f)?,
        },
        "receive" => Intent::ReceivePurchaseOrder {
            po: f.num("po")?,
            date: f.opt("date", |t| t.parse().ok())?,
            today: f.date("today")?,
            lines: f.list("lines", |p| match p {
                [q, r] => Some((q.parse().ok()?, parse_money(r)?)),
                _ => None,
            })?,
            remaining: f.list("remaining", |p| p.first()?.parse().ok())?,
        },
        "receivegoods" => Intent::ReceiveGoods {
            po: f.num("po")?,
            date: f.opt("date", |t| t.parse().ok())?,
            today: f.date("today")?,
            lines: f.list("lines", |p| p.first()?.parse().ok())?,
            remaining: f.list("remaining", |p| p.first()?.parse().ok())?,
        },
        "poclose" => Intent::ClosePurchaseOrder {
            po: f.num("po")?,
            remaining: f.list("remaining", |p| p.first()?.parse().ok())?,
        },
        "crate" => Intent::SaveCrate(CrateTerms {
            id: f.opt("id", |t| t.parse().ok())?,
            name: f.text("name")?,
            price: f.money("price")?,
            components: f.list("items", component)?,
        }),
        "cratedel" => Intent::DeleteCrate { id: f.num("id")? },
        "reorderdefault" => Intent::SetReorderDefault {
            level: f.num("level")?,
        },
        "loadingdefault" => Intent::SetLoadingDefault {
            rate: f.money("rate")?,
        },
        "shopdetails" => Intent::SaveShopDetails(ShopDetailsTerms {
            version: f.num("version")?,
            name: f.text("name")?,
            tagline: f.text("tagline")?,
            owner: f.text("owner")?,
            mobile: f.text("mobile")?,
            address: f.text("address")?,
            gstin: f.text("gstin")?,
            fssai: f.text("fssai")?,
            show_fssai: f.flag("showfssai")?,
            show_gstin: f.flag("showgstin")?,
            loading: f.money("loading")?,
            reorder: f.num("reorder")?,
        }),
        "restorelog" => Intent::RecordRestore,
        ShopFill::KIND => Intent::FillFromBackup(Box::new(ShopFill {
            checkpoint: f.num("checkpoint")?,
            rows: f.text("rows")?,
        })),
        "legacyimport" => Intent::ImportLegacy(Box::new(
            alm_core::legacy::import::ImportPlan::from_json(&f.text("plan")?)?,
        )),
        "legacyresolve" => Intent::ResolveLegacyQuarantine(Box::new(
            serde_json::from_str(&f.text("decision")?).ok()?,
        )),
        "cratesale" => Intent::SellCrate(CrateSale {
            draft: f.num("draft")?,
            template: f.num("template")?,
            quantity: Quantity::read_signed(f.get("qty")?)?.nonzero()?,
            customer: (f.text("customer")?, f.text("name")?),
            date: f.date("date")?,
            paid: f.money("paid")?,
            rate: f.money("rate")?,
            components: f.list("items", component)?,
            mode: super::parse_mode(f.get("mode"))?,
            note: match f.get("note") {
                Some(note) => unescape(note)?,
                None => String::new(),
            },
        }),
        "customer" => {
            Intent::SaveCustomer(alm_core::confirmation::owner_billing::CustomerContact {
                id: Some(f.text("id")?).filter(|id| !id.is_empty()),
                name: f.text("name")?,
                mobile: f.text("mobile")?,
                addr1: f.text("addr1")?,
                addr2: f.text("addr2")?,
                was: match f.get("was") {
                    Some(was) => Some(unescape(was)?),
                    None => None,
                },
                gstin: match f.get("gstin") {
                    Some(gstin) => Some(unescape(gstin)?),
                    None => None,
                },
                opening: match f.get("opening") {
                    Some(opening) => Some(parse_money(opening)?),
                    None => None,
                },
            })
        }
        "customerdel" => Intent::DeleteCustomer { id: f.text("id")? },
        "opening" => Intent::SaveOpening {
            customer: f.text("customer")?,
            amount: f.opt("amount", parse_money)?,
            date: f.opt("date", |t| t.parse().ok())?,
        },
        "godown" => Intent::SaveGodown {
            item: f.text("item")?,
            cases: f.text("cases")?,
            note: f.text("note")?,
        },
        "godowndel" => Intent::DeleteGodown {
            item: f.text("item")?,
        },
        "count" => Intent::CountStock {
            product: f.num("product")?,
            counted: f.num("counted")?,
            fridge: f.opt("fridge", |t| t.parse().ok())?,
            date: f.date("date")?,
            reason: f.opt("reason", unescape)?,
            note: f.opt("note", unescape)?,
            on_hand: f.num("onhand")?,
            loose: if f.get("loose").is_some() {
                f.opt("loose", |t| t.parse().ok())?
            } else {
                None
            },
            on_hand_pieces: if f.get("pieces").is_some() {
                f.opt("pieces", |t| t.parse().ok())?
            } else {
                None
            },
            pack: if f.get("pack").is_some() {
                f.opt("pack", |t| t.parse().ok())?
            } else {
                None
            },
        },
        "gst" => Intent::SaveGstBill {
            bill: f.text("bill")?,
        },
        "gst-reviewed" => Intent::SaveReviewedGstBill {
            bill: f.text("bill")?,
            previous: f.opt("previous", |t| t.parse().ok())?,
        },
        "gstcancel" => Intent::CancelGstBill { id: f.num("id")? },
        "gstdel" => Intent::DeleteGstBill { id: f.num("id")? },
        "gstimport" => Intent::ImportGstBill {
            bill: f.opt("bill", unescape)?,
            deleted: f.opt("deleted", |t| t.parse().ok())?,
        },
        _ => return None,
    })
}
