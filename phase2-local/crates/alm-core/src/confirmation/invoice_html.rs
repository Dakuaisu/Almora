//! The saved bill, Print and PDF (`invoiceHTML(s, simple)`, HTML L4235-4320): the full estimate
//! from the same document, party and loading rate as the shared picture (`invoice_image`), so
//! the page and the picture cannot disagree.
use std::fmt::Write;

use super::bill_image::{BillImageParty, mrp_savings};
use super::estimate::{EstimateDocument, display_date, escape_text as esc};
use super::image_handoff::format_amount as fmt_n;
use super::invoice_image::{crate_line, loading_packets};
use super::{BalanceMode, ConfirmationError, ConfirmationFixture, EstimateError, EstimateRequest};
use crate::Money;

impl ConfirmationFixture {
    /// The full estimate of a posted bill as the saved bill page, Print and PDF show it (DEC-034:
    /// the Owner and a Manager print bills).
    ///
    /// # Errors
    /// Denies a role the matrix keeps from printing and rejects missing, unsupported or
    /// mislabelled bills.
    pub fn invoice_html(
        &self,
        request: EstimateRequest<'_>,
        party: &BillImageParty<'_>,
        loading_rate: Option<Money>,
        simple: bool,
    ) -> Result<String, EstimateError> {
        crate::permissions::require(request.role, crate::permissions::Capability::PrintEstimate)
            .map_err(|_| EstimateError::Preview(ConfirmationError::AccessDenied))?;
        let preview = self.preview_estimate(request)?;
        Ok(invoice_html(
            &super::estimate::estimate_document(&preview, request.display),
            party,
            loading_rate,
            simple,
        ))
    }
}

fn rupees(amount: Money) -> String {
    format!("₹{}", fmt_n(amount))
}

