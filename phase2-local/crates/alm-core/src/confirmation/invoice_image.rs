//! The full-invoice bill image (`invoiceHTML(s, simple)` rendered by `htmlToPNG(html, 760)`,
//! HTML L4245–4310 and L4718–4766) as a display list next to the canvas layout. The HTML shares
//! this image on WhatsApp (`waInvoice`: the simple variant) and keeps the canvas only as a
//! fallback. Core lays out the CSS boxes (padding, borders, flex rows, the auto-width items
//! table, right-aligned totals) with the caller's text measure; the caller rasterizes.
use super::bill_image::{
    BillImage, BillImageLine, BillImageParty, DrawOp, FontStyle, TextAlign, mrp_savings,
};
use super::estimate::{EstimateDocument, EstimateRow, display_date};
use super::image_handoff::format_amount;
use super::painter::{
    BAND, BLUE, CONTENT, Cell, INK, LEFT, Measure, Painter, RIGHT, RULE, Run, TOP, baseline,
    line_height, px, run,
};
use super::{BalanceMode, ConfirmationFixture, EstimateError, EstimateRequest, Money};

impl ConfirmationFixture {
    /// Lays out the full-invoice bill image for a posted bill (`invoiceHTML`; DEC-034: the
    /// Owner and a Manager share it).
    ///
    /// # Errors
    /// Denies a role the matrix keeps from sharing bills and rejects missing, unsupported or
    /// mislabelled bills.
    pub fn invoice_image(
        &self,
        request: EstimateRequest<'_>,
        party: &BillImageParty<'_>,
        loading_rate: Option<Money>,
        simple: bool,
        measure: Measure<'_>,
    ) -> Result<BillImage, EstimateError> {
        crate::permissions::require(request.role, crate::permissions::Capability::ShareBill)
            .map_err(|_| EstimateError::Preview(super::ConfirmationError::AccessDenied))?;
        let preview = self.preview_estimate(request)?;
        Ok(invoice_image_layout(
            &super::estimate::estimate_document(&preview, request.display),
            party,
            loading_rate,
            simple,
            measure,
        ))
    }
}

const GREEN: u32 = 0x15803d;
const RED: u32 = 0xb91c1c;

fn rupees(amount: Money) -> String {
    format!("₹{}", format_amount(amount))
}

/// A crate row of the bill: its contents are known, or its label names it.
pub(super) fn crate_line(line: &EstimateRow<'_>, detail: Option<&BillImageLine>) -> bool {
    detail.is_some_and(|d| !d.contents.is_empty()) || line.label.starts_with("Crate: ")
}

/// `Math.round(loadAmt / loadRate * 100) / 100`, in paise: the packets the loading was charged on.
pub(super) fn loading_packets(loading: Money, rate: Money) -> Money {
    let (loading, rate) = (
        i128::from(loading.minor_units()),
        i128::from(rate.minor_units()),
    );
    Money::from_minor_units(
        (loading * 200 + rate)
            .div_euclid(rate * 2)
            .try_into()
            .unwrap_or(i64::MAX),
    )
}

/// "Note: …" is 11.5px in the HTML (L4314); text here is drawn at whole pixels.
const NOTE_SIZE: u32 = 12;

