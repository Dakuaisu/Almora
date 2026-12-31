//! Legacy case L06-02.
use super::*;

/// A total with paise saves; the Invoice Total is the lines' sum rounded to the rupee, half up
/// (`grand = Math.round(sumIncl)`, `roundOff = grand - sumIncl`, L5038-5039, L5745-5746).
#[test]
fn standalone_gst_rounds_a_fractional_rupee_total_with_a_round_off() {
    for (rate, total, round_off) in [(101, 100, -1), (150, 200, 50), (14_049, 14_000, -49)] {
        let mut fixture = gst_invoice::fixture(3_000);
        let lines = [GstBillLineInput {
            inclusive_rate: Money::from_minor_units(rate),
            gst_basis_points: 0,
            quantity: 1.into(),
            ..WATER
        }];
        let draft = gst_draft(&lines);
        let form = fixture.gst_bill_form(Role::Owner, &draft).unwrap();
        assert_eq!(
            (form.total.minor_units(), form.round_off.minor_units()),
            (total, round_off),
            "{rate}"
        );
        let mut saved = Vec::new();
        fixture
            .save_gst_bill(Role::Owner, &draft, &mut |invoice| {
                saved.push(invoice.totals)
            })
            .unwrap();
        assert_eq!(saved[0].total.minor_units(), total);
        assert_eq!(saved[0].round_off.minor_units(), round_off);
        assert_eq!(
            saved[0].taxable.minor_units(),
            rate,
            "the tax is on the lines"
        );
        assert_eq!(
            fixture.gst_bill_list(Role::Owner).unwrap()[0]
                .total
                .minor_units(),
            rate,
            "the list sums the lines; it shows them rounded"
        );
    }
    let whole = gst_invoice::fixture(3_000)
        .gst_bill_form(Role::Owner, &gst_draft(LINES))
        .unwrap();
    assert_eq!(whole.round_off.minor_units(), 0);
}

/// `sellerCode = gstStateCodeOf(m.gst) || "09"` (L4999-5001): a Maharashtra seller charges a
/// Maharashtra buyer CGST and SGST and an Uttar Pradesh buyer IGST. The bill does not change.
#[test]
fn the_tax_is_split_against_the_sellers_own_state() {
    let mut fixture = gst_invoice::fixture(3_000);
    fixture
        .save_gst_bill(Role::Owner, &gst_draft(LINES), &mut |_| {})
        .unwrap();
    let mut invoice = None;
    fixture
        .emit_gst_bill(Role::Owner, ID, &mut |emitted| {
            invoice = Some(emitted.clone())
        })
        .unwrap();
    let invoice = invoice.unwrap();
    assert_eq!(
        invoice.jurisdiction(),
        GstJurisdiction::Inter,
        "27 against 09"
    );
    assert_eq!(invoice.seller_state(), ("Uttar Pradesh", "09"));
    let maharashtra = invoice.sold_by("27AAAPL1234C1ZV").unwrap();
    assert_eq!(maharashtra.jurisdiction(), GstJurisdiction::Intra);
    assert_eq!(maharashtra.seller_state(), ("Maharashtra", "27"));
    assert_eq!(maharashtra.totals.igst.minor_units(), 0);
    assert_eq!(
        maharashtra.totals.cgst.minor_units() + maharashtra.totals.sgst.minor_units(),
        invoice.totals.igst.minor_units()
    );
    assert_eq!(maharashtra.record, invoice.record, "nothing is stored");
    for blank in ["", "  ", "XX123", "40ABCDE1234F1Z5"] {
        assert_eq!(invoice.sold_by(blank).unwrap().seller_state_code, "09");
    }
    let mut legacy = invoice.record.clone();
    legacy.legacy_jurisdiction = Some(GstJurisdiction::Inter);
    assert_eq!(
        legacy.jurisdiction_against("27"),
        GstJurisdiction::Inter,
        "an archive's recorded jurisdiction still wins"
    );
}

#[test]
fn standalone_gst_view_calculates_from_saved_amount_and_rate() {
    let mut fixture = gst_invoice::fixture(3_000);
    fixture
        .save_gst_bill(Role::Owner, &gst_draft(LINES), &mut |_| {})
        .unwrap();
    let record = fixture.gst_bills.get_mut(&ID).unwrap();
    record.lines[0].amount = Money::from_minor_units(42_000);
    record.lines[0].gst_basis_points = 4_000;
    let mut emitted = Vec::new();
    fixture
        .emit_gst_bill(Role::Owner, ID, &mut |invoice| {
            emitted.push(invoice.clone())
        })
        .unwrap();
    assert_eq!(amounts(emitted[0].totals), [40_000, 0, 0, 12_500, 52_500]);
    assert_eq!(emitted[0].record.lines[0].quantity, 2);
}

