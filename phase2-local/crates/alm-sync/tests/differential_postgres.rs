//! Opt-in differential suite: every scenario runs the same commands through the core's
//! `LocalAuthority` and the dev Postgres authority and fails on any difference in outcome or
//! effect. Run with the server suite against a disposable local `ALM_PG_URL`.
#![forbid(unsafe_code)]

mod conformance;
mod differential;
mod pg_authority;

use alm_core::Role;
use alm_sync::{Intent, Outcome};
use differential::Pair;
use differential::script::{
    Bill, CUSTOMER, For, LIME, MARKET, SODA, cash_day, count, crate_sale, crate_terms, mixed_sale,
    on_device, on_hand, paid_in, product, product_pack, purchase, receipt, receive, sale,
};

fn created(outcome: Option<Outcome>) -> u64 {
    match outcome {
        Some(Outcome::Created(id)) => id,
        other => panic!("expected a created ID, got {other:?}"),
    }
}

/// Batch 1: one customer, a part-paid bill, a separately dated online receipt, Cash Book
/// closes, cancellation (the receipt survives), restore and cancel again.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn batch1() {
    let Some(mut p) = Pair::new("batch1") else {
        return;
    };
    let core = p.core();
    let bill = Bill {
        draft: 1,
        to: For::Customer(CUSTOMER),
        lines: &[(LIME, 2)],
        date: "2025-04-30",
        paid: 5_000,
        loading: 0,
    };
    p.owner("post", &sale(&core, &bill));
    p.owner("receipt", &receipt(CUSTOMER.0, "2025-05-02", 3_050, true));
    p.owner("close 30 Apr", &cash_day(None, "2025-04-30", 5_000, 0, 0));
    p.owner("close 2 May", &cash_day(None, "2025-05-02", 0, 3_100, 0));
    p.owner(
        "cancel",
        &Intent::CancelSale {
            draft: alm_core::DraftId::new(1),
            reason: None,
        },
    );
    p.owner(
        "restore",
        &Intent::RestoreSale {
            draft: alm_core::DraftId::new(1),
        },
    );
    p.owner(
        "cancel again",
        &Intent::CancelSale {
            draft: alm_core::DraftId::new(1),
            reason: None,
        },
    );
    p.owner(
        "restore twice",
        &Intent::RestoreSale {
            draft: alm_core::DraftId::new(1),
        },
    );
    p.owner(
        "restore again refused",
        &Intent::RestoreSale {
            draft: alm_core::DraftId::new(1),
        },
    );
    let log: Vec<String> = p
        .core()
        .owner
        .unwrap()
        .book
        .activity
        .iter()
        .map(|a| format!("{} {} {}", a.device, a.kind, a.message()))
        .collect();
    assert_eq!(
        log,
        [
            "diff-device bill-save #1 Synthetic Customer ₹241",
            "diff-device payment Synthetic Customer ₹31 (Online)",
            "diff-device bill-cancel #1 Synthetic Customer ₹241",
            "diff-device bill-restore #1 Synthetic Customer",
            "diff-device bill-cancel #1 Synthetic Customer ₹241",
            "diff-device bill-restore #1 Synthetic Customer",
        ]
    );
    p.finish();
}

/// Batch 2: products, quotes, a purchase order received in parts at changed rates, close
/// remaining, crates, godown rows, stock counts and a bill spanning received lots.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn batch2() {
    let Some(mut p) = Pair::new("batch2") else {
        return;
    };
    p.owner("reorder default", &Intent::SetReorderDefault { level: 7 });
    p.owner("restore log", &Intent::RecordRestore);
    p.owner(
        "new product",
        &product(3, true, "Synthetic Orange", 3_000, 4_500, None),
    );
    p.owner(
        "edit lime",
        &product(
            LIME,
            false,
            "Synthetic Lime",
            7_000,
            12_550,
            Some((7_000, 12_050)),
        ),
    );
    p.owner(
        "stale edit",
        &product(
            LIME,
            false,
            "Synthetic Lime",
            7_000,
            12_650,
            Some((7_000, 12_050)),
        ),
    );
    let supplier = created(p.owner(
        "supplier",
        &Intent::AddSupplier {
            name: "Batch Two Traders".into(),
            mobile: String::new(),
            note: String::new(),
        },
    ));
    p.owner(
        "quotes",
        &Intent::SetSupplierPrices {
            product: 3,
            rates: vec![
                (0, Some(alm_core::Money::from_minor_units(2_950))),
                (supplier, None),
            ],
        },
    );
    let po = created(p.owner(
        "po",
        &purchase(
            "Synthetic Wholesale",
            "2025-05-03",
            &[
                ("Synthetic Orange", Some(3), 12, 2_900),
                ("Synthetic Soda", Some(SODA), 6, 3_700),
            ],
        ),
    ));
    let core = p.core();
    p.owner(
        "receive part",
        &receive(
            &core,
            po,
            Some("2025-05-04"),
            "2025-05-05",
            &[(5, 0), (6, 3_650)],
        ),
    );
    let core = p.core();
    p.owner(
        "receive more",
        &receive(&core, po, None, "2025-05-06", &[(4, 2_800), (0, 0)]),
    );
    let core = p.core();
    p.owner(
        "close remaining",
        &Intent::ClosePurchaseOrder {
            po,
            remaining: differential::script::remaining(&core, po),
        },
    );
    let id = created(p.owner(
        "crate",
        &crate_terms(
            None,
            "Party Crate",
            40_000,
            &[(LIME, 2, false), (3, 1, true)],
        ),
    ));
    p.owner(
        "crate edit",
        &crate_terms(Some(id), "Party Crate", 41_000, &[(LIME, 1, false)]),
    );
    p.owner("crate delete", &Intent::DeleteCrate { id });
    p.owner(
        "godown",
        &Intent::SaveGodown {
            item: "Soda".into(),
            cases: "9".into(),
            note: "back room".into(),
        },
    );
    p.owner(
        "godown again",
        &Intent::SaveGodown {
            item: "soda".into(),
            cases: "12".into(),
            note: String::new(),
        },
    );
    let core = p.core();
    let orange = on_hand(&core, 3);
    p.owner(
        "count down",
        &count(&core, 3, orange - 2, Some(3), "2025-05-07"),
    );
    let core = p.core();
    let lime = on_hand(&core, LIME);
    p.owner(
        "count up",
        &count(&core, LIME, lime + 3, None, "2025-05-07"),
    );
    let core = p.core();
    let typed = Bill {
        draft: 2,
        to: For::Typed("Walk In Buyer"),
        lines: &[(3, 6), (SODA, 2)],
        date: "2025-05-08",
        paid: 39_500,
        loading: 0,
    };
    p.owner("typed customer refused", &sale(&core, &typed));
    let bill = Bill {
        to: For::Customer(MARKET),
        ..typed
    };
    p.owner("sale across lots", &sale(&core, &bill));
    p.owner(
        "renamed customer refused",
        &sale(
            &core,
            &Bill {
                draft: 3,
                to: For::Customer((MARKET.0, "Market Renamed")),
                lines: &[(SODA, 1)],
                date: "2025-05-08",
                paid: 0,
                loading: 0,
            },
        ),
    );
    // DEC-040: a listed customer may pay above the bill.
    p.owner(
        "paid above the bill",
        &sale(
            &core,
            &Bill {
                draft: 3,
                to: For::Customer(MARKET),
                lines: &[(SODA, 1)],
                date: "2025-05-08",
                paid: 6_251,
                loading: 0,
            },
        ),
    );
    p.owner("delete sold product", &Intent::DeleteProduct { id: 3 });
    p.finish();
}

/// Batch 4: a posted bill with a loading charge, a receipt, a Cash Book close edited and
/// deleted, and a walk-in bill.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn batch4() {
    let Some(mut p) = Pair::new("batch4") else {
        return;
    };
    let core = p.core();
    let bill = Bill {
        draft: 1,
        to: For::Customer(MARKET),
        lines: &[(LIME, 3), (SODA, 1)],
        date: "2025-06-01",
        paid: 5_000,
        loading: 150,
    };
    p.owner("post with loading", &sale(&core, &bill));
    p.owner("receipt", &receipt(MARKET.0, "2025-06-01", 20_000, false));
    p.owner("close", &cash_day(None, "2025-06-01", 20_000, 0, 1_050));
    let id = p.core().cash_days.last().map_or(0, |d| d.id);
    p.owner(
        "close edit",
        &cash_day(Some(id), "2025-06-01", 19_950, 50, 1_050),
    );
    p.owner("close delete", &Intent::DeleteCashDay { id });
    let core = p.core();
    let walkin = Bill {
        draft: 2,
        to: For::Walkin,
        lines: &[(SODA, 4)],
        date: "2025-06-02",
        paid: 25_000,
        loading: 0,
    };
    p.owner("walk-in refused", &sale(&core, &walkin));
    p.owner(
        "unpaid",
        &sale(
            &core,
            &Bill {
                to: For::Customer(CUSTOMER),
                paid: 0,
                ..walkin
            },
        ),
    );
    p.owner(
        "cancel unpaid refused",
        &Intent::CancelSale {
            draft: alm_core::DraftId::new(2),
            reason: None,
        },
    );
    p.owner(
        "receipt moves no stock",
        &receipt(CUSTOMER.0, "2025-06-02", 100, true),
    );
    p.owner(
        "cancel after movement",
        &Intent::CancelSale {
            draft: alm_core::DraftId::new(1),
            reason: None,
        },
    );
    p.finish();
}

/// Milestone C: a Manager is denied every command and sees only the catalog; the Owner posts.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn milestone_c() {
    let Some(mut p) = Pair::new("milestone_c") else {
        return;
    };
    let core = p.core();
    let bill = Bill {
        draft: 1,
        to: For::Customer(CUSTOMER),
        lines: &[(LIME, 1)],
        date: "2025-04-30",
        paid: 12_050,
        loading: 0,
    };
    p.run(Role::Manager, "manager post", &sale(&core, &bill));
    p.owner("owner post", &sale(&core, &bill));
    p.owner("post again", &sale(&core, &bill));
    p.run(
        Role::Manager,
        "manager cancel",
        &Intent::CancelSale {
            draft: alm_core::DraftId::new(1),
            reason: None,
        },
    );
    p.finish();
}

/// L14: opening balances (dated, advance, cleared), receipts with half rupees, a part-paid
/// bill edited down, and a cancelled fully paid bill.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn l14_ledger() {
    let Some(mut p) = Pair::new("l14") else {
        return;
    };
    let opening = |customer: &str, amount: Option<i64>, date: Option<&str>| Intent::SaveOpening {
        customer: customer.into(),
        amount: amount.map(alm_core::Money::from_minor_units),
        date: date.map(differential::script::day),
    };
    p.owner(
        "opening",
        &opening(CUSTOMER.0, Some(15_050), Some("2025-04-01")),
    );
    p.owner("advance", &opening(MARKET.0, Some(-2_550), None));
    let core = p.core();
    let bill = Bill {
        draft: 1,
        to: For::Customer(CUSTOMER),
        lines: &[(LIME, 1)],
        date: "2025-04-10",
        paid: 2_050,
        loading: 0,
    };
    p.owner("part paid", &sale(&core, &bill));
    p.owner(
        "cash receipt",
        &receipt(CUSTOMER.0, "2025-04-11", 4_550, false),
    );
    p.owner("half rupee", &receipt(MARKET.0, "2025-04-11", 50, true));
    p.owner(
        "edit down",
        &Intent::EditSale {
            draft: alm_core::DraftId::new(1),
            lines: vec![(1, 11_050)],
        },
    );
    let core = p.core();
    let paid = Bill {
        draft: 2,
        to: For::Customer(MARKET),
        lines: &[(SODA, 3)],
        date: "2025-04-12",
        paid: 18_750,
        loading: 0,
    };
    p.owner("fully paid", &sale(&core, &paid));
    p.owner(
        "cancel paid",
        &Intent::CancelSale {
            draft: alm_core::DraftId::new(2),
            reason: None,
        },
    );
    p.owner("clear opening", &opening(CUSTOMER.0, None, None));
    p.owner(
        "unknown customer",
        &receipt("nobody", "2025-04-12", 100, false),
    );
    p.finish();
}

/// L15: Cash Book day closes with paise, an edit, a delete and an unknown row.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn l15_cashbook() {
    let Some(mut p) = Pair::new("l15") else {
        return;
    };
    p.owner("close", &cash_day(None, "2025-04-30", 12_345, 50, 1_999));
    p.owner("second", &cash_day(None, "2025-04-29", 100, 0, 0));
    let id = p.core().cash_days.first().map_or(0, |d| d.id);
    p.owner("edit", &cash_day(Some(id), "2025-04-28", 1, 2, 3));
    p.owner("delete", &Intent::DeleteCashDay { id });
    p.owner("unknown", &cash_day(Some(999), "2025-04-30", 1, 0, 0));
    p.finish();
}

/// L10: repeated-product FIFO layers at different costs and dates, a bill spanning layers,
/// edits up and down, cancel and restore, a count down, and a crate repeating a product, its
/// bills edited, cancelled and restored.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn l10_crate_fifo() {
    // A Lime piece is half a packet under these checkout terms.
    let Some(mut p) = Pair::new_with("l10", |shop| {
        shop.set_checkout_product(
            alm_core::ProductId::new(LIME),
            alm_core::confirmation::ProductTerms {
                pack: std::num::NonZeroU32::new(2).unwrap(),
                piece_price: alm_core::Money::from_minor_units(6_100),
                case_price: alm_core::Money::from_minor_units(12_050),
            },
        )
        .unwrap();
    }) else {
        return;
    };
    let po = created(p.owner(
        "po",
        &purchase(
            "Synthetic Depot",
            "2025-02-01",
            &[("Synthetic Lime", Some(LIME), 10, 6_500)],
        ),
    ));
    let core = p.core();
    p.owner(
        "receive dated",
        &receive(&core, po, Some("2025-02-02"), "2025-02-03", &[(4, 0)]),
    );
    let core = p.core();
    p.owner(
        "receive backdated",
        &receive(&core, po, Some("2025-02-01"), "2025-02-03", &[(6, 6_800)]),
    );
    let core = p.core();
    let bill = Bill {
        draft: 1,
        to: For::Customer(CUSTOMER),
        lines: &[(LIME, 55)],
        date: "2025-02-05",
        paid: 10_000,
        loading: 0,
    };
    p.owner("sale across layers", &sale(&core, &bill));
    p.owner(
        "edit down",
        &Intent::EditSale {
            draft: alm_core::DraftId::new(1),
            lines: vec![(52, 12_050)],
        },
    );
    p.owner(
        "edit up",
        &Intent::EditSale {
            draft: alm_core::DraftId::new(1),
            lines: vec![(58, 12_050)],
        },
    );
    p.owner(
        "cancel",
        &Intent::CancelSale {
            draft: alm_core::DraftId::new(1),
            reason: None,
        },
    );
    p.owner(
        "restore",
        &Intent::RestoreSale {
            draft: alm_core::DraftId::new(1),
        },
    );
    let core = p.core();
    let lime = on_hand(&core, LIME);
    p.owner(
        "count down",
        &count(&core, LIME, lime - 1, Some(1), "2025-02-06"),
    );
    p.owner(
        "repeated crate",
        &crate_terms(
            None,
            "Lime Twins",
            30_000,
            &[(LIME, 1, false), (LIME, 2, true)],
        ),
    );
    // L10 crate FIFO: a crate repeating a product takes from its lots once per component,
    // across a fresh dated layer at another cost.
    let po = created(p.owner(
        "po for crates",
        &purchase(
            "Synthetic Depot",
            "2025-02-06",
            &[("Synthetic Lime", Some(LIME), 20, 6_600)],
        ),
    ));
    let core = p.core();
    p.owner(
        "receive for crates",
        &receive(&core, po, Some("2025-02-06"), "2025-02-06", &[(20, 0)]),
    );
    let twins = [(LIME, 1, false), (LIME, 2, true)];
    let template = p.core().crates.last().map(|c| c.id).unwrap();
    p.owner(
        "crate sale stale",
        &crate_sale(7, template, 3, CUSTOMER, 0, 31_000, &twins),
    );
    // DEC-040, DEC-044: any amount paid is taken, one below zero too.
    let paid = crate_sale(703, template, 1, CUSTOMER, -1, 30_000, &twins);
    assert!(p.owner("crate sale paid below zero", &paid).is_some());
    let gone = Intent::CancelSale {
        draft: alm_core::DraftId::new(703),
        reason: None,
    };
    assert!(p.owner("and cancelled", &gone).is_some());
    p.owner(
        "crate sale typed customer",
        &crate_sale(7, template, 1, ("walk-in", "Walk In"), 0, 30_000, &twins),
    );
    // DEC-041: 500 crates beyond the stock post in both, and their cancel gives back every piece.
    assert!(
        p.owner(
            "crate sale beyond stock",
            &crate_sale(701, template, 500, CUSTOMER, 0, 30_000, &twins),
        )
        .is_some()
    );
    assert!(
        p.owner(
            "crate sale beyond stock cancelled",
            &Intent::CancelSale {
                draft: alm_core::DraftId::new(701),
                reason: None,
            },
        )
        .is_some()
    );
    let sold = p.owner(
        "crate sale",
        &crate_sale(7, template, 3, CUSTOMER, 20_000, 30_000, &twins),
    );
    assert!(
        matches!(sold, Some(Outcome::Sale(r)) if r.quantity == 6),
        "{sold:?}"
    );
    p.owner(
        "crate sale again",
        &crate_sale(7, template, 3, CUSTOMER, 20_000, 30_000, &twins),
    );
    p.owner(
        "crate sale twice",
        &crate_sale(8, template, 2, MARKET, 0, 30_000, &twins),
    );
    // Crate bills are edited (crates and rate), cancelled and restored like any bill.
    let edit = |crates: u32, rate: i64| Intent::EditSale {
        draft: alm_core::DraftId::new(7),
        lines: vec![(crates, rate)],
    };
    assert!(p.owner("crate edit up", &edit(4, 31_000)).is_some());
    assert!(p.owner("crate edit down", &edit(2, 29_500)).is_some());
    // DEC-040: the extra paid stays as the customer's advance.
    assert!(p.owner("crate edit below paid", &edit(1, 100)).is_some());
    // DEC-041: an edit beyond the stock saves in both, and editing back returns the pieces.
    assert!(
        p.owner("crate edit beyond stock", &edit(500, 30_000))
            .is_some()
    );
    assert!(p.owner("crate edit back", &edit(1, 100)).is_some());
    p.owner(
        "crate edit two lines",
        &Intent::EditSale {
            draft: alm_core::DraftId::new(7),
            lines: vec![(1, 30_000), (1, 30_000)],
        },
    );
    assert!(
        p.owner(
            "crate cancel",
            &Intent::CancelSale {
                draft: alm_core::DraftId::new(7),
                reason: None,
            }
        )
        .is_some()
    );
    p.owner("crate edit cancelled", &edit(3, 30_000));
    assert!(
        p.owner(
            "crate restore",
            &Intent::RestoreSale {
                draft: alm_core::DraftId::new(7)
            }
        )
        .is_some()
    );
    // An unpaid crate bill is cancelled and restored like any other.
    assert!(
        p.owner(
            "crate cancel unpaid",
            &Intent::CancelSale {
                draft: alm_core::DraftId::new(8),
                reason: None,
            }
        )
        .is_some()
    );
    assert!(
        p.owner(
            "crate restore unpaid",
            &Intent::RestoreSale {
                draft: alm_core::DraftId::new(8)
            }
        )
        .is_some()
    );
    p.owner(
        "receipt after crate",
        &receipt(CUSTOMER.0, "2025-02-08", 5_000, false),
    );
    let solo = created(p.owner(
        "case crate",
        &crate_terms(None, "Soda Case", 9_000, &[(SODA, 1, false)]),
    ));
    let sold = p.owner(
        "case crate sale",
        &crate_sale(9, solo, 2, MARKET, 9_000, 9_000, &[(SODA, 1, false)]),
    );
    assert!(matches!(sold, Some(Outcome::Sale(_))), "{sold:?}");
    let core = p.core();
    assert_eq!(core.sales_unsupported, None);
    let twins = |cancelled: bool| {
        core.sales
            .iter()
            .filter(|s| s.items == ["Lime Twins"] && s.cancelled == cancelled)
            .count()
    };
    assert_eq!(
        (twins(false), twins(true)),
        (2, 2),
        "bills 7 and 8; 701 and 703 cancelled"
    );
    p.finish();
}

