//! GST invoice form: ALM_Business_Manager.html L5332–5768 (gstBillForm, gstRow, renderGstTot).
//! Line parsing, defaults, item fill and totals come from core (`gst_line_input`, `gst_bill_form`).
use std::fmt::Write as _;

use alm_core::Role;
use alm_core::confirmation::{ConfirmationFixture, GstBillError, GstBillFields, gst_state_code_of};

use crate::gst_print::{esc, fmt_rupees};
use crate::views::widgets::search_popup;
use crate::views::{CODE_INPUT, DIGITS_CODE_INPUT, EMAIL_INPUT, money_r};

/// Which header notes read as the HTML writes them while typing (`applyGstin`, the E-Way box's
/// `oninput`) rather than as drawn when the form opened (L5575-5579, L5541).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GstTyped {
    pub gstin: bool,
    pub eway: bool,
    /// Timestamp frozen on the first Save press so retrying unchanged fields produces the same
    /// request payload.
    pub save_now: Option<u64>,
}

impl GstTyped {
    /// The flags the form drew in its `typed` box, plus the boxes typed in since it drew
    /// `gstin_seen` and `eway_seen`.
    pub fn read(terms: &std::collections::HashMap<String, String>) -> Self {
        let flags = terms.get("typed").map_or("", String::as_str);
        let differs = |field: &str, seen: &str| {
            terms
                .get(seen)
                .is_some_and(|seen| terms.get(field).is_some_and(|now| now != seen))
        };
        Self {
            gstin: flags.contains('g') || differs("gstin", "gstin_seen"),
            eway: flags.contains('e') || differs("eway_number", "eway_seen"),
            save_now: None,
        }
    }

    fn flags(self) -> &'static str {
        match (self.gstin, self.eway) {
            (true, true) => "ge",
            (true, false) => "g",
            (false, true) => "e",
            (false, false) => "",
        }
    }
}

fn input(label: &str, id: &str, name: &str, value: &str, extra: &str) -> String {
    format!(
        r#"<div><label>{label} <input class="inp" id="{id}" name="{name}" value="{}"{extra}></label></div>"#,
        esc(value)
    )
}

