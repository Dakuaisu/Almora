//! Canonical text for the catalog, purchasing, stock, opening, godown and GST intents.
//! Values are escaped; lists join items with `,` and item parts with `:`; `~` is "none".
use std::fmt::Write as _;

use alm_core::Money;
use alm_core::confirmation::PaymentMode;

use super::{Intent, ShopFill};

mod parse;
pub(super) use parse::parse;

pub(super) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// A bill's note as request text: absent when blank, so a request from before it keeps its text.
pub(super) fn note_text(note: &str) -> String {
    if note.is_empty() {
        String::new()
    } else {
        format!(" note={}", escape(note))
    }
}

pub(super) fn unescape(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = text.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

pub(super) const NONE: &str = "~";

fn opt<T>(value: Option<T>, text: impl FnOnce(T) -> String) -> String {
    value.map_or_else(|| NONE.into(), text)
}

fn money(value: Money) -> String {
    value.minor_units().to_string()
}

/// DEC-040: ` mode=online` or ` mode=credit`, nothing for cash, so a cash request written
/// before the Payment Mode keeps its text byte for byte.
pub(super) fn mode_text(mode: PaymentMode) -> String {
    crate::wire::payment_mode(mode).map_or_else(String::new, |mode| format!(" mode={mode}"))
}

/// Reads [`mode_text`]: absent is cash; `cash` itself is never written, so it is not read.
pub(super) fn parse_mode(text: Option<&str>) -> Option<PaymentMode> {
    match text {
        None => Some(PaymentMode::Cash),
        Some("online") => Some(PaymentMode::Online),
        Some("credit") => Some(PaymentMode::Credit),
        Some(_) => None,
    }
}

fn list<T>(items: &[T], item: impl Fn(&T) -> Vec<String>) -> String {
    items
        .iter()
        .map(|i| item(i).join(":"))
        .collect::<Vec<_>>()
        .join(",")
}

/// The canonical text of the intents this module owns; `None` for the others.
pub(super) fn encode(intent: &Intent) -> Option<String> {
    Some(match intent {
        Intent::SaveProduct(p) => format!(
            "product id={} new={} item={} brand={} buy={} sell={} reorder={} was={}{}{}{}{}",
            p.id,
            u8::from(p.new),
            escape(&p.item),
            escape(&p.brand),
            money(p.buy),
            money(p.sell),
            opt(p.reorder, |r| r.to_string()),
            opt(p.reviewed, |(b, s)| format!("{}:{}", money(b), money(s))),
            p.pack
                .map_or_else(String::new, |pack| format!(" pack={pack}")),
            // Omitted for a save from before DEC-039, so its text replays byte for byte.
            p.label.as_ref().map_or_else(String::new, |l| format!(
                " label={}:{}:{}",
                escape(&l.pack_size),
                escape(&l.uom),
                opt(l.mrp, money)
            )),
            // Omitted for a save from before GST %, Cess % and HSN, and before the costs.
            p.tax.as_ref().map_or_else(String::new, |t| format!(
                " tax={}:{}:{}",
                opt(t.gst_rate, |r| r.to_string()),
                opt(t.cess, |r| r.to_string()),
                opt(t.hsn.as_deref(), escape)
            )),
            p.costs.map_or_else(String::new, |c| format!(
                " costs={}:{}",
                opt(c.average, money),
                opt(c.opening, money)
            ))
        ),
        Intent::DeleteProduct { id } => format!("productdel id={id}"),
        Intent::AddSupplier { name, mobile, note } => format!(
            "supplier name={}{}",
            escape(name),
            // Nothing without a mobile or note, so a request from before them keeps its text.
            if mobile.is_empty() && note.is_empty() {
                String::new()
            } else {
                format!(" mobile={} note={}", escape(mobile), escape(note))
            }
        ),
        Intent::EditSupplier {
            id,
            name,
            mobile,
            note,
        } => format!(
            "supplieredit id={id} name={} mobile={} note={}",
            escape(name),
            escape(mobile),
            escape(note)
        ),
        Intent::DeleteSupplier { id } => format!("supplierdel id={id}"),
        Intent::SetSupplierPrices { product, rates } => format!(
            "quotes product={product} rates={}",
            list(rates, |(s, r)| vec![s.to_string(), opt(*r, money)])
        ),
        Intent::SavePurchaseOrder(po) => format!("po {}", po_terms(po)),
        Intent::EditPurchaseOrder { po, edits, terms } => {
            format!("poedit po={po} edits={edits} {}", po_terms(terms))
        }
        Intent::DeletePurchaseOrder { po, edits } => format!("podelete po={po} edits={edits}"),
        Intent::ReceivePurchaseOrder {
            po,
            date,
            today,
            lines,
            remaining,
        } => format!(
            "receive po={po} date={} today={today} lines={} remaining={}",
            opt(*date, |d| d.to_string()),
            list(lines, |(q, r)| vec![q.to_string(), money(*r)]),
            list(remaining, |r| vec![r.to_string()])
        ),
        Intent::ReceiveGoods {
            po,
            date,
            today,
            lines,
            remaining,
        } => format!(
            "receivegoods po={po} date={} today={today} lines={} remaining={}",
            opt(*date, |d| d.to_string()),
            list(lines, |q| vec![q.to_string()]),
            list(remaining, |r| vec![r.to_string()])
        ),
        Intent::ClosePurchaseOrder { po, remaining } => format!(
            "poclose po={po} remaining={}",
            list(remaining, |r| vec![r.to_string()])
        ),
        Intent::SaveCrate(c) => format!(
            "crate id={} name={} price={} items={}",
            opt(c.id, |id| id.to_string()),
            escape(&c.name),
            money(c.price),
            list(&c.components, |(p, q, piece)| vec![
                p.to_string(),
                q.to_string(),
                if *piece { "piece" } else { "case" }.into(),
            ])
        ),
        Intent::DeleteCrate { id } => format!("cratedel id={id}"),
        Intent::SetReorderDefault { level } => format!("reorderdefault level={level}"),
        Intent::SetLoadingDefault { rate } => format!("loadingdefault rate={}", money(*rate)),
        Intent::SaveShopDetails(d) => format!(
            "shopdetails version={} name={} tagline={} owner={} mobile={} address={} gstin={} fssai={} showfssai={} showgstin={} loading={} reorder={}",
            d.version,
            escape(&d.name),
            escape(&d.tagline),
            escape(&d.owner),
            escape(&d.mobile),
            escape(&d.address),
            escape(&d.gstin),
            escape(&d.fssai),
            u8::from(d.show_fssai),
            u8::from(d.show_gstin),
            money(d.loading),
            d.reorder
        ),
        Intent::RecordRestore => "restorelog".into(),
        Intent::FillFromBackup(fill) => format!(
            "{} checkpoint={} rows={}",
            ShopFill::KIND,
            fill.checkpoint,
            escape(&fill.rows)
        ),
        Intent::ImportLegacy(plan) => format!("legacyimport plan={}", escape(&plan.to_json())),
        Intent::ResolveLegacyQuarantine(d) => format!(
            "legacyresolve decision={}",
            escape(&serde_json::to_string(d.as_ref()).unwrap_or_default())
        ),
        Intent::SellCrate(c) => format!(
            "cratesale draft={} template={} qty={} customer={} name={} date={} paid={} rate={} items={}{}{}",
            c.draft,
            c.template,
            c.quantity,
            escape(&c.customer.0),
            escape(&c.customer.1),
            c.date,
            money(c.paid),
            money(c.rate),
            list(&c.components, |(p, q, piece)| vec![
                p.to_string(),
                q.to_string(),
                if *piece { "piece" } else { "case" }.into(),
            ]),
            mode_text(c.mode),
            note_text(&c.note)
        ),
        Intent::SaveCustomer(c) => format!(
            "customer id={} name={} mobile={} addr1={} addr2={}{}{}{}",
            escape(c.id.as_deref().unwrap_or("")),
            escape(&c.name),
            escape(&c.mobile),
            escape(&c.addr1),
            escape(&c.addr2),
            // Each written only when the form changed it, so earlier requests keep their text.
            c.was
                .as_deref()
                .map_or_else(String::new, |was| format!(" was={}", escape(was))),
            c.gstin
                .as_deref()
                .map_or_else(String::new, |gstin| format!(" gstin={}", escape(gstin))),
            c.opening.map_or_else(String::new, |opening| format!(
                " opening={}",
                money(opening)
            ))
        ),
        Intent::DeleteCustomer { id } => format!("customerdel id={}", escape(id)),
        Intent::SaveOpening {
            customer,
            amount,
            date,
        } => format!(
            "opening customer={} amount={} date={}",
            escape(customer),
            opt(*amount, money),
            opt(*date, |d| d.to_string())
        ),
        Intent::SaveGodown { item, cases, note } => format!(
            "godown item={} cases={} note={}",
            escape(item),
            escape(cases),
            escape(note)
        ),
        Intent::DeleteGodown { item } => format!("godowndel item={}", escape(item)),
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
            let mut line = format!(
                "count product={product} counted={counted} fridge={} date={date} reason={} note={} onhand={on_hand}",
                opt(*fridge, |f| f.to_string()),
                opt(reason.as_deref(), escape),
                opt(note.as_deref(), escape)
            );
            let optional = [
                ("loose", loose.map(i64::from)),
                ("pieces", *on_hand_pieces),
                ("pack", pack.map(i64::from)),
            ];
            for (key, value) in optional {
                if let Some(value) = value {
                    line.push_str(&format!(" {key}={value}"));
                }
            }
            line
        }
        Intent::SaveGstBill { bill } => format!("gst bill={}", escape(bill)),
        Intent::SaveReviewedGstBill { bill, previous } => format!(
            "gst-reviewed bill={} previous={}",
            escape(bill),
            previous.map_or_else(|| NONE.into(), |version| version.to_string())
        ),
        Intent::CancelGstBill { id } => format!("gstcancel id={id}"),
        Intent::DeleteGstBill { id } => format!("gstdel id={id}"),
        Intent::ImportGstBill { bill, deleted } => format!(
            "gstimport bill={} deleted={}",
            opt(bill.as_deref(), escape),
            opt(*deleted, |id| id.to_string())
        ),
        _ => return None,
    })
}

fn po_terms(po: &crate::intent::PurchaseOrderTerms) -> String {
    format!(
        "supplier={} supplierid={} date={} note={} lines={}",
        opt(po.supplier.as_ref(), |(_, n)| escape(n)),
        opt(po.supplier.as_ref().and_then(|(id, _)| *id), |id| id
            .to_string()),
        opt(po.date, |d| d.to_string()),
        escape(&po.note),
        list(&po.lines, |l| vec![
            escape(&l.item),
            opt(l.product, |p| p.to_string()),
            l.ordered.to_string(),
            money(l.rate),
        ])
    )
}
