//! What a full backup holds: a shop with one of each record, beside what its server sends anew.
use alm_core::confirmation::{GstBill, ProductLabel};
use alm_core::legacy::resolve::{Decision, QuarantineDecision};
use alm_core::projection::rows::decode_rows;
use alm_core::synthetic_read_model::ReadModel;
use alm_sync::CrateSale;

use super::*;

/// Every array of `value` by its path without indexes, and whether one of them holds anything.
fn arrays(value: &Value, path: &str, out: &mut BTreeMap<String, bool>) {
    match value {
        Value::Object(object) => {
            for (key, value) in object {
                arrays(value, &format!("{path}.{key}"), out);
            }
        }
        Value::Array(items) => {
            *out.entry(path.to_owned()).or_default() |= !items.is_empty();
            for item in items {
                arrays(item, &format!("{path}[]"), out);
            }
        }
        _ => {}
    }
}

/// The records of `sent` that `kept` drops or changes, by path.
fn lost(sent: &Value, kept: &Value, path: &str, out: &mut BTreeSet<String>) {
    match (sent, kept) {
        (Value::Object(sent), Value::Object(kept)) => {
            for key in sent.keys().chain(kept.keys()) {
                let (a, b) = (sent.get(key), kept.get(key));
                let path = format!("{path}.{key}");
                match (a, b) {
                    (Some(a), Some(b)) => lost(a, b, &path, out),
                    _ => drop(out.insert(path)),
                }
            }
        }
        (Value::Array(sent), Value::Array(kept)) if sent.len() == kept.len() => {
            for (sent, kept) in sent.iter().zip(kept) {
                lost(sent, kept, &format!("{path}[]"), out);
            }
        }
        _ if sent != kept => drop(out.insert(path.to_owned())),
        _ => {}
    }
}

/// Imports the old app's fuller file, and decides on a record it holds back.
fn hold_and_decide(trial: &mut Trial) {
    let file = include_bytes!("../../../alm-core/tests/legacy/rehearsal-a.json");
    let (_, plan) = alm_core::legacy::import::plan_file(file).unwrap();
    let import = Intent::ImportLegacy(Box::new(plan));
    submit(trial, "each-import", &import).unwrap();
    let now = owner_rows(trial);
    let manifests = &now.owner.as_ref().unwrap().book.legacy.manifests;
    let (manifest, entry) = (manifests.iter())
        .find_map(|m| {
            let at = m.entries.iter().position(|e| e.legacy_id == "pay_9")?;
            Some((m, at))
        })
        .unwrap();
    let decision = QuarantineDecision {
        manifest: manifest.id,
        entry: entry as u64,
        kind: manifest.entries[entry].kind.clone(),
        legacy_id: "pay_9".into(),
        decision: Decision::KeepExcluded,
        body: None,
        reason: "deleted in the shop".into(),
    };
    let decide = Intent::ResolveLegacyQuarantine(Box::new(decision));
    submit(trial, "each-decided", &decide).unwrap();
}