fn select(label: &str, id: &str, name: &str, value: &str, options: &[&str]) -> String {
    let mut html = format!(r#"<div><label>{label} <select class="inp" id="{id}" name="{name}">"#);
    for option in options {
        let selected = if *option == value { " selected" } else { "" };
        let text = if option.is_empty() {
            "— Select —"
        } else {
            option
        };
        let _ = write!(
            html,
            r#"<option value="{option}"{selected}>{text}</option>"#
        );
    }
    html + "</select></label></div>"
}

const RED: &str = r#"<span style="color:var(--bad)">"#;

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// The note under the GSTIN: `applyGstin`'s while it is typed in, else the form's own.
fn gstin_note(f: &GstBillFields, typed: bool) -> String {
    if typed {
        let g = f.gstin.trim();
        let mut note = match gst_state_code_of(g) {
            Some(code) => format!(
                "🔒 Buyer state auto-set: <b>{} ({code})</b>.",
                esc(&f.cust_state)
            ),
            None if g.is_empty() => "Enter GSTIN to auto-set the buyer state.".to_owned(),
            None => "State code not recognised — type the state manually below.".to_owned(),
        };
        if !g.is_empty() && utf16_len(g) != 15 {
            let _ = write!(
                note,
                " {RED}⚠ GSTIN must be 15 characters (currently {}).</span>",
                utf16_len(g)
            );
        }
        return note;
    }
    if !f.gstin.is_empty() && utf16_len(&f.gstin) != 15 {
        format!(
            "{RED}⚠ GSTIN must be 15 characters (currently {}).</span>",
            utf16_len(&f.gstin)
        )
    } else if f.state_locked() {
        format!(
            "🔒 Buyer state auto-set from GSTIN: <b>{} ({})</b>.",
            esc(&f.cust_state),
            esc(&f.cust_state_code)
        )
    } else {
        "Tip: enter the GSTIN and the buyer state fills in automatically.".to_owned()
    }
}

/// The red E-Way Bill warning while the number is not 12 digits (L5535-5544).
fn eway_note(f: &GstBillFields, typed: bool) -> String {
    let digits = f.eway_number.bytes().filter(u8::is_ascii_digit).count();
    if f.eway_number.is_empty() || digits == 12 {
        String::new()
    } else if typed {
        format!("{RED}⚠ E-Way Bill must be 12 digits (currently {digits}).</span>")
    } else {
        format!("{RED}⚠ E-Way Bill must be 12 digits.</span>")
    }
}

/// `"ALM/" + fyStr(d.date) + "/" + d.no`, for the header while the form is open; without a
/// date the year is left out, where the HTML prints "NaN-NaN".
pub fn gst_form_number(f: &GstBillFields) -> String {
    match f.date.parse::<alm_core::BillDate>() {
        Ok(date) => {
            let (year, month, _) = date.parts();
            let start = if month >= 4 { year } else { year - 1 };
            format!(
                "ALM/{:02}-{:02}/{}",
                start % 100,
                (start + 1) % 100,
                f.number.0
            )
        }
        Err(_) => format!("ALM/{}", f.number.0),
    }
}

pub fn gst_form(
    fixture: &ConfirmationFixture,
    role: Role,
    f: &GstBillFields,
    typed: GstTyped,
) -> Result<String, GstBillError> {
    let mut html = String::from(
        r#"<div style="max-width:1050px;margin:0 auto" data-busy><div class="help" style="margin-bottom:10px">Fill this GST bill yourself. It is not linked to stock or customer credit — it only produces a GST tax invoice to print or save as PDF.</div><form data-action="gst_submit" data-payload="terms" data-live="gst_live" data-target="gst-lines"><button type="submit" disabled hidden aria-hidden="true" tabindex="-1"></button>"#,
    );
    html += &gst_body(fixture, role, f, typed);
    let save = crate::views::icons::icon("save", 15);
    let _ = write!(
        html,
        r#"<div class="row" style="justify-content:flex-end;gap:10px"><button class="btn" type="button" data-action="gst_back">Cancel</button><button class="btn primary" style="padding:11px 22px" data-once type="submit" name="intent" value="save"><span class="bi">{save}</span>Save &amp; View Invoice</button></div></form></div>"#
    );
    Ok(html)
}

/// The GSTIN's note, with what the form drew (`gstin_seen`) and which notes read as typed.
fn gstin_part(f: &GstBillFields, typed: GstTyped) -> String {
    format!(
        r#"<div class="help" id="gst-gstin-note" style="margin:-2px 0 9px">{}<input type="hidden" name="gstin_seen" value="{}"><input type="hidden" name="typed" value="{}"></div>"#,
        gstin_note(f, typed.gstin),
        esc(&f.gstin),
        typed.flags()
    )
}

/// State and State Code, locked to the GSTIN's state (a disabled box sends nothing, so its
/// value goes in a hidden one).
fn state_part(f: &GstBillFields) -> String {
    let (lock, carried) = if f.state_locked() {
        (
            " disabled",
            format!(
                r#"<input type="hidden" name="cust_state" value="{}"><input type="hidden" name="cust_state_code" value="{}">"#,
                esc(&f.cust_state),
                esc(&f.cust_state_code)
            ),
        )
    } else {
        ("", String::new())
    };
    format!(
        r#"<div class="f2" id="gst-state-box">{}{}{carried}</div>"#,
        input("State", "gst-state", "cust_state", &f.cust_state, lock),
        input(
            "State Code",
            "gst-state-code",
            "cust_state_code",
            &f.cust_state_code,
            &format!("{DIGITS_CODE_INPUT}{lock}")
        ),
    )
}

fn pos_part(f: &GstBillFields) -> String {
    format!(
        r#"<div class="f2" id="gst-pos-box">{}{}</div>"#,
        input(
            "Place of Supply (State)",
            "gst-pos",
            "pos_state",
            &f.pos_state,
            ""
        ),
        input(
            "Place of Supply Code",
            "gst-pos-code",
            "pos_code",
            &f.pos_code,
            DIGITS_CODE_INPUT
        ),
    )
}

fn eway_part(f: &GstBillFields, typed: GstTyped) -> String {
    format!(
        r#"<div class="help" id="gst-eway-note" style="margin-top:-2px">{}<input type="hidden" name="eway_seen" value="{}"></div>"#,
        eway_note(f, typed.eway),
        esc(&f.eway_number)
    )
}

/// What typing in the form draws again, each part replacing the one with its id: the GSTIN's
/// note, State and State Code, the Place of Supply, the E-Way note, and the lines with the
/// totals. The other boxes (the date and email among them) stay as they are typed.
pub(crate) fn gst_parts(
    fixture: &ConfirmationFixture,
    role: Role,
    f: &GstBillFields,
    typed: GstTyped,
) -> String {
    gstin_part(f, typed)
        + &state_part(f)
        + &pos_part(f)
        + &eway_part(f, typed)
        + &gst_lines(fixture, role, f)
}

/// The form's header card and its lines.
fn gst_body(
    fixture: &ConfirmationFixture,
    role: Role,
    f: &GstBillFields,
    typed: GstTyped,
) -> String {
    let mut html = String::from(r#"<div class="card">"#);
    let _ = write!(
        html,
        r#"<div class="autobox field"><label>Pick customer (optional — fills the fields below) <input class="inp" id="gst-pick" role="combobox" aria-autocomplete="list" aria-expanded="false" aria-controls="gst-customer-list" name="pick_q" data-search="gst_customer_search" placeholder="Search a saved customer to auto-fill…" autocomplete="off"></label><input type="hidden" name="pick" value="">{}</div><div class="f2">{}{}</div>{}<div class="field">{}</div><div class="f2">{}{}</div>{}{}<div class="f2">{}<div><label>GST Invoice No <input class="inp" value="{}" readonly></label></div></div><div class="f2">{}{}</div><div class="field">{}{}</div><div class="f3">{}{}{}</div><div class="field">{}</div></div>"#,
        search_popup("gst-customer-list", "Customer"),
        input(
            "Customer Name *",
            "gst-customer",
            "customer",
            &f.customer,
            ""
        ),
        input(
            "GSTIN",
            "gst-gstin",
            "gstin",
            &f.gstin,
            &format!(r#"{CODE_INPUT} data-upper placeholder="e.g. 09ABCDE1234F1Z5""#)
        ),
        gstin_part(f, typed),
        input("Address", "gst-addr", "cust_addr", &f.cust_addr, ""),
        input("Phone", "gst-phone", "cust_phone", &f.cust_phone, ""),
        input(
            "Email",
            "gst-email",
            "cust_email",
            &f.cust_email,
            EMAIL_INPUT
        ),
        state_part(f),
        pos_part(f),
        input("Date", "gst-date", "date", &f.date, r#" type="date""#),
        f.number.0,
        select(
            "Payment Mode",
            "gst-pay-mode",
            "pay_mode",
            &f.pay_mode,
            &["Cash", "UPI", "Bank Transfer", "Credit"]
        ),
        select(
            "Reverse Charge",
            "gst-reverse",
            "reverse_charge",
            &f.reverse_charge,
            &["No", "Yes"]
        ),
        input(
            "E-Way Bill No.",
            "gst-eway",
            "eway_number",
            &f.eway_number,
            &format!(r#"{DIGITS_CODE_INPUT} placeholder="12 digits (optional)""#)
        ),
        eway_part(f, typed),
        select(
            "Transporter",
            "gst-transporter",
            "transporter",
            &f.transporter,
            &["", "Self Delivery", "Customer Pickup"]
        ),
        input(
            "Vehicle No.",
            "gst-vehicle",
            "vehicle_no",
            &f.vehicle_no,
            CODE_INPUT
        ),
        input("LR / GR No.", "gst-lr", "lr_no", &f.lr_no, CODE_INPUT),
        input(
            "Terms of Delivery",
            "gst-terms",
            "terms_delivery",
            &f.terms_delivery,
            r#" placeholder="optional — e.g. Door delivery""#
        ),
    );
    html + &gst_lines(fixture, role, f)
}

/// Every line with its amount, and the totals.
fn gst_lines(fixture: &ConfirmationFixture, role: Role, f: &GstBillFields) -> String {
    let mut html = String::from(r#"<div id="gst-lines">"#);
    let _ = write!(
        html,
        r#"<div class="card"><div class="row" style="justify-content:space-between"><div class="sectit" style="margin:0">Items</div><button class="btn sm" type="submit" name="intent" value="add">＋ Add Item</button></div><div class="bill-items" style="margin-top:12px"><div class="gst-line bill-labels"><div>Item</div><div>HSN</div><div>Unit</div><div class="num">Qty</div><div class="num">Rate ₹</div><div class="num">GST %</div><div class="num">Pack</div><div class="num">Amount</div><div></div></div>"#
    );
    for (i, line) in f.lines.iter().enumerate() {
        let amount = fixture.gst_line_amount(role, line).map_or_else(
            |_| "—".to_owned(),
            |amount| format!("₹{}", fmt_rupees(amount)),
        );
        let unit = select(
            "",
            &format!("gst-unit-{i}"),
            &format!("unit_{i}"),
            &line.unit,
            &["Case", "Piece"],
        );
        let _ = write!(
            html,
            r#"<div class="gst-line"><div class="autobox"><input class="inp" role="combobox" aria-autocomplete="list" aria-expanded="false" aria-controls="gst-item-list-{i}" id="gst-item-{i}" name="item_{i}" data-search="gst_item_search" autocomplete="off" placeholder="Type item…" aria-label="Item {n}" value="{}">{}</div><div class="cell" data-label="HSN"><input class="inp" id="gst-hsn-{i}" name="hsn_{i}"{DIGITS_CODE_INPUT} aria-label="HSN {n}" value="{}"></div><div class="cell" data-label="Unit">{unit}</div><div class="cell" data-label="Qty"><input class="inp num" id="gst-qty-{i}" name="qty_{i}" inputmode="decimal" aria-label="Quantity {n}" value="{}"></div><div class="cell" data-label="Rate ₹"><input class="inp num" id="gst-rate-{i}" name="rate_{i}" inputmode="decimal" aria-label="Rate {n}" value="{}"></div><div class="cell" data-label="GST %"><input class="inp num" id="gst-gst-{i}" name="gst_{i}" placeholder="auto" aria-label="GST % {n}" value="{}"></div><div class="cell" data-label="Pack"><input class="inp num" id="gst-pack-{i}" name="pack_{i}" inputmode="numeric" aria-label="Pack {n}" value="{}"></div><div class="cell" data-label="Amount"><span class="num" style="font-weight:700;padding:9px 4px" id="gst-amount-{i}">{amount}</span></div><button class="x" style="font-size:17px" type="submit" name="intent" value="remove:{i}" aria-label="Remove line {n}">×</button></div>"#,
            esc(&line.item),
            search_popup(&format!("gst-item-list-{i}"), &format!("Item {}", i + 1)),
            esc(&line.hsn),
            esc(&line.quantity),
            esc(&line.rate),
            esc(&line.gst),
            esc(&line.packet_qty),
            n = i + 1
        );
    }
    html += "</div></div>";
    html + &gst_totals(fixture, role, f) + "</div>"
}

fn gst_totals(fixture: &ConfirmationFixture, role: Role, f: &GstBillFields) -> String {
    let lines: Result<Vec<_>, _> = f
        .lines
        .iter()
        .map(|line| fixture.gst_line_input(role, line))
        .collect();
    let totals = lines.and_then(|lines| {
        fixture.gst_bill_form(role, &fixture.gst_bill_draft(role, f, &lines, 0)?)
    });
    let mut html = String::from(
        r#"<div id="gst-totals" class="card"><div style="min-width:280px;margin-left:auto">"#,
    );
    match totals {
        Ok(t) => {
            for (label, value) in [
                ("Taxable Value", t.taxable),
                ("CGST", t.cgst),
                ("SGST", t.sgst),
            ] {
                let _ = write!(
                    html,
                    r#"<div class="row" style="justify-content:space-between;padding:5px 0"><span class="muted">{label}</span><b>₹{}</b></div>"#,
                    fmt_rupees(value)
                );
            }
            let _ = write!(
                html,
                r#"<hr class="sep" style="margin:7px 0"><div class="row" style="justify-content:space-between;padding:8px 11px;background:var(--bg2);border-radius:9px"><b>Invoice Total</b><b style="font-size:18px">{}</b></div>"#,
                money_r(t.total)
            );
        }
        Err(error) => {
            let _ = write!(
                html,
                r#"<div class="help" role="alert">Totals unavailable: {}</div>"#,
                error.warning().unwrap_or("check the amounts")
            );
        }
    }
    html + "</div></div>"
}