/// L10-style mixed bills (OPEN-013): ordinary lines beside crate rows on one bill, a crate
/// repeating a product that is also an ordinary line (each component its own FIFO demand after
/// the lines, OPEN-010), across a fresh dated layer at another cost; the rejections; edits of
/// lines and crates up and down; cancel, edit while cancelled, restore; a loading charge.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn l10_mixed_bills() {
    // A Lime piece is half a packet under these checkout terms.
    let Some(mut p) = Pair::new_with("l10_mixed", |shop| {
        shop.set_checkout_product(
            alm_core::ProductId::new(LIME),
            alm_core::confirmation::ProductTerms {
                pack: std::num::NonZeroU32::new(2).unwrap(),
                piece_price: alm_core::Money::from_minor_units(6_100),
                case_price: alm_core::Money::from_minor_units(12_050),
            },
        )
        .unwrap();
    }) else {
        return;
    };
    p.owner(
        "twins template",
        &crate_terms(
            None,
            "Lime Twins",
            30_000,
            &[(LIME, 1, false), (LIME, 2, true)],
        ),
    );
    p.owner(
        "soda template",
        &crate_terms(None, "Soda Case", 9_000, &[(SODA, 1, false)]),
    );
    let po = created(p.owner(
        "po for mixed",
        &purchase(
            "Synthetic Depot",
            "2025-02-06",
            &[("Synthetic Lime", Some(LIME), 20, 6_600)],
        ),
    ));
    let core = p.core();
    p.owner(
        "receive for mixed",
        &receive(&core, po, Some("2025-02-06"), "2025-02-06", &[(20, 0)]),
    );
    let twins: &[(u64, u32, bool)] = &[(LIME, 1, false), (LIME, 2, true)];
    let soda: &[(u64, u32, bool)] = &[(SODA, 1, false)];
    let core = p.core();
    let bill = |draft: u64, lines: &'static [(u64, u32)], paid: i64, loading: i64| Bill {
        draft,
        to: For::Customer(CUSTOMER),
        lines,
        date: "2025-02-07",
        paid,
        loading,
    };
    let lime_twins = (Some("Lime Twins"), 30_000, 3, twins);
    p.owner(
        "mixed unpriced crate",
        &mixed_sale(&core, &bill(11, &[(LIME, 2)], 0, 0), &[(None, 0, 1, twins)]),
    );
    p.owner(
        "mixed typed customer",
        &mixed_sale(
            &core,
            &Bill {
                to: For::Typed("Walk In"),
                ..bill(11, &[(LIME, 2)], 0, 0)
            },
            &[lime_twins],
        ),
    );
    // DEC-040, DEC-044: any amount paid is taken, one below zero too.
    let paid = mixed_sale(&core, &bill(703, &[(LIME, 2)], -1, 0), &[lime_twins]);
    assert!(p.owner("mixed paid below zero", &paid).is_some());
    let gone = Intent::CancelSale {
        draft: alm_core::DraftId::new(703),
        reason: None,
    };
    assert!(p.owner("and cancelled", &gone).is_some());
    // DEC-041: a mixed bill beyond the stock posts in both; its cancel gives back every piece.
    assert!(
        p.owner(
            "mixed beyond stock",
            &mixed_sale(
                &core,
                &bill(702, &[(LIME, 2)], 0, 0),
                &[(Some("Lime Twins"), 30_000, 500, twins)],
            ),
        )
        .is_some()
    );
    assert!(
        p.owner(
            "mixed beyond stock cancelled",
            &Intent::CancelSale {
                draft: alm_core::DraftId::new(702),
                reason: None,
            },
        )
        .is_some()
    );
    assert!(
        p.owner(
            "mixed loose piece",
            &mixed_sale(
                &core,
                &bill(13, &[(LIME, 2)], 0, 0),
                &[(Some("Odd"), 1_000, 1, &[(LIME, 1, true)])],
            ),
        )
        .is_some()
    );
    let sold = p.owner(
        "mixed sale",
        &mixed_sale(&core, &bill(11, &[(LIME, 2)], 20_000, 0), &[lime_twins]),
    );
    assert!(
        matches!(sold, Some(Outcome::Sale(r)) if r.quantity == 8),
        "{sold:?}"
    );
    p.owner(
        "mixed sale again",
        &mixed_sale(&core, &bill(11, &[(LIME, 2)], 20_000, 0), &[lime_twins]),
    );
    let sold = p.owner(
        "two lines two crates with loading",
        &mixed_sale(
            &core,
            &bill(12, &[(SODA, 1), (LIME, 1)], 5_000, 150),
            &[
                (Some("Soda Case"), 9_000, 2, soda),
                (Some("Lime Twins"), 30_000, 1, twins),
            ],
        ),
    );
    assert!(matches!(sold, Some(Outcome::Sale(_))), "{sold:?}");
    let price = |core: &alm_core::projection::ProjectionSnapshot, id: u64| {
        core.products
            .iter()
            .find(|x| x.id == id)
            .unwrap()
            .sell
            .minor_units()
    };
    let lime = price(&p.core(), LIME);
    let edit = |line: u32, crates: u32, rate: i64| Intent::EditSale {
        draft: alm_core::DraftId::new(11),
        lines: vec![(line, lime), (crates, rate)],
    };
    assert!(p.owner("mixed edit up", &edit(3, 4, 31_000)).is_some());
    assert!(p.owner("mixed edit down", &edit(1, 2, 29_500)).is_some());
    // DEC-040: the extra paid stays as the customer's advance.
    assert!(p.owner("mixed edit below paid", &edit(1, 1, 100)).is_some());
    // DEC-041: an edit beyond the stock saves in both, and editing back returns the pieces.
    assert!(
        p.owner("mixed edit beyond stock", &edit(1, 500, 30_000))
            .is_some()
    );
    assert!(p.owner("mixed edit back", &edit(1, 1, 100)).is_some());
    p.owner(
        "mixed edit one entry",
        &Intent::EditSale {
            draft: alm_core::DraftId::new(11),
            lines: vec![(1, lime)],
        },
    );
    assert!(
        p.owner(
            "mixed cancel",
            &Intent::CancelSale {
                draft: alm_core::DraftId::new(11),
                reason: None,
            }
        )
        .is_some()
    );
    p.owner("mixed edit cancelled", &edit(2, 2, 30_000));
    assert!(
        p.owner(
            "mixed restore",
            &Intent::RestoreSale {
                draft: alm_core::DraftId::new(11)
            }
        )
        .is_some()
    );
    p.owner(
        "receipt after mixed",
        &receipt(CUSTOMER.0, "2025-02-08", 5_000, false),
    );
    let core = p.core();
    assert_eq!(core.sales_unsupported, None);
    assert!(core.sales.iter().any(|s| s.items
        == [
            "Synthetic Soda",
            "Synthetic Lime",
            "Soda Case",
            "Lime Twins"
        ]));
    p.finish();
}

/// Crates holding Piece components of products without checkout terms (`linePackets`:
/// `packetQty || 1`): a crate sale, a mixed bill with loading, edits up and down, cancel and
/// restore, and a piece demand beside a case demand of the same product.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn piece_crates_without_pack_terms() {
    let Some(mut p) = Pair::new("piece_crates") else {
        return;
    };
    let pieces: &[(u64, u32, bool)] = &[(LIME, 3, true), (SODA, 1, false)];
    let template = created(p.owner(
        "piece template",
        &crate_terms(None, "Piece Mix", 25_000, pieces),
    ));
    p.owner(
        "piece crate sale",
        &crate_sale(21, template, 2, CUSTOMER, 10_000, 25_000, pieces),
    );
    for (step, intent) in [
        (
            "piece crate cancel",
            Intent::CancelSale {
                draft: alm_core::DraftId::new(21),
                reason: None,
            },
        ),
        (
            "piece crate restore",
            Intent::RestoreSale {
                draft: alm_core::DraftId::new(21),
            },
        ),
    ] {
        assert!(p.owner(step, &intent).is_some(), "{step}");
    }
    let core = p.core();
    let bill = Bill {
        draft: 22,
        to: For::Customer(CUSTOMER),
        lines: &[(LIME, 1)],
        date: "2025-02-07",
        paid: 5_000,
        loading: 250,
    };
    let sold = p.owner(
        "mixed piece bill",
        &mixed_sale(&core, &bill, &[(Some("Piece Mix"), 25_000, 2, pieces)]),
    );
    assert!(
        matches!(sold, Some(Outcome::Sale(r)) if r.quantity == 1 + 2 * 4),
        "{sold:?}"
    );
    let lime = core
        .products
        .iter()
        .find(|x| x.id == LIME)
        .unwrap()
        .sell
        .minor_units();
    let edit = |line: u32, crates: u32, rate: i64| Intent::EditSale {
        draft: alm_core::DraftId::new(22),
        lines: vec![(line, lime), (crates, rate)],
    };
    assert!(p.owner("piece edit up", &edit(2, 3, 26_000)).is_some());
    assert!(p.owner("piece edit down", &edit(1, 1, 24_000)).is_some());
    for (step, intent) in [
        (
            "piece cancel",
            Intent::CancelSale {
                draft: alm_core::DraftId::new(22),
                reason: None,
            },
        ),
        (
            "piece restore",
            Intent::RestoreSale {
                draft: alm_core::DraftId::new(22),
            },
        ),
    ] {
        assert!(p.owner(step, &intent).is_some(), "{step}");
    }
    p.finish();
}

/// Bills of crate rows only (HTML `saveBill` whose lines are all crates): two and three crate
/// rows with no item line, with and without loading, rows beyond the stock (DEC-041), edits up
/// and down, a refused edit below the amount paid, cancel and restore of the bill moved last.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn crate_only_bills() {
    let Some(mut p) = Pair::new("crate_only") else {
        return;
    };
    let case: &[(u64, u32, bool)] = &[(LIME, 2, false), (SODA, 1, false)];
    let soda: &[(u64, u32, bool)] = &[(SODA, 1, false)];
    let pieces: &[(u64, u32, bool)] = &[(LIME, 3, true)];
    for (name, price, components) in [
        ("Case Pair", 30_000, case),
        ("Soda Case", 9_000, soda),
        ("Lime Pieces", 12_000, pieces),
    ] {
        created(p.owner(name, &crate_terms(None, name, price, components)));
    }
    let core = p.core();
    let bill = |draft: u64, paid: i64, loading: i64| Bill {
        draft,
        to: For::Customer(CUSTOMER),
        lines: &[],
        date: "2025-02-07",
        paid,
        loading,
    };
    let sold = p.owner(
        "two crate rows",
        &mixed_sale(
            &core,
            &bill(31, 10_000, 0),
            &[
                (Some("Case Pair"), 30_000, 2, case),
                (Some("Soda Case"), 9_000, 1, soda),
            ],
        ),
    );
    assert!(
        matches!(sold, Some(Outcome::Sale(r)) if r.quantity == 7 && r.total.minor_units() == 69_000),
        "{sold:?}"
    );
    let sold = p.owner(
        "three crate rows with loading",
        &mixed_sale(
            &core,
            &bill(32, 0, 125),
            &[
                (Some("Lime Pieces"), 12_000, 1, pieces),
                (Some("Case Pair"), 30_000, 1, case),
                (Some("Soda Case"), 9_000, 2, soda),
            ],
        ),
    );
    assert!(
        matches!(sold, Some(Outcome::Sale(r)) if r.quantity == 8),
        "{sold:?}"
    );
    // DEC-041: crate rows beyond the stock post in both; their cancel gives back every piece.
    assert!(
        p.owner(
            "crate rows beyond stock",
            &mixed_sale(
                &core,
                &bill(33, 0, 0),
                &[
                    (Some("Case Pair"), 30_000, 1, case),
                    (Some("Soda Case"), 9_000, 9_000, soda),
                ],
            ),
        )
        .is_some()
    );
    assert!(
        p.owner(
            "crate rows beyond stock cancelled",
            &Intent::CancelSale {
                draft: alm_core::DraftId::new(33),
                reason: None,
            },
        )
        .is_some()
    );
    let edit = |a: u32, b: u32, rate: i64| Intent::EditSale {
        draft: alm_core::DraftId::new(31),
        lines: vec![(a, rate), (b, 9_000)],
    };
    assert!(p.owner("crate rows edit up", &edit(3, 2, 31_000)).is_some());
    assert!(
        p.owner("crate rows edit down", &edit(1, 1, 29_000))
            .is_some()
    );
    // DEC-040: the extra paid stays as the customer's advance.
    assert!(
        p.owner("crate rows edit below paid", &edit(1, 1, 0))
            .is_some()
    );
    for (step, intent) in [
        (
            "crate rows cancel",
            Intent::CancelSale {
                draft: alm_core::DraftId::new(31),
                reason: None,
            },
        ),
        (
            "crate rows restore",
            Intent::RestoreSale {
                draft: alm_core::DraftId::new(31),
            },
        ),
    ] {
        assert!(p.owner(step, &intent).is_some(), "{step}");
    }
    p.owner(
        "receipt after crate rows",
        &receipt(CUSTOMER.0, "2025-02-08", 4_000, false),
    );
    p.finish();
}

