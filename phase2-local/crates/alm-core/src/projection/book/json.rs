//! The book rows in the authority's wire format (`owner.book` in `pull_projection`), both
//! ways; the device stores the same JSON per top-level section.
use super::{
    ActivityRow, BookAllocation, BookCashDay, BookCheckout, BookCrate, BookCrateRow, BookCrates,
    BookCustomer, BookCustomerRef, BookGodownRow, BookLot, BookOrder, BookOrderLine,
    BookOrderReceipt, BookPayment, BookProduct, BookProductDetails, BookPurchasing, BookReceipt,
    BookReceiptInventory, BookSale, BookSaleLine, BookSettings, BookShort, BookSupplier, OwnerBook,
};
use crate::confirmation::{GstBill, LotSource, PaymentMode, StockCountMovement, StockCountReason};
use crate::{BillDate, Money};
use serde_json::{Value, json};

/// Malformed book rows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BookFormatError;

type R<T> = Result<T, BookFormatError>;

const REASONS: [(StockCountReason, &str); 6] = [
    (StockCountReason::CountCorrection, "count"),
    (StockCountReason::DamageOrLeakage, "damage"),
    (StockCountReason::Expired, "expired"),
    (StockCountReason::TheftOrUnknown, "theft"),
    (StockCountReason::OwnUseOrSample, "own-use"),
    (StockCountReason::Other, "other"),
];

/// The wire code of a stock count reason.
pub fn reason_code(reason: StockCountReason) -> &'static str {
    REASONS
        .iter()
        .find(|(r, _)| *r == reason)
        .map_or("other", |(_, code)| code)
}

/// Reads [`reason_code`] back.
pub fn reason_from_code(code: &str) -> Option<StockCountReason> {
    REASONS.iter().find(|(_, c)| *c == code).map(|(r, _)| *r)
}

fn number(value: &Value) -> u64 {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|t| t.parse().ok()))
        .unwrap_or(0)
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn money(value: &Value) -> Money {
    Money::from_minor_units(value.as_i64().unwrap_or(0))
}

fn small(value: &Value) -> R<u32> {
    u32::try_from(number(value)).map_err(|_| BookFormatError)
}

fn signed(value: &Value) -> i64 {
    value
        .as_i64()
        .or_else(|| value.as_str().and_then(|t| t.parse().ok()))
        .unwrap_or(0)
}

fn opt_signed(value: &Value) -> Option<i64> {
    (!value.is_null()).then(|| signed(value))
}

fn basis(value: &Value) -> R<Option<(i128, i128, u32)>> {
    if value.is_null() {
        return Ok(None);
    }
    let part = |v: &Value| {
        v.as_str()
            .and_then(|t| t.parse().ok())
            .ok_or(BookFormatError)
    };
    Ok(Some((
        part(&value[0])?,
        part(&value[1])?,
        small(&value[2])?,
    )))
}

