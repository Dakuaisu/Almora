use std::num::NonZeroU32;

use alm_core::confirmation::manual_cashbook::CashBookAmounts;
use alm_core::{
    BillDate, DraftCustomer, DraftCustomerId, DraftId, DraftLine, Money, ProductId,
    ProvisionalDraft,
};

use super::{
    CrateTerms, Intent, Outcome, ProductTerms, PurchaseLineTerms, PurchaseOrderTerms, SaleIntent,
    SaleReceipt, ShopDetailsTerms,
};

#[test]
fn canonical_text_round_trips_and_rejects_other_text() {
    let draft = ProvisionalDraft::new(
        DraftId::new(7),
        vec![DraftLine::new(
            ProductId::new(1),
            NonZeroU32::new(2).unwrap(),
        )],
    )
    .with_customer(DraftCustomer::Selected {
        id: DraftCustomerId::new("batch1-customer".into()),
        name: "Synthetic Customer: A&B".into(),
    })
    .with_bill_date(Some(BillDate::new(2025, 4, 30).unwrap()));
    let sale = Intent::PostSale(SaleIntent {
        draft,
        date: BillDate::new(2025, 4, 30).unwrap(),
        paid: Money::from_minor_units(2_000),
        prices: vec![Money::from_minor_units(12_050)],
        mode: alm_core::confirmation::PaymentMode::Cash,
    });
    let text = sale.canonical();
    assert_eq!(
        text,
        "sale draft=7 customer=s:batch1-customer:Synthetic%20Customer%3A%20A%26B billdate=2025-04-30 date=2025-04-30 paid=2000 lines=1x2@12050"
    );
    assert_eq!(Intent::parse(&text), Some(sale.clone()));
    assert_eq!(
        sale.supabase_terms().unwrap(),
        r#"{"draft_id": "7", "lines": [{"product_id": 1, "quantity": 2, "unit_price_minor": 12050}]}"#
    );
    for intent in [
        Intent::CancelSale {
            draft: alm_core::DraftId::new(7),
            reason: None,
        },
        Intent::EditSale {
            draft: alm_core::DraftId::new(7),
            lines: vec![(3, 11_800)],
        },
        Intent::RecordReceipt {
            customer: "batch1-market".into(),
            date: BillDate::new(2025, 5, 1).unwrap(),
            amount: Money::from_minor_units(3_050),
            online: true,
            note: String::new(),
        },
        Intent::SaveCashDay {
            id: None,
            date: BillDate::new(2025, 4, 30).unwrap(),
            amounts: CashBookAmounts::ZERO,
            notes: None,
        },
    ] {
        assert_eq!(Intent::parse(&intent.canonical()), Some(intent));
    }
    let day = BillDate::new(2025, 4, 30).unwrap();
    for intent in [
        Intent::SaveProduct(ProductTerms {
            id: 3,
            new: false,
            item: "Orange: 1,5 L".into(),
            brand: String::new(),
            buy: Money::from_minor_units(3_000),
            sell: Money::from_minor_units(4_700),
            reorder: None,
            reviewed: Some((
                Money::from_minor_units(3_000),
                Money::from_minor_units(4_500),
            )),
            pack: None,
            label: None,
            tax: None,
            costs: None,
        }),
        Intent::SetSupplierPrices {
            product: 3,
            rates: vec![(0, None), (2, Some(Money::from_minor_units(2_950)))],
        },
        Intent::SavePurchaseOrder(PurchaseOrderTerms {
            supplier: Some((None, "~".into())),
            date: None,
            note: "a=b c".into(),
            lines: vec![PurchaseLineTerms {
                item: "Soda, 1:2".into(),
                product: None,
                ordered: 10.into(),
                rate: Money::from_minor_units(3_600),
            }],
        }),
        Intent::DeletePurchaseOrder { po: 4, edits: 7 },
        Intent::EditPurchaseOrder {
            po: 2,
            edits: 3,
            terms: PurchaseOrderTerms {
                supplier: Some((Some(1), "Depot = 2".into())),
                date: Some(day),
                note: String::new(),
                lines: vec![PurchaseLineTerms {
                    item: "Soda".into(),
                    product: Some(2),
                    ordered: 6.into(),
                    rate: Money::from_minor_units(0),
                }],
            },
        },
        Intent::ReceivePurchaseOrder {
            po: 0,
            date: Some(day),
            today: day,
            lines: vec![(4.into(), Money::from_minor_units(2_950))],
            remaining: vec![10.into()],
        },
        Intent::ClosePurchaseOrder {
            po: 0,
            remaining: Vec::new(),
        },
        Intent::SaveCrate(CrateTerms {
            id: Some(1),
            name: "Party".into(),
            price: Money::from_minor_units(40_000),
            components: vec![(1, 2.into(), false), (2, 1.into(), true)],
        }),
        Intent::SaveOpening {
            customer: "batch1-market".into(),
            amount: Some(Money::from_minor_units(-500)),
            date: None,
        },
        Intent::SaveGodown {
            item: "Soda".into(),
            cases: " 9".into(),
            note: String::new(),
        },
        Intent::DeleteGodown {
            item: "Soda 5% = small".into(),
        },
        Intent::CountStock {
            product: 2,
            counted: 37,
            fridge: None,
            date: day,
            reason: Some("damage".into()),
            note: None,
            on_hand: 40,
            loose: None,
            on_hand_pieces: None,
            pack: None,
        },
        Intent::SaveGstBill {
            bill: r#"{"id":2}"#.into(),
        },
        Intent::ImportGstBill {
            bill: None,
            deleted: Some(6),
        },
        Intent::DeleteProduct { id: 4 },
        Intent::AddSupplier {
            name: "X Y".into(),
            mobile: String::new(),
            note: String::new(),
        },
        Intent::DeleteCrate { id: 1 },
        Intent::SetReorderDefault { level: 7 },
        Intent::RecordRestore,
        Intent::FillFromBackup(Box::new(crate::ShopFill {
            checkpoint: 12,
            rows: r#"{"customers":[{"name":"X = Y, 5%\nठंडा"}]}"#.into(),
        })),
        Intent::ImportLegacy(Box::new(alm_core::legacy::import::ImportPlan {
            digest: "ab".into(),
            version: "legacy-map-1".into(),
            records: vec![alm_core::legacy::import::PlannedRecord {
                kind: "customer".into(),
                legacy_id: "c 1,%".into(),
                body: serde_json::json!({"name": "X Y", "openingBalance": 150}),
                refs: vec![("product".into(), "p_1".into())],
                source: "/customers/0".into(),
            }],
            quarantine: vec![alm_core::legacy::import::PlannedQuarantine {
                kind: "payment".into(),
                legacy_id: "pay_9".into(),
                reason: "no legacy ID".into(),
                source: String::new(),
            }],
            source: "{\"products\": [1]}".into(),
        })),
        Intent::ResolveLegacyQuarantine(Box::new(alm_core::legacy::resolve::QuarantineDecision {
            manifest: 1,
            entry: 3,
            kind: "payment".into(),
            legacy_id: "pay 4,%".into(),
            decision: alm_core::legacy::resolve::Decision::ImportCorrected,
            body: Some(serde_json::json!({"amount": 1001})),
            reason: "rounded = ok".into(),
        })),
        Intent::CancelGstBill { id: 2 },
        Intent::DeleteGstBill { id: 2 },
    ] {
        assert_eq!(Intent::parse(&intent.canonical()), Some(intent));
    }
    assert_eq!(Outcome::parse("created id=2"), Some(Outcome::Created(2)));
    assert_eq!(Intent::parse("cancel draft=7 extra=1"), None);
    assert_eq!(Intent::parse("cancel draft=07"), None);
    let outcome = Outcome::Sale(SaleReceipt {
        draft: alm_core::DraftId::new(7),
        invoice: 3,
        quantity: 2,
        total: Money::from_minor_units(24_100),
    });
    assert_eq!(Outcome::parse(&outcome.canonical()), Some(outcome));
}