/// Partial PO: two lines received in parts with a backdated date and a kept rate, a stale
/// receipt, an over-receipt, close remaining and a receipt after closing.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn partial_po() {
    let Some(mut p) = Pair::new("partial_po") else {
        return;
    };
    let po = created(p.owner(
        "po",
        &purchase(
            "Synthetic Wholesale",
            "2025-03-01",
            &[
                ("Synthetic Lime", Some(LIME), 12, 6_900),
                ("Synthetic Soda", Some(SODA), 9, 3_700),
            ],
        ),
    ));
    let core = p.core();
    p.owner(
        "receive backdated",
        &receive(
            &core,
            po,
            Some("2025-02-27"),
            "2025-03-02",
            &[(8, 0), (5, 3_650)],
        ),
    );
    p.owner(
        "stale",
        &Intent::ReceivePurchaseOrder {
            po,
            date: None,
            today: differential::script::day("2025-03-02"),
            lines: vec![(1.into(), alm_core::Money::from_minor_units(0)); 2],
            remaining: vec![12.into(), 9.into()],
        },
    );
    let core = p.core();
    p.owner(
        "over-receive",
        &receive(&core, po, None, "2025-03-03", &[(10, 0), (0, 0)]),
    );
    let core = p.core();
    p.owner(
        "close",
        &Intent::ClosePurchaseOrder {
            po,
            remaining: differential::script::remaining(&core, po),
        },
    );
    let core = p.core();
    p.owner(
        "after close",
        &receive(&core, po, None, "2025-03-04", &[(1, 0), (1, 0)]),
    );
    p.finish();
}

/// Pcs/Packet (DEC-035): loose pieces of a pack of six, refused and allowed changes, a first declaration.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn pcs_per_packet() {
    const SIX: u64 = 9;
    let Some(mut p) = Pair::new("pcs_per_packet") else {
        return;
    };
    let item = "Synthetic Six Pack";
    p.owner("new pack 6", &product_pack(SIX, true, item, 6_000, 6));
    let po = created(p.owner(
        "po",
        &purchase(
            "Synthetic Wholesale",
            "2025-03-01",
            &[(item, Some(SIX), 5, 3_000)],
        ),
    ));
    let core = p.core();
    p.owner(
        "receive",
        &receive(&core, po, None, "2025-03-01", &[(5, 3_000)]),
    );
    let loose = [(SIX, 4, true)];
    let template = created(p.owner(
        "loose crate",
        &crate_terms(None, "Loose Four", 4_000, &loose),
    ));
    p.owner(
        "loose sale",
        &crate_sale(31, template, 1, CUSTOMER, 0, 4_000, &loose),
    );
    assert!(
        p.owner(
            "pack 12 with pieces on hand",
            &product_pack(SIX, false, item, 6_000, 12)
        )
        .is_none()
    );
    let core = p.core();
    p.owner("count to zero", &count(&core, SIX, 0, None, "2025-03-02"));
    p.owner(
        "pack 12 at zero",
        &product_pack(SIX, false, item, 6_600, 12),
    );
    let po = created(p.owner(
        "po twelve",
        &purchase(
            "Synthetic Wholesale",
            "2025-03-03",
            &[(item, Some(SIX), 2, 3_000)],
        ),
    ));
    let core = p.core();
    p.owner(
        "receive twelve",
        &receive(&core, po, None, "2025-03-03", &[(2, 3_000)]),
    );
    p.owner(
        "first declaration with stock",
        &product_pack(LIME, false, "Synthetic Lime", 12_050, 6),
    );
    p.finish();
}

/// Standalone GST bills: numbers, save, cancel, delete (frees the top number) and import.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn gst_bills() {
    let Some(mut p) = Pair::new("gst") else {
        return;
    };
    let first = p.gst_number("allocate", 50).unwrap();
    p.owner(
        "save",
        &Intent::SaveGstBill {
            bill: conformance::gst_bill(50, first, "GST Buyer"),
        },
    );
    let second = p.gst_number("allocate second", 51).unwrap();
    p.owner(
        "save second",
        &Intent::SaveGstBill {
            bill: conformance::gst_bill(51, second, "GST Buyer Two"),
        },
    );
    p.owner("cancel", &Intent::CancelGstBill { id: 50 });
    p.owner("delete top", &Intent::DeleteGstBill { id: 51 });
    p.gst_number("reuse freed", 52);
    p.owner(
        "import",
        &Intent::ImportGstBill {
            bill: Some(conformance::gst_bill(70, 70, "Moved Buyer")),
            deleted: Some(71),
        },
    );
    let paise = p.gst_number("allocate paise", 53).unwrap();
    p.owner(
        "save a total with paise",
        &Intent::SaveGstBill {
            bill: conformance::gst_bill_priced(53, paise, "Paise Buyer", 10_550),
        },
    );
    p.finish();
}

/// Legacy import: both synthetic files, the same file again under a new request, a file that
/// changed one record (quarantined, no duplicate); the manifests, records and quarantine are
/// identical, and so is the reconciliation report computed from each authority's rows.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn legacy_import_original_backups() {
    use alm_core::legacy::{LegacyBackup, live_numbers, reconcile};
    let Some(mut p) = Pair::new("legacy") else {
        return;
    };
    let a = LegacyBackup::parse_for_import(conformance::LEGACY_A).unwrap();
    let b = LegacyBackup::parse_for_import(conformance::LEGACY_B).unwrap();
    let edited_text = String::from_utf8(conformance::LEGACY_A.to_vec())
        .unwrap()
        .replace("\"amount\": 91,", "\"amount\": 92,");
    let edited = LegacyBackup::parse_for_import(edited_text.as_bytes()).unwrap();
    let import_a = conformance::legacy_plan(conformance::LEGACY_A);
    let (_, mut altered) = alm_core::legacy::import::plan_file(conformance::LEGACY_A).unwrap();
    altered.quarantine[0].reason = "Different reason".into();
    assert!(
        p.owner(
            "refuse changed quarantine",
            &Intent::ImportLegacy(Box::new(altered))
        )
        .is_none()
    );
    assert!(p.core().owner.unwrap().book.legacy.manifests.is_empty());
    assert!(p.sql_book().legacy.manifests.is_empty());
    assert_eq!(created(p.owner("import a", &import_a)), 1);
    assert_eq!(created(p.owner("import a again", &import_a)), 1);
    assert_eq!(
        created(p.owner(
            "import edited a",
            &conformance::legacy_plan(edited_text.as_bytes())
        )),
        2
    );
    assert_eq!(
        created(p.owner("import b", &conformance::legacy_plan(conformance::LEGACY_B))),
        3
    );
    let core = p.core().owner.unwrap().book;
    let sql = p.sql_book();
    assert_eq!(
        core.legacy.manifests[0].count(alm_core::legacy::import::EntryStatus::Quarantined),
        4
    );
    assert_eq!(
        core.legacy.manifests[2].count(alm_core::legacy::import::EntryStatus::Quarantined),
        3,
        "B has two source quarantines and a meta conflict with previously imported A"
    );
    for (backup, id) in [(&a, 1), (&edited, 2), (&b, 3)] {
        let from_core = reconcile(backup, &core.legacy, id, live_numbers(&core)).unwrap();
        let from_sql = reconcile(backup, &sql.legacy, id, live_numbers(&sql)).unwrap();
        assert_eq!(from_core, from_sql, "manifest {id}");
    }
    // Quarantine decisions: refusals first, then one kept excluded and one corrected import.
    {
        use alm_core::legacy::resolve::{Decision, QuarantineDecision, map_corrected};
        let book = p.core().owner.unwrap().book.legacy;
        let manifest = book.manifests.iter().find(|m| m.id == 1).unwrap().clone();
        let decide = |legacy: &str, decision, body, reason: &str| {
            let entry = manifest
                .entries
                .iter()
                .position(|e| e.legacy_id == legacy)
                .unwrap();
            Intent::ResolveLegacyQuarantine(Box::new(QuarantineDecision {
                manifest: 1,
                entry: entry as u64,
                kind: manifest.entries[entry].kind.clone(),
                legacy_id: legacy.into(),
                decision,
                body,
                reason: reason.into(),
            }))
        };
        let raw: serde_json::Value = serde_json::from_slice(conformance::LEGACY_A).unwrap();
        let mut pay_4 = raw["payments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == "pay_4")
            .unwrap()
            .clone();
        pay_4["amount"] = serde_json::json!(10.01);
        let corrected = map_corrected("payment", &pay_4, &book).unwrap();
        let b_7 = raw["sales"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == "b_7")
            .unwrap();
        let sale = map_corrected("sale", b_7, &book).unwrap();
        assert!(
            p.owner(
                "resolve no reason",
                &decide("pay_9", Decision::KeepExcluded, None, " "),
            )
            .is_none()
        );
        assert!(
            p.owner(
                "resolve not quarantined",
                &decide("pay_1", Decision::KeepExcluded, None, "x"),
            )
            .is_none()
        );
        assert!(
            p.owner(
                "resolve body with exclude",
                &decide(
                    "pay_9",
                    Decision::KeepExcluded,
                    Some(corrected.clone()),
                    "x",
                ),
            )
            .is_none()
        );
        assert!(
            p.owner(
                "resolve unresolved reference",
                &decide("b_7", Decision::ImportCorrected, Some(sale), "x"),
            )
            .is_none()
        );
        assert!(
            p.owner(
                "resolve exclude",
                &decide("pay_9", Decision::KeepExcluded, None, "deleted in the shop"),
            )
            .is_some()
        );
        assert!(
            p.owner(
                "resolve twice",
                &decide("pay_9", Decision::KeepExcluded, None, "again"),
            )
            .is_none()
        );
        assert!(
            p.owner(
                "resolve corrected",
                &decide(
                    "pay_4",
                    Decision::ImportCorrected,
                    Some(corrected),
                    "rounded to paise",
                ),
            )
            .is_some()
        );
        assert_eq!(p.core().owner.unwrap().book.legacy.resolutions.len(), 2);
    }
    p.finish();
}

#[test]
#[ignore = "requires local ALM_PG_URL"]
fn legacy_schema3_import() {
    let Some(mut p) = Pair::new("legacy_schema3") else {
        return;
    };
    let intent = conformance::legacy_plan(conformance::LEGACY_SCHEMA3);
    assert_eq!(created(p.owner("import", &intent)), 1);
    assert_eq!(created(p.owner("import again", &intent)), 1);
    let core = p.core().owner.unwrap().book.legacy;
    assert_eq!(
        core.manifests[0].count(alm_core::legacy::import::EntryStatus::Quarantined),
        4
    );
    p.finish();
}

/// Two devices of one account each post their draft 1 beside the earlier bare draft 1: three
/// bills with three invoices; cancelling, editing and restoring one device's bill touches only
/// that bill; a second post of a device's draft 1 is refused as already posted.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn two_devices_first_drafts() {
    let Some(mut p) = Pair::new("two_devices_first_drafts") else {
        return;
    };
    let core = p.core();
    let bill = Bill {
        draft: 1,
        to: For::Customer(CUSTOMER),
        lines: &[(LIME, 2)],
        date: "2025-04-30",
        paid: 5_000,
        loading: 0,
    };
    let (a, b) = (
        alm_sync::request_prefix("diff-shop", "dev-00000000000000a1"),
        alm_sync::request_prefix("diff-shop", "dev-00000000000000b2"),
    );
    let id = |origin: &str| alm_core::DraftId::scoped(origin, 1).unwrap();
    p.owner("bare draft 1", &sale(&core, &bill));
    p.owner("device A draft 1", &on_device(sale(&core, &bill), &a));
    p.owner(
        "device B draft 1",
        &on_device(
            sale(
                &core,
                &Bill {
                    draft: 1,
                    to: For::Customer(CUSTOMER),
                    lines: &[(SODA, 1)],
                    date: "2025-04-30",
                    paid: 5_000,
                    loading: 0,
                },
            ),
            &b,
        ),
    );
    p.owner("device B draft 1 again", &on_device(sale(&core, &bill), &b));
    p.owner(
        "cancel device A",
        &Intent::CancelSale {
            draft: id(&a),
            reason: None,
        },
    );
    p.owner(
        "edit device B",
        &Intent::EditSale {
            draft: id(&b),
            lines: vec![(3, 4_000)],
        },
    );
    p.owner("restore device A", &Intent::RestoreSale { draft: id(&a) });
    p.owner(
        "cancel bare",
        &Intent::CancelSale {
            draft: alm_core::DraftId::new(1),
            reason: None,
        },
    );
    let sales = p.core().sales;
    assert_eq!(sales.len(), 3);
    let invoices: std::collections::BTreeSet<_> = sales.iter().map(|s| s.invoice).collect();
    assert_eq!(invoices.len(), 3, "{sales:?}");
    p.finish();
}

/// DEC-034: a Manager posts an item bill and a mixed bill, records a payment, edits and cancels
/// a bill and saves a crate template, godown row and stock count; restoring a bill and stale or
/// Owner-only commands are refused alike. Both authorities log the Manager's account.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn manager_posts_edits_and_cancels() {
    let Some(mut p) = Pair::new("manager") else {
        return;
    };
    let manager = |p: &mut Pair, step: &str, intent: &Intent| p.run(Role::Manager, step, intent);
    manager(
        &mut p,
        "crate template",
        &crate_terms(None, "Soda Case", 9_000, &[(SODA, 1, false)]),
    );
    let core = p.core();
    let bill = |draft: u64, lines: &'static [(u64, u32)], paid: i64| Bill {
        draft,
        to: For::Customer(CUSTOMER),
        lines,
        date: "2025-04-30",
        paid,
        loading: 150,
    };
    manager(&mut p, "post", &sale(&core, &bill(31, &[(LIME, 2)], 5_000)));
    let soda: &[(u64, u32, bool)] = &[(SODA, 1, false)];
    manager(
        &mut p,
        "post mixed",
        &mixed_sale(
            &core,
            &bill(32, &[(LIME, 1)], 2_000),
            &[(Some("Soda Case"), 9_000, 2, soda)],
        ),
    );
    let mut stale = sale(&core, &bill(33, &[(LIME, 1)], 0));
    if let Intent::PostSale(sale) = &mut stale {
        sale.prices[0] = alm_core::Money::from_minor_units(1);
    }
    manager(&mut p, "stale price", &stale);
    manager(
        &mut p,
        "payment",
        &receipt(CUSTOMER.0, "2025-05-02", 3_050, false),
    );
    let contact = |id: Option<&str>, name: &str, mobile: &str| {
        Intent::SaveCustomer(alm_core::confirmation::owner_billing::CustomerContact {
            id: id.map(str::to_owned),
            name: name.into(),
            mobile: mobile.into(),
            addr1: " 3 Synthetic Road ".into(),
            addr2: String::new(),
            ..Default::default()
        })
    };
    manager(
        &mut p,
        "add customer",
        &contact(None, " Synthetic Corner ", "90000 00009"),
    );
    manager(
        &mut p,
        "same name refused",
        &contact(None, "synthetic CORNER", ""),
    );
    manager(&mut p, "blank name refused", &contact(None, "  ", ""));
    manager(
        &mut p,
        "edit contact",
        &contact(Some("cust-1"), "Synthetic Corner", "90000 00010"),
    );
    manager(
        &mut p,
        "unknown customer",
        &contact(Some("cust-9"), "x", ""),
    );
    manager(
        &mut p,
        "pay the new customer",
        &receipt("cust-1", "2025-05-02", 500, true),
    );
    let corner = p
        .core()
        .customers
        .into_iter()
        .find(|c| c.id == "cust-1")
        .expect("the added customer");
    assert_eq!(
        (
            corner.name.as_str(),
            corner.mobile.as_str(),
            corner.addr1.as_str()
        ),
        ("Synthetic Corner", "90000 00010", "3 Synthetic Road")
    );
    assert_eq!(corner.balance, alm_core::Money::from_minor_units(-500));
    manager(
        &mut p,
        "edit",
        &Intent::EditSale {
            draft: alm_core::DraftId::new(31),
            lines: vec![(3, 12_050)],
        },
    );
    manager(
        &mut p,
        "cancel",
        &Intent::CancelSale {
            draft: alm_core::DraftId::new(31),
            reason: None,
        },
    );
    manager(
        &mut p,
        "restore refused",
        &Intent::RestoreSale {
            draft: alm_core::DraftId::new(31),
        },
    );
    p.owner(
        "owner restores",
        &Intent::RestoreSale {
            draft: alm_core::DraftId::new(31),
        },
    );
    manager(
        &mut p,
        "godown",
        &Intent::SaveGodown {
            item: "Synthetic Soda".into(),
            cases: "4".into(),
            note: String::new(),
        },
    );
    let po = created(p.owner(
        "po",
        &purchase(
            "Synthetic Depot",
            "2025-04-30",
            &[("Synthetic Soda", Some(SODA), 10, 3_610)],
        ),
    ));
    let receive_goods = |quantity: u32, remaining: u32| Intent::ReceiveGoods {
        po,
        date: Some(alm_core::BillDate::new(2025, 5, 1).unwrap()),
        today: alm_core::BillDate::new(2025, 5, 1).unwrap(),
        lines: vec![quantity.into()],
        remaining: vec![remaining.into()],
    };
    manager(&mut p, "receive quantities", &receive_goods(4, 10));
    manager(&mut p, "receive stale", &receive_goods(1, 10));
    manager(
        &mut p,
        "receive at a rate refused",
        &Intent::ReceivePurchaseOrder {
            po,
            date: None,
            today: alm_core::BillDate::new(2025, 5, 1).unwrap(),
            lines: vec![(1.into(), alm_core::Money::from_minor_units(1))],
            remaining: vec![6.into()],
        },
    );
    manager(
        &mut p,
        "close refused",
        &Intent::ClosePurchaseOrder {
            po,
            remaining: vec![6.into()],
        },
    );
    let core = p.core();
    manager(
        &mut p,
        "count",
        &count(&core, SODA, on_hand(&core, SODA) - 1, None, "2025-05-02"),
    );
    manager(
        &mut p,
        "opening refused",
        &Intent::SaveOpening {
            customer: CUSTOMER.0.into(),
            amount: Some(alm_core::Money::from_minor_units(100)),
            date: None,
        },
    );
    let accounts: Vec<(String, String)> = p
        .core()
        .owner
        .unwrap()
        .book
        .activity
        .iter()
        .map(|a| (a.kind.clone(), a.account.clone()))
        .collect();
    for kind in [
        "bill-save",
        "payment",
        "bill-edit",
        "bill-cancel",
        "crate-save",
        "adjust",
    ] {
        assert!(
            accounts
                .iter()
                .any(|(k, account)| k == kind && account == "diff-manager"),
            "{kind}: {accounts:?}"
        );
    }
    assert!(
        accounts
            .iter()
            .any(|(k, account)| k == "bill-restore" && account == "diff-owner")
    );
    p.finish();
}

