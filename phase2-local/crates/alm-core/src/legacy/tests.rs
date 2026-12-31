use serde_json::{Value, json};

use super::{COLLECTIONS, LegacyBackup, LegacyError, MigrateClock};

pub(crate) const A: &[u8] = include_bytes!("../../tests/legacy/rehearsal-a.json");
pub(crate) const B: &[u8] = include_bytes!("../../tests/legacy/rehearsal-b.json");

const PARTS: &[u8] = include_bytes!("../../tests/legacy/part-quantities.json");
const RETURNS: &[u8] = include_bytes!("../../tests/legacy/returns.json");

pub(crate) const CLOCK: MigrateClock<'static> = MigrateClock {
    now_ms: 1_767_900_000_000,
    today: "2026-01-08",
};

#[test]
fn restore_requires_a_json_object_with_products() {
    assert_eq!(
        LegacyBackup::parse(b"not json", CLOCK),
        Err(LegacyError::NotJson)
    );
    assert_eq!(
        LegacyBackup::parse(b"[1]", CLOCK),
        Err(LegacyError::NotJson)
    );
    for missing in [&b"{}"[..], b"{\"products\": null}", b"{\"products\": 0}"] {
        assert_eq!(
            LegacyBackup::parse(missing, CLOCK),
            Err(LegacyError::NoProducts)
        );
    }
    // `[]` is truthy in JavaScript: an empty shop restores.
    let empty = LegacyBackup::parse(b"{\"products\": []}", CLOCK).unwrap();
    assert_eq!(empty.counts().len(), COLLECTIONS.len());
    // `migrate()` logs the v1.3 upgrade; nothing else is created.
    assert!(
        empty
            .counts()
            .iter()
            .all(|(name, n)| *n == usize::from(matches!(*name, "meta" | "log")))
    );
}

#[test]
fn the_import_clock_comes_from_the_file_so_a_reparse_is_identical() {
    let b = LegacyBackup::parse_for_import(B).unwrap();
    assert_eq!(b, LegacyBackup::parse_for_import(B).unwrap());
    // The latest stamp in rehearsal-b is the log entry's ts (2025-06-01).
    let migrated = b
        .stock_log()
        .into_iter()
        .find(|e| e.reason == "Migrated balance (old adjustments)")
        .unwrap();
    assert_eq!(migrated.id, "adj_mig5");
    assert_eq!(
        b.collection("stockLog")[1]["date"],
        json!("2025-06-01"),
        "{:?}",
        b.collection("stockLog")
    );
}

#[test]
fn every_collection_is_read_with_its_records() {
    let a = LegacyBackup::parse(A, CLOCK).unwrap();
    assert_eq!(a.source_schema, 3);
    assert_eq!(a.digest, super::sha256_hex(A));
    assert_eq!(
        a.counts(),
        [
            ("products", 4),
            ("customers", 3),
            ("suppliers", 2),
            ("sales", 7),
            ("purchases", 1),
            ("purchaseOrders", 1),
            ("expenses", 2),
            ("payments", 5),
            ("stock", 3),
            ("crates", 1),
            ("priceSuppliers", 1),
            ("gstBills", 2),
            ("stockLog", 3),
            ("log", 1),
            ("godown", 1),
            ("deleted", 2),
            ("meta", 1),
        ]
    );
    // A current backup needs no structural fix-up; only the HTML's derived defaults.
    assert_eq!(a.fixes, ["products: openingCost from avgCost/buyRate"]);
    let sales = a.sales();
    let crate_bill = sales.iter().find(|s| s.no == 1004.0).unwrap();
    let (name, components) = crate_bill.lines[0].crate_line.as_ref().unwrap();
    assert_eq!((name.as_str(), components.len()), ("Party Crate", 2));
    assert!(sales.iter().find(|s| s.no == 1003.0).unwrap().cancelled);
    assert_eq!(a.cash_days()[1].misc_desc, "tea");
    assert_eq!(a.stock_entries()[0].key, "p_guava");
    assert_eq!(
        a.purchase_lots().len(),
        4,
        "two purchase lines and two PO receipts"
    );
    assert_eq!(
        a.line_packets(&crate_bill.lines[0]),
        [
            ("p_guava".to_owned(), "Synthetic Guava".to_owned(), 4.0),
            ("p_tonic".to_owned(), "Synthetic Tonic".to_owned(), 6.0)
        ]
    );
}