#[test]
fn product_codec_keeps_older_saves_without_a_pack_and_round_trips_pcs_per_packet() {
    let older = Intent::SaveProduct(ProductTerms {
        id: 3,
        new: true,
        item: "Synthetic Six Pack".into(),
        brand: String::new(),
        buy: Money::from_minor_units(3_000),
        sell: Money::from_minor_units(6_000),
        reorder: None,
        reviewed: None,
        pack: None,
        label: None,
        tax: None,
        costs: None,
    });
    let text = older.canonical();
    assert!(!text.contains("pack="), "{text}");
    assert_eq!(Intent::parse(&text), Some(older.clone()));
    assert!(crate::wire::command(&older).1.get("pack").is_none());

    let Intent::SaveProduct(terms) = older else {
        unreachable!()
    };
    let six = Intent::SaveProduct(ProductTerms {
        pack: NonZeroU32::new(6),
        ..terms
    });
    assert_eq!(six.canonical(), format!("{text} pack=6"));
    assert_eq!(Intent::parse(&six.canonical()), Some(six.clone()));
    assert_eq!(crate::wire::command(&six).1["pack"], 6);
    assert_eq!(Intent::parse(&format!("{text} pack=0")), None);
}

#[test]
fn count_codec_preserves_old_lines_and_round_trips_exact_reviews() {
    let old = "count product=2 counted=37 fridge=~ date=2025-04-30 reason=damage note=~ onhand=40";
    let mut intent = Intent::parse(old).unwrap();
    assert_eq!(intent.canonical(), old);
    let (_, old_terms) = crate::wire::command(&intent);
    assert_eq!(
        old_terms,
        serde_json::json!({"product_id":2,"counted":37,"fridge":null,
        "date":"2025-04-30","reason":"damage","note":null,"on_hand":40})
    );
    if let Intent::CountStock {
        loose,
        on_hand_pieces,
        pack,
        ..
    } = &mut intent
    {
        *loose = Some(2);
        *on_hand_pieces = Some(243);
        *pack = Some(6);
    } else {
        panic!("count intent expected");
    }
    let (function, terms) = crate::wire::command(&intent);
    assert_eq!(function, "count_stock");
    assert_eq!(terms["loose_piece_qty"], 2);
    assert_eq!(terms["on_hand_piece_qty"], 243);
    assert_eq!(terms["pack_size"], 6);
    assert_eq!(
        intent.canonical(),
        format!("{old} loose=2 pieces=243 pack=6")
    );
    assert_eq!(Intent::parse(&intent.canonical()), Some(intent));
}

#[test]
fn a_count_below_zero_round_trips_its_signs() {
    let text = "count product=9 counted=-3 fridge=~ date=2025-07-03 reason=count note=~ onhand=-4 loose=3 pieces=-19 pack=6";
    let intent = Intent::parse(text).unwrap();
    assert_eq!(intent.canonical(), text);
    assert!(matches!(
        intent,
        Intent::CountStock {
            counted: -3,
            on_hand: -4,
            loose: Some(3),
            on_hand_pieces: Some(-19),
            pack: Some(6),
            ..
        }
    ));
    let (function, terms) = crate::wire::command(&intent);
    assert_eq!(function, "count_stock");
    assert_eq!(
        terms,
        serde_json::json!({"product_id": 9, "counted": -3, "fridge": null, "date": "2025-07-03",
            "reason": "count", "note": null, "on_hand": -4, "loose_piece_qty": 3,
            "on_hand_piece_qty": -19, "pack_size": 6})
    );
    for bad in [
        text.replace("counted=-3", "counted=+3"),
        text.replace("counted=-3", "counted=-03"),
        text.replace("onhand=-4", "onhand=-0"),
        text.replace("pieces=-19", "pieces=+19"),
        text.replace("loose=3", "loose=-3"),
        text.replace("pack=6", "pack=-6"),
    ] {
        assert_eq!(Intent::parse(&bad), None, "{bad}");
    }
}