/// Walk-in cash sales ("Local - Neighbor", no customer ID): paid in full by the Owner and a
/// Manager, with loading; part paid, unpaid, another typed name and crate rows refused; cancel
/// and restore of the bill moved last; an edit refused; a listed namesake billed on credit.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn walk_in_cash_sales() {
    let Some(mut p) = Pair::new("walk_in") else {
        return;
    };
    let core = p.core();
    let sell = |id: u64| {
        core.products
            .iter()
            .find(|x| x.id == id)
            .unwrap()
            .sell
            .minor_units()
    };
    let walk_in = alm_core::confirmation::WALK_IN;
    let full = sell(LIME) * 2 + sell(SODA) + 3 * 150;
    let bill = Bill {
        draft: 1,
        to: For::Typed(walk_in),
        lines: &[(LIME, 2), (SODA, 1)],
        date: "2025-06-03",
        paid: full,
        loading: 150,
    };
    p.owner(
        "part paid refused",
        &sale(
            &core,
            &Bill {
                paid: full - 1,
                to: For::Typed(walk_in),
                ..bill
            },
        ),
    );
    p.owner(
        "unpaid refused",
        &sale(
            &core,
            &Bill {
                paid: 0,
                to: For::Typed(walk_in),
                ..bill
            },
        ),
    );
    p.owner(
        "other typed name refused",
        &sale(
            &core,
            &Bill {
                to: For::Typed("Local - neighbor"),
                ..bill
            },
        ),
    );
    p.owner(
        "crate rows refused",
        &mixed_sale(
            &core,
            &Bill {
                paid: full + 9_000,
                to: For::Typed(walk_in),
                ..bill
            },
            &[(Some("Soda Case"), 9_000, 1, &[(SODA, 1, false)])],
        ),
    );
    let sold = p.run(
        Role::Manager,
        "manager walk-in",
        &sale(
            &core,
            &Bill {
                to: For::Typed(walk_in),
                ..bill
            },
        ),
    );
    assert!(
        matches!(sold, Some(Outcome::Sale(r)) if r.total.minor_units() == full),
        "{sold:?}"
    );
    let second = Bill {
        draft: 2,
        lines: &[(SODA, 2)],
        paid: sell(SODA) * 2,
        loading: 0,
        to: For::Typed(walk_in),
        ..bill
    };
    p.owner("owner walk-in", &sale(&core, &second));
    p.run(
        Role::Manager,
        "cancel",
        &Intent::CancelSale {
            draft: alm_core::DraftId::new(2),
            reason: None,
        },
    );
    p.owner(
        "restore",
        &Intent::RestoreSale {
            draft: alm_core::DraftId::new(2),
        },
    );
    p.owner(
        "edit refused",
        &Intent::EditSale {
            draft: alm_core::DraftId::new(2),
            lines: vec![(3, sell(SODA))],
        },
    );
    p.owner(
        "close",
        &cash_day(None, "2025-06-03", full + sell(SODA) * 2, 0, 0),
    );
    p.owner(
        "namesake",
        &Intent::SaveCustomer(alm_core::confirmation::owner_billing::CustomerContact {
            id: None,
            name: walk_in.into(),
            mobile: String::new(),
            addr1: String::new(),
            addr2: String::new(),
            ..Default::default()
        }),
    );
    let core = p.core();
    let namesake = core
        .customers
        .iter()
        .find(|c| c.name == walk_in)
        .expect("the listed namesake")
        .id
        .clone();
    p.owner(
        "namesake on credit",
        &sale(
            &core,
            &Bill {
                draft: 3,
                to: For::Customer((&namesake, walk_in)),
                lines: &[(SODA, 1)],
                paid: 0,
                loading: 0,
                ..bill
            },
        ),
    );
    p.finish();
}

/// DEC-039: Pack Size, Unit and MRP on Products; a pack of six with an MRP; loose pieces at the
/// MRP and at typed rates by each role; a stale untouched rate; a Piece without an MRP; edit,
/// cancel and restore of a piece line; a mixed bill with a crate.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn loose_pieces_and_typed_rates() {
    use alm_core::confirmation::ProductLabel;
    use alm_core::{Money, SaleUnit};
    const SIX: u64 = 9;
    let Some(mut p) = Pair::new("loose_pieces") else {
        return;
    };
    let item = "Synthetic Six Pack";
    let labelled = |mrp: Option<i64>, new: bool| {
        let Intent::SaveProduct(terms) = product_pack(SIX, new, item, 6_000, 6) else {
            unreachable!()
        };
        Intent::SaveProduct(alm_sync::ProductTerms {
            label: Some(ProductLabel {
                pack_size: " 500 ml ".into(),
                uom: "Bottle".into(),
                mrp: mrp.map(Money::from_minor_units),
            }),
            ..terms
        })
    };
    p.owner("new pack 6 with MRP", &labelled(Some(1_250), true));
    let po = created(p.owner(
        "po",
        &purchase(
            "Synthetic Wholesale",
            "2025-03-01",
            &[(item, Some(SIX), 5, 3_000)],
        ),
    ));
    let core = p.core();
    p.owner(
        "receive",
        &receive(&core, po, None, "2025-03-01", &[(5, 3_000)]),
    );
    let bill = |draft: u64, paid: i64| Bill {
        draft,
        to: For::Customer(CUSTOMER),
        lines: &[(SIX, 1)],
        date: "2025-03-02",
        paid,
        loading: 149,
    };
    // `(quantity, unit, price, typed)` on the one line.
    let core = p.core();
    let line = |draft: u64, paid: i64, terms: (u32, SaleUnit, i64, bool)| {
        let Intent::PostSale(mut sale) = sale(&core, &bill(draft, paid)) else {
            unreachable!()
        };
        let base = alm_core::DraftLine::new(
            alm_core::ProductId::new(SIX),
            std::num::NonZeroU32::new(terms.0).unwrap(),
        )
        .with_unit(terms.1)
        .with_rate(terms.3.then(|| Money::from_minor_units(terms.2)));
        sale.draft.replace_line(std::num::NonZeroUsize::MIN, base);
        sale.prices = vec![Money::from_minor_units(terms.2)];
        Intent::PostSale(sale)
    };
    let four = line(1, 10, (4, SaleUnit::Piece, 1_250, false));
    let stale = line(2, 10, (4, SaleUnit::Piece, 1_000, false));
    let negative = line(3, 10, (4, SaleUnit::Piece, -1, true));
    let typed_manager = line(4, 10, (1, SaleUnit::Case, 5_500, true));
    let typed_owner = line(5, 0, (2, SaleUnit::Piece, 0, true));
    assert!(
        p.run(Role::Manager, "stale untouched piece", &stale)
            .is_none()
    );
    assert!(
        p.run(Role::Manager, "negative typed rate", &negative)
            .is_none()
    );
    let sold = |o: Option<Outcome>| match o {
        Some(Outcome::Sale(receipt)) => receipt.total.minor_units(),
        other => panic!("a sale, got {other:?}"),
    };
    assert_eq!(
        sold(p.run(Role::Manager, "4 loose pieces at the MRP", &four)),
        5_099
    );
    assert_eq!(
        sold(p.run(Role::Manager, "typed packet rate", &typed_manager)),
        5_649
    );
    assert_eq!(sold(p.owner("typed free pieces", &typed_owner)), 50);
    let edited = p.owner(
        "edit the piece line",
        &Intent::EditSale {
            draft: alm_core::DraftId::new(1),
            lines: vec![(5, 1_100)],
        },
    );
    assert_eq!(sold(edited), 5_624);
    assert!(
        p.run(
            Role::Manager,
            "cancel",
            &Intent::CancelSale {
                draft: alm_core::DraftId::new(1),
                reason: None,
            },
        )
        .is_some()
    );
    assert!(
        p.owner(
            "restore",
            &Intent::RestoreSale {
                draft: alm_core::DraftId::new(1),
            },
        )
        .is_some()
    );
    let no_mrp = line(6, 10, (1, SaleUnit::Piece, 0, false));
    p.owner("later label", &labelled(None, false));
    assert!(
        p.run(Role::Manager, "piece without an MRP", &no_mrp)
            .is_none()
    );
    let core = p.core();
    let Intent::PostSale(mut mixed) = mixed_sale(
        &core,
        &bill(7, 10),
        &[(Some("Soda Case"), 9_000, 1, &[(SODA, 1, false)])],
    ) else {
        unreachable!()
    };
    let piece = alm_core::DraftLine::new(
        alm_core::ProductId::new(SIX),
        std::num::NonZeroU32::new(3).unwrap(),
    )
    .with_unit(SaleUnit::Piece)
    .with_rate(Some(Money::from_minor_units(900)));
    mixed.draft.replace_line(std::num::NonZeroUsize::MIN, piece);
    mixed.prices[0] = Money::from_minor_units(900);
    assert!(
        p.owner(
            "mixed bill with a typed piece line",
            &Intent::PostSale(mixed)
        )
        .is_some()
    );
    let core = p.core();
    assert_eq!(
        core.stock
            .iter()
            .find(|r| r.product == SIX)
            .map(|r| r.on_hand),
        Some(2),
        "30 pieces less 5, 1 packet, 2 and 3 pieces: 16, 2 + 4pc"
    );
    p.finish();
}

/// DEC-040: online, Credit and above-the-bill payments by both roles; "Full + Old" and an
/// advance, each cancelled and restored; an edit below the amount paid; walk-ins paid online,
/// and refused part paid, above the bill or on Credit; a crate bill paid online; the day closed.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn payment_on_a_bill() {
    use alm_core::confirmation::PaymentMode;
    let Some(mut p) = Pair::new("payment_mode") else {
        return;
    };
    let core = p.core();
    let sell = |id: u64| {
        core.products
            .iter()
            .find(|x| x.id == id)
            .unwrap()
            .sell
            .minor_units()
    };
    let bill = |draft: u64, lines: &'static [(u64, u32)], paid: i64| Bill {
        draft,
        to: For::Customer(CUSTOMER),
        lines,
        date: "2025-06-04",
        paid,
        loading: 0,
    };
    let online = |intent| paid_in(intent, PaymentMode::Online);
    p.owner(
        "online part paid",
        &online(sale(&core, &bill(1, &[(LIME, 2)], 2_000))),
    );
    p.run(
        Role::Manager,
        "manager credit",
        &paid_in(
            sale(&core, &bill(2, &[(SODA, 1)], 500)),
            PaymentMode::Credit,
        ),
    );
    let owed = p
        .core()
        .customers
        .iter()
        .find(|c| c.id == CUSTOMER.0)
        .unwrap()
        .balance
        .minor_units();
    p.owner(
        "full + old",
        &sale(&core, &bill(3, &[(LIME, 1)], sell(LIME) + owed)),
    );
    let bill_id = alm_core::DraftId::new;
    p.run(
        Role::Manager,
        "cancel full + old",
        &Intent::CancelSale {
            draft: bill_id(3),
            reason: None,
        },
    );
    p.owner(
        "restore full + old",
        &Intent::RestoreSale { draft: bill_id(3) },
    );
    p.run(
        Role::Manager,
        "manager advance online",
        &online(sale(&core, &bill(4, &[(SODA, 1)], sell(SODA) + 1_000))),
    );
    p.owner(
        "cancel advance",
        &Intent::CancelSale {
            draft: bill_id(4),
            reason: None,
        },
    );
    p.owner(
        "restore advance",
        &Intent::RestoreSale { draft: bill_id(4) },
    );
    p.owner(
        "edit below paid",
        &Intent::EditSale {
            draft: bill_id(4),
            lines: vec![(1, 100)],
        },
    );
    let walk_in = |paid: i64, mode: PaymentMode| {
        paid_in(
            sale(
                &core,
                &Bill {
                    draft: 5,
                    to: For::Typed(alm_core::confirmation::WALK_IN),
                    ..bill(5, &[(LIME, 1)], paid)
                },
            ),
            mode,
        )
    };
    p.owner(
        "walk-in on credit refused",
        &walk_in(sell(LIME), PaymentMode::Credit),
    );
    p.owner(
        "walk-in part paid refused",
        &walk_in(sell(LIME) - 1, PaymentMode::Online),
    );
    p.owner(
        "walk-in above the bill refused",
        &walk_in(sell(LIME) + 1, PaymentMode::Online),
    );
    p.run(
        Role::Manager,
        "manager walk-in online",
        &walk_in(sell(LIME), PaymentMode::Online),
    );
    let template = created(p.owner(
        "crate",
        &crate_terms(None, "Pay Crate", 30_000, &[(LIME, 1, false)]),
    ));
    p.owner(
        "crate bill paid above it online",
        &online(crate_sale(
            7,
            template,
            1,
            CUSTOMER,
            31_000,
            30_000,
            &[(LIME, 1, false)],
        )),
    );
    p.owner("close", &cash_day(None, "2025-06-04", 0, 0, 0));
    p.finish();
}