fn product_id(b: &LegacyBackup, item: &str) -> String {
    b.product_by_item(item).unwrap().id
}

#[test]
fn migrate_fixes_every_legacy_shape_as_the_html_does() {
    let b = LegacyBackup::parse(B, CLOCK).unwrap();
    assert_eq!(b.source_schema, 0);
    let meta = b.meta();
    assert_eq!(meta["schema"], json!(3));
    assert_eq!(meta["gstRate"], json!(18));
    assert_eq!(meta["gstHsn"], json!("2202"));
    assert_eq!(meta["defaultReorder"], json!(5));
    assert_eq!(meta["rev"], json!(0));
    assert_eq!(meta["_d"], json!("legacy"));
    // The shop identity defaults are not copied from the HTML: blank when missing.
    assert_eq!(meta["name"], json!("Synthetic Old Shop"));
    for key in ["owner", "mobile", "address", "gst", "fssai", "msme"] {
        assert_eq!(meta[key], json!(""), "{key}");
    }
    // Non-records dropped, names made text, ids assigned in order.
    let products = b.products();
    let items: Vec<_> = products.iter().map(|p| p.item.as_str()).collect();
    assert_eq!(
        items,
        ["Synthetic Mango", "Synthetic Mango", "Synthetic Berry", "7"]
    );
    let ids: Vec<_> = products.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["p_mig1", "p_mig2", "p_mig3", "p_mig4"]);
    let berry = &products[2];
    assert_eq!(
        (berry.avg_cost, berry.opening_cost, berry.sell_rate),
        (11.0, 11.0, 15.0)
    );
    assert_eq!(products[0].avg_cost, 20.0, "avgCost from buyRate");
    let customers = b.customers();
    assert_eq!(customers.len(), 2);
    assert_eq!(customers[1].name, "404");
    assert_eq!(customers[0].opening, 25.0);
    let suppliers = b.suppliers();
    assert_eq!(
        suppliers
            .iter()
            .map(|s| (s.id.as_str(), s.name.as_str()))
            .collect::<Vec<_>>(),
        [("s_mig7", "Synthetic Old Supplier"), ("s_mig8", "")]
    );
    // Lines: broken item lists repaired, pid linked by exact name (first of duplicates wins).
    let sales = b.sales();
    assert_eq!(sales[0].lines.len(), 1);
    assert_eq!(sales[0].lines[0].pid.as_deref(), Some("p_mig3"));
    assert_eq!(
        (sales[0].no, sales[0].lines[0].qty, sales[0].paid),
        (7.0, 3.0, 10.0)
    );
    assert!(sales[1].lines.is_empty());
    let order = &b.collection("purchaseOrders")[0];
    assert_eq!(order["supId"], json!("s_mig7"));
    assert_eq!(order["items"][0]["pid"], json!("p_mig1"));
    // Stock re-keyed by product ID; the old adjust counters become effective log entries.
    let stock = b.stock_entries();
    let keys: Vec<_> = stock.iter().map(|s| s.key.as_str()).collect();
    assert_eq!(keys, ["n:Old Cola", "p_mig1", "p_mig3"]);
    assert_eq!((stock[2].opening, stock[2].fridge), (4.0, 1.0));
    let log: Vec<_> = b
        .stock_log()
        .into_iter()
        .map(|e| (e.key, e.delta, e.eff))
        .collect();
    assert_eq!(
        log,
        [
            ("p_mig3".to_owned(), 1.0, false),
            ("n:Old Cola".to_owned(), 1.0, true),
            ("p_mig3".to_owned(), -2.0, true),
        ]
    );
    // Not-a-list collections start empty; godown item made text.
    assert!(b.crates().is_empty());
    assert!(b.collection("deleted").is_empty());
    assert_eq!(b.godown()[0].item, "");
    // The hygiene and upgrade notes the HTML logs.
    let messages: Vec<String> = b
        .collection("log")
        .iter()
        .map(|e| e["msg"].as_str().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(messages.len(), 3);
    assert!(messages[1].contains("duplicate product name(s): Synthetic Mango."));
    assert!(
        messages[1]
            .contains("1 old product name(s) still hold stock history from renames: Old Cola")
    );
    assert!(messages[2].starts_with("Upgraded data to v1.3"));
    assert!(
        b.collection("log")
            .iter()
            .all(|e| e["id"].is_string() && e["_v"] == json!(1))
    );
    // Deterministic: the same file and clock give the same result.
    assert_eq!(LegacyBackup::parse(B, CLOCK).unwrap(), b);
    assert_eq!(product_id(&b, "Synthetic Berry"), "p_mig3");
    assert_eq!(b.key_of_name("Old Cola"), "n:Old Cola");
    let _: &Value = &b.db["meta"];
}