/// Posts every kind of command some times over, and what those leave out: a sale beyond the
/// stock, a piece line, a crate sold alone, a product with every detail, a held record that was
/// decided on, and a GST invoice of each state.
pub(super) fn one_of_each(trial: &mut Trial) {
    let mut shop = Shop {
        dice: 0x5EED_0004,
        made: 0,
    };
    let mut waiting: BTreeSet<_> = KINDS.iter().copied().collect();
    for round in 0..12 {
        let mut kinds = KINDS.to_vec();
        while !kinds.is_empty() {
            let kind = kinds.swap_remove(shop.below(kinds.len()));
            if let Some(intent) = shop.intent(kind, &owner_rows(trial))
                && submit(trial, &format!("each-{round}-{}", shop.number()), &intent).is_ok()
            {
                waiting.remove(kind);
            }
        }
        if waiting.is_empty() && round > 2 {
            break;
        }
    }
    assert!(waiting.is_empty(), "never accepted: {waiting:?}");

    let now = owner_rows(trial);
    let packed = ProductTerms {
        id: now.products.iter().map(|p| p.id).max().unwrap() + 1,
        new: true,
        item: "Synthetic Cola".into(),
        brand: "Synthetic".into(),
        buy: rs(40_000),
        sell: rs(48_000),
        reorder: Some(3),
        reviewed: None,
        pack: NonZeroU32::new(24),
        label: Some(ProductLabel {
            pack_size: "250".into(),
            uom: "ML".into(),
            mrp: Some(rs(2_000)),
        }),
        tax: None,
        costs: None,
    };
    submit(trial, "each-packed", &Intent::SaveProduct(packed)).unwrap();
    hold_and_decide(trial);

    let customer = now.customers.first().unwrap();
    for (quantity, unit) in [(9_999, SaleUnit::Case), (3, SaleUnit::Piece)] {
        let product = now.products.first().unwrap();
        let id = DraftId::new(5_000 + shop.number());
        let line = DraftLine::new(ProductId::new(product.id), some(quantity))
            .with_unit(unit)
            .with_rate(Some(product.sell));
        let intent = Intent::PostSale(SaleIntent {
            draft: ProvisionalDraft::new(id, vec![line])
                .with_customer(DraftCustomer::Selected {
                    id: DraftCustomerId::new(customer.id.clone()),
                    name: customer.name.clone(),
                })
                .with_bill_date(Some(day())),
            date: day(),
            paid: rs(0),
            prices: vec![product.sell],
            mode: PaymentMode::Credit,
        });
        submit(trial, &format!("each-{quantity}"), &intent).unwrap();
    }
    let templates = &now.owner.as_ref().unwrap().book.crates.templates;
    let template = templates.first().unwrap();
    let sold = CrateSale {
        draft: DraftId::new(5_000 + shop.number()),
        template: template.id,
        quantity: 1.into(),
        customer: (customer.id.clone(), customer.name.clone()),
        date: day(),
        paid: rs(0),
        rate: template.price,
        components: template.components.clone(),
        mode: PaymentMode::Credit,
        note: "for the fair".into(),
    };
    submit(trial, "each-crate", &Intent::SellCrate(sold)).unwrap();
    let bill = |trial: &mut Trial, id| {
        let number = (trial.authority)
            .allocate_gst_number(Role::Owner, &alm_sync::gst_bill_key(id))
            .unwrap();
        let mut bill: GstBill = now.owner.as_ref().unwrap().book.gst_bills[0].clone();
        bill.id = alm_core::confirmation::GstBillId(id);
        bill.number = alm_core::confirmation::GstBillNumber(number);
        Intent::SaveGstBill {
            bill: bill.to_record_text().unwrap(),
        }
    };
    for id in [71, 72, 73] {
        let save = bill(trial, id);
        submit(trial, &format!("each-gst-{id}"), &save).unwrap();
    }
    submit(trial, "each-gst-off", &Intent::CancelGstBill { id: 72 }).unwrap();
    submit(trial, "each-gst-gone", &Intent::DeleteGstBill { id: 73 }).unwrap();
}

#[test]
fn a_full_backup_holds_every_record_of_the_owners_device() {
    let root = Root::new("archive-each");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    one_of_each(&mut trial);
    follow(&mut trial, Role::Owner);

    let made = trial.backup_source().unwrap().make().unwrap();
    let file = ReadModel::open(Role::Owner, || Ok(made.bytes)).unwrap();
    let held = file.held_book(Role::Owner).unwrap().unwrap();
    let sent = full_rows(&mut trial, LIST_EDITS).rows().unwrap();

    let mut dropped = BTreeSet::new();
    lost(&sent, &held.rows, "", &mut dropped);
    assert_eq!(dropped, BTreeSet::new(), "dropped or changed");

    let mut lists = BTreeMap::new();
    arrays(&sent, "", &mut lists);
    let empty: Vec<_> = (lists.iter())
        .filter_map(|(path, any)| (!any).then_some(path.as_str()))
        .collect();
    // The names are a Manager's list, no command sets a piece's MRP for crates, and a crate sold
    // alone has no lines beside it.
    let never = [
        ".customer_names",
        ".owner.book.crates.piece_mrps",
        ".owner.book.sales[].checkout.lines",
    ];
    assert_eq!(empty, never, "the shop has none of these");
    let shop = decode_rows(&held.rows, Role::Owner).unwrap();
    assert_eq!(shop, owner_rows(&trial), "the file makes the same shop");
}