/// Cancel, restore and edit any bill: an unpaid bill cancelled with a Reason after a later sale
/// of its product, a receipt of goods and a stock count; restored after its first lot sold
/// (the rest from the next lot, then short, DEC-041); a Manager's restore
/// denied. A bill older than another edited as a whole (lines changed, added and dropped, a
/// Piece line, a crate row added and dropped, another customer, date, mode, payment and
/// loading) by the Owner and a Manager; a stale edit, a walk-in and a cancelled bill refused.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn cancel_and_edit_any_bill() {
    use alm_core::confirmation::{BillEdit, EditedCrate, EditedLine, PaymentMode};
    use alm_core::{CrateComponent, CrateRow, DraftLine, Money, ProductId, SaleUnit};
    use differential::script::rs;
    let Some(mut p) = Pair::new("any_bill") else {
        return;
    };
    let core = p.core();
    let sell = |id: u64| core.products.iter().find(|x| x.id == id).unwrap().sell;
    let bill = |draft: u64, lines: &'static [(u64, u32)], paid: i64| Bill {
        draft,
        to: For::Customer(CUSTOMER),
        lines,
        date: "2025-06-10",
        paid,
        loading: 0,
    };
    let id = alm_core::DraftId::new;
    let cancel = |draft: u64, reason: Option<&str>| Intent::CancelSale {
        draft: id(draft),
        reason: reason.map(str::to_owned),
    };
    let restore = |draft: u64| Intent::RestoreSale { draft: id(draft) };
    p.owner("unpaid", &sale(&core, &bill(1, &[(LIME, 3)], 0)));
    p.owner(
        "later sale",
        &sale(&core, &bill(2, &[(LIME, 2), (SODA, 1)], 100)),
    );
    let po = created(p.owner(
        "order",
        &purchase(
            "Synthetic Depot",
            "2025-06-11",
            &[("Synthetic Lime", Some(LIME), 10, 7_500)],
        ),
    ));
    let core = p.core();
    p.owner(
        "receive",
        &receive(&core, po, Some("2025-06-11"), "2025-06-11", &[(10, 7_500)]),
    );
    let core = p.core();
    p.owner(
        "count",
        &count(&core, SODA, on_hand(&core, SODA) - 1, None, "2025-06-11"),
    );
    assert!(
        p.run(
            Role::Manager,
            "cancel unpaid old bill",
            &cancel(1, Some("entry mistake"))
        )
        .is_some()
    );
    assert!(
        p.owner("cancel again is a no-op", &cancel(1, Some("x")))
            .is_some()
    );
    let core = p.core();
    let first = core.owner.as_ref().unwrap().book.products[0].lots[0].remaining;
    let lines = [(LIME, first)];
    p.owner(
        "sell its first lot",
        &sale(
            &core,
            &Bill {
                lines: &lines,
                ..bill(3, &[], 0)
            },
        ),
    );
    assert_eq!(
        p.run(Role::Manager, "manager restore denied", &restore(1)),
        None
    );
    assert!(p.owner("restore from the next lot", &restore(1)).is_some());
    assert!(p.owner("cancel for short", &cancel(1, None)).is_some());
    let core = p.core();
    let lines = [(LIME, u32::try_from(on_hand(&core, LIME)).unwrap())];
    p.owner(
        "sell the rest",
        &sale(
            &core,
            &Bill {
                lines: &lines,
                ..bill(4, &[], 0)
            },
        ),
    );
    // DEC-041: the restore goes below zero in both; cancelling bill 4 covers the shortage.
    assert!(p.owner("restore beyond stock", &restore(1)).is_some());
    p.owner("cancel the rest", &cancel(4, Some("returned")));
    assert!(p.owner("restore again is a no-op", &restore(1)).is_some());

    // Bill 2, older than bills 3 and 1's restore, edited as a whole.
    let template = created(p.owner(
        "crate",
        &crate_terms(None, "Lime Twins", 30_000, &[(LIME, 2, false)]),
    ));
    let line = |keep: Option<usize>, product: u64, quantity: u32, price: Money| EditedLine {
        keep,
        line: DraftLine::new(
            ProductId::new(product),
            std::num::NonZeroU32::new(quantity).unwrap(),
        ),
        price,
    };
    let twins = EditedCrate {
        keep: None,
        row: CrateRow::new(
            std::num::NonZeroU32::new(1).unwrap(),
            vec![CrateComponent::new(
                ProductId::new(LIME),
                std::num::NonZeroU32::new(2).unwrap(),
                SaleUnit::Case,
            )],
        )
        .with_price("Lime Twins".into(), rs(30_000)),
    };
    let edit =
        |revision: u64, customer: (&str, &str), lines, crates, mode, paid: i64| Intent::EditBill {
            draft: id(2),
            edit: Box::new(BillEdit {
                revision,
                customer: alm_core::DraftCustomer::Selected {
                    id: alm_core::DraftCustomerId::new(customer.0.into()),
                    name: customer.1.into(),
                },
                date: "2025-06-12".parse().unwrap(),
                mode,
                paid: rs(paid),
                loading_rate: rs(149),
                lines,
                crates,
                note: None,
            }),
        };
    let mut piece = line(None, LIME, 2, rs(600));
    piece.line = piece.line.with_unit(SaleUnit::Piece);
    assert!(template > 0);
    assert!(
        p.owner(
            "edit: customer, date, mode, paid, loading, lines, a piece line and a crate",
            &edit(
                0,
                MARKET,
                vec![
                    line(Some(0), LIME, 1, rs(11_000)),
                    line(Some(1), SODA, 3, sell(SODA)),
                    piece
                ],
                vec![twins],
                PaymentMode::Online,
                90_000,
            ),
        )
        .is_some()
    );
    assert_eq!(
        p.owner(
            "a stale edit",
            &edit(
                0,
                MARKET,
                vec![line(Some(0), LIME, 1, rs(1))],
                vec![],
                PaymentMode::Cash,
                0
            ),
        ),
        None
    );
    assert!(
        p.run(
            Role::Manager,
            "manager edit: drop a line and the crate, Credit",
            &edit(
                1,
                CUSTOMER,
                vec![
                    line(Some(1), SODA, 2, sell(SODA)),
                    line(None, SODA, 1, sell(SODA))
                ],
                vec![],
                PaymentMode::Credit,
                0,
            ),
        )
        .is_some()
    );
    let walk_in = Intent::EditBill {
        draft: id(2),
        edit: Box::new(BillEdit {
            revision: 2,
            customer: alm_core::DraftCustomer::Typed(alm_core::confirmation::WALK_IN.into()),
            date: "2025-06-12".parse().unwrap(),
            mode: PaymentMode::Cash,
            paid: rs(0),
            loading_rate: rs(0),
            lines: vec![line(Some(0), SODA, 2, sell(SODA))],
            crates: vec![],
            note: None,
        }),
    };
    assert_eq!(p.owner("an edit into a walk-in refused", &walk_in), None);
    assert!(
        p.owner("cancel the edited bill", &cancel(2, None))
            .is_some()
    );
    assert_eq!(
        p.owner(
            "a cancelled bill is not edited",
            &edit(
                3,
                CUSTOMER,
                vec![line(Some(0), SODA, 1, sell(SODA))],
                vec![],
                PaymentMode::Cash,
                0
            ),
        ),
        None
    );
    assert!(p.owner("restore the edited bill", &restore(2)).is_some());
    p.finish();
}

/// DEC-041: bills beyond the stock post in both for either role, short at the buy price:
/// Packet and Piece lines of a pack of six, crates, a mixed bill, a walk-in and a whole-bill
/// edit. Receipts (the Owner's and a Manager's) cover the oldest shortage first, a count's
/// before a bill's; a count goes below zero (-3 + 3pc); cancel, restore and line edits move the
/// same pieces before and after a cover, and pieces an edit gives back cover other bills.
/// Pcs/Packet changes only at zero; a first declaration converts a shortage.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn selling_more_than_stock() {
    use alm_core::confirmation::{BillEdit, EditedCrate, EditedLine, ProductLabel};
    use alm_core::projection::ProjectionSnapshot;
    use alm_core::{DraftId, DraftLine, ProductId, SaleUnit};
    use differential::script::{day, remaining, rs};
    use std::num::{NonZeroU32, NonZeroUsize};
    const SIX: u64 = 9;
    let Some(mut p) = Pair::new("beyond_stock") else {
        return;
    };
    let n = |v: u32| NonZeroU32::new(v).unwrap();
    let pieces = |p: &Pair, product: u64| {
        p.core()
            .owner
            .unwrap()
            .book
            .products
            .into_iter()
            .find(|x| x.id == product)
            .unwrap()
            .piece_qty
    };
    let item = "Synthetic Six Pack";
    let Intent::SaveProduct(terms) = product_pack(SIX, true, item, 6_000, 6) else {
        unreachable!("a product")
    };
    p.owner(
        "pack of six with an MRP",
        &Intent::SaveProduct(alm_sync::ProductTerms {
            label: Some(ProductLabel {
                pack_size: "500 ml".into(),
                uom: "Bottle".into(),
                mrp: Some(rs(1_250)),
            }),
            ..terms
        }),
    );
    let po = created(p.owner(
        "po",
        &purchase(
            "Synthetic Wholesale",
            "2025-07-01",
            &[(item, Some(SIX), 30, 3_000)],
        ),
    ));
    let core = p.core();
    p.owner(
        "receive two",
        &receive(&core, po, Some("2025-07-01"), "2025-07-01", &[(2, 3_000)]),
    );
    let six_mix: &[(u64, u32, bool)] = &[(SIX, 3, true), (LIME, 1, false)];
    let template = created(p.owner("six mix", &crate_terms(None, "Six Mix", 9_000, six_mix)));
    let core = p.core();
    let bill = |draft: u64, lines: &'static [(u64, u32)]| Bill {
        draft,
        to: For::Customer(CUSTOMER),
        lines,
        date: "2025-07-02",
        paid: 0,
        loading: 0,
    };
    let piece = |draft: u64, quantity: u32| {
        let Intent::PostSale(mut sale) = sale(&core, &bill(draft, &[(SIX, 1)])) else {
            unreachable!("a sale")
        };
        sale.draft.replace_line(
            NonZeroUsize::MIN,
            DraftLine::new(ProductId::new(SIX), n(quantity)).with_unit(SaleUnit::Piece),
        );
        sale.prices = vec![rs(1_250)];
        Intent::PostSale(sale)
    };
    assert!(
        p.run(
            Role::Manager,
            "three packets against two",
            &sale(&core, &bill(1, &[(SIX, 3)]))
        )
        .is_some()
    );
    assert!(p.owner("four pieces against none", &piece(2, 4)).is_some());
    let lime = u32::try_from(on_hand(&core, LIME)).unwrap() + 2;
    let walk_in = [(LIME, lime)];
    let sell = |id: u64| {
        core.products
            .iter()
            .find(|x| x.id == id)
            .unwrap()
            .sell
            .minor_units()
    };
    assert!(
        p.run(
            Role::Manager,
            "a walk-in beyond the stock",
            &sale(
                &core,
                &Bill {
                    to: For::Typed(alm_core::confirmation::WALK_IN),
                    lines: &walk_in,
                    paid: sell(LIME) * i64::from(lime),
                    ..bill(3, &[])
                }
            )
        )
        .is_some()
    );
    assert!(
        p.run(
            Role::Manager,
            "crates beyond the stock",
            &crate_sale(4, template, 2, CUSTOMER, 0, 9_000, six_mix)
        )
        .is_some()
    );
    let soda = [(SODA, u32::try_from(on_hand(&core, SODA)).unwrap() + 1)];
    assert!(
        p.owner(
            "a mixed bill beyond the stock",
            &mixed_sale(
                &core,
                &Bill {
                    lines: &soda,
                    ..bill(5, &[])
                },
                &[(Some("Six Mix"), 9_000, 1, six_mix)]
            )
        )
        .is_some()
    );
    assert_eq!(
        (pieces(&p, SIX), pieces(&p, LIME), pieces(&p, SODA)),
        (-19, -5, -1)
    );
    assert!(
        p.owner(
            "a first declaration while short",
            &product_pack(SODA, false, "Synthetic Soda", 6_250, 12)
        )
        .is_some()
    );
    assert_eq!(
        pieces(&p, SODA),
        -12,
        "the shortage converts with the stock"
    );
    let core = p.core();
    p.owner(
        "receive one: the oldest shortage first",
        &receive(&core, po, Some("2025-07-03"), "2025-07-03", &[(1, 3_200)]),
    );
    assert_eq!(pieces(&p, SIX), -13);
    let count_six = |core: &ProjectionSnapshot, counted: i64, loose: u32| {
        let book = &core.owner.as_ref().unwrap().book;
        let six = book.products.iter().find(|x| x.id == SIX).unwrap();
        Intent::CountStock {
            product: SIX,
            counted,
            fridge: None,
            date: day("2025-07-03"),
            reason: Some("count".into()),
            note: None,
            on_hand: on_hand(core, SIX),
            loose: Some(loose),
            on_hand_pieces: Some(six.piece_qty),
            pack: Some(six.pack_size),
        }
    };
    let core = p.core();
    assert!(
        p.run(
            Role::Manager,
            "a count below zero: -3 + 3pc",
            &count_six(&core, -3, 3)
        )
        .is_some()
    );
    assert_eq!(pieces(&p, SIX), -15);
    let core = p.core();
    assert!(
        p.owner(
            "a bill on the count's shortage",
            &sale(&core, &bill(6, &[(SIX, 1)]))
        )
        .is_some()
    );
    let id = DraftId::new;
    let cancel = |draft: u64| Intent::CancelSale {
        draft: id(draft),
        reason: None,
    };
    let restore = |draft: u64| Intent::RestoreSale { draft: id(draft) };
    let edit = |draft: u64, quantity: u32| Intent::EditSale {
        draft: id(draft),
        lines: vec![(quantity, 6_000)],
    };
    for (role, step, intent, after) in [
        (Role::Manager, "cancel before the cover", cancel(2), -17),
        (Role::Owner, "restore before the cover", restore(2), -21),
        (Role::Manager, "edit up beyond the stock", edit(1, 5), -33),
        (
            Role::Manager,
            "edit down: the pieces given back cover others",
            edit(1, 2),
            -15,
        ),
    ] {
        assert!(p.run(role, step, &intent).is_some(), "{step}");
        assert_eq!(pieces(&p, SIX), after, "{step}");
    }
    assert!(
        p.owner(
            "Pcs/Packet refused below zero",
            &product_pack(SIX, false, item, 6_000, 12)
        )
        .is_none()
    );
    let core = p.core();
    let goods = Intent::ReceiveGoods {
        po,
        date: Some(day("2025-07-04")),
        today: day("2025-07-04"),
        lines: vec![2.into()],
        remaining: remaining(&core, po),
    };
    assert!(
        p.run(Role::Manager, "a Manager's receipt covers some", &goods)
            .is_some()
    );
    assert_eq!(pieces(&p, SIX), -3);
    let core = p.core();
    p.owner(
        "receive ten: all covered and more",
        &receive(&core, po, Some("2025-07-05"), "2025-07-05", &[(10, 2_900)]),
    );
    assert_eq!(pieces(&p, SIX), 57);
    let core = p.core();
    assert!(
        p.run(Role::Manager, "a count up", &count_six(&core, 10, 0))
            .is_some()
    );
    assert_eq!(pieces(&p, SIX), 60);
    for (role, step, intent, after) in [
        (Role::Manager, "cancel after the cover", cancel(6), 66),
        (Role::Owner, "restore after the cover", restore(6), 60),
        (Role::Manager, "edit up after the cover", edit(6, 3), 48),
        (Role::Owner, "edit down after the cover", edit(6, 1), 60),
    ] {
        assert!(p.run(role, step, &intent).is_some(), "{step}");
        assert_eq!(pieces(&p, SIX), after, "{step}");
    }
    let whole = {
        let shop = p.local.fixture();
        let (review, receipt) = shop.current_sale(Role::Owner, id(5)).unwrap();
        let draft = review.draft();
        let mut lines: Vec<EditedLine> = draft
            .lines()
            .iter()
            .zip(review.unit_prices())
            .enumerate()
            .map(|(index, (line, price))| EditedLine {
                keep: Some(index),
                line: *line,
                price: *price,
            })
            .collect();
        lines[0].line = DraftLine::new(ProductId::new(SODA), n(60));
        lines.push(EditedLine {
            keep: None,
            line: DraftLine::new(ProductId::new(SIX), n(5)).with_unit(SaleUnit::Piece),
            price: rs(1_250),
        });
        Intent::EditBill {
            draft: id(5),
            edit: Box::new(BillEdit {
                revision: shop.sale_revision(Role::Owner, id(5)).unwrap(),
                customer: draft.customer().clone(),
                date: draft.bill_date().unwrap(),
                mode: review.mode(),
                paid: receipt.received.unwrap(),
                loading_rate: review.loading_rate(),
                lines,
                crates: draft
                    .crate_rows()
                    .iter()
                    .enumerate()
                    .map(|(index, row)| EditedCrate {
                        keep: Some(index),
                        row: row.clone(),
                    })
                    .collect(),
                note: None,
            }),
        }
    };
    assert!(
        p.run(Role::Manager, "a whole-bill edit beyond the stock", &whole)
            .is_some()
    );
    assert_eq!((pieces(&p, SODA), pieces(&p, SIX)), (-240, 55));
    let core = p.core();
    p.owner("count to zero", &count_six(&core, 0, 0));
    assert!(
        p.owner(
            "Pcs/Packet at zero",
            &product_pack(SIX, false, item, 6_000, 12)
        )
        .is_some()
    );
    p.finish();
}