mod import {
    use super::{A, B, CLOCK};
    use crate::legacy::import::{EntryStatus, LegacyImports, apply, plan};
    use crate::legacy::{LegacyBackup, LineStatus, dry_run, reconcile};

    fn quarantine(imports: &LegacyImports, id: u64) -> Vec<(String, String, String)> {
        imports.manifests[usize::try_from(id - 1).unwrap()]
            .entries
            .iter()
            .filter(|e| e.status == EntryStatus::Quarantined)
            .map(|e| (e.kind.clone(), e.legacy_id.clone(), e.reason.clone()))
            .collect()
    }

    #[test]
    fn a_imports_with_a_manifest_and_quarantines_what_cannot_be_mapped() {
        let a = LegacyBackup::parse(A, CLOCK).unwrap();
        let p = plan(&a);
        assert_eq!(p.digest, a.digest);
        assert_eq!(p.version, crate::legacy::import::MAPPING_VERSION);
        let mut imports = LegacyImports::default();
        let id = apply(&mut imports, &p);
        assert_eq!(id, 1);
        let q = quarantine(&imports, id);
        let q: Vec<_> = q
            .iter()
            .map(|(k, l, r)| (k.as_str(), l.as_str(), r.as_str()))
            .collect();
        assert_eq!(
            q,
            [
                ("stock_log", "adj_2", "delta -0.5 is not a whole quantity"),
                ("payment", "pay_4", "amount 10.005 is below a paisa"),
                (
                    "payment",
                    "pay_9",
                    "deleted in the same file (tombstone payments:pay_9)"
                ),
                ("sale", "b_7", "unresolved reference customer c_gone"),
            ]
        );
        let m = &imports.manifests[0];
        assert_eq!(m.count(EntryStatus::Imported), imports.records.len());
        assert_eq!(m.count(EntryStatus::Already), 0);
        // Every legacy record is accounted for: imported or quarantined.
        let total: usize = a
            .counts()
            .iter()
            .filter(|(name, _)| *name != "meta")
            .map(|(_, n)| n)
            .sum::<usize>()
            + 1;
        assert_eq!(m.entries.len(), total);
        let sale = imports
            .records
            .iter()
            .find(|r| r.legacy_id == "b_2")
            .unwrap();
        assert_eq!(sale.authority_id, "sale-5");
        assert_eq!(sale.body["total"], serde_json::json!(30_600));
        assert_eq!(sale.body["items"][1]["rate"], serde_json::json!(6_000));

        // The same file again: nothing changes, the same manifest.
        let before = imports.clone();
        assert_eq!(apply(&mut imports, &plan(&a)), 1);
        assert_eq!(imports, before);
    }

    #[test]
    fn a_changed_file_maps_known_records_and_quarantines_conflicts() {
        let a = LegacyBackup::parse(A, CLOCK).unwrap();
        let mut imports = LegacyImports::default();
        apply(&mut imports, &plan(&a));
        let records = imports.records.len();
        let edited = String::from_utf8(A.to_vec())
            .unwrap()
            .replace("\"amount\": 91,", "\"amount\": 92,");
        let edited = LegacyBackup::parse(edited.as_bytes(), CLOCK).unwrap();
        assert_ne!(edited.digest, a.digest);
        let id = apply(&mut imports, &plan(&edited));
        assert_eq!(id, 2);
        assert_eq!(imports.records.len(), records, "no duplicates");
        let m = &imports.manifests[1];
        assert_eq!(m.count(EntryStatus::Imported), 0);
        assert_eq!(m.count(EntryStatus::Already), records - 1);
        assert!(
            quarantine(&imports, 2).contains(&(
                "payment".into(),
                "pay_1".into(),
                "differs from the imported record payment-3".into()
            )),
            "{:?}",
            quarantine(&imports, 2)
        );
    }