/// A walk-in sale's request text and wire terms are the typed-customer forms the codec always
/// had: queued walk-in requests replay byte for byte, and no customer ID is sent.
#[test]
fn a_walk_in_sale_keeps_the_typed_customer_text_and_sends_no_customer_id() {
    let draft = ProvisionalDraft::new(
        DraftId::new(9),
        vec![DraftLine::new(
            ProductId::new(1),
            NonZeroU32::new(2).unwrap(),
        )],
    )
    .with_customer(DraftCustomer::Typed(alm_core::confirmation::WALK_IN.into()))
    .with_bill_date(Some(BillDate::new(2025, 4, 30).unwrap()));
    let sale = Intent::PostSale(SaleIntent {
        draft,
        date: BillDate::new(2025, 4, 30).unwrap(),
        paid: Money::from_minor_units(24_100),
        prices: vec![Money::from_minor_units(12_050)],
        mode: alm_core::confirmation::PaymentMode::Cash,
    });
    let text = sale.canonical();
    assert_eq!(
        text,
        "sale draft=9 customer=t:Local%20-%20Neighbor billdate=2025-04-30 date=2025-04-30 paid=24100 lines=1x2@12050"
    );
    assert_eq!(Intent::parse(&text), Some(sale.clone()));
    let (function, terms) = crate::wire::command(&sale);
    assert_eq!(function, "post_sale");
    assert_eq!(
        terms,
        serde_json::json!({"draft_id": "9", "lines": [{"product_id": 1, "quantity": 2,
            "unit_price_minor": 12050}], "customer": "Local - Neighbor",
            "date": "2025-04-30", "paid_minor": 24100})
    );
    assert!(terms.get("customer_id").is_none());
}

#[test]
fn product_codec_keeps_older_saves_without_a_label_and_round_trips_pack_size_unit_and_mrp() {
    let older = "product id=3 new=0 item=Six brand=Co buy=3000 sell=6000 reorder=~ was=~ pack=6";
    let parsed = Intent::parse(older).unwrap();
    let Intent::SaveProduct(terms) = &parsed else {
        panic!("{parsed:?}");
    };
    assert_eq!(terms.label, None);
    assert_eq!(parsed.canonical(), older, "replayed byte for byte");
    let (_, json) = crate::wire::command(&parsed);
    assert!(json.get("label").is_none(), "{json}");

    let mut with_label = terms.clone();
    with_label.label = Some(alm_core::confirmation::ProductLabel {
        pack_size: "500 ml: x".into(),
        uom: "Bottle".into(),
        mrp: Some(Money::from_minor_units(1_250)),
    });
    let intent = Intent::SaveProduct(with_label.clone());
    let text = intent.canonical();
    assert_eq!(text, format!("{older} label=500%20ml%3A%20x:Bottle:1250"));
    assert_eq!(Intent::parse(&text), Some(intent.clone()));
    let (_, json) = crate::wire::command(&intent);
    assert_eq!(
        json["label"],
        serde_json::json!({"pack_size": "500 ml: x", "uom": "Bottle", "mrp_minor": 1250})
    );
    with_label.label.as_mut().unwrap().mrp = None;
    let blank = Intent::SaveProduct(with_label);
    assert!(
        blank
            .canonical()
            .ends_with(" label=500%20ml%3A%20x:Bottle:~")
    );
    assert_eq!(Intent::parse(&blank.canonical()), Some(blank.clone()));
    for bad in [
        format!("{older} label=a:b"),
        format!("{older} label=a:b:-5"),
        format!("{older} label=a:b:x"),
    ] {
        assert_eq!(Intent::parse(&bad), None, "{bad}");
    }
}

#[test]
fn sale_codec_keeps_older_lines_and_marks_piece_and_typed_lines() {
    let day = BillDate::new(2025, 4, 30).unwrap();
    let older = "sale draft=7 customer=s:c:C billdate=2025-04-30 date=2025-04-30 paid=0 lines=1x2@12050,2x1@5900 load=149";
    let parsed = Intent::parse(older).unwrap();
    assert_eq!(parsed.canonical(), older, "replayed byte for byte");
    let Intent::PostSale(sale) = &parsed else {
        panic!("{parsed:?}");
    };
    assert!(sale.draft.lines().iter().all(|line| !line.has_terms()));
    let (_, json) = crate::wire::command(&parsed);
    assert_eq!(
        json["lines"],
        serde_json::json!([
            {"product_id": 1, "quantity": 2, "unit_price_minor": 12050},
            {"product_id": 2, "quantity": 1, "unit_price_minor": 5900}
        ])
    );

    let lines = vec![
        DraftLine::new(ProductId::new(1), NonZeroU32::new(4).unwrap())
            .with_unit(alm_core::SaleUnit::Piece),
        DraftLine::new(ProductId::new(2), NonZeroU32::new(1).unwrap())
            .with_rate(Some(Money::from_minor_units(5_000))),
        DraftLine::new(ProductId::new(1), NonZeroU32::new(3).unwrap())
            .with_unit(alm_core::SaleUnit::Piece)
            .with_rate(Some(Money::from_minor_units(0))),
    ];
    let sale = Intent::PostSale(SaleIntent {
        draft: ProvisionalDraft::new(DraftId::new(7), lines)
            .with_customer(DraftCustomer::Selected {
                id: DraftCustomerId::new("c".into()),
                name: "C".into(),
            })
            .with_bill_date(Some(day)),
        date: day,
        paid: Money::from_minor_units(0),
        prices: vec![
            Money::from_minor_units(1_250),
            Money::from_minor_units(5_000),
            Money::from_minor_units(0),
        ],
        mode: alm_core::confirmation::PaymentMode::Cash,
    });
    let text = sale.canonical();
    assert!(
        text.ends_with("lines=1x4@1250:pc,2x1@5000:typed,1x3@0:pc:typed"),
        "{text}"
    );
    assert_eq!(Intent::parse(&text), Some(sale.clone()));
    let (_, json) = crate::wire::command(&sale);
    assert_eq!(
        json["lines"],
        serde_json::json!([
            {"product_id": 1, "quantity": 4, "unit_price_minor": 1250, "piece": true},
            {"product_id": 2, "quantity": 1, "unit_price_minor": 5000, "typed": true},
            {"product_id": 1, "quantity": 3, "unit_price_minor": 0, "piece": true, "typed": true}
        ])
    );
    for bad in ["1x4@1250:pcs", "1x4@1250:typed:pc", "1x4@1250:"] {
        let text = older.replace("1x2@12050", bad);
        assert_eq!(Intent::parse(&text), None, "{bad}");
    }
}

