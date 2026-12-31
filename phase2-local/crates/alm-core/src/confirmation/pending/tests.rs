use super::*;
use crate::BillDate;

#[test]
fn legacy_v1_snapshot_decodes_prices_for_each_line() {
    let review = decode("1|43|2|3|125|0,,|1,2;2,3;1,1").unwrap();
    assert_eq!(review.prices, vec![Money::from_minor_units(125); 3]);
    assert_eq!(review.draft.lines().len(), 3);
    assert_eq!(review.draft.bill_date(), None);
    assert_eq!(encode(&review), "2|43|2|3|125,125,125|0,,|1,2;2,3;1,1");
}

#[test]
fn versioned_snapshot_rejects_mismatched_line_prices() {
    assert!(decode("2|43|2|3|125,210|0,,|1,2;2,3;1,1").is_err());
}

#[test]
fn checkout_snapshot_rejects_invalid_unit_and_zero_pack() {
    let base = hex("3|43|2|3|125|2,61,62|1,12|100");
    assert!(decode(&format!("4|{base}|13|2,6,17,150")).is_err());
    assert!(decode(&format!("4|{base}|13|0,0,17,150")).is_err());
    assert!(decode(&format!("4|{base}|13|0,5,17,150")).is_err());
}

#[test]
fn fractional_checkout_snapshot_uses_new_version_and_round_trips() {
    let base = hex("3|43|2|3|125|2,61,62|1,12|100");
    let snapshot = format!("11|{base}|13|0,5,17,150");
    let review = decode(&snapshot).unwrap();
    assert_eq!(review.amounts().unwrap().exact_packets.numerator(), 12);
    assert_eq!(review.amounts().unwrap().exact_packets.denominator(), 5);
    assert_eq!(encode(&review), snapshot);
}

#[test]
fn a_part_packet_keeps_its_text_in_a_snapshot() {
    // DEC-044: what comes back is below zero.
    for (plain, thousandths) in [
        ("2|43|2|3|125,100|0,,|1,0.5;2,2.25", 2_250),
        ("2|43|2|3|125,100|0,,|1,0.5;2,-2.25", -2_250),
        ("2|43|2|3|125,100|0,,|1,0.5;2,-1", -1_000),
    ] {
        let review = decode(plain).unwrap();
        assert_eq!(
            review.draft.lines()[1].quantity().thousandths(),
            thousandths
        );
        assert_eq!(encode(&review), plain);
    }
    let base = hex("3|43|2|3|125|2,61,62|1,0.5|100");
    let snapshot = format!("11|{base}|13|1,24,17,150");
    let review = decode(&snapshot).unwrap();
    assert_eq!(review.amounts().unwrap().exact_packets.denominator(), 2);
    assert_eq!(encode(&review), snapshot);
    assert!(decode(&snapshot.replacen("11|", "4|", 1)).is_err());
    for bad in [
        "1,0", "1,0.50", "1,.5", "1,-0", "1,--1", "1,-0.50", "1,0.0001",
    ] {
        assert!(decode(&format!("2|43|2|3|125|0,,|{bad}")).is_err(), "{bad}");
    }
}

#[test]
fn snapshot_round_trips_customer_variants_and_ordered_lines() {
    for customer in [
        DraftCustomer::Unassigned,
        DraftCustomer::Typed("नाम | ' \0\n".into()),
        DraftCustomer::Selected {
            id: DraftCustomerId::new("id | \0".into()),
            name: "客户 ; ' \n".into(),
        },
    ] {
        let review = Review {
            draft: ProvisionalDraft::new(
                DraftId::new(u64::MAX),
                vec![
                    DraftLine::new(ProductId::new(987), NonZeroU32::new(13).unwrap()),
                    DraftLine::new(ProductId::new(12), NonZeroU32::new(7).unwrap()),
                ],
            )
            .with_customer(customer),
            draft_revision: u64::MAX,
            terms_revision: 39,
            prices: vec![Money::from_minor_units(223), Money::from_minor_units(456)],
            payment: ProposedPayment::Legacy,
            payment_mode: crate::confirmation::PaymentMode::Cash,
            checkout: None,
            line_packs: None,
            crate_packs: None,
        };
        assert_eq!(decode(&encode(&review)).unwrap(), review);
    }
}

#[test]
fn l03_03_v6_dates_round_trip_without_changing_the_undated_writer() {
    let named = "3|43|2|3|125|2,61,62|1,12|100";
    let checkout = format!("4|{}|13|0,6,17,150", hex(named));
    for payload in ["2|43|2|3|125|1,,62|1,12", named, &checkout] {
        let undated = decode(payload).unwrap();
        assert_eq!(undated.draft.bill_date(), None);
        assert_eq!(encode(&undated), payload);

        let envelope = format!("6|2024-02-29|{payload}");
        let dated = decode(&envelope).unwrap();
        let mut expected = undated;
        expected.draft = expected
            .draft
            .with_bill_date(Some(BillDate::new(2024, 2, 29).unwrap()));
        assert_eq!(dated, expected);
        assert_eq!(encode(&dated), envelope);
    }
}

#[test]
fn l03_03_v6_rejects_invalid_dates_and_nested_or_missing_payloads() {
    let payload = "2|43|2|3|125|1,,62|1,12";
    for snapshot in [
        format!("6||{payload}"),
        format!("6|2025-02-29|{payload}"),
        format!("6|2024-2-29|{payload}"),
        format!("6|2024-02-29|6|2024-02-29|{payload}"),
        "6|2024-02-29".into(),
    ] {
        assert!(matches!(decode(&snapshot), Err(InvalidStoredText)));
    }
}