    #[test]
    fn reconciliation_explains_every_difference_by_quarantine() {
        let a = LegacyBackup::parse(A, CLOCK).unwrap();
        let mut imports = LegacyImports::default();
        let id = apply(&mut imports, &plan(&a));
        let report = reconcile(&a, &imports, id, (1, 1)).unwrap();
        assert_eq!(report, dry_run(&a, &LegacyImports::default(), (1, 1)));
        let unexplained: Vec<_> = report
            .sections
            .iter()
            .flat_map(|s| s.lines.iter().map(move |l| (s.name, l)))
            .filter(|(_, l)| matches!(l.status, LineStatus::Unexplained(_)))
            .map(|(s, l)| format!("{s}: {} {:?} {:?}", l.key, l.legacy, l.authority))
            .collect();
        // Only the numbering: the authority's live series starts at 1 (OPEN-003).
        assert_eq!(
            unexplained,
            [
                "Numbering (shown, not issued): invoice: next in the file vs next in this app Some(\"1008\") Some(\"1\")",
                "Numbering (shown, not issued): GST number: next in the file vs next in this app Some(\"3\") Some(\"1\")",
            ]
        );
        let line = |section: &str, key: &str| {
            report
                .sections
                .iter()
                .find(|s| s.name == section)
                .and_then(|s| s.lines.iter().find(|l| l.key == key))
                .cloned()
                .unwrap()
        };
        let invoice = line("Invoices", "#1007 (b_7)");
        assert_eq!(invoice.status, LineStatus::Explained);
        assert_eq!(invoice.authority, None);
        // Without the quarantined bill the imported series ends at #1006; the numbering line
        // keeps the legacy file's next number (#1008), so #1007 is never reissued.
        let next = line("Invoices", "next invoice (not issued)");
        assert_eq!(
            (
                next.legacy.as_deref(),
                next.authority.as_deref(),
                next.status
            ),
            (Some("#1008"), Some("#1007"), LineStatus::Explained)
        );
        let balance = line("Customer balances", "c_cust Synthetic Customer");
        assert_eq!(balance.legacy.as_deref(), Some("₹190"));
        assert_eq!(balance.status, LineStatus::Explained);
        assert_eq!(balance.authority.as_deref(), Some("₹200"));
        let guava = line("Stock by item and location", "p_guava Synthetic Guava");
        assert_eq!(guava.status, LineStatus::Explained);
        assert_eq!(
            (guava.legacy.as_deref(), guava.authority.as_deref()),
            (Some("shop 22.5 · fridge 2"), Some("shop 23 · fridge 2"))
        );
        assert_eq!(line("Invoices", "#1002 (b_2)").status, LineStatus::Match);
        assert_eq!(
            line("FIFO lots and value", "total value").status,
            LineStatus::Explained
        );
        assert_eq!(report.unexplained(), 2);
        // Live series at or past the legacy next numbers: no unexplained difference.
        let continued = reconcile(&a, &imports, id, (1008, 3)).unwrap();
        assert_eq!(continued.unexplained(), 0);
    }

    #[test]
    fn b_migrated_shapes_import_and_reconcile() {
        let b = LegacyBackup::parse(B, CLOCK).unwrap();
        let mut imports = LegacyImports::default();
        let id = apply(&mut imports, &plan(&b));
        let q = quarantine(&imports, id);
        let q: Vec<_> = q
            .iter()
            .map(|(k, l, r)| (k.as_str(), l.as_str(), r.as_str()))
            .collect();
        assert_eq!(
            q,
            [
                ("stock_log", "stockLog[0]", "no legacy ID"),
                ("godown", "godown[0]", "no legacy ID"),
            ]
        );
        let report = reconcile(&b, &imports, id, (1, 1)).unwrap();
        // The invoice series only: no GST bills, so the GST numbering matches.
        assert_eq!(report.unexplained(), 1, "{report:#?}");
        let continued = reconcile(&b, &imports, id, (9, 1)).unwrap();
        assert_eq!(continued.unexplained(), 0, "{continued:#?}");
    }
}

/// The reasons `plan` sets records aside for, by legacy ID.
fn aside(plan: &super::import::ImportPlan) -> Vec<(&str, &str)> {
    plan.quarantine
        .iter()
        .map(|entry| (entry.legacy_id.as_str(), entry.reason.as_str()))
        .collect()
}