fn encode_basis(basis: Option<(i128, i128, u32)>) -> Value {
    json!(basis.map(|(n, d, p)| (n.to_string(), d.to_string(), p)))
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn date(value: &Value) -> R<BillDate> {
    value
        .as_str()
        .and_then(|t| t.parse().ok())
        .ok_or(BookFormatError)
}

fn m(value: Money) -> i64 {
    value.minor_units()
}

fn om(value: Option<Money>) -> Value {
    value.map_or(Value::Null, |v| json!(v.minor_units()))
}

fn od(value: Option<BillDate>) -> Value {
    value.map_or(Value::Null, |d| json!(d.to_string()))
}

fn opt_money(value: &Value) -> Option<Money> {
    value.as_i64().map(Money::from_minor_units)
}

fn opt_date(value: &Value) -> R<Option<BillDate>> {
    if value.is_null() {
        Ok(None)
    } else {
        date(value).map(Some)
    }
}

fn opt_text(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

fn opt_small(value: &Value) -> R<Option<u32>> {
    if value.is_null() {
        Ok(None)
    } else {
        small(value).map(Some)
    }
}

fn flag(value: &Value) -> bool {
    value.as_bool().unwrap_or(false)
}

fn rows<T>(value: &Value, f: impl Fn(&Value) -> R<T>) -> R<Vec<T>> {
    list(value).iter().map(f).collect()
}

/// Pack Size, Unit and MRP as `pack_size`, `uom`, `mrp` (absent in books from before DEC-039).
fn label(d: &Value) -> R<crate::confirmation::ProductLabel> {
    let mrp = opt_money(&d["mrp"]);
    if mrp.is_some_and(|mrp| mrp.minor_units() < 0) || !(d["mrp"].is_null() || mrp.is_some()) {
        return Err(BookFormatError);
    }
    Ok(crate::confirmation::ProductLabel {
        pack_size: text(&d["pack_size"]),
        uom: text(&d["uom"]),
        mrp,
    })
}

/// A lot row: its date, packets, cost, pieces and pack, then the pieces first put in it and where
/// it came from when either is known (`"opening"`, `"count"`, or `[order, line, receipt]`).
fn encode_lot(l: &BookLot) -> Value {
    let mut row = json!([
        od(l.date),
        l.remaining,
        om(l.unit_cost),
        l.piece_qty,
        l.pack_size
    ]);
    if (l.first.is_some() || l.source.is_some())
        && let Value::Array(cells) = &mut row
    {
        cells.push(json!(l.first));
        cells.push(match l.source {
            None => Value::Null,
            Some(LotSource::Opening) => json!("opening"),
            Some(LotSource::Count) => json!("count"),
            Some(LotSource::Receipt {
                order,
                line,
                receipt,
            }) => json!([order, line, receipt]),
        });
    }
    row
}

fn lot_source(value: &Value) -> R<Option<LotSource>> {
    Ok(match value {
        Value::Null => None,
        Value::String(kind) if kind == "opening" => Some(LotSource::Opening),
        Value::String(kind) if kind == "count" => Some(LotSource::Count),
        Value::Array(cells) if cells.len() == 3 => Some(LotSource::Receipt {
            order: cells[0].as_u64().ok_or(BookFormatError)?,
            line: small(&cells[1])?,
            receipt: small(&cells[2])?,
        }),
        _ => return Err(BookFormatError),
    })
}

fn encode_product(p: &BookProduct) -> Value {
    let mut product = json!({
        "id": p.id,
        "details": p.details.as_ref().map(|d| json!({"item": d.item, "brand": d.brand,
            "reorder_level": d.reorder_level, "gst_rate": d.gst_rate, "cess": d.cess,
            "hsn": d.hsn, "pack_size": d.label.pack_size, "uom": d.label.uom,
            "mrp": om(d.label.mrp)})),
        "buy": m(p.buy), "margin": m(p.margin), "sell": m(p.sell), "stock": p.stock,
        "piece_qty": p.piece_qty, "pack_size": p.pack_size,
        "seeded_opening": p.seeded_opening, "fridge": p.fridge,
        "lots": p.lots.iter().map(encode_lot)
            .collect::<Vec<_>>(),
        "counts": p.counts.iter().enumerate().map(|(i, c)| {
            let mut row = json!({"date": c.date.to_string(), "from": c.from,
                "to": c.to, "delta": c.delta, "reason": c.reason.map(reason_code),
                "note": c.note, "pieces": p.count_pieces.get(i).copied().flatten()});
            // Named only when known, so a count from before it reads and writes as before.
            if let Some(seq) = c.seq {
                row["seq"] = json!(seq);
            }
            row
        }).collect::<Vec<_>>(),
    });
    // Named only while a count's shortage is open, so every other row is as before.
    if p.count_short > 0 {
        product["count_short"] = json!(p.count_short);
    }
    product
}

fn decode_product(r: &Value) -> R<BookProduct> {
    let d = &r["details"];
    Ok(BookProduct {
        id: number(&r["id"]),
        details: if d.is_object() {
            Some(BookProductDetails {
                item: text(&d["item"]),
                brand: text(&d["brand"]),
                reorder_level: small(&d["reorder_level"])?,
                gst_rate: opt_small(&d["gst_rate"])?,
                cess: opt_small(&d["cess"])?,
                hsn: opt_text(&d["hsn"]),
                label: label(d)?,
            })
        } else {
            None
        },
        buy: money(&r["buy"]),
        margin: money(&r["margin"]),
        sell: money(&r["sell"]),
        stock: signed(&r["stock"]),
        piece_qty: opt_signed(&r["piece_qty"]).unwrap_or_else(|| signed(&r["stock"])),
        pack_size: opt_small(&r["pack_size"])?.unwrap_or(1),
        seeded_opening: small(&r["seeded_opening"])?,
        fridge: small(&r["fridge"])?,
        lots: rows(&r["lots"], |l| {
            Ok(BookLot {
                date: opt_date(&l[0])?,
                remaining: small(&l[1])?,
                unit_cost: opt_money(&l[2]),
                piece_qty: opt_small(&l[3])?.unwrap_or(small(&l[1])?),
                pack_size: opt_small(&l[4])?.unwrap_or(1),
                first: opt_small(&l[5])?,
                source: lot_source(&l[6])?,
            })
        })?,
        counts: rows(&r["counts"], |c| {
            Ok(StockCountMovement {
                date: date(&c["date"])?,
                from: signed(&c["from"]),
                to: signed(&c["to"]),
                delta: c["delta"].as_i64().ok_or(BookFormatError)?,
                reason: match c["reason"].as_str() {
                    None => None,
                    Some(code) => Some(reason_from_code(code).ok_or(BookFormatError)?),
                },
                note: opt_text(&c["note"]),
                seq: match &c["seq"] {
                    Value::Null => None,
                    seq => Some(seq.as_u64().ok_or(BookFormatError)?),
                },
            })
        })?,
        count_pieces: rows(&r["counts"], |c| {
            if c["pieces"].is_null() {
                Ok(None)
            } else {
                Ok(Some((
                    signed(&c["pieces"][0]),
                    signed(&c["pieces"][1]),
                    small(&c["pieces"][2])?,
                )))
            }
        })?,
        count_short: opt_small(&r["count_short"])?.unwrap_or(0),
    })
}

fn encode_sale(s: &BookSale) -> Value {
    let customer = match &s.customer {
        BookCustomerRef::Unassigned => json!({"kind": "unassigned"}),
        BookCustomerRef::Typed(name) => json!({"kind": "typed", "name": name}),
        BookCustomerRef::Selected { id, name } => {
            json!({"kind": "selected", "id": id, "name": name})
        }
    };
    let mut payment = match s.payment {
        BookPayment::Legacy => json!({"kind": "legacy"}),
        BookPayment::Named(a) => json!({"kind": "named", "amount": m(a)}),
        BookPayment::WalkIn(a) => json!({"kind": "walk_in", "amount": m(a)}),
    };
    // Named only on a Credit bill, so the rows of every other bill are as before.
    if s.mode == PaymentMode::Credit {
        payment["credit"] = json!(true);
    }
    let mut sale = json!({
        "draft": s.draft.to_json(), "invoice": s.invoice, "customer": customer, "date": od(s.date),
        "loading": m(s.loading_rate),
        "lines": s.lines.iter().map(|l| if l.piece {
            json!([l.product, l.quantity, true])
        } else {
            json!([l.product, l.quantity])
        }).collect::<Vec<_>>(),
        "line_packs": s.line_packs,
        "prices": s.prices.iter().map(|p| m(*p)).collect::<Vec<_>>(),
        "crate_rows": s.crate_rows.iter().map(|c| json!({"quantity": c.quantity,
            "components": c.components.iter().map(|(p, q, piece)| json!([p, q, piece]))
                .collect::<Vec<_>>(),
            "name": c.price.as_ref().map(|p| &p.0), "rate": c.price.as_ref().map(|p| m(p.1))}))
            .collect::<Vec<_>>(),
        "checkout": s.checkout.as_ref().map(|c| json!({"loading": m(c.loading_rate),
            "lines": c.lines.iter().map(|(piece, pack, pp, cp)| json!([piece, pack, m(*pp), m(*cp)]))
                .collect::<Vec<_>>()})),
        "crate_packs": s.crate_packs,
        "payment": payment, "online": s.mode == PaymentMode::Online, "quantity": s.quantity,
        "total": m(s.total),
        "received": om(s.received), "due": om(s.due),
        "customer_balance": om(s.customer_balance), "edits": s.edits,
        "cancelled": s.cancelled, "epoch": s.epoch, "creation_key": s.creation_key,
        "items": s.items.iter().enumerate().map(|(n, (p, i))| match s.item_labels.get(n) {
            Some(Some(l)) => json!([p, i, l.pack_size, l.uom, om(l.mrp)]),
            _ => json!([p, i]),
        }).collect::<Vec<_>>(),
        "cost": om(s.cost),
        "line_units": s.line_units.iter().map(|(l, u)| json!([l, om(*u)])).collect::<Vec<_>>(),
        "allocations": s.allocations.iter().map(|a| json!([a.line, a.product, a.lot,
            a.quantity, om(a.cost), a.piece_qty, a.pack_size,
            encode_basis(a.cost_basis)])).collect::<Vec<_>>(),
    });
    // Named only on a bill cancelled with a Reason, so every other row is as before.
    if let Some(reason) = &s.cancel_reason {
        sale["cancel_reason"] = json!(reason);
    }
    // Named only on a bill with a note, likewise.
    if !s.note.is_empty() {
        sale["note"] = json!(s.note);
    }
    // Named only on a bill holding short pieces (DEC-041), likewise.
    if !s.shorts.is_empty() {
        sale["shorts"] = s
            .shorts
            .iter()
            .map(|x| {
                json!([
                    x.line,
                    x.product,
                    x.piece_qty,
                    x.pack_size,
                    m(x.unit_cost),
                    x.seq,
                    encode_basis(x.cost_basis)
                ])
            })
            .collect();
    }
    sale
}

fn decode_crate_row(c: &Value) -> R<BookCrateRow> {
    Ok(BookCrateRow {
        quantity: small(&c["quantity"])?,
        components: rows(&c["components"], |x| {
            Ok((number(&x[0]), small(&x[1])?, flag(&x[2])))
        })?,
        price: match (c["name"].as_str(), opt_money(&c["rate"])) {
            (Some(name), Some(rate)) => Some((name.to_owned(), rate)),
            _ => None,
        },
    })
}

fn decode_sale(r: &Value) -> R<BookSale> {
    let c = &r["customer"];
    let customer = match c["kind"].as_str() {
        Some("unassigned") => BookCustomerRef::Unassigned,
        Some("typed") => BookCustomerRef::Typed(text(&c["name"])),
        Some("selected") => BookCustomerRef::Selected {
            id: text(&c["id"]),
            name: text(&c["name"]),
        },
        _ => return Err(BookFormatError),
    };
    let p = &r["payment"];
    let payment = match p["kind"].as_str() {
        Some("legacy") => BookPayment::Legacy,
        Some("named") => BookPayment::Named(money(&p["amount"])),
        Some("walk_in") => BookPayment::WalkIn(money(&p["amount"])),
        _ => return Err(BookFormatError),
    };
    Ok(BookSale {
        draft: crate::DraftId::from_json(&r["draft"]).ok_or(BookFormatError)?,
        invoice: number(&r["invoice"]),
        customer,
        date: opt_date(&r["date"])?,
        loading_rate: money(&r["loading"]),
        lines: rows(&r["lines"], |l| {
            Ok(BookSaleLine {
                product: number(&l[0]),
                quantity: small(&l[1])?,
                piece: flag(&l[2]),
            })
        })?,
        line_packs: if r["line_packs"].is_array() {
            Some(rows(&r["line_packs"], small)?)
        } else {
            None
        },
        prices: list(&r["prices"]).iter().map(money).collect(),
        // Books written before mixed bills hold one optional `crate_row`.
        crate_rows: if r["crate_rows"].is_array() {
            rows(&r["crate_rows"], decode_crate_row)?
        } else if r["crate_row"].is_object() {
            vec![decode_crate_row(&r["crate_row"])?]
        } else {
            Vec::new()
        },
        checkout: if r["checkout"].is_object() {
            let c = &r["checkout"];
            Some(BookCheckout {
                lines: rows(&c["lines"], |x| {
                    Ok((flag(&x[0]), small(&x[1])?, money(&x[2]), money(&x[3])))
                })?,
                loading_rate: money(&c["loading"]),
            })
        } else {
            None
        },
        crate_packs: if r["crate_packs"].is_array() {
            Some(rows(&r["crate_packs"], small)?)
        } else {
            None
        },
        payment,
        mode: match (flag(&p["credit"]), flag(&r["online"])) {
            (true, false) => PaymentMode::Credit,
            (false, true) => PaymentMode::Online,
            (false, false) => PaymentMode::Cash,
            (true, true) => return Err(BookFormatError),
        },
        quantity: small(&r["quantity"])?,
        total: money(&r["total"]),
        received: opt_money(&r["received"]),
        due: opt_money(&r["due"]),
        customer_balance: opt_money(&r["customer_balance"]),
        edits: number(&r["edits"]),
        cancelled: flag(&r["cancelled"]),
        cancel_reason: r["cancel_reason"].as_str().map(str::to_owned),
        note: text(&r["note"]),
        epoch: number(&r["epoch"]),
        creation_key: r["creation_key"].as_u64(),
        items: rows(&r["items"], |i| Ok((number(&i[0]), opt_text(&i[1]))))?,
        item_labels: rows(&r["items"], |i| {
            if list(i).len() <= 2 {
                return Ok(None);
            }
            label(&json!({"pack_size": i[2], "uom": i[3], "mrp": i[4]})).map(Some)
        })?,
        cost: opt_money(&r["cost"]),
        line_units: rows(&r["line_units"], |u| Ok((number(&u[0]), opt_money(&u[1]))))?,
        allocations: rows(&r["allocations"], |a| {
            Ok(BookAllocation {
                line: number(&a[0]),
                product: number(&a[1]),
                lot: number(&a[2]),
                quantity: small(&a[3])?,
                cost: opt_money(&a[4]),
                piece_qty: opt_small(&a[5])?.unwrap_or(small(&a[3])?),
                pack_size: opt_small(&a[6])?.unwrap_or(1),
                cost_basis: basis(&a[7])?,
            })
        })?,
        shorts: rows(&r["shorts"], |x| {
            Ok(BookShort {
                line: number(&x[0]),
                product: number(&x[1]),
                piece_qty: small(&x[2])?,
                pack_size: small(&x[3])?,
                unit_cost: opt_money(&x[4]).ok_or(BookFormatError)?,
                seq: number(&x[5]),
                cost_basis: basis(&x[6])?,
            })
        })?,
    })
}

fn encode_purchasing(p: &BookPurchasing) -> Value {
    json!({
        "products": p.products.iter().map(|(id, item, buy)| json!([id, item, m(*buy)]))
            .collect::<Vec<_>>(),
        "suppliers": p.suppliers.iter().map(|s| {
            let mut row = vec![json!(s.id), json!(s.name)];
            if s.deleted || !s.mobile.is_empty() || !s.note.is_empty() {
                row.extend([json!(s.mobile), json!(s.note)]);
            }
            if s.deleted {
                row.push(json!(true));
            }
            Value::Array(row)
        }).collect::<Vec<_>>(),
        "price_suppliers": p.price_suppliers,
        "costs": p.costs.iter().map(|(id, avg)| json!([id, m(*avg)])).collect::<Vec<_>>(),
        "quotes": p.quotes.iter().map(|(id, q)| json!([id, q.iter()
            .map(|(name, rate)| json!([name, m(*rate)])).collect::<Vec<_>>()]))
            .collect::<Vec<_>>(),
        "orders": p.orders.iter().map(|o| { let mut order = json!({"id": o.id, "supplier": o.supplier,
            "supplier_name": o.supplier_name, "date": o.date.to_string(), "note": o.note,
            "cancelled": o.cancelled, "lines": o.lines.iter().map(|l| json!({"item": l.item,
                "product": l.product, "ordered": l.ordered, "received": l.received,
                "closed": l.closed, "rate": m(l.rate), "receipts": l.receipts.iter()
                    .map(|r| json!([r.date.to_string(), r.quantity, m(r.rate),
                        r.inventory.map(|inventory| match inventory {
                            BookReceiptInventory::Unmatched => json!(false),
                            BookReceiptInventory::Applied { product, pack_size } => json!([product, pack_size]),
                        })]))
                    .collect::<Vec<_>>()})).collect::<Vec<_>>()});
            // Named only once the order has changed, so an order from before it is as it was.
            if o.edits > 0 {
                order["edits"] = json!(o.edits);
            }
            if o.deleted {
                order["deleted"] = json!(true);
            }
            order })
            .collect::<Vec<_>>(),
    })
}

fn decode_purchasing(p: &Value) -> R<BookPurchasing> {
    Ok(BookPurchasing {
        products: rows(&p["products"], |r| {
            Ok((number(&r[0]), text(&r[1]), money(&r[2])))
        })?,
        suppliers: rows(&p["suppliers"], |r| {
            Ok(BookSupplier {
                id: number(&r[0]),
                name: text(&r[1]),
                mobile: text(&r[2]),
                note: text(&r[3]),
                deleted: flag(&r[4]),
            })
        })?,
        price_suppliers: list(&p["price_suppliers"]).iter().map(number).collect(),
        costs: rows(&p["costs"], |r| Ok((number(&r[0]), money(&r[1]))))?,
        quotes: rows(&p["quotes"], |r| {
            Ok((
                number(&r[0]),
                rows(&r[1], |q| Ok((text(&q[0]), money(&q[1]))))?,
            ))
        })?,
        orders: rows(&p["orders"], |o| {
            Ok(BookOrder {
                id: number(&o["id"]),
                supplier: number(&o["supplier"]),
                supplier_name: text(&o["supplier_name"]),
                date: date(&o["date"])?,
                note: text(&o["note"]),
                cancelled: flag(&o["cancelled"]),
                edits: match &o["edits"] {
                    Value::Null => 0,
                    edits => edits.as_u64().ok_or(BookFormatError)?,
                },
                deleted: flag(&o["deleted"]),
                lines: rows(&o["lines"], |l| {
                    Ok(BookOrderLine {
                        item: text(&l["item"]),
                        product: l["product"].as_u64(),
                        ordered: small(&l["ordered"])?,
                        received: small(&l["received"])?,
                        closed: small(&l["closed"])?,
                        rate: money(&l["rate"]),
                        receipts: rows(&l["receipts"], |r| {
                            Ok(BookOrderReceipt {
                                date: date(&r[0])?,
                                quantity: small(&r[1])?,
                                rate: money(&r[2]),
                                inventory: if r[3].is_null() {
                                    None
                                } else if r[3] == json!(false) {
                                    Some(BookReceiptInventory::Unmatched)
                                } else {
                                    Some(BookReceiptInventory::Applied {
                                        product: number(&r[3][0]),
                                        pack_size: small(&r[3][1])?,
                                    })
                                },
                            })
                        })?,
                    })
                })?,
            })
        })?,
    })
}

/// The book in the wire format.
pub fn to_json(b: &OwnerBook) -> Value {
    let s = &b.settings;
    let mut settings = json!({"default_product": s.default_product,
        "reorder_default": s.reorder_default, "loading": m(s.loading_rate),
        "crate_rate": om(s.crate_rate), "next_invoice": s.next_invoice, "movement": s.movement,
        "ledger": m(s.ledger), "received_ledger": m(s.received_ledger),
        "next_cash": s.next_cash});
    // Named once a bill has sold short (DEC-041), so books from before keep their rows.
    if s.next_short > 0 {
        settings["next_short"] = json!(s.next_short);
    }
    json!({
        "settings": settings,
        "products": b.products.iter().map(encode_product).collect::<Vec<_>>(),
        "checkout_terms": b.checkout_terms.iter().map(|(p, pack, piece, case)|
            json!([p, pack, m(*piece), m(*case)])).collect::<Vec<_>>(),
        "sales": b.sales.iter().map(encode_sale).collect::<Vec<_>>(),
        "receipts": b.receipts.iter().map(|r| {
            let mut row = json!({"customer": r.customer,
            "amount": m(r.amount), "date": r.date.to_string(), "after_invoice": r.after_invoice,
            "online": r.online, "selected_name": r.selected.as_ref().map(|s| &s.0),
            "creation_key": r.selected.as_ref().map(|s| s.1)});
            if !r.note.is_empty() {
                row["note"] = json!(r.note);
            }
            row
        }).collect::<Vec<_>>(),
        "customers": b.customers.iter().map(|c| json!({"id": c.id, "registered": c.registered,
            "balance": om(c.balance), "has_opening": c.opening.is_some(),
            "opening": c.opening.map(|o| m(o.0)), "opening_date": od(c.opening.and_then(|o| o.1))}))
            .collect::<Vec<_>>(),
        "purchasing": encode_purchasing(&b.purchasing),
        "crates": {"last_id": b.crates.last_id, "templates": b.crates.templates.iter()
            .map(|t| json!({"id": t.id, "name": t.name, "price": m(t.price),
                "components": t.components.iter().map(|(p, q, piece)| json!([p, q, piece]))
                    .collect::<Vec<_>>()})).collect::<Vec<_>>(),
            "piece_mrps": b.crates.piece_mrps.iter().map(|(p, mrp)| json!([p, m(*mrp)]))
                .collect::<Vec<_>>()},
        "godown": b.godown.iter().map(|g| json!({"item": g.item, "cases": g.cases,
            "note": g.note})).collect::<Vec<_>>(),
        "gst_bills": b.gst_bills.iter()
            .map(|bill| bill.to_record_text().ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null))
            .collect::<Vec<_>>(),
        "gst_deleted": b.gst_deleted,
        "activity": b.activity.iter().map(|a| json!({"at_ms": a.at_ms, "device": a.device,
            "account": a.account, "kind": a.kind, "subject": a.subject,
            "amount": om(a.amount), "detail": a.detail})).collect::<Vec<_>>(),
        "legacy": serde_json::to_value(&b.legacy).unwrap_or(Value::Null),
        "cash_days": b.cash_days.iter().map(|r| {
            let a = r.amounts;
            let mut row = json!({"id": r.id, "date": r.date.to_string(), "cash": m(a.cash),
                "paytm": m(a.paytm), "phonepe": m(a.phonepe), "goods": m(a.goods),
                "misc": m(a.misc), "salary": m(a.salary), "debt": m(a.debt)});
            if !r.notes.goods.is_empty() {
                row["goods_note"] = json!(r.notes.goods);
            }
            if !r.notes.misc.is_empty() {
                row["misc_note"] = json!(r.notes.misc);
            }
            row
        }).collect::<Vec<_>>(),
    })
}

/// Reads `owner.book`.
///
/// # Errors
/// [`BookFormatError`] for malformed rows.
pub fn from_json(b: &Value) -> R<OwnerBook> {
    let s = &b["settings"];
    let c = &b["crates"];
    let checkout_terms: Vec<super::BookCheckoutTerms> = rows(&b["checkout_terms"], |r| {
        Ok((number(&r[0]), small(&r[1])?, money(&r[2]), money(&r[3])))
    })?;
    let mut products = rows(&b["products"], decode_product)?;
    for (product, raw) in products.iter_mut().zip(list(&b["products"])) {
        if raw["piece_qty"].is_null() {
            let pack = checkout_terms
                .iter()
                .find(|terms| terms.0 == product.id)
                .map_or(1, |terms| terms.1);
            if pack == 0 {
                return Err(BookFormatError);
            }
            product.pack_size = pack;
            product.piece_qty = product
                .stock
                .checked_mul(i64::from(pack))
                .ok_or(BookFormatError)?;
            for (lot, row) in product.lots.iter_mut().zip(list(&raw["lots"])) {
                if row[3].is_null() {
                    lot.pack_size = pack;
                    lot.piece_qty = lot.remaining.checked_mul(pack).ok_or(BookFormatError)?;
                }
            }
        }
    }
    let mut sales = rows(&b["sales"], decode_sale)?;
    for (sale, raw) in sales.iter_mut().zip(list(&b["sales"])) {
        for (allocation, row) in sale.allocations.iter_mut().zip(list(&raw["allocations"])) {
            if row[5].is_null() {
                let pack = products
                    .iter()
                    .find(|p| p.id == allocation.product)
                    .map_or(1, |p| p.pack_size);
                allocation.pack_size = pack;
                allocation.piece_qty = allocation
                    .quantity
                    .checked_mul(pack)
                    .ok_or(BookFormatError)?;
            }
        }
    }
    Ok(OwnerBook {
        settings: BookSettings {
            default_product: number(&s["default_product"]),
            reorder_default: small(&s["reorder_default"])?,
            loading_rate: money(&s["loading"]),
            crate_rate: opt_money(&s["crate_rate"]),
            next_invoice: number(&s["next_invoice"]),
            movement: number(&s["movement"]),
            ledger: money(&s["ledger"]),
            received_ledger: money(&s["received_ledger"]),
            next_cash: number(&s["next_cash"]),
            next_short: number(&s["next_short"]),
        },
        products,
        checkout_terms,
        sales,
        receipts: rows(&b["receipts"], |r| {
            Ok(BookReceipt {
                customer: text(&r["customer"]),
                amount: money(&r["amount"]),
                date: date(&r["date"])?,
                after_invoice: number(&r["after_invoice"]),
                online: r["online"].as_bool(),
                selected: match (r["selected_name"].as_str(), r["creation_key"].as_u64()) {
                    (Some(name), Some(key)) => Some((name.to_owned(), key)),
                    _ => None,
                },
                note: text(&r["note"]),
            })
        })?,
        customers: rows(&b["customers"], |r| {
            Ok(BookCustomer {
                id: text(&r["id"]),
                registered: flag(&r["registered"]),
                balance: opt_money(&r["balance"]),
                opening: if flag(&r["has_opening"]) {
                    Some((money(&r["opening"]), opt_date(&r["opening_date"])?))
                } else {
                    None
                },
            })
        })?,
        purchasing: decode_purchasing(&b["purchasing"])?,
        crates: BookCrates {
            last_id: number(&c["last_id"]),
            templates: rows(&c["templates"], |t| {
                Ok(BookCrate {
                    id: number(&t["id"]),
                    name: text(&t["name"]),
                    price: money(&t["price"]),
                    components: rows(&t["components"], |r| {
                        Ok((number(&r[0]), small(&r[1])?, flag(&r[2])))
                    })?,
                })
            })?,
            piece_mrps: rows(&c["piece_mrps"], |r| Ok((number(&r[0]), money(&r[1]))))?,
        },
        godown: rows(&b["godown"], |g| {
            Ok(BookGodownRow {
                item: text(&g["item"]),
                cases: small(&g["cases"])?,
                note: opt_text(&g["note"]),
            })
        })?,
        gst_bills: rows(&b["gst_bills"], |g| {
            GstBill::from_record_text(&g.to_string()).map_err(|_| BookFormatError)
        })?,
        gst_deleted: list(&b["gst_deleted"]).iter().map(number).collect(),
        activity: rows(&b["activity"], |a| {
            Ok(ActivityRow {
                at_ms: number(&a["at_ms"]),
                device: text(&a["device"]),
                account: text(&a["account"]),
                kind: text(&a["kind"]),
                subject: text(&a["subject"]),
                amount: opt_money(&a["amount"]),
                detail: text(&a["detail"]),
            })
        })?,
        legacy: if b["legacy"].is_null() {
            crate::legacy::import::LegacyImports::default()
        } else {
            serde_json::from_value(b["legacy"].clone()).map_err(|_| BookFormatError)?
        },
        cash_days: rows(&b["cash_days"], |r| {
            Ok(BookCashDay {
                id: number(&r["id"]),
                date: date(&r["date"])?,
                amounts: crate::confirmation::manual_cashbook::CashBookAmounts {
                    cash: money(&r["cash"]),
                    paytm: money(&r["paytm"]),
                    phonepe: money(&r["phonepe"]),
                    goods: money(&r["goods"]),
                    misc: money(&r["misc"]),
                    salary: money(&r["salary"]),
                    debt: money(&r["debt"]),
                },
                notes: crate::confirmation::manual_cashbook::CashDayNotes {
                    goods: text(&r["goods_note"]),
                    misc: text(&r["misc_note"]),
                },
            })
        })?,
    })
}

/// The Manager's book (DEC-034): the Owner book rows in the wire format with every cost, buy
/// rate, supplier, quote, FIFO lot, short entry, stock count, GST bill, activity and legacy row
/// left out, purchase order lines without rates. The SQL `alm_private.manager_book` is the same
/// transformation; a book read back from it with [`from_json`] has zero or no costs.
pub fn manager_json(owner: &Value) -> Value {
    fn without(value: &Value, keys: &[&str]) -> Value {
        let mut value = value.clone();
        if let Value::Object(map) = &mut value {
            for key in keys {
                map.remove(*key);
            }
        }
        value
    }
    let each = |path: &Value, keys: &[&str]| -> Vec<Value> {
        list(path).iter().map(|row| without(row, keys)).collect()
    };
    let orders: Vec<Value> = list(&owner["purchasing"]["orders"])
        .iter()
        .map(|order| {
            let mut order = order.clone();
            order["lines"] = Value::Array(
                list(&order["lines"])
                    .iter()
                    .map(|line| {
                        let mut kept = without(line, &["rate", "receipts"]);
                        kept["receipts"] = Value::Array(
                            list(&line["receipts"])
                                .iter()
                                .map(|r| json!([r[0], r[1], null, r[3]]))
                                .collect(),
                        );
                        kept
                    })
                    .collect(),
            );
            order
        })
        .collect();
    json!({
        "settings": owner["settings"],
        "products": each(&owner["products"], &["buy", "margin", "lots", "counts"]),
        "checkout_terms": owner["checkout_terms"],
        "sales": each(&owner["sales"], &["cost", "line_units", "allocations", "shorts"]),
        "receipts": owner["receipts"],
        "customers": owner["customers"],
        "purchasing": {"orders": orders},
        "crates": owner["crates"],
        "godown": owner["godown"],
        "cash_days": owner["cash_days"],
    })
}

/// The book as `(section, JSON body)` rows, as the device stores it.
pub fn to_sections(book: &OwnerBook) -> Vec<(String, String)> {
    match to_json(book) {
        Value::Object(map) => map.into_iter().map(|(k, v)| (k, v.to_string())).collect(),
        _ => Vec::new(),
    }
}

/// The Manager's book ([`manager_json`]) as `(section, JSON body)` rows.
pub fn manager_sections(book: &OwnerBook) -> Vec<(String, String)> {
    match manager_json(&to_json(book)) {
        Value::Object(map) => map.into_iter().map(|(k, v)| (k, v.to_string())).collect(),
        _ => Vec::new(),
    }
}

/// Reads [`to_sections`] back; no sections is the empty book.
///
/// # Errors
/// [`BookFormatError`] for malformed sections.
pub fn from_sections(sections: &[(String, String)]) -> R<OwnerBook> {
    if sections.is_empty() {
        return Ok(OwnerBook::default());
    }
    let mut map = serde_json::Map::new();
    for (name, body) in sections {
        map.insert(
            name.clone(),
            serde_json::from_str(body).map_err(|_| BookFormatError)?,
        );
    }
    from_json(&Value::Object(map))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::lot_source;
    use super::{BookLot, BookProduct, LotSource, decode_product, encode_lot, encode_product};
    use crate::confirmation::StockCountMovement;
    use crate::{BillDate, Money};

    /// D5: a count row names its save number only when one is known, so a book from before it
    /// reads and writes as it did; a number that is not a whole number is refused.
    #[test]
    fn a_count_row_names_its_save_number_only_when_one_is_known() {
        let count = |seq| StockCountMovement {
            date: BillDate::new(2026, 1, 1).unwrap(),
            from: 5,
            to: 4,
            delta: -1,
            reason: None,
            note: None,
            seq,
        };
        let product = BookProduct {
            id: 7,
            details: None,
            buy: Money::from_minor_units(0),
            margin: Money::from_minor_units(0),
            sell: Money::from_minor_units(100),
            stock: 4,
            piece_qty: 4,
            pack_size: 1,
            seeded_opening: 0,
            fridge: 0,
            lots: Vec::new(),
            counts: vec![count(None), count(Some(42))],
            count_pieces: vec![None, None],
            count_short: 0,
        };
        let row = encode_product(&product);
        assert!(row["counts"][0].get("seq").is_none(), "{row}");
        assert_eq!(row["counts"][1]["seq"], json!(42));
        assert_eq!(decode_product(&row).unwrap(), product);
        let mut bad = row;
        bad["counts"][1]["seq"] = json!(-1);
        assert!(decode_product(&bad).is_err());
    }

    #[test]
    fn a_lot_row_names_its_pieces_and_source_only_when_one_is_known() {
        let old = BookLot {
            date: None,
            remaining: 3,
            unit_cost: Some(Money::from_minor_units(55)),
            piece_qty: 3,
            pack_size: 1,
            first: None,
            source: None,
        };
        assert_eq!(encode_lot(&old), json!([null, 3, 55, 3, 1]));
        let receipt = BookLot {
            date: Some(BillDate::new(2026, 1, 2).unwrap()),
            remaining: 4,
            unit_cost: Some(Money::from_minor_units(70)),
            piece_qty: 24,
            pack_size: 6,
            first: Some(24),
            source: Some(LotSource::Receipt {
                order: 2,
                line: 0,
                receipt: 1,
            }),
        };
        assert_eq!(
            encode_lot(&receipt),
            json!(["2026-01-02", 4, 70, 24, 6, 24, [2, 0, 1]])
        );
        for (cell, source) in [
            (json!(null), None),
            (json!("opening"), Some(LotSource::Opening)),
            (json!("count"), Some(LotSource::Count)),
            (
                json!([2, 0, 1]),
                Some(LotSource::Receipt {
                    order: 2,
                    line: 0,
                    receipt: 1,
                }),
            ),
        ] {
            assert_eq!(lot_source(&cell).unwrap(), source, "{cell}");
        }
        for bad in [json!("purchase"), json!([2, 0]), json!(7)] {
            assert!(lot_source(&bad).is_err(), "{bad}");
        }
    }
}