/// `invoiceHTML(s, simple)`: `simple` is the WhatsApp variant (no Pcs/Pkt, the MRP savings).
/// A shop detail that is not set leaves no empty line (DEC-038), as in the picture.
#[allow(clippy::too_many_lines)]
pub fn invoice_html(
    bill: &EstimateDocument<'_>,
    party: &BillImageParty<'_>,
    loading_rate: Option<Money>,
    simple: bool,
) -> String {
    let mut html = String::from(
        r#"<div class="invoice" style="background:#fff;color:#000;font-family:'Segoe UI',Arial,sans-serif;padding:26px 30px;width:100%;max-width:720px;margin:0 auto;box-sizing:border-box;border:1.5px solid #334155;border-radius:6px">"#,
    );
    let _ = write!(
        html,
        "<style>.estbl{{border-collapse:collapse}}.estbl td,.estbl th{{border:1px solid #8b97a8;padding:6px 8px}}{}</style>",
        if simple {
            ".estbl td.num{text-align:right}.estbl thead th:nth-child(n+3){text-align:right}"
        } else {
            ""
        }
    );
    let _ = write!(
        html,
        r#"<div style="display:flex;justify-content:space-between;border-bottom:3px solid #2563eb;padding-bottom:12px"><div><div style="font-size:26px;font-weight:800;color:#1d4ed8">{}</div>"#,
        esc(party.business)
    );
    if !party.tagline.is_empty() {
        let _ = write!(
            html,
            r#"<div style="font-size:13px;color:#000;margin-top:2px">{}</div>"#,
            esc(party.tagline)
        );
    }
    if !party.address.is_empty() {
        let _ = write!(
            html,
            r#"<div style="font-size:12px;color:#000;margin-top:5px;max-width:330px;overflow-wrap:break-word;word-break:normal">{}</div>"#,
            esc(party.address)
        );
    }
    for line in party
        .profile
        .map(crate::synthetic_read_model::BusinessProfile::estimate_lines)
        .unwrap_or_default()
    {
        let _ = write!(
            html,
            r#"<div style="font-size:12px;color:#000">{}</div>"#,
            esc(&line)
        );
    }
    if !party.mobile.is_empty() {
        let _ = write!(
            html,
            r#"<div style="font-size:12px;color:#000;font-weight:700">Mob: {}</div>"#,
            esc(party.mobile)
        );
    }
    html.push_str(r#"</div><div style="text-align:right"><div style="font-size:19px;font-weight:700;letter-spacing:1px;color:#1d4ed8">ESTIMATE</div>"#);
    if bill.cancelled {
        html.push_str(r#"<div style="font-size:12px;font-weight:800;color:#b91c1c;border:2px solid #b91c1c;border-radius:6px;padding:2px 10px;display:inline-block;margin-top:6px">CANCELLED</div>"#);
    }
    let _ = write!(
        html,
        r#"<div style="font-size:13px;margin-top:8px"><b>No:</b> {}</div><div style="font-size:13px"><b>Date:</b> {}</div></div></div>"#,
        bill.invoice,
        display_date(bill.date)
    );

    let _ = write!(
        html,
        r#"<div style="display:flex;justify-content:space-between;margin:13px 0;font-size:14px"><div><span style="color:#000">Bill To:</span> <b>{}</b>"#,
        esc(bill.customer)
    );
    if !party.customer_mobile.is_empty() {
        let _ = write!(
            html,
            r#" · <span style="font-weight:400">{}</span>"#,
            esc(party.customer_mobile)
        );
    }
    if !party.customer_address.is_empty() {
        let _ = write!(
            html,
            r#"<div style="color:#000;font-size:12px;max-width:380px;overflow-wrap:break-word;word-break:normal">{}</div>"#,
            esc(party.customer_address)
        );
    }
    html.push_str("</div></div>");

    let pack_align = if simple { "right" } else { "center" };
    let _ = write!(
        html,
        r#"<table class="estbl" style="width:100%;border-collapse:collapse;font-size:14px"><thead><tr style="background:#eef2fb;color:#000"><th style="padding:7px;text-align:left">#</th><th style="padding:7px;text-align:left">Item</th><th style="padding:7px">Pack</th><th style="padding:7px">MRP</th>{}<th style="padding:7px">Rate</th><th style="padding:7px">Pkt</th><th style="padding:7px">Amount</th></tr></thead><tbody>"#,
        if simple {
            ""
        } else {
            r#"<th style="padding:7px">Pcs/Pkt</th>"#
        }
    );
    for (index, line) in bill.lines.iter().enumerate() {
        let detail = party.lines.get(index);
        let _ = write!(html, "<tr><td>{}</td>", index + 1);
        if crate_line(line, detail) {
            let _ = write!(
                html,
                r#"<td>{}<div style="font-size:10px;color:#000">{}</div></td><td style="text-align:{pack_align}">crate</td><td class="num">—</td>{}"#,
                esc(&line.label),
                esc(detail.map_or("", |d| d.contents.as_str())),
                if simple {
                    ""
                } else {
                    r#"<td class="num"></td>"#
                }
            );
        } else {
            let _ = write!(
                html,
                r#"<td>{}</td><td style="text-align:{pack_align}">{}</td><td class="num">{}</td>"#,
                esc(&line.label),
                esc(detail.map_or("", |d| d.pack.as_str())),
                detail
                    .and_then(|d| d.mrp)
                    .filter(|mrp| mrp.minor_units() > 0)
                    .map_or_else(String::new, rupees)
            );
            if !simple {
                let _ = write!(
                    html,
                    r#"<td class="num">{}</td>"#,
                    detail
                        .filter(|d| d.packet_quantity > 0)
                        .map_or_else(String::new, |d| d.packet_quantity.to_string())
                );
            }
        }
        let _ = write!(
            html,
            r#"<td class="num">{}</td><td class="num">{}</td><td class="num">{}</td></tr>"#,
            fmt_n(line.price),
            line.quantity_text(),
            rupees(line.amount)
        );
    }
    let _ = write!(
        html,
        r#"</tbody><tfoot><tr style="background:#eef2fb;color:#000;font-weight:800"><td colspan="{}" style="padding:8px;text-align:right">Items Total</td><td class="num" style="padding:8px">{}</td><td class="num" style="padding:8px">{}</td></tr></tfoot></table>"#,
        if simple { 5 } else { 6 },
        fmt_n(Money::from_minor_units(
            i64::from(bill.items_quantity) * 100
        )),
        rupees(bill.items_total)
    );

    let use_live = bill.balance_mode == BalanceMode::Latest;
    html.push_str(r#"<div style="display:flex;justify-content:flex-end;margin-top:10px"><table style="font-size:14px;min-width:300px"><tr><td style="padding:3px 10px;color:#000">Loading/Delivery"#);
    if let Some(rate) = loading_rate.filter(|rate| rate.minor_units() > 0) {
        let _ = write!(
            html,
            r#" <span style="font-size:11px">({} pkt &times; &#8377;{}/pkt)</span>"#,
            fmt_n(loading_packets(bill.loading, rate)),
            fmt_n(rate)
        );
    }
    let _ = write!(
        html,
        r#"</td><td style="padding:3px 10px;text-align:right">{}</td></tr><tr><td style="padding:3px 10px;color:#000;font-weight:700">Bill Amount</td><td style="padding:3px 10px;text-align:right;font-weight:700">{}</td></tr>"#,
        rupees(bill.loading),
        rupees(bill.total)
    );
    if !use_live && let Some(previous) = bill.previous_balance.filter(|p| !p.amount.is_zero()) {
        html.push_str(r#"<tr><td style="padding:3px 10px;color:#000">Prev Balance"#);
        if let Some(date) = previous.date {
            let _ = write!(
                html,
                r#" <span style="font-size:11px">(as on {})</span>"#,
                display_date(date)
            );
        }
        let _ = write!(
            html,
            r#"</td><td style="padding:3px 10px;text-align:right">{}</td></tr>"#,
            rupees(previous.amount)
        );
    }
    let _ = write!(
        html,
        r#"<tr><td style="padding:3px 10px;color:#000">{}</td><td style="padding:3px 10px;text-align:right;color:#15803d">{}</td></tr><tr style="background:#eef2fb"><td style="padding:7px 10px;font-weight:800">{}</td><td style="padding:7px 10px;text-align:right;font-weight:800;color:{}">{}</td></tr></table></div>"#,
        if use_live {
            "Paid on this bill"
        } else {
            "Paid"
        },
        rupees(bill.paid),
        if use_live {
            format!(
                r#"Total Due <span style="font-size:11px;font-weight:600">(as on {})</span>"#,
                display_date(bill.today)
            )
        } else {
            "Balance Due".to_owned()
        },
        if bill.balance.minor_units() > 0 {
            "#b91c1c"
        } else {
            "#15803d"
        },
        rupees(bill.balance)
    );
    if use_live {
        html.push_str(r#"<div style="font-size:11px;color:#000;margin-top:7px;text-align:right"><i>Balance is the running total today, including every bill and payment to date.</i></div>"#);
    }
    let save = mrp_savings(bill, party.lines);
    if simple && save.minor_units() > 0 {
        let _ = write!(
            html,
            r#"<div style="margin-top:12px;padding:9px 12px;border:1.5px dashed #15803d;border-radius:6px;background:#f0fdf4;color:#15803d;font-size:16px;font-weight:800;text-align:center">You saved ₹{} on MRP!</div>"#,
            fmt_n(save)
        );
    }
    if !bill.note.is_empty() {
        let _ = write!(
            html,
            r#"<div style="font-size:11.5px;color:#000;margin-top:8px">Note: {}</div>"#,
            esc(bill.note)
        );
    }
    let _ = write!(
        html,
        r#"<div style="display:flex;justify-content:space-between;margin-top:26px;font-size:11px;color:#000"><div><i>Go paperless, save trees &amp; reduce carbon emission</i><br>E&amp; OE</div><div style="text-align:right">For <b>{}</b><br><br>______________________<br>Proprietor</div></div></div>"#,
        esc(party.business)
    );
    html
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::invoice_html;
    use crate::confirmation::bill_image::{BillImageLine, BillImageParty, DrawOp, FontStyle};
    use crate::confirmation::estimate::{EstimateDocument, EstimateRow};
    use crate::confirmation::invoice_image::invoice_image_layout;
    use crate::confirmation::{BalanceMode, PreviousBalance};
    use crate::synthetic_read_model::BusinessProfile;
    use crate::{BillDate, Money};

    fn rs(paise: i64) -> Money {
        Money::from_minor_units(paise)
    }

    fn bill(mode: BalanceMode, note: &'static str) -> EstimateDocument<'static> {
        let day = BillDate::new(2025, 4, 30).unwrap();
        EstimateDocument {
            invoice: 7,
            date: day,
            customer: "Synthetic & Sons",
            lines: vec![
                EstimateRow {
                    label: Cow::Borrowed("Synthetic Lime"),
                    quantity: 2,
                    price: rs(12_050),
                    amount: rs(24_100),
                    piece: false,
                },
                EstimateRow {
                    label: Cow::Borrowed("Synthetic Soda"),
                    quantity: 1_200,
                    price: rs(600),
                    amount: rs(720_000),
                    piece: true,
                },
                EstimateRow {
                    label: Cow::Borrowed("Crate: Party"),
                    quantity: 1,
                    price: rs(40_000),
                    amount: rs(40_000),
                    piece: false,
                },
            ],
            items_quantity: 1_203,
            items_total: rs(784_100),
            loading: rs(1_050),
            total: rs(785_150),
            paid: rs(10_000),
            cancelled: true,
            balance_mode: mode,
            balance: rs(795_150),
            previous_balance: Some(PreviousBalance {
                amount: rs(20_000),
                date: Some(BillDate::new(2025, 4, 1).unwrap()),
            }),
            today: BillDate::new(2025, 5, 2).unwrap(),
            note,
        }
    }

    fn lines() -> [BillImageLine; 3] {
        [
            BillImageLine {
                pack: "500 ml Bottle".into(),
                packet_quantity: 12,
                mrp: Some(rs(1_500)),
                contents: String::new(),
                crate_mrp: None,
            },
            BillImageLine {
                pack: String::new(),
                packet_quantity: 0,
                mrp: None,
                contents: String::new(),
                crate_mrp: None,
            },
            BillImageLine {
                pack: String::new(),
                packet_quantity: 1,
                mrp: None,
                contents: "2cs Synthetic Lime + 3pc Synthetic <Soda>".into(),
                crate_mrp: None,
            },
        ]
    }

    fn profile() -> BusinessProfile {
        BusinessProfile {
            fssai: "12345678901234".into(),
            gstin: "09ABCDE1234F1Z5".into(),
            show_gstin: Some(true),
            ..BusinessProfile::default()
        }
    }

    fn party<'a>(lines: &'a [BillImageLine], profile: &'a BusinessProfile) -> BillImageParty<'a> {
        BillImageParty {
            business: "ALM Synthetic",
            tagline: "Wholesale",
            address: "1 Synthetic Road, Sadar",
            mobile: "90000 00000",
            profile: Some(profile),
            customer_mobile: "90000 00001",
            customer_address: "Gate 2, Synthetic Market",
            lines,
        }
    }

    #[test]
    fn the_saved_bill_is_invoice_html_with_every_part_the_html_prints() {
        let (lines, profile) = (lines(), profile());
        let html = invoice_html(
            &bill(BalanceMode::AsOnBillDate, "by Ravi <gate 2>"),
            &party(&lines, &profile),
            Some(rs(350)),
            false,
        );
        let mut rest = html.as_str();
        for part in [
            r#"<div class="invoice" style="background:#fff;color:#000;font-family:'Segoe UI',Arial,sans-serif;padding:26px 30px;width:100%;max-width:720px"#,
            r#"<div style="font-size:26px;font-weight:800;color:#1d4ed8">ALM Synthetic</div>"#,
            r#">Wholesale</div>"#,
            r#">1 Synthetic Road, Sadar</div>"#,
            r#"<div style="font-size:12px;color:#000">FSSAI: 12345678901234</div><div style="font-size:12px;color:#000">GSTIN: 09ABCDE1234F1Z5</div>"#,
            r#">Mob: 90000 00000</div>"#,
            ">ESTIMATE</div>",
            ">CANCELLED</div>",
            "<b>No:</b> 7</div>",
            "<b>Date:</b> 30-Apr-2025</div>",
            r#"Bill To:</span> <b>Synthetic &amp; Sons</b> · <span style="font-weight:400">90000 00001</span>"#,
            r#">Gate 2, Synthetic Market</div>"#,
            r#"<th style="padding:7px;text-align:left">#</th><th style="padding:7px;text-align:left">Item</th><th style="padding:7px">Pack</th><th style="padding:7px">MRP</th><th style="padding:7px">Pcs/Pkt</th><th style="padding:7px">Rate</th><th style="padding:7px">Pkt</th><th style="padding:7px">Amount</th>"#,
            r#"<tr><td>1</td><td>Synthetic Lime</td><td style="text-align:center">500 ml Bottle</td><td class="num">₹15</td><td class="num">12</td><td class="num">120.5</td><td class="num">2</td><td class="num">₹241</td></tr>"#,
            // A product without its pieces per packet shows none (`li.packetQty ? … : ""`).
            r#"<tr><td>2</td><td>Synthetic Soda</td><td style="text-align:center"></td><td class="num"></td><td class="num"></td><td class="num">6</td><td class="num">1,200pc</td><td class="num">₹7,200</td></tr>"#,
            r#"<tr><td>3</td><td>Crate: Party<div style="font-size:10px;color:#000">2cs Synthetic Lime + 3pc Synthetic &lt;Soda&gt;</div></td><td style="text-align:center">crate</td><td class="num">—</td><td class="num"></td><td class="num">400</td><td class="num">1</td><td class="num">₹400</td></tr>"#,
            r#"<td colspan="6" style="padding:8px;text-align:right">Items Total</td><td class="num" style="padding:8px">1,203</td><td class="num" style="padding:8px">₹7,841</td>"#,
            r#"Loading/Delivery <span style="font-size:11px">(3 pkt &times; &#8377;3.5/pkt)</span></td><td style="padding:3px 10px;text-align:right">₹10.5</td>"#,
            r#"Bill Amount</td><td style="padding:3px 10px;text-align:right;font-weight:700">₹7,851.5</td>"#,
            r#"Prev Balance <span style="font-size:11px">(as on 01-Apr-2025)</span></td><td style="padding:3px 10px;text-align:right">₹200</td>"#,
            r#">Paid</td><td style="padding:3px 10px;text-align:right;color:#15803d">₹100</td>"#,
            r#"Balance Due</td><td style="padding:7px 10px;text-align:right;font-weight:800;color:#b91c1c">₹7,951.5</td>"#,
            r#"<div style="font-size:11.5px;color:#000;margin-top:8px">Note: by Ravi &lt;gate 2&gt;</div>"#,
            "<i>Go paperless, save trees &amp; reduce carbon emission</i><br>E&amp; OE</div>",
            "For <b>ALM Synthetic</b><br><br>______________________<br>Proprietor</div></div></div>",
        ] {
            let (_, after) = rest
                .split_once(part)
                .unwrap_or_else(|| panic!("missing or out of order: {part}\n{html}"));
            rest = after;
        }
        assert!(rest.is_empty(), "{rest}");
        for absent in ["You saved", "running total today", "Paid on this bill"] {
            assert!(!html.contains(absent), "{absent}");
        }
    }

    #[test]
    fn the_whatsapp_variant_and_the_running_balance_follow_the_html() {
        let (lines, profile) = (lines(), profile());
        let simple = invoice_html(
            &bill(BalanceMode::Latest, ""),
            &party(&lines, &profile),
            None,
            true,
        );
        for part in [
            ".estbl td.num{text-align:right}.estbl thead th:nth-child(n+3){text-align:right}",
            r#"<th style="padding:7px">MRP</th><th style="padding:7px">Rate</th>"#,
            r#"<td style="text-align:right">crate</td><td class="num">—</td><td class="num">400</td>"#,
            r#"<td colspan="5" style="padding:8px;text-align:right">Items Total</td>"#,
            r#">Loading/Delivery</td>"#,
            ">Paid on this bill</td>",
            r#"Total Due <span style="font-size:11px;font-weight:600">(as on 02-May-2025)</span></td>"#,
            "<i>Balance is the running total today, including every bill and payment to date.</i>",
            "You saved ₹119 on MRP!</div>",
        ] {
            assert!(simple.contains(part), "{part}\n{simple}");
        }
        for absent in ["Pcs/Pkt", "Prev Balance", "Note:", "pkt &times;"] {
            assert!(!simple.contains(absent), "{absent}");
        }
        // DEC-038: shop details that are not set leave no empty line.
        let blank = BillImageParty {
            tagline: "",
            address: "",
            mobile: "",
            profile: None,
            customer_mobile: "",
            customer_address: "",
            ..party(&lines, &profile)
        };
        let html = invoice_html(&bill(BalanceMode::AsOnBillDate, ""), &blank, None, false);
        for absent in [
            "Mob:",
            "FSSAI",
            "margin-top:2px",
            "max-width:330px",
            " · ",
            "max-width:380px",
        ] {
            assert!(!html.contains(absent), "{absent}");
        }
    }

    #[allow(clippy::cast_precision_loss)]
    fn measure(text: &str, size: u32, _: FontStyle) -> f32 {
        text.chars().count() as f32 * size as f32 * 0.5
    }

    /// The page's text, without tags and with the entities it writes read back.
    fn shown(html: &str) -> String {
        let mut text = String::new();
        let mut inside = false;
        for c in html.chars() {
            match c {
                '<' => inside = true,
                '>' => inside = false,
                c if !inside => text.push(c),
                _ => {}
            }
        }
        [
            ("&lt;", "<"),
            ("&gt;", ">"),
            ("&quot;", "\""),
            ("&#39;", "'"),
            ("&times;", "×"),
            ("&#8377;", "₹"),
            ("&amp;", "&"),
        ]
        .iter()
        .fold(text, |text, (entity, character)| {
            text.replace(entity, character)
        })
    }

    #[test]
    fn every_text_of_the_shared_picture_is_on_the_page() {
        let (lines, profile) = (lines(), profile());
        for (mode, simple, rate) in [
            (BalanceMode::AsOnBillDate, false, Some(rs(350))),
            (BalanceMode::Latest, true, None),
            (BalanceMode::AsOnBillDate, true, Some(rs(350))),
        ] {
            let bill = bill(mode, "delivered by Ravi, gate 2");
            let party = party(&lines, &profile);
            let page = shown(&invoice_html(&bill, &party, rate, simple));
            let image = invoice_image_layout(&bill, &party, rate, simple, &measure);
            for op in &image.ops {
                if let DrawOp::Text { text, .. } = op {
                    assert!(
                        page.contains(text.trim()),
                        "{mode:?} simple={simple}: the picture's {text:?} is not on the page: {page}"
                    );
                }
            }
            assert!(page.contains("Note: delivered by Ravi, gate 2"));
        }
    }
}