#[test]
fn a_part_quantity_of_whole_pieces_is_mapped_exactly_and_a_split_is_set_aside() {
    use super::import::{LegacyImports, apply, is_canonical, plan_file};
    let (backup, plan) = plan_file(PARTS).unwrap();
    assert!(is_canonical(&plan));
    assert_eq!(
        aside(&plan),
        [
            (
                "l2",
                "qty 1.5 of Synthetic Juice would split a piece: 5 in a packet"
            ),
            (
                "o2",
                "received 0.3 of Synthetic Cola would split a piece: 24 in a packet; \
                 qty 0.3 of Synthetic Cola would split a piece: 24 in a packet"
            ),
            (
                "k2",
                "qty 0.5 of Synthetic Juice would split a piece: 5 in a packet"
            ),
            (
                "s2",
                "qty 0.5 of Synthetic Juice would split a piece: 5 in a packet; \
                 qty 1.5 of Synthetic Juice is a part of a piece"
            ),
            (
                "s3",
                "qty 0.5 x 5 of Synthetic Cola would split a piece: 24 in a packet"
            ),
            (
                "s4",
                "qty 0.0625 is not a quantity with up to three decimals"
            ),
            ("t2", "qty 2.5 of Synthetic Juice is a part of a piece"),
        ]
    );
    let body = |id: &str| {
        &plan
            .records
            .iter()
            .find(|r| r.legacy_id == id)
            .unwrap()
            .body
    };
    assert_eq!(body("l1")["items"][0]["qty"], "1.5");
    let ordered = &body("o1")["items"][0];
    assert_eq!(
        (&ordered["ordered"], &ordered["received"]),
        (&json!("2.5"), &json!("0.125"))
    );
    assert_eq!(ordered["receipts"][0]["qty"], "0.125");
    assert_eq!(
        body("o1")["items"][1]["ordered"],
        "1.125",
        "no product, no pack"
    );
    assert_eq!(body("k1")["components"][0]["qty"], "0.5");
    assert_eq!(body("s1")["items"][0]["qty"], "0.5");
    assert_eq!(body("t1")["items"][0]["qty"], "2.5", "cases as typed");
    assert_eq!(body("g")["qty"], "2.25");
    // 1.5 bought, 0.125 received and 0.5 sold: 1.125 left, the same in the file and the import.
    let mut imports = LegacyImports::default();
    let id = apply(&mut imports, &plan);
    assert!(super::verify::verify(PARTS, &imports.manifests[0], &imports).is_empty());
    let report = super::reconcile(&backup, &imports, id, (5, 3)).unwrap();
    assert_eq!(report.unexplained(), 0, "{report:#?}");
    let s1 = report
        .sections
        .iter()
        .flat_map(|section| &section.lines)
        .find(|line| line.key == "#1 (s1)")
        .unwrap();
    assert_eq!(s1.status, super::LineStatus::Match);
}

#[test]
fn a_plan_of_the_earlier_app_still_sets_every_part_quantity_aside() {
    use super::import::{
        LegacyImports, WHOLE_MAPPING, apply, is_accepted, is_canonical, plan_file,
        plan_file_version,
    };
    let (_, plan) = plan_file_version(PARTS, WHOLE_MAPPING).unwrap();
    assert!(is_accepted(&plan.version) && is_canonical(&plan));
    for (id, reason) in [
        ("l1", "qty 1.5 is not a whole quantity"),
        ("s1", "qty 0.5 is not a whole quantity"),
        ("s4", "qty 0.0625 is not a whole quantity"),
        ("t1", "qty 2.5 is not a whole quantity"),
        ("g", "qty 2.25 is not a whole quantity"),
    ] {
        assert!(aside(&plan).contains(&(id, reason)), "{plan:?}");
    }
    let mut imports = LegacyImports::default();
    apply(&mut imports, &plan);
    assert!(super::verify::verify(PARTS, &imports.manifests[0], &imports).is_empty());
    // The same file under the new mapping brings in what was set aside.
    let (_, plan) = plan_file(PARTS).unwrap();
    assert_eq!(apply(&mut imports, &plan), 2);
    assert!(
        imports
            .records
            .iter()
            .any(|r| r.legacy_id == "s1" && r.manifest == 2 && r.body["items"][0]["qty"] == "0.5")
    );
    // A file without part quantities maps the same either way.
    let (_, mut earlier) = plan_file_version(A, WHOLE_MAPPING).unwrap();
    earlier.version = super::import::MAPPING_VERSION.into();
    assert_eq!(earlier, plan_file(A).unwrap().1);
}