/// DEC-040: a bill's Payment Mode is written only when it is not cash, so every request queued
/// before it (all cash) replays byte for byte and sends the same terms.
#[test]
fn payment_mode_is_named_only_when_not_cash_and_earlier_requests_replay_as_cash() {
    use alm_core::confirmation::PaymentMode;
    let older = [
        "sale draft=7 customer=s:c:C billdate=2025-04-30 date=2025-04-30 paid=0 lines=1x2@12050,2x1@5900 load=149",
        "sale draft=9 customer=t:Local%20-%20Neighbor billdate=2025-04-30 date=2025-04-30 paid=24100 lines=1x2@12050",
        "sale draft=4 customer=s:c:C billdate=2025-04-30 date=2025-04-30 paid=500 lines=1x1@12050 crates=1,31000,076105109101;1,2,1",
        "cratesale draft=3 template=1 qty=2 customer=c name=C date=2025-04-30 paid=20000 rate=31000 items=1:2:case",
    ];
    for text in older {
        let parsed = Intent::parse(text).unwrap_or_else(|| panic!("{text}"));
        let mode = match &parsed {
            Intent::PostSale(sale) => sale.mode,
            Intent::SellCrate(sale) => sale.mode,
            other => panic!("{other:?}"),
        };
        assert_eq!(mode, PaymentMode::Cash, "{text}");
        assert_eq!(parsed.canonical(), text, "replayed byte for byte");
        let (_, terms) = crate::wire::command(&parsed);
        assert!(terms.get("payment_mode").is_none(), "{terms}");
    }
    for (mode, word) in [
        (PaymentMode::Online, "online"),
        (PaymentMode::Credit, "credit"),
    ] {
        let Some(Intent::PostSale(mut sale)) = Intent::parse(older[0]) else {
            panic!("a sale");
        };
        sale.mode = mode;
        let intent = Intent::PostSale(sale);
        let text = intent.canonical();
        assert_eq!(text, format!("{} mode={word}", older[0]));
        assert_eq!(Intent::parse(&text), Some(intent.clone()));
        let (function, terms) = crate::wire::command(&intent);
        assert_eq!(
            (function, &terms["payment_mode"]),
            ("post_sale", &serde_json::json!(word))
        );
        assert!(
            intent
                .supabase_terms()
                .unwrap()
                .ends_with(&format!(r#", "payment_mode": "{word}"}}"#))
        );
        let Some(Intent::SellCrate(mut crate_sale)) = Intent::parse(older[3]) else {
            panic!("a crate sale");
        };
        crate_sale.mode = mode;
        let intent = Intent::SellCrate(crate_sale);
        let text = intent.canonical();
        assert_eq!(text, format!("{} mode={word}", older[3]));
        assert_eq!(Intent::parse(&text), Some(intent.clone()));
        let (function, terms) = crate::wire::command(&intent);
        assert_eq!(
            (function, &terms["payment_mode"]),
            ("sell_crate", &serde_json::json!(word))
        );
    }
    // Cash is never written, so its spelled-out form is not a canonical request.
    for bad in [
        format!("{} mode=cash", older[0]),
        format!("{} mode=Online", older[0]),
        format!("{} mode=", older[3]),
    ] {
        assert_eq!(Intent::parse(&bad), None, "{bad}");
    }
}

/// A bill's note (L3834-3840) is written on a sale and a crate sale only when set, and on a
/// whole-bill edit only when the edit names it (blank clears), so earlier requests replay byte
/// for byte and send no `note`.
#[test]
fn a_bill_note_is_written_only_when_set_and_earlier_requests_replay_byte_for_byte() {
    let older = [
        "sale draft=7 customer=s:c:C billdate=2025-04-30 date=2025-04-30 paid=0 lines=1x2@12050,2x1@5900 load=149",
        "cratesale draft=3 template=1 qty=2 customer=c name=C date=2025-04-30 paid=20000 rate=31000 items=1:2:case",
        "editbill draft=7 rev=3 customer=s:c:C billdate=2025-05-02 paid=0 lines=1x3@11800 keep=1",
    ];
    for text in older {
        let parsed = Intent::parse(text).unwrap_or_else(|| panic!("{text}"));
        let note = match &parsed {
            Intent::PostSale(sale) => Some(sale.draft.note().to_owned()),
            Intent::SellCrate(sale) => Some(sale.note.clone()),
            Intent::EditBill { edit, .. } => edit.note.clone(),
            other => panic!("{other:?}"),
        };
        assert!(note.is_none_or(|note| note.is_empty()), "{text}");
        assert_eq!(parsed.canonical(), text, "replayed byte for byte");
        assert!(crate::wire::command(&parsed).1.get("note").is_none());
    }
    let note = "by Ravi — gate 2 = ₹40";
    let written = " note=by%20Ravi%20%E2%80%94%20gate%202%20%3D%20%E2%82%B940";
    let Some(Intent::PostSale(mut sale)) = Intent::parse(older[0]) else {
        panic!("a sale");
    };
    sale.draft = sale.draft.with_note(note);
    let Some(Intent::SellCrate(mut crate_sale)) = Intent::parse(older[1]) else {
        panic!("a crate sale");
    };
    crate_sale.note = note.into();
    let Some(Intent::EditBill { draft, mut edit }) = Intent::parse(older[2]) else {
        panic!("an edit");
    };
    edit.note = Some(note.into());
    let mut cleared = edit.clone();
    cleared.note = Some(String::new());
    for (intent, text, sent) in [
        (
            Intent::PostSale(sale),
            format!("{}{written}", older[0]),
            note,
        ),
        (
            Intent::SellCrate(crate_sale),
            format!("{}{written}", older[1]),
            note,
        ),
        (
            Intent::EditBill { draft, edit },
            format!("{}{written}", older[2]),
            note,
        ),
        (
            Intent::EditBill {
                draft,
                edit: cleared,
            },
            format!("{} note=", older[2]),
            "",
        ),
    ] {
        assert_eq!(intent.canonical(), text);
        assert_eq!(Intent::parse(&text), Some(intent.clone()));
        assert_eq!(crate::wire::command(&intent).1["note"], sent, "{text}");
    }
    // A blank note is never written on a sale or a crate sale.
    for bad in [format!("{} note=", older[0]), format!("{} note=", older[1])] {
        assert_eq!(Intent::parse(&bad), None, "{bad}");
    }
}

/// Requests queued before a Reason and whole-bill edits existed (cancel, restore and the
/// line-only edit) keep their text and their terms byte for byte.
#[test]
fn earlier_cancel_restore_and_line_edits_replay_byte_for_byte() {
    let older = [
        (
            "cancel draft=7",
            "set_sale_cancelled",
            r#"{"cancel":true,"draft_id":"7"}"#,
        ),
        (
            "restore draft=7",
            "set_sale_cancelled",
            r#"{"cancel":false,"draft_id":"7"}"#,
        ),
        (
            "edit draft=7 lines=3@11800,1@31000",
            "edit_sale",
            r#"{"draft_id":"7","lines":[{"quantity":3,"rate_minor":11800},{"quantity":1,"rate_minor":31000}]}"#,
        ),
    ];
    for (text, function, terms) in older {
        let parsed = Intent::parse(text).unwrap_or_else(|| panic!("{text}"));
        assert_eq!(parsed.canonical(), text);
        if let Intent::CancelSale { reason, .. } = &parsed {
            assert_eq!(reason, &None);
        }
        let (name, sent) = crate::wire::command(&parsed);
        assert_eq!((name, sent.to_string().as_str()), (function, terms));
    }
}

#[test]
fn a_cancel_reason_is_written_only_when_given_and_round_trips() {
    let intent = Intent::CancelSale {
        draft: DraftId::new(7),
        reason: Some("order returned — 2 crates = ₹40".into()),
    };
    let text = intent.canonical();
    assert_eq!(
        text,
        "cancel draft=7 reason=order%20returned%20%E2%80%94%202%20crates%20%3D%20%E2%82%B940"
    );
    assert_eq!(Intent::parse(&text), Some(intent.clone()));
    let (function, terms) = crate::wire::command(&intent);
    assert_eq!(function, "set_sale_cancelled");
    assert_eq!(terms["reason"], "order returned — 2 crates = ₹40");
    assert_eq!(terms["cancel"], true);
    for bad in ["cancel draft=7 reason=%E2", "cancel draft=7 reason=a b"] {
        assert_eq!(Intent::parse(bad), None, "{bad}");
    }
}

#[test]
fn a_whole_bill_edit_round_trips_its_text_and_names_its_revision() {
    use alm_core::confirmation::{BillEdit, EditedCrate, EditedLine, PaymentMode};
    use alm_core::{CrateComponent, CrateRow, SaleUnit};
    let n = |v| NonZeroU32::new(v).unwrap();
    let edit = BillEdit {
        revision: 3,
        customer: DraftCustomer::Selected {
            id: DraftCustomerId::new("batch1-market".into()),
            name: "Synthetic Market".into(),
        },
        date: BillDate::new(2025, 5, 2).unwrap(),
        mode: PaymentMode::Online,
        paid: Money::from_minor_units(50_000),
        loading_rate: Money::from_minor_units(149),
        lines: vec![
            EditedLine {
                keep: Some(1),
                line: DraftLine::new(ProductId::new(1), n(3)),
                price: Money::from_minor_units(11_800),
            },
            EditedLine {
                keep: None,
                line: DraftLine::new(ProductId::new(2), n(4))
                    .with_unit(SaleUnit::Piece)
                    .with_rate(Some(Money::from_minor_units(700))),
                price: Money::from_minor_units(700),
            },
        ],
        crates: vec![EditedCrate {
            keep: Some(0),
            row: CrateRow::new(
                n(2),
                vec![CrateComponent::new(ProductId::new(1), n(1), SaleUnit::Case)],
            )
            .with_price("Lime".into(), Money::from_minor_units(31_000)),
        }],
        note: None,
    };
    let intent = Intent::EditBill {
        draft: DraftId::new(7),
        edit: Box::new(edit.clone()),
    };
    let text = intent.canonical();
    assert_eq!(
        text,
        "editbill draft=7 rev=3 customer=s:batch1-market:Synthetic%20Market billdate=2025-05-02 paid=50000 lines=1x3@11800,2x4@700:pc:typed keep=1,~ load=149 crates=2,31000,076105109101;1,1,1 ckeep=0 mode=online"
    );
    assert_eq!(Intent::parse(&text), Some(intent.clone()));
    let (function, terms) = crate::wire::command(&intent);
    assert_eq!(function, "edit_sale");
    assert_eq!(
        terms,
        serde_json::json!({"draft_id": "7", "revision": 3, "date": "2025-05-02",
            "paid_minor": 50_000, "customer_id": "batch1-market", "customer": "Synthetic Market",
            "loading_minor": 149, "payment_mode": "online",
            "lines": [{"product_id": 1, "quantity": 3, "unit_price_minor": 11_800, "keep": 1},
                {"product_id": 2, "quantity": 4, "unit_price_minor": 700, "piece": true,
                    "typed": true}],
            "crates": [{"name": "Lime", "rate_minor": 31_000, "quantity": 2, "keep": 0,
                "components": [{"product_id": 1, "quantity": 1, "piece": false}]}]})
    );
    // A cash bill with no crate rows and no loading names none of them.
    let mut plain = edit;
    plain.mode = PaymentMode::Cash;
    plain.loading_rate = Money::from_minor_units(0);
    plain.crates.clear();
    let plain = Intent::EditBill {
        draft: DraftId::new(7),
        edit: Box::new(plain),
    };
    let text = plain.canonical();
    assert!(text.ends_with("keep=1,~"), "{text}");
    assert_eq!(Intent::parse(&text), Some(plain.clone()));
    let (_, terms) = crate::wire::command(&plain);
    for key in ["crates", "loading_minor", "payment_mode"] {
        assert!(terms.get(key).is_none(), "{key}");
    }
    assert_eq!(
        plain.capability(),
        alm_core::permissions::Capability::EditSale
    );
    for bad in [
        text.replace("keep=1,~", "keep=1"),
        text.replace(" rev=3", ""),
        text.replace("keep=1,~", "keep=1,x"),
        format!("{text} mode=cash"),
    ] {
        assert_eq!(Intent::parse(&bad), None, "{bad}");
    }
}

/// Suppliers (HTML `editSupplier`): an Add queued before Mobile and Note / Area keeps its text
/// and terms byte for byte; Add with them, Edit and Delete round-trip and go to `add_supplier`.
#[test]
fn supplier_requests_keep_earlier_adds_and_round_trip_contacts_edits_and_deletes() {
    let older = Intent::parse("supplier name=X%20Y").unwrap();
    assert_eq!(
        older,
        Intent::AddSupplier {
            name: "X Y".into(),
            mobile: String::new(),
            note: String::new(),
        }
    );
    assert_eq!(older.canonical(), "supplier name=X%20Y");
    let (function, terms) = crate::wire::command(&older);
    assert_eq!(
        (function, terms.to_string().as_str()),
        ("add_supplier", r#"{"name":"X Y"}"#)
    );
    let cases = [
        (
            Intent::AddSupplier {
                name: "Shree Agencies".into(),
                mobile: "98765 43210".into(),
                note: String::new(),
            },
            "supplier name=Shree%20Agencies mobile=98765%2043210 note=",
            r#"{"mobile":"98765 43210","name":"Shree Agencies","note":""}"#,
        ),
        (
            Intent::EditSupplier {
                id: 3,
                name: "Shree & Co".into(),
                mobile: String::new(),
                note: "Sadar Bazar".into(),
            },
            "supplieredit id=3 name=Shree%20%26%20Co mobile= note=Sadar%20Bazar",
            r#"{"id":3,"mobile":"","name":"Shree & Co","note":"Sadar Bazar"}"#,
        ),
        (
            Intent::DeleteSupplier { id: 3 },
            "supplierdel id=3",
            r#"{"delete":true,"id":3}"#,
        ),
    ];
    for (intent, text, sent) in cases {
        assert_eq!(intent.canonical(), text);
        assert_eq!(Intent::parse(text), Some(intent.clone()));
        let (function, terms) = crate::wire::command(&intent);
        assert_eq!(
            (function, terms.to_string().as_str()),
            ("add_supplier", sent)
        );
    }
    // Mobile and note are written together or not at all.
    assert_eq!(Intent::parse("supplier name=X mobile= note="), None);
    assert_eq!(
        Intent::DeleteSupplier { id: 0 }.capability(),
        alm_core::permissions::Capability::DeleteSupplier
    );
}

/// GST %, Cess %, HSN and the costs: a save from before them keeps its text and terms; with
/// them they round-trip, blank (automatic) is `~`, and the terms name them only when sent.
#[test]
fn product_codec_keeps_older_saves_and_round_trips_tax_and_costs() {
    let older = "product id=3 new=0 item=Six brand=Co buy=3000 sell=6000 reorder=~ was=~ pack=6 label=500%20ml:Bottle:1250";
    let parsed = Intent::parse(older).unwrap();
    let Intent::SaveProduct(terms) = &parsed else {
        panic!("{parsed:?}");
    };
    assert_eq!((terms.tax.as_ref(), terms.costs), (None, None));
    assert_eq!(parsed.canonical(), older, "replayed byte for byte");
    let (_, json) = crate::wire::command(&parsed);
    assert!(
        json.get("tax").is_none() && json.get("costs").is_none(),
        "{json}"
    );

    let mut full = terms.clone();
    full.tax = Some(alm_core::confirmation::ProductTaxOverrides {
        gst_rate: Some(1_250),
        cess: None,
        hsn: Some("2202: 99".into()),
    });
    full.costs = Some(alm_core::confirmation::ProductCosts {
        average: Some(Money::from_minor_units(5_050)),
        opening: None,
    });
    let intent = Intent::SaveProduct(full.clone());
    let text = intent.canonical();
    assert_eq!(
        text,
        format!("{older} tax=1250:~:2202%3A%2099 costs=5050:~")
    );
    assert_eq!(Intent::parse(&text), Some(intent.clone()));
    let (function, json) = crate::wire::command(&intent);
    assert_eq!(function, "save_product");
    assert_eq!(
        (&json["tax"], &json["costs"]),
        (
            &serde_json::json!({"gst_rate": 1250, "cess": null, "hsn": "2202: 99"}),
            &serde_json::json!({"avg_minor": 5050, "opening_minor": null})
        )
    );
    full.tax = Some(alm_core::confirmation::ProductTaxOverrides::default());
    full.costs = Some(alm_core::confirmation::ProductCosts::default());
    let blank = Intent::SaveProduct(full);
    assert!(blank.canonical().ends_with(" tax=~:~:~ costs=~:~"));
    assert_eq!(Intent::parse(&blank.canonical()), Some(blank.clone()));
    for bad in [
        format!("{older} tax=1:2"),
        format!("{older} tax=x:~:~"),
        format!("{older} costs=-1:~"),
        format!("{older} costs=1"),
    ] {
        assert_eq!(Intent::parse(&bad), None, "{bad}");
    }
}

/// Cash Book notes: a close from before them keeps its text and terms; with them they
/// round-trip escaped and the terms name them.
#[test]
fn cash_day_notes_are_written_only_when_sent_and_round_trip() {
    let older = "cashday id=- date=2025-04-30 amounts=100,0,0,0,0,0,0";
    let parsed = Intent::parse(older).unwrap();
    assert!(matches!(&parsed, Intent::SaveCashDay { notes: None, .. }));
    assert_eq!(parsed.canonical(), older, "replayed byte for byte");
    assert!(crate::wire::command(&parsed).1.get("notes").is_none());
    let Intent::SaveCashDay {
        id, date, amounts, ..
    } = parsed
    else {
        unreachable!()
    };
    let noted = Intent::SaveCashDay {
        id,
        date,
        amounts,
        notes: Some(alm_core::confirmation::manual_cashbook::CashDayNotes {
            goods: "Water Sure: 2".into(),
            misc: String::new(),
        }),
    };
    let text = noted.canonical();
    assert_eq!(text, format!("{older} notes=Water%20Sure%3A%202:"));
    assert_eq!(Intent::parse(&text), Some(noted.clone()));
    assert_eq!(
        crate::wire::command(&noted).1["notes"],
        serde_json::json!({"goods": "Water Sure: 2", "misc": ""})
    );
    assert_eq!(Intent::parse(&format!("{older} notes=a")), None);
}

/// E3: a saved order's request is written as before; an edit is `poedit` with the order and the
/// count its form opened with, sent as save_purchase_order with `po` and `edits`.
#[test]
fn a_purchase_order_edit_names_its_order_and_count_and_a_save_is_written_as_before() {
    let terms = PurchaseOrderTerms {
        supplier: Some((Some(1), "Depot".into())),
        date: Some(BillDate::new(2025, 4, 30).unwrap()),
        note: "gate 2".into(),
        lines: vec![PurchaseLineTerms {
            item: "Synthetic Soda".into(),
            product: Some(2),
            ordered: 6.into(),
            rate: Money::from_minor_units(3_600),
        }],
    };
    let older = "po supplier=Depot supplierid=1 date=2025-04-30 note=gate%202 lines=Synthetic%20Soda:2:6:3600";
    let save = Intent::SavePurchaseOrder(terms.clone());
    assert_eq!(save.canonical(), older);
    assert_eq!(Intent::parse(older), Some(save.clone()));
    let edit = Intent::EditPurchaseOrder {
        po: 2,
        edits: 3,
        terms,
    };
    assert_eq!(
        edit.canonical(),
        format!("poedit po=2 edits=3 {}", &older[3..])
    );
    let (command, body) = crate::wire::command(&edit);
    assert_eq!(
        (command, &body["po"], &body["edits"]),
        (
            "save_purchase_order",
            &serde_json::json!(2),
            &serde_json::json!(3)
        )
    );
    let (command, saved) = crate::wire::command(&save);
    assert_eq!(command, "save_purchase_order");
    assert!(saved.get("po").is_none() && saved.get("edits").is_none());
    let mut sent = body.clone();
    sent.as_object_mut()
        .unwrap()
        .retain(|key, _| key != "po" && key != "edits");
    assert_eq!(sent, saved);
}

/// The shop's details are written with every field, blank or not, and the version they were made
/// from; text of any kind survives.
#[test]
fn shop_details_round_trip_with_their_version() {
    let intent = Intent::SaveShopDetails(ShopDetailsTerms {
        version: 3,
        name: "Shiv & Sons = 100%".into(),
        tagline: String::new(),
        owner: "A B".into(),
        mobile: "~".into(),
        address: "Shop 7,\nशिव चौक".into(),
        gstin: "09ZZZZZ9999Z1Z9".into(),
        fssai: String::new(),
        show_fssai: true,
        show_gstin: false,
        loading: Money::from_minor_units(150),
        reorder: 7,
    });
    let text = intent.canonical();
    assert_eq!(
        text,
        "shopdetails version=3 name=Shiv%20%26%20Sons%20%3D%20100%25 tagline= owner=A%20B mobile=%7E address=Shop%207%2C%0A%E0%A4%B6%E0%A4%BF%E0%A4%B5%20%E0%A4%9A%E0%A5%8C%E0%A4%95 gstin=09ZZZZZ9999Z1Z9 fssai= showfssai=1 showgstin=0 loading=150 reorder=7"
    );
    assert_eq!(Intent::parse(&text), Some(intent.clone()));
    let (function, terms) = crate::wire::command(&intent);
    assert_eq!(function, "save_shop_details");
    assert_eq!(
        terms,
        serde_json::json!({"version": 3, "name": "Shiv & Sons = 100%", "tagline": "",
            "owner": "A B", "mobile": "~", "address": "Shop 7,\nशिव चौक",
            "gstin": "09ZZZZZ9999Z1Z9", "fssai": "", "show_fssai": true, "show_gstin": false,
            "loading_minor": 150, "reorder_level": 7})
    );
    for bad in [
        text.replace(" version=3", ""),
        text.replace("showfssai=1", "showfssai=on"),
        text.replace("reorder=7", "reorder=-7"),
        text.replace("reorder=7", "reorder=07"),
    ] {
        assert_eq!(Intent::parse(&bad), None, "{bad}");
    }
}

/// A part of a packet or a crate is written as entered, and sent as text: a whole quantity stays
/// the number it always was.
#[test]
fn part_quantities_round_trip_and_are_sent_exactly() {
    let half = "0.5";
    for (text, pointers) in [
        (
            "sale draft=7 customer=s:c:C billdate=2025-04-30 date=2025-04-30 paid=0 lines=1x0.5@12050,2x2.25@5900,1x3@1250:pc crates=0.5,31000,076105109101;1,2,1",
            vec![
                ("/lines/0/quantity", serde_json::json!(half)),
                ("/lines/1/quantity", serde_json::json!("2.25")),
                ("/lines/2/quantity", serde_json::json!(3)),
                ("/crates/0/quantity", serde_json::json!(half)),
                ("/crates/0/components/0/quantity", serde_json::json!(2)),
            ],
        ),
        (
            "editbill draft=7 rev=3 customer=s:c:C billdate=2025-05-02 paid=0 lines=1x0.125@11800 keep=1 crates=1.5,31000,076105109101;1,0.5,1 ckeep=0",
            vec![
                ("/lines/0/quantity", serde_json::json!("0.125")),
                ("/crates/0/quantity", serde_json::json!("1.5")),
                ("/crates/0/components/0/quantity", serde_json::json!(half)),
            ],
        ),
        (
            "cratesale draft=3 template=1 qty=0.5 customer=c name=C date=2025-04-30 paid=20000 rate=31000 items=1:2:case",
            vec![("/quantity", serde_json::json!(half))],
        ),
        (
            "po supplier=Depot supplierid=1 date=2025-04-30 note= lines=Soda:2:6.5:3600",
            vec![("/lines/0/ordered", serde_json::json!("6.5"))],
        ),
        (
            "receive po=2 date=2025-04-30 today=2025-04-30 lines=0.5:2950,1:0 remaining=6.5,1",
            vec![
                ("/lines/0/quantity", serde_json::json!(half)),
                ("/lines/1/quantity", serde_json::json!(1)),
                ("/remaining", serde_json::json!(["6.5", 1])),
            ],
        ),
        (
            "receivegoods po=2 date=2025-04-30 today=2025-04-30 lines=0.5 remaining=6.5",
            vec![
                ("/remaining", serde_json::json!(["6.5"])),
                ("/lines/0/quantity", serde_json::json!(half)),
            ],
        ),
        (
            "poclose po=2 remaining=0.5",
            vec![("/remaining", serde_json::json!([half]))],
        ),
        (
            "godown item=Soda cases=0.5 note=",
            vec![("/cases", serde_json::json!(half))],
        ),
    ] {
        let intent = Intent::parse(text).unwrap_or_else(|| panic!("{text}"));
        assert_eq!(intent.canonical(), text);
        let (_, terms) = crate::wire::command(&intent);
        for (pointer, sent) in pointers {
            assert_eq!(terms.pointer(pointer), Some(&sent), "{pointer}: {terms}");
        }
    }
    let sale = "sale draft=7 customer=s:c:C billdate=2025-04-30 date=2025-04-30 paid=0 lines=";
    for bad in [
        "1x0.50@100",
        "1x.5@100",
        "1x0.0005@100",
        "1x-0@100",
        "1x--1@100",
        "1x-0.50@100",
        "1x0@100",
    ] {
        assert_eq!(Intent::parse(&format!("{sale}{bad}")), None, "{bad}");
    }
    // An edit queued by the version before this one has whole quantities only.
    assert_eq!(Intent::parse("edit draft=7 lines=0.5@11800"), None);
}

/// Goods and money that come back keep their sign in the request, and nothing else may have one.
#[test]
fn amounts_below_zero_round_trip_only_where_something_comes_back() {
    for (text, pointers) in [
        (
            "sale draft=7 customer=s:c:C billdate=2025-04-30 date=2025-04-30 paid=-500 lines=1x-0.5@12050,2x-3@5900 crates=-0.5,31000,076105109101;1,2,1",
            vec![
                ("/lines/0/quantity", serde_json::json!("-0.5")),
                ("/lines/1/quantity", serde_json::json!(-3)),
                ("/crates/0/quantity", serde_json::json!("-0.5")),
                ("/crates/0/components/0/quantity", serde_json::json!(2)),
                ("/paid_minor", serde_json::json!(-500)),
            ],
        ),
        (
            "editbill draft=7 rev=3 customer=s:c:C billdate=2025-05-02 paid=-1 lines=1x-2@11800 keep=1",
            vec![
                ("/lines/0/quantity", serde_json::json!(-2)),
                ("/paid_minor", serde_json::json!(-1)),
            ],
        ),
        (
            "cratesale draft=3 template=1 qty=-2 customer=c name=C date=2025-04-30 paid=-20000 rate=31000 items=1:2:case",
            vec![("/quantity", serde_json::json!(-2))],
        ),
    ] {
        let intent = Intent::parse(text).unwrap_or_else(|| panic!("{text}"));
        assert_eq!(intent.canonical(), text);
        let (_, terms) = crate::wire::command(&intent);
        for (pointer, sent) in pointers {
            assert_eq!(terms.pointer(pointer), Some(&sent), "{pointer}: {terms}");
        }
    }
    for bad in [
        "sale draft=7 customer=s:c:C billdate=2025-04-30 date=2025-04-30 paid=0 lines= crates=1,31000,076105109101;1,-2,1",
        "cratesale draft=3 template=1 qty=1 customer=c name=C date=2025-04-30 paid=0 rate=1 items=1:-2:case",
        "cratesale draft=3 template=1 qty=0 customer=c name=C date=2025-04-30 paid=0 rate=1 items=1:2:case",
        "po supplier=Depot supplierid=1 date=2025-04-30 note= lines=Soda:2:-2:3600",
        "receive po=2 date=2025-04-30 today=2025-04-30 lines=-1:2950 remaining=6",
        "crate id=~ name=C price=100 items=1:-2:case",
    ] {
        assert_eq!(Intent::parse(bad), None, "{bad}");
    }
}

#[test]
fn requests_written_before_part_quantities_replay_byte_for_byte() {
    for (older, pointer) in [
        (
            "cratesale draft=3 template=1 qty=2 customer=c name=C date=2025-04-30 paid=20000 rate=31000 items=1:2:case",
            "/quantity",
        ),
        (
            "po supplier=Depot supplierid=1 date=2025-04-30 note= lines=Soda:2:2:3600",
            "/lines/0/ordered",
        ),
        (
            "receive po=2 date=2025-04-30 today=2025-04-30 lines=2:2950 remaining=6",
            "/lines/0/quantity",
        ),
        (
            "receivegoods po=2 date=2025-04-30 today=2025-04-30 lines=2 remaining=6",
            "/lines/0/quantity",
        ),
        ("poclose po=2 remaining=2", "/remaining/0"),
    ] {
        let intent = Intent::parse(older).unwrap_or_else(|| panic!("{older}"));
        assert_eq!(intent.canonical(), older);
        let (_, terms) = crate::wire::command(&intent);
        assert_eq!(terms.pointer(pointer), Some(&serde_json::json!(2)));
    }
    // The Godown list's cases were always sent as text.
    let older = "godown item=Soda cases=2 note=";
    let intent = Intent::parse(older).unwrap();
    assert_eq!(intent.canonical(), older);
    assert_eq!(crate::wire::command(&intent).1["cases"], "2");
}