/// A line that came back (`+li.qty` below zero, L5700, L5773) takes its amount and its tax off the
/// invoice, halves up; its rate stays zero or more, also in a record another device built.
#[test]
fn standalone_gst_takes_a_quantity_below_zero_and_no_rate_below_zero() {
    let mut fixture = gst_invoice::fixture(3_000);
    let back = |rate: i64| GstBillLineInput {
        quantity: crate::Quantity::parse_signed("-2.5").unwrap(),
        inclusive_rate: Money::from_minor_units(rate),
        packet_qty: 4,
        ..WATER
    };
    let lines = [WATER, back(1_001)];
    let form = fixture.gst_bill_form(Role::Owner, &gst_draft(&lines));
    // −2.5 × ₹10.01 = −₹25.025 → −₹25.02; ₹105 − ₹25.02 = ₹79.98 at 5%, rounded to ₹80.
    assert_eq!(amounts(form.unwrap()), [7_617, 190, 190, 0, 8_000]);
    let mut invoice = None;
    let mut keep = |saved: &GstBillInvoice| invoice = Some(saved.clone());
    let alone = [back(1_001)];
    fixture
        .save_gst_bill(Role::Owner, &gst_draft(&alone), &mut keep)
        .unwrap();
    let invoice = invoice.unwrap();
    assert_eq!(invoice.record.lines[0].amount.minor_units(), -2_502);
    assert_eq!(invoice.totals.total.minor_units(), -2_500);
    assert_eq!(invoice.totals.round_off.minor_units(), 2);
    let printed = invoice.lines().unwrap();
    assert_eq!(printed[0].quantity.to_string(), "-2.5");
    assert_eq!(printed[0].pieces.unwrap().to_string(), "-10");
    assert_eq!(invoice.total_quantity().unwrap().to_string(), "-2.5");
    let text = invoice.record.to_record_text().unwrap();
    assert_eq!(GstBill::from_record_text(&text), Ok(invoice.record.clone()));

    let below = [back(-1_001)];
    let refused = fixture.save_gst_bill(Role::Owner, &gst_draft(&below), &mut |_| {});
    assert_eq!(refused, Err(GstBillError::InvalidAmount));
    let mut record = invoice.record;
    record.lines[0].inclusive_rate = Money::from_minor_units(-1);
    let refused = fixture.put_gst_bill_record(Role::Owner, record);
    assert_eq!(refused, Err(GstBillError::InvalidAmount));
}

/// DEC-044 on an invoice, which moves no stock: a case may be a part one whatever its pack, as
/// `+li.qty` allows (L5773); its amount is to the paisa, halves up; pieces are whole.
#[test]
fn standalone_gst_takes_part_cases_and_whole_pieces() {
    let mut fixture = gst_invoice::fixture(3_000);
    let before = fixture.clone();
    let part = |text: &str| crate::Quantity::parse(text).unwrap();
    let lines = [
        GstBillLineInput {
            quantity: part("0.5"),
            inclusive_rate: Money::from_minor_units(1_001),
            packet_qty: 5,
            ..COLA
        },
        GstBillLineInput {
            quantity: part("2.125"),
            packet_qty: 24,
            ..WATER
        },
    ];
    let mut invoice = None;
    fixture
        .save_gst_bill(Role::Owner, &gst_draft(&lines), &mut |saved| {
            invoice = Some(saved.clone());
        })
        .unwrap();
    assert_ordinary_unchanged(&fixture, &before);
    let invoice = invoice.unwrap();
    // 0.5 × 10.01 = 5.005 and 2.125 × 105.00 = 223.125.
    let amounts: Vec<_> = (invoice.record.lines.iter())
        .map(|line| line.amount.minor_units())
        .collect();
    assert_eq!(amounts, [501, 22_313]);
    let printed: Vec<_> = (invoice.lines().unwrap().iter())
        .map(|line| (line.quantity.to_string(), line.pieces.unwrap().to_string()))
        .collect();
    assert_eq!(
        printed,
        [
            ("0.5".into(), "2.5".to_owned()),
            ("2.125".into(), "51".into())
        ]
    );
    assert_eq!(invoice.total_quantity().unwrap().to_string(), "2.625");
    let text = invoice.record.to_record_text().unwrap();
    assert!(text.contains(r#""quantity":"0.5""#), "{text}");
    assert_eq!(GstBill::from_record_text(&text), Ok(invoice.record.clone()));

    let pieces = [GstBillLineInput {
        unit: crate::confirmation::GstUnit::Piece,
        quantity: part("1.5"),
        ..WATER
    }];
    let refused = fixture.save_gst_bill(Role::Owner, &gst_draft(&pieces), &mut |_| {});
    assert_eq!(
        refused.unwrap_err().warning(),
        Some("A quantity of pieces must be a whole number")
    );
    let mut record = invoice.record;
    record.id = GstBillId(2);
    record.lines[0].unit = crate::confirmation::GstUnit::Piece;
    assert_eq!(
        fixture.put_gst_bill_record(Role::Owner, record),
        Err(GstBillError::PartPiece)
    );
    let mut typed = crate::confirmation::GstLineFields {
        item: "Water".into(),
        quantity: "1.5".into(),
        gst: "5".into(),
        ..crate::confirmation::GstLineFields::blank()
    };
    assert_eq!(
        fixture
            .gst_line_input(Role::Owner, &typed)
            .unwrap()
            .quantity,
        part("1.5")
    );
    typed.unit = "Piece".into();
    assert_eq!(
        fixture.gst_line_input(Role::Owner, &typed).unwrap_err(),
        GstBillError::PartPiece
    );
    typed.quantity = "1.0005".into();
    assert_eq!(
        fixture.gst_line_input(Role::Owner, &typed).unwrap_err(),
        GstBillError::InvalidAmount
    );
}