/// Below zero is taken where goods come back, a bill's line and a GST line, and nowhere else.
#[test]
fn a_part_quantity_that_came_back_is_mapped_and_the_earlier_app_sets_it_aside() {
    use super::import::{
        LegacyImports, PART_MAPPING, apply, is_accepted, is_canonical, plan_file, plan_file_version,
    };
    let not_taken = [
        ("l1", "qty -1.5 is not a quantity with up to three decimals"),
        (
            "o1",
            "ordered -0.5 is not a quantity with up to three decimals",
        ),
        ("k1", "qty -0.5 is not a quantity with up to three decimals"),
        ("g", "qty -2.25 is not a quantity with up to three decimals"),
    ];
    let (backup, plan) = plan_file(RETURNS).unwrap();
    assert!(is_canonical(&plan));
    let mut expected = not_taken.to_vec();
    expected.splice(
        3..3,
        [
            (
                "s3",
                "qty -0.5 of Synthetic Juice would split a piece: 5 in a packet; \
                 qty -1.5 of Synthetic Juice is a part of a piece",
            ),
            (
                "s4",
                "qty -0.5 x 5 of Synthetic Cola would split a piece: 24 in a packet",
            ),
            ("t2", "qty -2.5 of Synthetic Juice is a part of a piece"),
        ],
    );
    assert_eq!(aside(&plan), expected);
    let line = |id: &str| {
        let record = plan.records.iter().find(|r| r.legacy_id == id).unwrap();
        record.body["items"][0].clone()
    };
    assert_eq!(line("s1")["qty"], "-0.5");
    assert_eq!(line("s2")["qty"], "-0.5");
    assert_eq!(line("s2")["components"][0]["qty"], "0.25");
    assert_eq!(line("t1")["qty"], "-2.5");
    let mut imports = LegacyImports::default();
    let id = apply(&mut imports, &plan);
    assert!(super::verify::verify(RETURNS, &imports.manifests[0], &imports).is_empty());
    let report = super::reconcile(&backup, &imports, id, (5, 3)).unwrap();
    assert_eq!(report.unexplained(), 0, "{report:#?}");

    let (_, earlier) = plan_file_version(RETURNS, PART_MAPPING).unwrap();
    assert!(is_accepted(&earlier.version) && is_canonical(&earlier));
    for (id, reason) in not_taken {
        assert!(aside(&earlier).contains(&(id, reason)), "{earlier:?}");
    }
    let sold = "qty -0.5 is not a quantity with up to three decimals";
    assert!(aside(&earlier).contains(&("s1", sold)) && aside(&earlier).contains(&("s2", sold)));
    // A file without a return maps the same either way.
    let (_, mut parts) = plan_file_version(PARTS, PART_MAPPING).unwrap();
    parts.version = super::import::MAPPING_VERSION.into();
    assert_eq!(parts, plan_file(PARTS).unwrap().1);
}

#[test]
fn a_corrected_part_quantity_is_judged_by_the_imported_products() {
    use super::import::{LegacyImports, apply, plan_file};
    use super::resolve::map_corrected;
    let mut imports = LegacyImports::default();
    apply(&mut imports, &plan_file(PARTS).unwrap().1);
    let raw: Value = serde_json::from_slice(PARTS).unwrap();
    let mut split = raw["crates"][1].clone();
    assert_eq!(
        map_corrected("crate", &split, &imports).unwrap_err(),
        "qty 0.5 of Synthetic Juice would split a piece: 5 in a packet"
    );
    split["components"][0]["qty"] = json!(0.4);
    let body = map_corrected("crate", &split, &imports).unwrap();
    assert_eq!(body["components"][0]["qty"], "0.4", "2 of 5 pieces");
}