/// DEC-044: part packets ordered, received by a Manager and the Owner, and sold over two lots;
/// half a crate with a product in it twice; saved crates in parts; then edits, cancels and
/// restores of those bills. What splits a piece is refused at every door.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn part_quantities() {
    use alm_core::confirmation::{BillEdit, EditedCrate, EditedLine};
    use alm_core::{DraftId, DraftLine, ProductId, Quantity};
    use differential::script::{
        components_of, day, part_purchase, part_receive, part_sale, remaining, rs,
    };
    const BOX: u64 = 9;
    const FIVE: u64 = 10;
    let Some(mut p) = Pair::new("part_quantities") else {
        return;
    };
    let q = |text: &str| Quantity::parse(text).unwrap();
    let id = DraftId::new;
    let pieces = |p: &Pair| {
        let book = p.core().owner.unwrap().book;
        [BOX, FIVE].map(|id| {
            let row = book.products.iter().find(|x| x.id == id).unwrap();
            row.piece_qty
        })
    };
    let (boxed, five) = ("Synthetic Box", "Synthetic Five");
    p.owner("a pack of 24", &product_pack(BOX, true, boxed, 10_001, 24));
    p.owner("a pack of 5", &product_pack(FIVE, true, five, 5_500, 5));
    let order = |box_cases: &str, five_cases: &str| {
        part_purchase(
            "Synthetic Wholesale",
            "2025-07-01",
            &[
                (boxed, Some(BOX), q(box_cases), 4_801),
                (five, Some(FIVE), q(five_cases), 2_500),
                ("Synthetic Unlisted", None, q("0.333"), 101),
            ],
        )
    };
    let refused = p.owner("an order that splits a piece", &order("2.5", "0.5"));
    assert!(refused.is_none());
    let po = created(p.owner("po", &order("2.5", "1.2")));
    let core = p.core();
    let goods = |cases: [&str; 3]| Intent::ReceiveGoods {
        po,
        date: Some(day("2025-07-02")),
        today: day("2025-07-02"),
        lines: cases.map(q).to_vec(),
        remaining: remaining(&core, po),
    };
    let split = goods(["0.25", "0.5", "0"]);
    assert!(
        p.run(Role::Manager, "a receipt that splits a piece", &split)
            .is_none()
    );
    let first = goods(["0.25", "0.4", "0.111"]);
    assert!(p.run(Role::Manager, "a Manager receives", &first).is_some());
    let core = p.core();
    let receive_rest = |lines: [(&str, i64); 3]| {
        let lines = lines.map(|(cases, rate)| (q(cases), rate));
        part_receive(&core, po, Some("2025-07-03"), "2025-07-03", &lines)
    };
    let split = receive_rest([("0.01", 0), ("0", 0), ("0", 0)]);
    assert!(p.owner("another", &split).is_none());
    let rest = receive_rest([("2", 7_200), ("0.6", 2_601), ("9.5", 101)]);
    assert!(p.owner("the Owner receives", &rest).is_some());
    assert_eq!(pieces(&p), [54, 5]);

    let core = p.core();
    let bill = |draft: u64| Bill {
        draft,
        to: For::Customer(CUSTOMER),
        lines: &[],
        date: "2025-07-04",
        paid: 0,
        loading: 149,
    };
    let half = part_sale(&core, &bill(1), &[(BOX, q("0.5")), (FIVE, q("0.2"))], &[]);
    assert!(
        p.run(Role::Manager, "half a packet over two lots", &half)
            .is_some()
    );
    assert_eq!(pieces(&p), [42, 4]);
    let split = part_sale(&core, &bill(2), &[(BOX, q("0.5")), (FIVE, q("0.5"))], &[]);
    assert!(p.owner("a sale that splits a piece", &split).is_none());
    let contents = [
        (BOX, q("1"), false),
        (FIVE, q("2"), false),
        (BOX, q("0.5"), false),
        (BOX, q("6"), true),
    ];
    let crates = |crates: &str| {
        let row = (Some("Synthetic Party"), 20_101, q(crates), &contents[..]);
        part_sale(&core, &bill(2), &[], &[row])
    };
    assert!(
        p.owner("a crate that splits a piece", &crates("0.25"))
            .is_none()
    );
    assert!(
        p.run(
            Role::Manager,
            "half a crate with a repeated product",
            &crates("0.5")
        )
        .is_some()
    );
    assert_eq!(pieces(&p), [21, -1]);
    let mixed = (Some("Synthetic Party"), 20_101, q("1.5"), &contents[..]);
    let mixed = part_sale(&core, &bill(3), &[(BOX, q("0.125"))], &[mixed]);
    assert!(p.owner("beyond the stock", &mixed).is_some());
    assert_eq!(pieces(&p), [-45, -16]);

    let saved = |cases: &str| {
        Intent::SaveCrate(alm_sync::CrateTerms {
            id: None,
            name: "Synthetic Half".into(),
            price: rs(12_001),
            components: vec![(BOX, q(cases), false), (BOX, q("6"), true)],
        })
    };
    assert!(
        p.owner("a saved crate that splits", &saved("0.01"))
            .is_none()
    );
    let template = created(p.owner("a saved crate", &saved("0.5")));
    let sell = |draft: u64, crates: &str| {
        Intent::SellCrate(alm_sync::CrateSale {
            draft: id(draft),
            template,
            quantity: q(crates),
            customer: (CUSTOMER.0.into(), CUSTOMER.1.into()),
            date: day("2025-07-04"),
            paid: rs(100),
            rate: rs(12_001),
            components: vec![(BOX, q("0.5"), false), (BOX, q("6"), true)],
            mode: alm_core::confirmation::PaymentMode::Online,
            note: String::new(),
        })
    };
    assert!(p.owner("a quarter of it", &sell(4, "0.25")).is_none());
    assert!(
        p.run(Role::Manager, "half of it", &sell(4, "0.5"))
            .is_some()
    );
    assert_eq!(pieces(&p), [-54, -16]);

    // Every line and crate row kept, the first line and the first row in other quantities.
    let edit = |p: &Pair, draft: u64, line: Option<&str>, crates: Option<&str>| {
        let shop = p.local.fixture();
        let (review, receipt) = shop.current_sale(Role::Owner, id(draft)).unwrap();
        let posted = review.draft();
        let mut lines: Vec<EditedLine> = (posted.lines().iter().zip(review.unit_prices()))
            .enumerate()
            .map(|(index, (line, price))| EditedLine {
                keep: Some(index),
                line: *line,
                price: *price,
            })
            .collect();
        if let Some(cases) = line {
            let product = lines[0].line.product_id();
            lines[0].line = DraftLine::new(product, q(cases));
        }
        let mut rows: Vec<EditedCrate> = (posted.crate_rows().iter().enumerate())
            .map(|(index, row)| EditedCrate {
                keep: Some(index),
                row: row.clone(),
            })
            .collect();
        if let Some(count) = crates {
            rows[0].row = rows[0].row.with_quantity(q(count));
        }
        Intent::EditBill {
            draft: id(draft),
            edit: Box::new(BillEdit {
                revision: shop.sale_revision(Role::Owner, id(draft)).unwrap(),
                customer: posted.customer().clone(),
                date: posted.bill_date().unwrap(),
                mode: review.mode(),
                paid: receipt.received.unwrap(),
                loading_rate: review.loading_rate(),
                lines,
                crates: rows,
                note: None,
            }),
        }
    };
    let split = edit(&p, 1, Some("0.01"), None);
    assert!(p.owner("an edit that splits a piece", &split).is_none());
    let split = edit(&p, 2, None, Some("0.25"));
    assert!(p.owner("a crate edit that splits", &split).is_none());
    let up = edit(&p, 1, Some("0.75"), None);
    assert!(p.run(Role::Manager, "edit a part line", &up).is_some());
    assert_eq!(pieces(&p), [-60, -16]);
    let down = edit(&p, 3, Some("0.25"), Some("0.5"));
    assert!(p.owner("edit a mixed bill", &down).is_some());
    assert_eq!(pieces(&p), [-21, -6]);
    let row = (Some("Synthetic Party"), 20_101, q("0.5"), &contents[..]);
    let Intent::EditBill {
        draft,
        edit: mut other,
    } = edit(&p, 2, None, None)
    else {
        unreachable!("an edit")
    };
    other.lines = vec![EditedLine {
        keep: None,
        line: DraftLine::new(ProductId::new(FIVE), q("1.4")),
        price: rs(5_500),
    }];
    other.crates = vec![EditedCrate {
        keep: None,
        row: alm_core::CrateRow::new(row.2, components_of(&row.3[..1]))
            .with_price("Synthetic Party".into(), rs(row.1)),
    }];
    let other = Intent::EditBill { draft, edit: other };
    assert!(p.owner("other contents", &other).is_some());

    let cancel = |draft: u64| Intent::CancelSale {
        draft: id(draft),
        reason: None,
    };
    let restore = |draft: u64| Intent::RestoreSale { draft: id(draft) };
    let before = pieces(&p);
    for draft in [1, 2, 3, 4] {
        assert!(p.run(Role::Manager, "cancel", &cancel(draft)).is_some());
    }
    assert_eq!(pieces(&p), [54, 5]);
    for draft in [2, 1, 4, 3] {
        assert!(p.owner("restore", &restore(draft)).is_some());
    }
    assert_eq!(pieces(&p), before);
    // A request queued by a version with whole quantities only.
    let older = Intent::EditSale {
        draft: id(1),
        lines: vec![(1, 10_001), (2, 5_500)],
    };
    assert!(p.owner("an older version's line edit", &older).is_some());

    let core = p.core();
    let next = |cases: &str| {
        part_purchase(
            "Synthetic Wholesale",
            "2025-07-05",
            &[(boxed, Some(BOX), q(cases), 4_800)],
        )
    };
    let later = created(p.owner("a second po", &next("1.5")));
    let Intent::SavePurchaseOrder(terms) = next("3.125") else {
        unreachable!("an order")
    };
    let edited = Intent::EditPurchaseOrder {
        po: later,
        edits: 0,
        terms,
    };
    assert!(p.owner("edit it", &edited).is_some());
    let core_after = p.core();
    let cover = part_receive(
        &core_after,
        later,
        Some("2025-07-05"),
        "2025-07-05",
        &[(q("2.125"), 4_800)],
    );
    assert!(p.owner("it covers what is short", &cover).is_some());
    let close = Intent::ClosePurchaseOrder {
        po: later,
        remaining: vec![q("1")],
    };
    assert!(p.owner("close the rest", &close).is_some());
    p.owner("count", &count(&core, LIME, 3, None, "2025-07-05"));
    let godown = |cases: &str| Intent::SaveGodown {
        item: boxed.into(),
        cases: cases.into(),
        note: String::new(),
    };
    assert!(p.owner("godown", &godown("2.25")).is_some());
    assert!(p.owner("godown", &godown("2.2505")).is_none());
    let edits = {
        let book = p.core().owner.unwrap().book;
        let order = book.purchasing.orders.iter().find(|o| o.id == po);
        order.unwrap().edits
    };
    assert!(
        p.owner(
            "delete the first order",
            &Intent::DeletePurchaseOrder { po, edits }
        )
        .is_some()
    );
    p.finish();
}

/// DEC-044 below zero: goods that come back, on a bill with a sale of the same product and alone,
/// sold again, cancelled, restored and edited both ways, whole, in half packets and half crates;
/// what the shortage was owed; an order deleted and a count after a return; money given back on a
/// bill in each mode, to a walk-in, as payments and in the Cash Book; a GST line; an old backup.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn returns() {
    if let Some(pair) = Pair::new("returns") {
        differential::returns::scenario(pair);
    }
}

/// Suppliers' Mobile and Note / Area, Edit with its rename and Delete (HTML `editSupplier`),
/// with orders and quotes under the names, the refusals, and a purchase order that lists a
/// deleted supplier again.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn supplier_contacts() {
    let Some(mut p) = Pair::new("supplier_contacts") else {
        return;
    };
    let add = |name: &str, mobile: &str, note: &str| Intent::AddSupplier {
        name: name.into(),
        mobile: mobile.into(),
        note: note.into(),
    };
    let edit = |id: u64, name: &str, mobile: &str, note: &str| Intent::EditSupplier {
        id,
        name: name.into(),
        mobile: mobile.into(),
        note: note.into(),
    };
    let quote = |supplier: u64, rate: Option<i64>| Intent::SetSupplierPrices {
        product: 3,
        rates: vec![(supplier, rate.map(alm_core::Money::from_minor_units))],
    };
    let depot = created(p.owner("add", &add("Diff Depot", "+91 98765-43210", "Sadar")));
    let plain = created(p.owner("add plain", &add("Plain Traders", "", "")));
    p.owner("add blank", &add("  ", "1", ""));
    p.owner("add taken", &add("diff DEPOT", "", ""));
    p.owner(
        "po",
        &purchase(
            "Diff Depot",
            "2025-05-03",
            &[("Synthetic Orange", Some(3), 4, 2_900)],
        ),
    );
    p.owner("quote", &quote(depot, Some(2_800)));
    p.owner("quote plain", &quote(plain, Some(2_700)));
    p.owner("rename", &edit(depot, "Diff & Sons", "98111 22333", ""));
    p.owner("rename taken", &edit(depot, "PLAIN traders", "", ""));
    p.owner("rename blank", &edit(depot, " ", "", ""));
    p.owner("edit unknown", &edit(99, "Nobody", "", ""));
    p.owner(
        "same name, new note",
        &edit(plain, "Plain Traders", "", "Gate 2"),
    );
    p.owner("delete quoted", &Intent::DeleteSupplier { id: depot });
    p.owner("delete again", &Intent::DeleteSupplier { id: depot });
    p.owner("edit deleted", &edit(depot, "Back", "", ""));
    p.owner("unquote plain", &quote(plain, None));
    p.owner("delete unquoted", &Intent::DeleteSupplier { id: plain });
    p.owner("add deleted again", &add("diff & sons", "9", "Back"));
    p.owner(
        "po names a supplier in other case",
        &purchase(
            "DIFF & sons",
            "2025-05-04",
            &[("Synthetic Orange", Some(3), 2, 2_900)],
        ),
    );
    p.owner(
        "po lists the deleted",
        &purchase(
            "Plain Traders",
            "2025-05-04",
            &[("Synthetic Orange", Some(3), 1, 2_900)],
        ),
    );
    p.finish();
}

/// Products' GST %, Cess %, HSN, Avg Cost and Opening Stock Cost (HTML `editProduct`), then
/// receipts that blend from the typed average, a cleared average, a sale from the revalued
/// opening stock, and a refused negative cost.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn product_tax_and_costs() {
    use alm_core::confirmation::{ProductCosts, ProductTaxOverrides};
    let Some(mut p) = Pair::new("product_tax_and_costs") else {
        return;
    };
    let save = |p: &Pair, tax: ProductTaxOverrides, costs: ProductCosts| {
        let core = p.core();
        let sell = core.products.iter().find(|r| r.id == LIME).unwrap().sell;
        let buy = core
            .owner
            .as_ref()
            .unwrap()
            .buy_rates
            .iter()
            .find(|(id, _)| *id == LIME)
            .unwrap()
            .1;
        let Intent::SaveProduct(mut terms) = product(
            LIME,
            false,
            "Synthetic Lime",
            buy.minor_units(),
            sell.minor_units(),
            Some((buy.minor_units(), sell.minor_units())),
        ) else {
            unreachable!()
        };
        terms.tax = Some(tax);
        terms.costs = Some(costs);
        Intent::SaveProduct(terms)
    };
    let tax = ProductTaxOverrides {
        gst_rate: Some(500),
        cess: Some(1_200),
        hsn: Some(" 22021010 ".into()),
    };
    let costs = |average: Option<i64>, opening: Option<i64>| ProductCosts {
        average: average.map(alm_core::Money::from_minor_units),
        opening: opening.map(alm_core::Money::from_minor_units),
    };
    let first = save(&p, tax.clone(), costs(Some(5_000), Some(4_500)));
    p.owner("tax and costs", &first);
    let refused = save(&p, tax.clone(), costs(Some(-1), None));
    p.owner("negative average", &refused);
    let po = created(p.owner(
        "po",
        &purchase(
            "Synthetic Wholesale",
            "2025-05-03",
            &[("Synthetic Lime", Some(LIME), 10, 8_000)],
        ),
    ));
    let core = p.core();
    p.owner(
        "receive blends from the typed average",
        &receive(&core, po, Some("2025-05-04"), "2025-05-05", &[(4, 8_000)]),
    );
    let cleared = save(&p, ProductTaxOverrides::default(), costs(Some(0), None));
    p.owner("blank tax, average cleared", &cleared);
    let core = p.core();
    p.owner(
        "receive starts from the buy price",
        &receive(&core, po, Some("2025-05-05"), "2025-05-05", &[(6, 0)]),
    );
    let core = p.core();
    let bill = Bill {
        draft: 1,
        to: For::Customer(CUSTOMER),
        lines: &[(LIME, 3)],
        date: "2025-05-05",
        paid: 0,
        loading: 0,
    };
    p.owner("sell from the opening stock", &sale(&core, &bill));
    p.owner(
        "average again",
        &save(
            &p,
            ProductTaxOverrides::default(),
            costs(Some(6_100), Some(3_900)),
        ),
    );
    // A Piece line on another bill, then the Lime's first Pcs/Packet declaration: the sold
    // pieces are converted with the stock, each keeping the cost it was sold at though the
    // opening cost changed since, and both books give the lines the new pack.
    let core = p.core();
    let Intent::PostSale(mut piece) = sale(
        &core,
        &Bill {
            draft: 2,
            to: For::Customer(CUSTOMER),
            lines: &[(LIME, 1)],
            date: "2025-05-05",
            paid: 0,
            loading: 0,
        },
    ) else {
        unreachable!()
    };
    piece.draft.replace_line(
        std::num::NonZeroUsize::MIN,
        alm_core::DraftLine::new(
            alm_core::ProductId::new(LIME),
            std::num::NonZeroU32::new(2).unwrap(),
        )
        .with_unit(alm_core::SaleUnit::Piece)
        .with_rate(Some(alm_core::Money::from_minor_units(7_500))),
    );
    piece.prices = vec![alm_core::Money::from_minor_units(7_500)];
    p.owner("a Piece line", &Intent::PostSale(piece));
    let sell = p
        .core()
        .products
        .iter()
        .find(|r| r.id == LIME)
        .unwrap()
        .sell
        .minor_units();
    assert!(
        p.owner(
            "first Pcs/Packet after the cost change",
            &product_pack(LIME, false, "Synthetic Lime", sell, 6)
        )
        .is_some()
    );
    // The bill sold from the opening stock keeps its cost through a cancel, a restore and an
    // edit that takes one more packet at the new opening cost.
    let bill_id = alm_core::DraftId::new(1);
    p.owner(
        "cancel after the cost change",
        &Intent::CancelSale {
            draft: bill_id,
            reason: None,
        },
    );
    p.owner("restore", &Intent::RestoreSale { draft: bill_id });
    let edit = {
        use alm_core::confirmation::{BillEdit, EditedCrate, EditedLine};
        let shop = p.local.fixture();
        let (review, receipt) = shop.current_sale(Role::Owner, bill_id).unwrap();
        let draft = review.draft();
        let mut lines: Vec<EditedLine> = draft
            .lines()
            .iter()
            .zip(review.unit_prices())
            .enumerate()
            .map(|(index, (line, price))| EditedLine {
                keep: Some(index),
                line: *line,
                price: *price,
            })
            .collect();
        lines[0].line = alm_core::DraftLine::new(
            alm_core::ProductId::new(LIME),
            std::num::NonZeroU32::new(4).unwrap(),
        );
        Intent::EditBill {
            draft: bill_id,
            edit: Box::new(BillEdit {
                revision: shop.sale_revision(Role::Owner, bill_id).unwrap(),
                customer: draft.customer().clone(),
                date: draft.bill_date().unwrap(),
                mode: review.mode(),
                paid: receipt.received.unwrap(),
                loading_rate: review.loading_rate(),
                lines,
                crates: draft
                    .crate_rows()
                    .iter()
                    .enumerate()
                    .map(|(index, row)| EditedCrate {
                        keep: Some(index),
                        row: row.clone(),
                    })
                    .collect(),
                note: None,
            }),
        }
    };
    p.owner("edit one more packet", &edit);
    p.owner(
        "cancel the edited bill",
        &Intent::CancelSale {
            draft: bill_id,
            reason: None,
        },
    );
    p.owner(
        "restore the edited bill",
        &Intent::RestoreSale { draft: bill_id },
    );
    for (step, average) in [("automatic opening cost", 5_250), ("from the buy price", 0)] {
        let terms = save(
            &p,
            ProductTaxOverrides::default(),
            costs(Some(average), Some(0)),
        );
        p.owner(step, &terms);
    }
    p.finish();
}