/// `invoiceHTML(s, simple)` laid out at 760 CSS pixels and drawn at ×2 (`htmlToPNG`).
/// `loading_rate` is the bill's per-packet rate (`s.loadingRate`), when known.
#[allow(clippy::too_many_lines)]
pub fn invoice_image_layout(
    bill: &EstimateDocument<'_>,
    party: &BillImageParty<'_>,
    loading_rate: Option<Money>,
    simple: bool,
    measure: Measure<'_>,
) -> BillImage {
    use FontStyle::{Bold, Italic, Regular};
    use TextAlign::{Center, Left, Right};
    let mut p = Painter::new(measure);
    let (left, right, content) = (LEFT, RIGHT, CONTENT);
    let mut y = TOP;

    // Header: shop on the left, ESTIMATE / No / Date on the right; 3px rule under it.
    let top = y;
    let mut ly = top;
    p.runs(
        left,
        ly + baseline(26),
        &[run(party.business, 26, Bold, BLUE)],
    );
    ly += line_height(26) + 2.0;
    if !party.tagline.is_empty() {
        p.runs(
            left,
            ly + baseline(13),
            &[run(party.tagline, 13, Regular, INK)],
        );
        ly += line_height(13);
    }
    ly += 5.0;
    ly = p.paragraph((left, ly), party.address, 330.0, (12, Regular, INK));
    for line in party
        .profile
        .map(crate::synthetic_read_model::BusinessProfile::estimate_lines)
        .unwrap_or_default()
    {
        p.runs(left, ly + baseline(12), &[run(line, 12, Regular, INK)]);
        ly += line_height(12);
    }
    // DEC-038: a shop detail that is not set leaves no empty label.
    if !party.mobile.is_empty() {
        p.runs(
            left,
            ly + baseline(12),
            &[run(format!("Mob: {}", party.mobile), 12, Bold, INK)],
        );
        ly += line_height(12);
    }

    let mut ry = top;
    p.title(ry, "ESTIMATE", 19);
    ry += line_height(19);
    if bill.cancelled {
        let label = "CANCELLED";
        let (w, h) = (
            measure(label, 12, Bold) + 2.0 * 10.0 + 4.0,
            line_height(12) + 2.0 * 2.0 + 4.0,
        );
        let (bx, by) = (right - w, ry + 6.0);
        p.ops.push(DrawOp::RoundRect {
            x: px(bx + 1.0),
            y: px(by + 1.0),
            w: px(w - 2.0),
            h: px(h - 2.0),
            radius: 6,
            fill: None,
            stroke: Some((RED, 20)),
            dash: None,
        });
        p.runs(
            bx + 2.0 + 10.0,
            by + 2.0 + 2.0 + baseline(12),
            &[run(label, 12, Bold, RED)],
        );
        ry = by + h;
    }
    ry += 8.0;
    p.aligned(
        (left, right),
        ry + baseline(13),
        Right,
        &[
            run("No:", 13, Bold, INK),
            run(format!(" {}", bill.invoice), 13, Regular, INK),
        ],
    );
    ry += line_height(13);
    p.aligned(
        (left, right),
        ry + baseline(13),
        Right,
        &[
            run("Date:", 13, Bold, INK),
            run(format!(" {}", display_date(bill.date)), 13, Regular, INK),
        ],
    );
    ry += line_height(13);
    y = ly.max(ry) + 12.0;
    p.fill((left, y, content, 3.0), RULE);
    y += 3.0;

    // Bill To: the name in bold, the mobile after it, the address below.
    y += 13.0;
    let mut bill_to = vec![
        run("Bill To:", 14, Regular, INK),
        run(" ", 14, Regular, INK),
        run(bill.customer, 14, Bold, INK),
    ];
    if !party.customer_mobile.is_empty() {
        bill_to.push(run(
            format!(" · {}", party.customer_mobile),
            14,
            Regular,
            INK,
        ));
    }
    p.runs(left, y + baseline(14), &bill_to);
    y += line_height(14);
    y = p.paragraph((left, y), party.customer_address, 380.0, (12, Regular, INK));
    y += 13.0;

    // The items table (`.estbl`, collapsed 1px borders, auto column widths over 100%).
    let num = if simple { Right } else { Left };
    let pack_align = if simple { Right } else { Center };
    let mut head: Vec<(&str, TextAlign)> = vec![("#", Left), ("Item", Left)];
    let rest = if simple { Right } else { Center };
    head.extend([("Pack", rest), ("MRP", rest)]);
    if !simple {
        head.push(("Pcs/Pkt", rest));
    }
    head.extend([("Rate", rest), ("Pkt", rest), ("Amount", rest)]);
    let header: Vec<Cell> = head
        .iter()
        .map(|(label, align)| Cell::text(*label, 14, Bold, *align))
        .collect();
    let mut body: Vec<Vec<Cell>> = Vec::new();
    for (index, line) in bill.lines.iter().enumerate() {
        let detail = party.lines.get(index);
        let mut row = vec![
            Cell::text((index + 1).to_string(), 14, Regular, Left),
            Cell::text(line.label.as_ref(), 14, Regular, Left),
        ];
        if crate_line(line, detail) {
            row[1].lines.push(vec![run(
                detail.map_or("", |d| d.contents.as_str()),
                10,
                Regular,
                INK,
            )]);
            row.push(Cell::text("crate", 14, Regular, pack_align));
            row.push(Cell::text("—", 14, Regular, num));
            if !simple {
                row.push(Cell::text("", 14, Regular, num));
            }
        } else {
            row.push(Cell::text(
                detail.map_or("", |d| d.pack.as_str()),
                14,
                Regular,
                pack_align,
            ));
            row.push(Cell::text(
                detail
                    .and_then(|d| d.mrp)
                    .filter(|mrp| mrp.minor_units() > 0)
                    .map_or_else(String::new, rupees),
                14,
                Regular,
                num,
            ));
            if !simple {
                row.push(Cell::text(
                    detail
                        .filter(|d| d.packet_quantity > 0)
                        .map_or_else(String::new, |d| d.packet_quantity.to_string()),
                    14,
                    Regular,
                    num,
                ));
            }
        }
        row.push(Cell::text(format_amount(line.price), 14, Regular, num));
        row.push(Cell::text(line.quantity_text(), 14, Regular, num));
        row.push(Cell::text(rupees(line.amount), 14, Regular, num));
        body.push(row);
    }
    let foot = [
        Cell::text("Items Total", 14, Bold, Right).over(header.len() - 2),
        Cell::text(bill.items_quantity.grouped(), 14, Bold, num),
        Cell::text(rupees(bill.items_total), 14, Bold, num),
    ];
    // Paddings: th 7px, td 6px 8px, and the footer's 8px.
    let cells = (body.iter().map(Vec::as_slice))
        .chain([foot.as_slice()])
        .map(|row| (row, 16.0));
    let columns = p.columns(std::iter::once((header.as_slice(), 14.0)).chain(cells));
    y += p.row(&columns, y, &header, (7.0, 7.0), true);
    for row in &body {
        y += p.row(&columns, y, row, (6.0, 8.0), false);
    }
    y += p.row(&columns, y, &foot, (8.0, 8.0), true);

    // Totals: a right-aligned table (min-width 300, 2px spacing, cells padded 3px 10px).
    y += 10.0;
    let use_live = bill.balance_mode == BalanceMode::Latest;
    let rate = loading_rate.filter(|rate| rate.minor_units() > 0);
    let mut loading_label = vec![run("Loading/Delivery", 14, Regular, INK)];
    if let Some(rate) = rate {
        let packets = loading_packets(bill.loading, rate);
        loading_label.push(run(
            format!(
                " ({} pkt × ₹{}/pkt)",
                format_amount(packets),
                format_amount(rate)
            ),
            11,
            Regular,
            INK,
        ));
    }
    let mut rows: Vec<(Vec<Run>, Run, f32)> = vec![
        (
            loading_label,
            run(rupees(bill.loading), 14, Regular, INK),
            3.0,
        ),
        (
            vec![run("Bill Amount", 14, Bold, INK)],
            run(rupees(bill.total), 14, Bold, INK),
            3.0,
        ),
    ];
    if !use_live && let Some(previous) = bill.previous_balance.filter(|p| !p.amount.is_zero()) {
        let mut label = vec![run("Prev Balance", 14, Regular, INK)];
        if let Some(date) = previous.date {
            label.push(run(
                format!(" (as on {})", display_date(date)),
                11,
                Regular,
                INK,
            ));
        }
        rows.push((label, run(rupees(previous.amount), 14, Regular, INK), 3.0));
    }
    rows.push((
        vec![run(
            if use_live {
                "Paid on this bill"
            } else {
                "Paid"
            },
            14,
            Regular,
            INK,
        )],
        run(rupees(bill.paid), 14, Regular, GREEN),
        3.0,
    ));
    let mut due = vec![run(
        if use_live { "Total Due" } else { "Balance Due" },
        14,
        Bold,
        INK,
    )];
    if use_live {
        due.push(run(
            format!(" (as on {})", display_date(bill.today)),
            11,
            Bold,
            INK,
        ));
    }
    let due_color = if bill.balance.minor_units() > 0 {
        RED
    } else {
        GREEN
    };
    rows.push((due, run(rupees(bill.balance), 14, Bold, due_color), 7.0));
    let label_w = rows
        .iter()
        .map(|(label, _, _)| p.width(label))
        .fold(0.0, f32::max)
        + 20.0;
    let value_w = rows
        .iter()
        .map(|(_, value, _)| p.width(std::slice::from_ref(value)))
        .fold(0.0, f32::max)
        + 20.0;
    let natural = label_w + value_w + 3.0 * 2.0;
    let (label_w, value_w) = if natural < 300.0 {
        let extra = 300.0 - natural;
        (
            label_w + extra * label_w / (label_w + value_w),
            value_w + extra * value_w / (label_w + value_w),
        )
    } else {
        (label_w, value_w)
    };
    let table_left = right - (label_w + value_w + 6.0);
    let last = rows.len() - 1;
    y += 2.0;
    for (index, (label, value, pad)) in rows.iter().enumerate() {
        let h = 2.0 * pad + line_height(14);
        if index == last {
            p.fill((table_left + 2.0, y, label_w, h), BAND);
            p.fill((table_left + 4.0 + label_w, y, value_w, h), BAND);
        }
        let by = y + pad + baseline(14);
        p.runs(table_left + 2.0 + 10.0, by, label);
        p.aligned(
            (table_left + 4.0 + label_w, right - 2.0 - 10.0),
            by,
            Right,
            std::slice::from_ref(value),
        );
        y += h + 2.0;
    }
    if use_live {
        y += 7.0;
        p.aligned(
            (left, right),
            y + baseline(11),
            Right,
            &[run(
                "Balance is the running total today, including every bill and payment to date.",
                11,
                Italic,
                INK,
            )],
        );
        y += line_height(11);
    }
    let save = mrp_savings(bill, party.lines);
    if simple && save.minor_units() > 0 {
        y += 12.0;
        let h = 2.0 * 1.5 + 2.0 * 9.0 + line_height(16);
        p.ops.push(DrawOp::RoundRect {
            x: px(left + 0.75),
            y: px(y + 0.75),
            w: px(content - 1.5),
            h: px(h - 1.5),
            radius: 6,
            fill: Some(0xf0fdf4),
            stroke: Some((GREEN, 15)),
            dash: Some((4, 3)),
        });
        p.aligned(
            (left, right),
            y + 1.5 + 9.0 + baseline(16),
            Center,
            &[run(
                format!("You saved ₹{} on MRP!", format_amount(save)),
                16,
                Bold,
                GREEN,
            )],
        );
        y += h;
    }
    if !bill.note.is_empty() {
        let note = format!("Note: {}", bill.note);
        y = p.paragraph((left, y + 8.0), &note, content, (NOTE_SIZE, Regular, INK));
    }

    // Footer: slogan and E& OE on the left; "For <shop>", a blank line, the rule, Proprietor.
    y += 26.0;
    let lh = line_height(11);
    p.runs(
        left,
        y + baseline(11),
        &[run(
            "Go paperless, save trees & reduce carbon emission",
            11,
            Italic,
            INK,
        )],
    );
    p.runs(
        left,
        y + lh + baseline(11),
        &[run("E& OE", 11, Regular, INK)],
    );
    y = p.signature(y, party.business, "Proprietor");
    p.finish(y)
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::super::bill_image::{BillImageLine, BillImageParty, DrawOp, FontStyle};
    use super::super::{BalanceMode, PreviousBalance};
    use super::invoice_image_layout;
    use crate::confirmation::estimate::{EstimateDocument, EstimateRow};
    use crate::{BillDate, Money};

    fn rs(paise: i64) -> Money {
        Money::from_minor_units(paise)
    }

    #[allow(clippy::cast_precision_loss)]
    fn measure(text: &str, size: u32, _: FontStyle) -> f32 {
        text.chars().count() as f32 * size as f32 * 0.5
    }

    fn texts(ops: &[DrawOp]) -> Vec<&str> {
        ops.iter()
            .filter_map(|op| match op {
                DrawOp::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    fn bill(mode: BalanceMode, cancelled: bool) -> EstimateDocument<'static> {
        let day = BillDate::new(2025, 4, 30).unwrap();
        EstimateDocument {
            invoice: 7,
            date: day,
            customer: "Synthetic Customer",
            lines: vec![
                EstimateRow {
                    label: Cow::Borrowed("Synthetic Lime"),
                    quantity: 2.into(),
                    price: rs(12_050),
                    amount: rs(24_100),
                    piece: false,
                },
                EstimateRow {
                    label: Cow::Borrowed("Crate: Party"),
                    quantity: 1.into(),
                    price: rs(40_000),
                    amount: rs(40_000),
                    piece: false,
                },
            ],
            items_quantity: 3.into(),
            items_total: rs(64_100),
            loading: rs(1_050),
            total: rs(65_150),
            paid: rs(10_000),
            cancelled,
            balance_mode: mode,
            balance: rs(75_150),
            previous_balance: Some(PreviousBalance {
                amount: rs(20_000),
                date: Some(BillDate::new(2025, 4, 1).unwrap()),
            }),
            today: day,
            note: "",
        }
    }

    const LINES: [BillImageLine; 2] = [
        BillImageLine {
            pack: String::new(),
            packet_quantity: 12,
            mrp: Some(Money::from_minor_units(1_500)),
            contents: String::new(),
            crate_mrp: None,
        },
        BillImageLine {
            pack: String::new(),
            packet_quantity: 1,
            mrp: None,
            contents: String::new(),
            crate_mrp: None,
        },
    ];

    fn party(lines: &[BillImageLine]) -> BillImageParty<'_> {
        BillImageParty {
            business: "ALM Synthetic",
            tagline: "Wholesale",
            address: "1 Synthetic Road",
            mobile: "90000 00000",
            profile: None,
            customer_mobile: "90000 00001",
            customer_address: "",
            lines,
        }
    }

    #[test]
    fn the_simple_invoice_has_seven_columns_crate_contents_loading_and_balance_rows() {
        let mut lines = LINES.to_vec();
        lines[1].contents = "2cs Synthetic Lime + 3pc Synthetic Soda".into();
        let image = invoice_image_layout(
            &bill(BalanceMode::AsOnBillDate, false),
            &party(&lines),
            Some(rs(350)),
            true,
            &measure,
        );
        let all = texts(&image.ops);
        for expected in [
            "Amount",
            "Crate: Party",
            "2cs Synthetic Lime + 3pc Synthetic Soda",
            "crate",
            "—",
            " (3 pkt × ₹3.5/pkt)",
            "Prev Balance",
            " (as on 01-Apr-2025)",
            "₹200",
            "Balance Due",
            "₹751.5",
            "You saved ₹119 on MRP!",
            "Items Total",
            "₹641",
        ] {
            assert!(all.contains(&expected), "{expected}: {all:?}");
        }
        assert!(!all.contains(&"Pcs/Pkt") && !all.contains(&"CANCELLED"));
        assert_eq!((image.width, image.scale), (760, 2));
        assert!(image.height >= 128);
    }

    #[test]
    fn the_full_invoice_adds_pieces_per_packet_and_latest_shows_the_running_total() {
        let image = invoice_image_layout(
            &bill(BalanceMode::Latest, true),
            &party(&LINES),
            None,
            false,
            &measure,
        );
        let all = texts(&image.ops);
        for expected in [
            "Pcs/Pkt",
            "12",
            "CANCELLED",
            "Paid on this bill",
            "Total Due",
            " (as on 30-Apr-2025)",
            "Balance is the running total today, including every bill and payment to date.",
        ] {
            assert!(all.contains(&expected), "{expected}: {all:?}");
        }
        assert!(!all.contains(&"Prev Balance"));
        assert!(!all.iter().any(|t| t.contains("You saved")));
        assert!(!all.iter().any(|t| t.contains("pkt ×")));
    }

    #[test]
    fn the_note_is_drawn_after_the_balance_and_before_the_footer() {
        let mut noted = bill(BalanceMode::AsOnBillDate, false);
        noted.note = "delivered by Ravi";
        let image = invoice_image_layout(&noted, &party(&LINES), None, true, &measure);
        let all = texts(&image.ops);
        let at = |text: &str| all.iter().position(|t| *t == text).unwrap();
        assert!(at("You saved ₹119 on MRP!") < at("Note: delivered by Ravi"));
        assert!(
            at("Note: delivered by Ravi") < at("Go paperless, save trees & reduce carbon emission")
        );
        let plain = invoice_image_layout(
            &bill(BalanceMode::AsOnBillDate, false),
            &party(&LINES),
            None,
            true,
            &measure,
        );
        assert!(!texts(&plain.ops).iter().any(|t| t.starts_with("Note:")));
        assert!(image.height > plain.height, "the note takes a line");
    }
}