#[test]
fn a_plan_from_the_file_carries_the_file_and_each_record_place_in_it() {
    use super::import::{SourceError, check_source, plan_file};
    let (backup, plan) = plan_file(A).unwrap();
    assert_eq!(plan.digest, backup.digest);
    assert_eq!(plan.source.as_bytes(), A);
    assert_eq!(check_source(&plan), Ok(()));
    let raw: Value = serde_json::from_slice(A).unwrap();
    // Every pointer names the record with that legacy ID in the file itself.
    for record in &plan.records {
        match record.kind.as_str() {
            "meta" => assert_eq!(record.source, "/meta"),
            "stock" => assert!(record.source.starts_with("/stock/"), "{record:?}"),
            "price_supplier" => {
                assert_eq!(raw.pointer(&record.source), Some(&json!(record.legacy_id)))
            }
            _ if !record.source.is_empty() => assert_eq!(
                raw.pointer(&record.source).and_then(|r| r.get("id")),
                Some(&json!(record.legacy_id)),
                "{record:?}"
            ),
            _ => {}
        }
    }
    let sale = plan.records.iter().find(|r| r.legacy_id == "b_1").unwrap();
    assert!(sale.source.starts_with("/sales/"), "{sale:?}");
    let quarantined = plan
        .quarantine
        .iter()
        .find(|q| q.legacy_id == "pay_4")
        .unwrap();
    assert_eq!(
        raw.pointer(&quarantined.source).and_then(|r| r.get("id")),
        Some(&json!("pay_4"))
    );
    // A file changed after mapping, or none at all, is refused.
    let mut tampered = plan.clone();
    tampered.source = tampered
        .source
        .replacen("\"amount\": 91,", "\"amount\": 92,", 1);
    assert_ne!(tampered.source, plan.source);
    assert_eq!(check_source(&tampered), Err(SourceError::DigestMismatch));
    let mut missing = plan;
    missing.source.clear();
    assert_eq!(check_source(&missing), Err(SourceError::Missing));
}

#[test]
fn the_verifier_rebuilds_the_plan_from_the_stored_file_and_compares_the_manifest() {
    use super::import::{LegacyImports, apply, plan_file};
    use super::verify::verify;
    let (_, plan) = plan_file(A).unwrap();
    let mut imports = LegacyImports::default();
    let id = apply(&mut imports, &plan);
    let manifest = imports.manifests[0].clone();
    assert_eq!(id, manifest.id);
    assert_eq!(verify(A, &manifest, &imports), []);

    // A body changed in the plan (the file untouched) is stored as sent and caught.
    let mut altered = plan.clone();
    let customer = altered
        .records
        .iter_mut()
        .find(|r| r.kind == "customer")
        .unwrap();
    customer.body["name"] = json!("Someone Else");
    let mut tampered = LegacyImports::default();
    apply(&mut tampered, &altered);
    let findings = verify(A, &tampered.manifests[0], &tampered);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(
        findings[0]
            .problem
            .contains("differs from the file's mapping")
    );

    // A dropped quarantine, an extra record, a moved pointer and another file are all caught.
    let mut dropped = plan.clone();
    dropped.quarantine.remove(0);
    let mut short = LegacyImports::default();
    apply(&mut short, &dropped);
    assert!(!verify(A, &short.manifests[0], &short).is_empty());
    let mut moved = manifest.clone();
    moved.entries[5].source = "/sales/999".into();
    assert_eq!(verify(A, &moved, &imports).len(), 1);
    let findings = verify(B, &manifest, &imports);
    assert_eq!(findings.len(), 1);
    assert!(findings[0].problem.contains("SHA-256"));
}

#[test]
fn provenance_distinguishes_duplicate_payments_and_quote_changes() {
    use crate::legacy::import::{EntryStatus, LegacyImports, apply, plan_file};
    let mut raw: Value = serde_json::from_slice(A).unwrap();
    let payments = raw["payments"].as_array_mut().unwrap();
    let first = payments
        .iter()
        .find(|row| row["id"] == "pay_1")
        .unwrap()
        .clone();
    let mut duplicate = first;
    duplicate["amount"] = json!(9876);
    payments.insert(0, Value::Null); // migration removes this; raw pointers must not shift
    let position = payments.len();
    payments.push(duplicate);
    raw["products"][0]["supplierPrices"] = json!({"Synthetic Supplier": 0, "No quote": null});
    let bytes = serde_json::to_vec(&raw).unwrap();
    let (_, plan) = plan_file(&bytes).unwrap();
    let duplicate = plan
        .quarantine
        .iter()
        .find(|row| row.legacy_id == "pay_1" && row.reason.contains("duplicate"))
        .unwrap();
    assert_eq!(duplicate.source, format!("/payments/{position}"));
    assert_eq!(raw.pointer(&duplicate.source).unwrap()["amount"], 9876);
    let mut imports = LegacyImports::default();
    apply(&mut imports, &plan);
    assert!(crate::legacy::verify::verify(&bytes, &imports.manifests[0], &imports).is_empty());
    raw["products"][0]["supplierPrices"]["Synthetic Supplier"] = json!(12);
    let second = serde_json::to_vec(&raw).unwrap();
    let (_, plan) = plan_file(&second).unwrap();
    apply(&mut imports, &plan);
    assert!(
        imports.manifests[1]
            .entries
            .iter()
            .any(|e| e.kind == "product"
                && e.status == EntryStatus::Quarantined
                && e.reason.starts_with("differs from the imported record "))
    );
    assert!(crate::legacy::verify::verify(&second, &imports.manifests[1], &imports).is_empty());
}