/// `renameProductRefs` (L734-750): a renamed product's Godown row, alone, in other letters, beside
/// a row of the new name, and rows that are not its own; then crates saved without a name.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn product_rename_and_unnamed_crates() {
    let Some(mut p) = Pair::new("product_rename_and_unnamed_crates") else {
        return;
    };
    let row = |item: &str, cases: &str, note: &str| Intent::SaveGodown {
        item: item.into(),
        cases: cases.into(),
        note: note.into(),
    };
    let named = |item: &str| product(LIME, false, item, 3_000, 12_050, None);
    p.owner("its row", &row("Synthetic Lime", "7", "back rack"));
    p.owner("renamed", &named(" Synthetic Mango "));
    p.owner("in other letters", &named("synthetic MANGO"));
    p.owner("a row of another name", &row("Synthetic Guava", "5", ""));
    p.owner("onto that name", &named("Synthetic Guava"));
    p.owner("another row", &row("Synthetic Plum", "999999999", "front"));
    p.owner("onto a full row", &named("Synthetic Plum"));
    p.owner("the buy price alone", &named("Synthetic Plum"));
    p.owner("a row in other letters", &row("SYNTHETIC SODA", "2", ""));
    p.owner(
        "keeps its own name",
        &product(SODA, false, "Synthetic Cola", 3_000, 6_250, None),
    );
    p.owner("a name already taken", &named("synthetic cola"));
    p.run(Role::Manager, "a Manager", &named("Synthetic Kiwi"));
    for name in ["", "  ", " Party "] {
        let step = format!("a crate called {name:?}");
        let saved = p.run(
            Role::Manager,
            &step,
            &crate_terms(None, name, 40_000, &[(LIME, 2, false)]),
        );
        p.owner(
            "and edited without a name",
            &crate_terms(Some(created(saved)), "", 41_000, &[(LIME, 1, false)]),
        );
    }
    p.owner("no items", &crate_terms(None, "", 40_000, &[]));
    p.finish();
}

/// The shop's details: saved by the Owner from the version held, in one press with the loading
/// charge and the reorder level; refused on an outdated version, whichever command moved it, and
/// on figures no shop has; trimmed where the form trims; each device follows in both formats.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn shop_details() {
    use alm_core::Money;
    use alm_sync::ShopDetailsTerms;
    let Some(mut p) = Pair::new("shop_details") else {
        return;
    };
    let form = |version: u64| ShopDetailsTerms {
        version,
        name: " Synthetic \"Drinks\" & Co ".into(),
        tagline: "ठंडा — chilled".into(),
        owner: "Synthetic Proprietor".into(),
        mobile: "90000 00002".into(),
        address: "Shop 7,\nSynthetic Chowk\\Lane".into(),
        gstin: "\u{a0}\u{2003}09ZZZZZ9999Z1Z9 \t\n".into(),
        fssai: "\u{3000}12345 678901234\u{85}".into(),
        show_fssai: false,
        show_gstin: true,
        loading: Money::from_minor_units(150),
        reorder: 12,
    };
    let save = Intent::SaveShopDetails;
    p.run(Role::Manager, "a Manager", &save(form(0)));
    p.owner("a version not held", &save(form(1)));
    p.owner(
        "a charge below zero",
        &save(ShopDetailsTerms {
            loading: Money::from_minor_units(-1),
            ..form(0)
        }),
    );
    p.owner(
        "a level no product can have",
        &save(ShopDetailsTerms {
            reorder: 2_147_483_648,
            ..form(0)
        }),
    );
    p.owner("saved", &save(form(0)));
    let held = p.core().shop.unwrap();
    assert!(held.saved);
    assert_eq!(held.profile.gstin, "09ZZZZZ9999Z1Z9");
    assert_eq!(held.profile.fssai, "12345 678901234");
    p.owner("from the same form again", &save(form(0)));
    p.owner(
        "the loading charge alone",
        &Intent::SetLoadingDefault {
            rate: Money::from_minor_units(200),
        },
    );
    p.owner("from a form opened before it", &save(form(1)));
    p.owner(
        "the reorder level alone",
        &Intent::SetReorderDefault { level: 7 },
    );
    p.owner("from a form opened before that", &save(form(2)));
    p.owner(
        "every field blank",
        &save(ShopDetailsTerms {
            version: 3,
            name: String::new(),
            tagline: String::new(),
            owner: String::new(),
            mobile: String::new(),
            address: String::new(),
            gstin: "  ".into(),
            fssai: String::new(),
            show_fssai: true,
            show_gstin: false,
            loading: Money::from_minor_units(0),
            reorder: 0,
        }),
    );
    p.owner(
        "the highest figures",
        &save(ShopDetailsTerms {
            loading: Money::from_minor_units(i64::MAX),
            reorder: 2_147_483_647,
            ..form(4)
        }),
    );
    let log = p.core().owner.unwrap().book.activity;
    assert_eq!(log.len(), 3, "the three saves alone: {log:?}");
    p.finish();
}

/// The Godown list's ✕ (`removeRec("godown", …)`): a row goes by its name in any letters, once;
/// a Manager removes none; the name saved again is a new row; a renamed product's row goes under
/// the new name alone.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn godown_row_delete() {
    let Some(mut p) = Pair::new("godown_row_delete") else {
        return;
    };
    let row = |item: &str, cases: &str, note: &str| Intent::SaveGodown {
        item: item.into(),
        cases: cases.into(),
        note: note.into(),
    };
    let gone = |item: &str| Intent::DeleteGodown { item: item.into() };
    p.owner("a row", &row("Synthetic Lime", "7", "back rack"));
    p.owner("another row", &row("Ice Bags", "2", ""));
    p.run(Role::Manager, "a Manager", &gone("Synthetic Lime"));
    p.owner("a name without a row", &gone("Synthetic"));
    p.owner("a blank name", &gone("  "));
    p.owner("deleted in other letters", &gone(" synthetic LIME "));
    let left: Vec<_> = p.core().godown.into_iter().map(|g| g.item).collect();
    assert_eq!(left, ["Ice Bags"]);
    p.owner("deleted again", &gone("Synthetic Lime"));
    p.run(
        Role::Manager,
        "added again",
        &row("synthetic lime", "3", ""),
    );
    p.owner("and deleted", &gone("Synthetic Lime"));
    p.owner("a product's row", &row("Synthetic Soda", "5", "front"));
    p.owner(
        "its product renamed",
        &product(SODA, false, "Synthetic Cola", 3_000, 6_250, None),
    );
    p.owner("the old name", &gone("Synthetic Soda"));
    p.owner("the new name", &gone("synthetic cola"));
    p.finish();
}

/// DEC-035: bills sold before a product's first Pcs/Packet keep the pack they were sold with (a
/// Piece line, a Packet-only bill and a crate of loose pieces, each at ₹2 loading a packet): the
/// book reports it, a date-only edit moves nothing, 2 pieces to 3 take 6 of the new pack, the
/// crate twice over takes 12, and a cancel and Undo. Mirrors alm-core `tests/as_sold_packs.rs`.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn first_pack_after_sales() {
    use alm_core::confirmation::{BillEdit, EditedCrate, EditedLine};
    use alm_core::{CrateComponent, CrateRow, DraftId, DraftLine, ProductId, SaleUnit};
    use std::num::NonZeroU32;
    let Some(mut p) = Pair::new("first_pack_after_sales") else {
        return;
    };
    let n = |v: u32| NonZeroU32::new(v).unwrap();
    let bill = |draft: u64, packets: u32| Bill {
        draft,
        to: For::Customer(CUSTOMER),
        lines: if packets == 3 {
            &[(LIME, 3)]
        } else {
            &[(LIME, 1)]
        },
        date: "2025-04-30",
        paid: 0,
        loading: 200,
    };
    let loose = |crates: u32| {
        CrateRow::new(
            n(crates),
            vec![CrateComponent::new(
                ProductId::new(LIME),
                n(2),
                SaleUnit::Piece,
            )],
        )
        .with_price("Loose Two".into(), alm_core::Money::from_minor_units(2_500))
    };
    let pieces = |quantity: u32| {
        DraftLine::new(ProductId::new(LIME), n(quantity))
            .with_unit(SaleUnit::Piece)
            .with_rate(Some(alm_core::Money::from_minor_units(1_000)))
    };
    let core = p.core();
    let Intent::PostSale(mut piece) = sale(&core, &bill(1, 1)) else {
        unreachable!()
    };
    piece
        .draft
        .replace_line(std::num::NonZeroUsize::MIN, pieces(2));
    piece.prices = vec![alm_core::Money::from_minor_units(1_000)];
    p.owner("2 pieces with loading", &Intent::PostSale(piece));
    p.owner("3 packets with loading", &sale(&core, &bill(2, 3)));
    let Intent::PostSale(mut crated) = sale(&core, &bill(3, 1)) else {
        unreachable!()
    };
    let mut only = alm_core::ProvisionalDraft::new(crated.draft.id(), Vec::new())
        .with_customer(crated.draft.customer().clone())
        .with_bill_date(crated.draft.bill_date())
        .with_loading_rate(crated.draft.loading_rate());
    only.add_crate_row(loose(1));
    crated.draft = only;
    crated.prices = Vec::new();
    p.owner("a crate of two loose pieces", &Intent::PostSale(crated));
    let sell = p
        .core()
        .products
        .iter()
        .find(|r| r.id == LIME)
        .unwrap()
        .sell
        .minor_units();
    assert!(
        p.owner(
            "first Pcs/Packet after the sales",
            &product_pack(LIME, false, "Synthetic Lime", sell, 6)
        )
        .is_some()
    );
    let edit = |p: &Pair, draft: u64| {
        let shop = p.local.fixture();
        let id = DraftId::new(draft);
        let (review, receipt) = shop.current_sale(Role::Owner, id).unwrap();
        let d = review.draft();
        BillEdit {
            revision: shop.sale_revision(Role::Owner, id).unwrap(),
            customer: d.customer().clone(),
            date: d.bill_date().unwrap(),
            mode: review.mode(),
            paid: receipt.received.unwrap(),
            loading_rate: review.loading_rate(),
            lines: d
                .lines()
                .iter()
                .zip(review.unit_prices())
                .enumerate()
                .map(|(index, (line, price))| EditedLine {
                    keep: Some(index),
                    line: *line,
                    price: *price,
                })
                .collect(),
            crates: d
                .crate_rows()
                .iter()
                .enumerate()
                .map(|(index, row)| EditedCrate {
                    keep: Some(index),
                    row: row.clone(),
                })
                .collect(),
            note: None,
        }
    };
    let send = |p: &mut Pair, step: &str, draft: u64, edit: BillEdit| {
        p.owner(
            step,
            &Intent::EditBill {
                draft: DraftId::new(draft),
                edit: Box::new(edit),
            },
        )
    };
    let stock = |p: &Pair| {
        p.core()
            .owner
            .unwrap()
            .book
            .products
            .into_iter()
            .find(|x| x.id == LIME)
            .unwrap()
            .piece_qty
    };
    let declared = stock(&p);
    for draft in 1..=3 {
        let mut dated = edit(&p, draft);
        dated.date = alm_core::BillDate::new(2025, 5, 1).unwrap();
        send(&mut p, "only the date", draft, dated);
    }
    assert_eq!(stock(&p), declared, "a date-only edit moves nothing");
    let mut more = edit(&p, 1);
    more.lines[0].line = pieces(3);
    send(&mut p, "2 pieces to 3", 1, more);
    let mut twice = edit(&p, 3);
    twice.crates[0].row = loose(2);
    send(&mut p, "the crate twice over", 3, twice);
    assert_eq!(stock(&p), declared - 6 - 12);
    p.owner(
        "cancel",
        &Intent::CancelSale {
            draft: DraftId::new(1),
            reason: None,
        },
    );
    p.owner(
        "restore",
        &Intent::RestoreSale {
            draft: DraftId::new(1),
        },
    );
    p.finish();
}

/// Cash Book notes (HTML `goodsDesc`, `miscDesc`): a close with notes, an edit from before them
/// that keeps them, one that changes and clears them, a Manager's close of today with a note,
/// and a delete.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn cash_day_notes() {
    use alm_core::confirmation::manual_cashbook::CashDayNotes;
    let Some(mut p) = Pair::new("cash_day_notes") else {
        return;
    };
    let noted = |id: Option<u64>, date: &str, goods: &str, misc: &str| {
        let Intent::SaveCashDay {
            id, date, amounts, ..
        } = cash_day(id, date, 2_000, 0, 50)
        else {
            unreachable!()
        };
        Intent::SaveCashDay {
            id,
            date,
            amounts,
            notes: Some(CashDayNotes {
                goods: goods.into(),
                misc: misc.into(),
            }),
        }
    };
    p.owner(
        "close with notes",
        &noted(None, "2025-04-29", " Water Sure ", "Polythene"),
    );
    let id = p.core().cash_days.last().unwrap().id;
    p.owner(
        "edit from before notes",
        &cash_day(Some(id), "2025-04-29", 2_100, 0, 50),
    );
    p.owner("edit notes", &noted(Some(id), "2025-04-29", "", "Tea"));
    p.owner("another close", &noted(None, "2025-04-30", "Bread", ""));
    let last = p.core().cash_days.last().unwrap().id;
    p.owner("delete", &Intent::DeleteCashDay { id: last });
    p.finish();
}

/// A crate built on the bill (`openCrateBuilder`) alone on it posts through `post_sale` with one
/// crate row and no item line, for the Owner and a Manager: edits with the same contents at
/// another price and with other contents, a cancel and a restore.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn one_off_crate_bills() {
    use alm_core::confirmation::{BillEdit, EditedCrate};
    use alm_core::{CrateComponent, CrateRow, DraftId, ProductId, SaleUnit};
    use std::num::NonZeroU32;
    let Some(mut p) = Pair::new("one_off_crate_bills") else {
        return;
    };
    let n = |v: u32| NonZeroU32::new(v).unwrap();
    let row = |crates: u32, lime: u32, soda: u32, rate: i64| {
        CrateRow::new(
            n(crates),
            vec![
                CrateComponent::new(ProductId::new(LIME), n(lime), SaleUnit::Case),
                CrateComponent::new(ProductId::new(SODA), n(soda), SaleUnit::Piece),
            ],
        )
        .with_price(
            "Built Crate".into(),
            alm_core::Money::from_minor_units(rate),
        )
    };
    let post = |p: &Pair, draft: u64, crate_row: CrateRow| {
        let core = p.core();
        let Intent::PostSale(mut sale) = sale(
            &core,
            &Bill {
                draft,
                to: For::Customer(CUSTOMER),
                lines: &[(LIME, 1)],
                date: "2025-04-30",
                paid: 0,
                loading: 0,
            },
        ) else {
            unreachable!()
        };
        let mut only = alm_core::ProvisionalDraft::new(sale.draft.id(), Vec::new())
            .with_customer(sale.draft.customer().clone())
            .with_bill_date(sale.draft.bill_date());
        only.add_crate_row(crate_row);
        sale.draft = only;
        sale.prices = Vec::new();
        Intent::PostSale(sale)
    };
    let edit = |p: &Pair, draft: u64, keep: Option<usize>, crate_row: CrateRow| {
        let shop = p.local.fixture();
        let id = DraftId::new(draft);
        let (review, receipt) = shop.current_sale(Role::Owner, id).unwrap();
        let d = review.draft();
        Intent::EditBill {
            draft: id,
            edit: Box::new(BillEdit {
                revision: shop.sale_revision(Role::Owner, id).unwrap(),
                customer: d.customer().clone(),
                date: d.bill_date().unwrap(),
                mode: review.mode(),
                paid: receipt.received.unwrap(),
                loading_rate: review.loading_rate(),
                lines: Vec::new(),
                crates: vec![EditedCrate {
                    keep,
                    row: crate_row,
                }],
                note: None,
            }),
        }
    };
    let owner = post(&p, 61, row(1, 2, 3, 26_000));
    p.owner("owner posts a built crate", &owner);
    let manager = post(&p, 62, row(2, 1, 4, 18_000));
    assert!(
        p.run(Role::Manager, "a manager posts one", &manager)
            .is_some()
    );
    let priced = edit(&p, 61, Some(0), row(1, 2, 3, 24_000));
    p.owner("same contents, another price", &priced);
    let changed = edit(&p, 62, None, row(2, 2, 2, 20_000));
    assert!(p.run(Role::Manager, "other contents", &changed).is_some());
    let cancel = |draft: u64| Intent::CancelSale {
        draft: DraftId::new(draft),
        reason: None,
    };
    assert!(
        p.run(Role::Manager, "a manager cancels", &cancel(62))
            .is_some()
    );
    p.owner("the owner cancels", &cancel(61));
    p.owner(
        "restore",
        &Intent::RestoreSale {
            draft: DraftId::new(62),
        },
    );
    p.owner(
        "restore",
        &Intent::RestoreSale {
            draft: DraftId::new(61),
        },
    );
    p.finish();
}