#[test]
fn named_online_snapshot_round_trips_and_legacy_named_defaults_to_cash() {
    let payload = "6|2024-02-29|3|43|2|3|125|2,61,62|1,12|100";
    let cash = decode(payload).unwrap();
    assert_eq!(cash.payment_mode(), crate::confirmation::ReceiptMode::Cash);
    assert_eq!(encode(&cash), payload);
    let online = decode(&format!("8|{payload}")).unwrap();
    assert_eq!(
        online.payment_mode(),
        crate::confirmation::ReceiptMode::Online
    );
    assert_ne!(online, cash);
    assert_eq!(decode(&encode(&online)).unwrap(), online);
    for invalid in [
        "8|8|3|43|2|3|125|2,61,62|1,12|100",
        "8|2|43|2|3|125|1,,62|1,12",
        "8|3|43|2|3|125|1,,62|1,12|100",
        "8|9|anything",
    ] {
        assert!(decode(invalid).is_err());
    }
}

#[test]
fn online_snapshot_rejects_undated_and_invalid_named_payments() {
    for invalid in [
        "8|3|43|2|3|125|2,61,62|1,1|100",
        "8|6|2024-02-29|3|43|2|3|125|2,61,62|1,1|--1",
        "8|6|2024-02-29|3|43|2|3|125|2,,62|1,1|100",
        "8|6|2024-02-29|3|43|2|3|125|2,61,|1,1|100",
    ] {
        assert!(decode(invalid).is_err(), "accepted {invalid}");
    }
    // DEC-040: a listed customer's payment above the bill is kept, the extra an advance.
    // DEC-044: so is money given back.
    for paid in [126, -1] {
        assert_eq!(
            decode(&format!("8|6|2024-02-29|3|43|2|3|125|2,61,62|1,1|{paid}"))
                .unwrap()
                .payment(),
            ProposedPayment::Named(Money::from_minor_units(paid))
        );
    }
}

#[test]
fn loaded_payments_validate_against_the_final_total() {
    let online = "9|50|8|6|2024-02-29|3|a:device-1|2|3|125|2,61,62|1,1|175";
    let cash =
        "9|50|7|175|6|2024-02-29|2|a:device-2|2|3|125|1,,4C6F63616C202D204E65696768626F72|1,1";
    for payload in [online, cash] {
        let restored = decode(payload).unwrap();
        assert_eq!(restored.amounts().unwrap().total.minor_units(), 175);
        assert_eq!(decode(&encode(&restored)).unwrap(), restored);
    }
}

#[test]
fn dec039_piece_and_typed_lines_round_trip_and_earlier_snapshots_stay_unchanged() {
    let named = "3|43|2|3|1250,500|2,61,62|7,4;8,2|100";
    let snapshot = format!("12|p:6:-;c:1:500|9|149|{named}");
    let review = decode(&snapshot).unwrap();
    assert_eq!(review.draft.lines()[0].unit(), crate::SaleUnit::Piece);
    assert_eq!(review.draft.lines()[0].rate(), None);
    assert_eq!(
        review.draft.lines()[1].rate(),
        Some(Money::from_minor_units(500))
    );
    assert_eq!(review.line_packs.as_ref().unwrap()[0].get(), 6);
    // 4 pieces of a six and 2 packets: 2⅔ packets of loading at ₹1.49.
    let amounts = review.amounts().unwrap();
    assert_eq!(amounts.subtotal.minor_units(), 6_000);
    assert_eq!(amounts.loading.minor_units(), 397);
    assert_eq!(encode(&review), snapshot);
    // Without line terms the writer is the one from before DEC-039.
    assert_eq!(encode(&decode(named).unwrap()), named);
    for bad in [
        format!("12|p:-:-;c:-:-|{named}"),
        format!("12|p:6:-|{named}"),
        format!("12|x:6:-;c:1:-|{named}"),
        format!("12|p:6:-;c:1:-1|{named}"),
        format!("12|p:6:-;c:1:-|12|p:6:-;c:1:-|{named}"),
    ] {
        assert!(decode(&bad).is_err(), "{bad}");
    }
}

#[test]
fn dec040_credit_and_online_walk_in_snapshots_round_trip_and_cash_ones_stay_unchanged() {
    use crate::confirmation::PaymentMode;
    let named = "6|2024-02-29|3|a:device-1|2|3|125|2,61,62|1,1|100";
    let walk_in = "7|125|6|2024-02-29|2|a:device-2|2|3|125|1,,4C6F63616C202D204E65696768626F72|1,1";
    // Earlier cash snapshots decode as cash and are written back byte for byte.
    for cash in [named, walk_in] {
        let review = decode(cash).unwrap();
        assert_eq!(review.mode(), PaymentMode::Cash);
        assert_eq!(encode(&review), cash);
    }
    let credit = decode(&format!("13|{named}")).unwrap();
    assert_eq!(
        (credit.mode(), credit.payment_mode()),
        (PaymentMode::Credit, crate::confirmation::ReceiptMode::Cash)
    );
    assert_eq!(encode(&credit), format!("13|{named}"));
    let online = decode(&format!("8|{walk_in}")).unwrap();
    assert_eq!(online.mode(), PaymentMode::Online);
    assert_eq!(
        online.payment(),
        ProposedPayment::WalkIn(Money::from_minor_units(125))
    );
    assert_eq!(encode(&online), format!("8|{walk_in}"));
    let loaded = format!("9|50|8|{}", walk_in.replace("7|125|", "7|175|"));
    assert_eq!(decode(&loaded).unwrap().mode(), PaymentMode::Online);
    // A walk-in is never on Credit, nor part-paid online.
    for bad in [
        format!("13|{walk_in}"),
        format!("8|{}", walk_in.replace("7|125|", "7|100|")),
        format!("13|13|{named}"),
    ] {
        assert!(decode(&bad).is_err(), "{bad}");
    }
}