#[test]
fn the_owner_decides_each_quarantined_record_and_the_report_separates_them() {
    use super::import::{LegacyImports, apply, plan_file};
    use super::resolve::{Decision, QuarantineDecision, ResolveError, map_corrected, resolve};
    let (backup, plan) = plan_file(A).unwrap();
    let mut imports = LegacyImports::default();
    let id = apply(&mut imports, &plan);
    let manifest = imports.manifests[0].clone();
    let at = |legacy: &str| {
        let n = manifest
            .entries
            .iter()
            .position(|e| e.legacy_id == legacy)
            .unwrap();
        (n as u64, &manifest.entries[n])
    };
    let raw: Value = serde_json::from_slice(A).unwrap();
    let decision = |legacy: &str, decision, body: Option<Value>, reason: &str| {
        let (entry, e) = at(legacy);
        QuarantineDecision {
            manifest: id,
            entry,
            kind: e.kind.clone(),
            legacy_id: legacy.into(),
            decision,
            body,
            reason: reason.into(),
        }
    };
    // pay_4 (₹10.005) corrected to ₹10.01 from its place in the stored file.
    let (_, pay_4) = at("pay_4");
    let mut corrected = raw.pointer(&pay_4.source).unwrap().clone();
    corrected["amount"] = json!(10.01);
    let body = map_corrected("payment", &corrected, &imports).unwrap();
    assert!(map_corrected("payment", raw.pointer(&pay_4.source).unwrap(), &imports).is_err());
    let before = imports.clone();
    for (bad, error) in [
        (
            decision("pay_4", Decision::ImportCorrected, Some(body.clone()), " "),
            ResolveError::NoReason,
        ),
        (
            decision("pay_4", Decision::KeepExcluded, Some(body.clone()), "x"),
            ResolveError::Body,
        ),
        (
            decision("pay_4", Decision::ImportCorrected, None, "x"),
            ResolveError::Body,
        ),
        (
            QuarantineDecision {
                legacy_id: "pay_1".into(),
                ..decision("pay_4", Decision::KeepExcluded, None, "x")
            },
            ResolveError::NotQuarantined,
        ),
    ] {
        assert_eq!(resolve(&mut imports, &bad), Err(error));
        assert_eq!(imports, before, "no effect");
    }
    assert_eq!(
        resolve(
            &mut imports,
            &decision(
                "pay_4",
                Decision::ImportCorrected,
                Some(body),
                "paise rounded by the shop"
            )
        ),
        Ok(Some("payment-4".into()))
    );
    assert_eq!(
        resolve(
            &mut imports,
            &decision("pay_4", Decision::KeepExcluded, None, "again")
        ),
        Err(ResolveError::AlreadyResolved)
    );
    assert_eq!(
        resolve(
            &mut imports,
            &decision("pay_9", Decision::KeepExcluded, None, "deleted in the shop")
        ),
        Ok(None)
    );
    // b_7 still refers to a customer no import placed.
    let (_, b_7) = at("b_7");
    let sale = map_corrected("sale", raw.pointer(&b_7.source).unwrap(), &imports).unwrap();
    assert_eq!(
        resolve(
            &mut imports,
            &decision("b_7", Decision::ImportCorrected, Some(sale), "x")
        ),
        Err(ResolveError::Unresolved("customer".into(), "c_gone".into()))
    );
    let report = super::reconcile(&backup, &imports, id, (1, 1)).unwrap();
    let resolved: Vec<_> = report
        .resolved
        .iter()
        .map(|(e, r)| (e.legacy_id.as_str(), r.decision))
        .collect();
    assert_eq!(
        resolved,
        [
            ("pay_4", Decision::ImportCorrected),
            ("pay_9", Decision::KeepExcluded)
        ]
    );
    let open: Vec<_> = report
        .quarantined
        .iter()
        .map(|e| e.legacy_id.as_str())
        .collect();
    assert_eq!(open, ["adj_2", "b_7"]);
}