/// Customers and payments (DEC-042): a stale rename, then one with a GSTIN and an opening that
/// the customer's bill and payments follow, a payment's note, the Manager's limits, a bill under
/// the old name (stale), a delete refused while owed and one done, and nothing new for the
/// deleted customer until the name is added again.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn customers_and_payments() {
    use alm_core::confirmation::owner_billing::CustomerContact;
    use differential::script::{day, rs};
    let Some(mut p) = Pair::new("customers_and_payments") else {
        return;
    };
    let contact = |id: Option<&str>, name: &str| CustomerContact {
        id: id.map(str::to_owned),
        name: name.into(),
        ..Default::default()
    };
    let bill = |draft: u64, to: (&'static str, &'static str)| Bill {
        draft,
        to: For::Customer(to),
        lines: &[(LIME, 1)],
        date: "2025-04-10",
        paid: 2_050,
        loading: 0,
    };
    let core = p.core();
    p.owner("bill", &sale(&core, &bill(1, CUSTOMER)));
    p.owner(
        "payment with a note",
        &Intent::RecordReceipt {
            customer: CUSTOMER.0.into(),
            date: day("2025-04-11"),
            amount: rs(1_000),
            online: false,
            note: "UPI ref 42".into(),
        },
    );
    p.owner("payment", &receipt(CUSTOMER.0, "2025-04-11", 500, true));
    p.owner(
        "stale rename",
        &Intent::SaveCustomer(CustomerContact {
            was: Some("Someone Else".into()),
            ..contact(Some(CUSTOMER.0), "Synthetic Corner")
        }),
    );
    p.owner(
        "rename",
        &Intent::SaveCustomer(CustomerContact {
            was: Some(CUSTOMER.1.into()),
            gstin: Some("27AAAPL1234C1ZV".into()),
            opening: Some(rs(-5_050)),
            mobile: "90000 00001".into(),
            ..contact(Some(CUSTOMER.0), "Synthetic Corner")
        }),
    );
    p.run(
        Role::Manager,
        "manager rename",
        &Intent::SaveCustomer(CustomerContact {
            was: Some("Synthetic Corner".into()),
            ..contact(Some(CUSTOMER.0), "Synthetic Two")
        }),
    );
    p.run(
        Role::Manager,
        "manager contact",
        &Intent::SaveCustomer(CustomerContact {
            mobile: "90000 00009".into(),
            ..contact(Some(CUSTOMER.0), "Synthetic Corner")
        }),
    );
    let core = p.core();
    p.owner("bill under the old name", &sale(&core, &bill(2, CUSTOMER)));
    let renamed = (CUSTOMER.0, "Synthetic Corner");
    p.owner("bill under the new name", &sale(&core, &bill(2, renamed)));
    p.owner(
        "delete refused while owed",
        &Intent::DeleteCustomer {
            id: CUSTOMER.0.into(),
        },
    );
    p.owner(
        "new customer with a GSTIN and an opening",
        &Intent::SaveCustomer(CustomerContact {
            gstin: Some("09ABCDE1234F1Z5".into()),
            opening: Some(rs(2_500)),
            ..contact(None, "Synthetic Depot")
        }),
    );
    p.owner(
        "delete",
        &Intent::DeleteCustomer {
            id: MARKET.0.into(),
        },
    );
    p.owner(
        "payment for the deleted",
        &receipt(MARKET.0, "2025-04-12", 100, false),
    );
    p.owner(
        "opening for the deleted",
        &Intent::SaveOpening {
            customer: MARKET.0.into(),
            amount: Some(rs(100)),
            date: None,
        },
    );
    p.owner("bill for the deleted", &sale(&core, &bill(3, MARKET)));
    p.owner(
        "the name again",
        &Intent::SaveCustomer(contact(None, MARKET.1)),
    );
    p.finish();
}

/// A bill's note (L3834-3840) on a bill, a Manager's bill and a crate bill, kept by an edit from
/// before notes, changed by one naming it and cleared by a blank one.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn bill_note() {
    use alm_core::confirmation::{BillEdit, EditedLine};
    use alm_core::{DraftId, ProductId};
    let Some(mut p) = Pair::new("bill_note") else {
        return;
    };
    let noted = |core: &alm_core::projection::ProjectionSnapshot, draft: u64, note: &str| {
        let bill = Bill {
            draft,
            to: For::Customer(CUSTOMER),
            lines: &[(LIME, 1)],
            date: "2025-04-10",
            paid: 0,
            loading: 0,
        };
        let Intent::PostSale(mut terms) = sale(core, &bill) else {
            unreachable!("a sale")
        };
        terms.draft = terms.draft.with_note(note);
        Intent::PostSale(terms)
    };
    let core = p.core();
    p.owner("bill with a note", &noted(&core, 1, "delivered by Ravi"));
    p.run(
        Role::Manager,
        "Manager's bill with a note",
        &noted(&core, 2, "gate 2"),
    );
    let template = created(p.owner(
        "crate",
        &crate_terms(None, "Synthetic Crate", 31_000, &[(LIME, 1, false)]),
    ));
    let Intent::SellCrate(mut crated) =
        crate_sale(3, template, 1, CUSTOMER, 0, 31_000, &[(LIME, 1, false)])
    else {
        unreachable!("a crate sale")
    };
    crated.note = "by tempo".into();
    p.owner("crate bill with a note", &Intent::SellCrate(crated));
    let edit = |p: &Pair, note: Option<&str>| {
        let shop = p.local.fixture();
        let id = DraftId::new(1);
        let (review, receipt) = shop.current_sale(Role::Owner, id).unwrap();
        let d = review.draft();
        Intent::EditBill {
            draft: id,
            edit: Box::new(BillEdit {
                revision: shop.sale_revision(Role::Owner, id).unwrap(),
                customer: d.customer().clone(),
                date: d.bill_date().unwrap(),
                mode: review.mode(),
                paid: receipt.received.unwrap(),
                loading_rate: review.loading_rate(),
                lines: vec![EditedLine {
                    keep: Some(0),
                    line: alm_core::DraftLine::new(ProductId::new(LIME), std::num::NonZeroU32::MIN),
                    price: review.unit_prices()[0],
                }],
                crates: Vec::new(),
                note: note.map(str::to_owned),
            }),
        }
    };
    p.owner("edit from before notes", &edit(&p, None));
    p.owner("edit the note", &edit(&p, Some("by Ram")));
    p.run(
        Role::Manager,
        "Manager clears the note",
        &edit(&p, Some("")),
    );
    p.finish();
}

/// Where each lot came from (DEC-042): an order received in two parts on two lines, at a typed
/// rate and at the order's; a count that finds more, at the shortage's cost; then a first
/// Pcs/Packet declaration that converts the pieces first put in each lot.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn lot_sources() {
    let Some(mut p) = Pair::new("lot_sources") else {
        return;
    };
    let po = created(p.owner(
        "po",
        &purchase(
            "Synthetic Depot",
            "2025-02-01",
            &[
                ("Synthetic Lime", Some(LIME), 10, 6_500),
                ("Synthetic Soda", Some(SODA), 6, 3_600),
            ],
        ),
    ));
    let core = p.core();
    p.owner(
        "receive a part",
        &receive(
            &core,
            po,
            Some("2025-02-02"),
            "2025-02-03",
            &[(4, 0), (2, 3_700)],
        ),
    );
    let core = p.core();
    p.owner(
        "receive the rest",
        &receive(
            &core,
            po,
            Some("2025-02-03"),
            "2025-02-03",
            &[(6, 6_800), (4, 0)],
        ),
    );
    let core = p.core();
    let soda = on_hand(&core, SODA);
    p.owner(
        "a count finds more",
        &count(&core, SODA, soda + 3, None, "2025-02-04"),
    );
    let sell = p
        .core()
        .products
        .iter()
        .find(|r| r.id == LIME)
        .unwrap()
        .sell
        .minor_units();
    p.owner(
        "first Pcs/Packet",
        &product_pack(LIME, false, "Synthetic Lime", sell, 6),
    );
    p.finish();
}

/// D5 (L8266): counts on two products in one day, Lime, Soda, Soda; both books number them in
/// the order they were saved, across products.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn count_order() {
    let Some(mut p) = Pair::new("count_order") else {
        return;
    };
    for (step, product, by) in [
        ("lime", LIME, -1),
        ("soda", SODA, -2),
        ("soda again", SODA, 3),
    ] {
        let core = p.core();
        let counted = on_hand(&core, product) + by;
        p.owner(step, &count(&core, product, counted, None, "2025-04-30"));
    }
    let book = p.core().owner.unwrap().book;
    let seq = |id: u64| -> Vec<_> {
        let product = book.products.iter().find(|p| p.id == id).unwrap();
        product.counts.iter().map(|c| c.seq.unwrap()).collect()
    };
    assert!(seq(LIME)[0] < seq(SODA)[0] && seq(SODA)[0] < seq(SODA)[1]);
    p.finish();
}

/// E3: an order's edits count, raised by the form saved over it, a receipt, a close and a
/// supplier rename, is the same in both books; a stale edit and an edit of an order no longer
/// Pending are refused by both.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn purchase_order_edits() {
    let Some(mut p) = Pair::new("purchase_order_edits") else {
        return;
    };
    let lines = |ordered| [("Synthetic Lime", Some(LIME), ordered, 6_500)];
    let po = created(p.owner("po", &purchase("Synthetic Depot", "2025-02-01", &lines(10))));
    let edit = |edits: u64, ordered: u32| {
        let Intent::SavePurchaseOrder(terms) =
            purchase("Synthetic Wholesale", "2025-02-01", &lines(ordered))
        else {
            unreachable!("a purchase order");
        };
        Intent::EditPurchaseOrder { po, edits, terms }
    };
    p.owner("edit", &edit(0, 12));
    assert!(p.owner("stale edit", &edit(0, 8)).is_none());
    let core = p.core();
    p.owner(
        "receive",
        &receive(&core, po, Some("2025-02-02"), "2025-02-03", &[(4, 0)]),
    );
    assert!(p.owner("edit after a receipt", &edit(2, 8)).is_none());
    let core = p.core();
    p.owner(
        "close",
        &Intent::ClosePurchaseOrder {
            po,
            remaining: differential::script::remaining(&core, po),
        },
    );
    let book = p.core().owner.unwrap().book;
    let order = book.purchasing.orders.iter().find(|o| o.id == po).unwrap();
    let supplier = order.supplier;
    p.owner(
        "rename supplier",
        &Intent::EditSupplier {
            id: supplier,
            name: "Synthetic Renamed".into(),
            mobile: String::new(),
            note: String::new(),
        },
    );
    let book = p.core().owner.unwrap().book;
    let order = book.purchasing.orders.iter().find(|o| o.id == po).unwrap();
    assert_eq!(
        (order.supplier_name.as_str(), order.edits),
        ("Synthetic Renamed", 4)
    );
    p.finish();
}

/// E5: an order received on and partly sold is deleted, with a bill cancelled before and
/// restored after, a count since and a later order covering what the bills are short; both
/// books, stock, shorts and every bill's cost stay the same in the core and in SQL.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn purchase_order_delete() {
    let Some(mut p) = Pair::new("purchase_order_delete") else {
        return;
    };
    let edits = |p: &Pair, po: u64| {
        let book = p.core().owner.unwrap().book;
        book.purchasing
            .orders
            .iter()
            .find(|o| o.id == po)
            .unwrap()
            .edits
    };
    let lime = |ordered| [("Synthetic Lime", Some(LIME), ordered, 6_500)];
    let po = created(p.owner("po", &purchase("Synthetic Depot", "2025-02-01", &lime(30))));
    let core = p.core();
    p.owner(
        "receive",
        &receive(&core, po, Some("2025-02-02"), "2025-02-03", &[(10, 0)]),
    );
    let core = p.core();
    let sold = on_hand(&core, LIME) - 4;
    let first = Bill {
        draft: 81,
        to: For::Customer(CUSTOMER),
        lines: &[(LIME, u32::try_from(sold).unwrap() - 3)],
        date: "2025-02-04",
        paid: 0,
        loading: 0,
    };
    p.owner("bill into the order's lot", &sale(&core, &first));
    let core = p.core();
    let second = Bill {
        draft: 82,
        lines: &[(LIME, 3)],
        ..first
    };
    p.owner("a second bill", &sale(&core, &second));
    p.owner(
        "cancel the second",
        &Intent::CancelSale {
            draft: alm_core::DraftId::new(82),
            reason: None,
        },
    );
    let core = p.core();
    let counted = on_hand(&core, LIME) - 2;
    p.owner(
        "count down",
        &count(&core, LIME, counted, None, "2025-02-05"),
    );
    let later = created(p.owner(
        "later po",
        &purchase("Synthetic Depot", "2025-02-06", &lime(20)),
    ));
    let core = p.core();
    p.owner(
        "receive later",
        &receive(
            &core,
            later,
            Some("2025-02-06"),
            "2025-02-06",
            &[(5, 6_800)],
        ),
    );
    assert!(
        p.owner(
            "stale delete",
            &Intent::DeletePurchaseOrder { po, edits: 0 }
        )
        .is_none()
    );
    let count = edits(&p, po);
    p.owner("delete", &Intent::DeletePurchaseOrder { po, edits: count });
    p.owner(
        "restore the second",
        &Intent::RestoreSale {
            draft: alm_core::DraftId::new(82),
        },
    );
    let count = edits(&p, later);
    p.owner(
        "delete the later",
        &Intent::DeletePurchaseOrder {
            po: later,
            edits: count,
        },
    );
    // A new product with no buy price, received at no rate: once its order is deleted, a
    // shortage no longer costs the order's rate. Then one deleted between receipt and delete.
    for (id, item, sold) in [(3, "Synthetic New", true), (4, "Synthetic Gone", false)] {
        p.owner(item, &product(id, true, item, 0, 9_000, None));
        let line = [(item, Some(id), 6, 6_500)];
        let po = created(p.owner("its po", &purchase("Synthetic Depot", "2025-02-07", &line)));
        let core = p.core();
        p.owner(
            "its receipt",
            &receive(&core, po, Some("2025-02-07"), "2025-02-07", &[(6, 0)]),
        );
        if !sold {
            p.owner("delete the product", &Intent::DeleteProduct { id });
        }
        let count = edits(&p, po);
        p.owner(
            "delete its order",
            &Intent::DeletePurchaseOrder { po, edits: count },
        );
        if sold {
            let core = p.core();
            let short = Bill {
                draft: 83,
                to: For::Customer(CUSTOMER),
                lines: &[(id, 2)],
                date: "2025-02-08",
                paid: 0,
                loading: 0,
            };
            p.owner("sell it short", &sale(&core, &short));
        }
    }
    p.finish();
}

/// A shop with every kind of record goes out as a file: both authorities take it holding nothing,
/// send the same rows, and agree on all the shop does next.
#[test]
#[ignore = "requires local ALM_PG_URL"]
fn filled_from_a_backup() {
    let Some(mut p) = Pair::new("every_kind") else {
        return;
    };
    conformance::filled::every_kind(&mut p);
    let rows = p.sql_rows();
    // Two servers' transactions would wait for each other.
    p.finish();
    let mut p = Pair::filled("filled", &rows).expect("the disposable database");
    conformance::filled::goes_on(&mut p);
    p.finish();
}
