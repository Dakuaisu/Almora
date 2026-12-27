/// The frozen HTML, read when the test runs: `ALM_FROZEN_HTML`, else `ALM_Business_Manager.html`
/// at the repository root. It is not in the repository, so the test fails without it.
fn frozen_source() -> String {
    let path = std::env::var_os("ALM_FROZEN_HTML").map_or_else(
        || {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../ALM_Business_Manager.html")
        },
        std::path::PathBuf::from,
    );
    std::fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "the frozen HTML {} is needed for this comparison: {error}",
            path.display()
        )
    })
}

fn in_order(value: &str, fragments: &[&str]) {
    let mut remaining = value;
    for fragment in fragments {
        let (_, suffix) = remaining
            .split_once(fragment)
            .unwrap_or_else(|| panic!("missing or out-of-order anchor: {fragment}"));
        remaining = suffix;
    }
}

pub(super) fn compare(html: &str, svg: &str) {
    let frozen = frozen_source();
    let number_format = frozen
        .split_once("const fmtN = n =>")
        .unwrap()
        .1
        .split_once("const money = n =>")
        .unwrap()
        .0;
    assert!(number_format.contains("toLocaleString(\"en-IN\""));
    assert!(number_format.contains("maximumFractionDigits: 2"));
    let invoice = frozen
        .split_once("function invoiceHTML(s, simple, live)")
        .unwrap()
        .1
        .split_once("function custBalanceBefore(s)")
        .unwrap()
        .0;
    let template = invoice
        .split_once("return `<div class=\"invoice\"")
        .unwrap()
        .1;
    in_order(
        template,
        &[
            "ESTIMATE</div>",
            "CANCELLED",
            "<b>No:</b>",
            "<b>Date:</b>",
            "Bill To:",
            "<table class=\"estbl\"",
            ">Item</th>",
            ">Pack</th>",
            ">MRP</th>",
            ">Rate</th>",
            ">Pkt</th>",
            ">Amount</th>",
            "Items Total",
            "Loading/Delivery",
            "Bill Amount",
            "${_paidLabel}",
            "${_balLabel}",
            "Go paperless",
            "Proprietor",
        ],
    );
    for anchor in [
        "max-width:720px",
        "padding:26px 30px",
        "display:flex;justify-content:space-between;border-bottom:3px solid #2563eb",
        "display:flex;justify-content:flex-end;margin-top:10px",
        "#1d4ed8",
        "#2563eb",
        "#eef2fb",
        "#b91c1c",
    ] {
        assert!(template.contains(anchor), "legacy layout anchor {anchor}");
    }
    in_order(
        svg,
        &[
            "viewBox=\"0 0 720 470\"",
            "<rect class=\"paper\"",
            "<g id=\"header\">",
            "<line class=\"rule\" x1=\"30\" y1=\"135\"",
            "id=\"bill-to\" x=\"30\" y=\"160\"",
            "<g id=\"items\">",
            "<g id=\"line-1\">",
            "<g id=\"line-2\">",
            "<g id=\"summary\">",
            "<g id=\"footer\">",
        ],
    );
    let print = frozen
        .split_once("function printInvoice(s)")
        .unwrap()
        .1
        .split_once("function pdfInvoice(s)")
        .unwrap()
        .0;
    in_order(
        print,
        &[
            "\"_print\"",
            "${invoiceHTML(s)}",
            "window.onload=function(){window.print();}",
        ],
    );
    let pdf = frozen
        .split_once("function pdfInvoice(s)")
        .unwrap()
        .1
        .split_once("function waText(s, live)")
        .unwrap()
        .0;
    in_order(
        pdf,
        &["\"_pdf\"", "${invoiceHTML(s)}", "window.print();},350)"],
    );
    let handoff = frozen
        .split_once("function waInvoice(s)")
        .unwrap()
        .1
        .split_once("function cleanPhone(p)")
        .unwrap()
        .0;
    in_order(
        handoff,
        &[
            "navigator.canShare",
            "navigator.share",
            "download: file.name",
            "htmlToPNG(invoiceHTML(s, true), 760",
            "billImageCanvas(s)",
        ],
    );
    in_order(
        svg,
        &[
            "Synthetic Business</text>",
            ">ESTIMATE</text>",
            ">CANCELLED</text>",
            ">No: 1</text>",
            ">Date: 21-Feb-2025</text>",
            ">Bill To: Synthetic Buyer</text>",
            ">Item</text>",
            ">Pack</text>",
            ">MRP</text>",
            ">Rate</text>",
            ">Pkt</text>",
            ">Amount</text>",
            ">Synthetic A</text>",
            ">₹177.00</text>",
            ">2</text>",
            ">₹354.00</text>",
            ">Synthetic B</text>",
            ">₹56.00</text>",
            ">1</text>",
            ">₹56.00</text>",
            ">Items Total</text>",
            ">Loading/Delivery</text>",
            ">Bill Amount</text>",
            ">Paid on this bill</text>",
            ">Total Due (as on 01-Mar-2025)</text>",
            ">₹-50.00</text>",
            "Go paperless",
            ">Proprietor</text>",
        ],
    );
    for anchor in ["width=\"720\"", "#1d4ed8", "#2563eb", "#eef2fb", "#b91c1c"] {
        assert!(
            svg.contains(anchor),
            "synthetic vector layout anchor {anchor}"
        );
    }
    // The print document is `invoiceHTML(s)` itself, in the frozen template's order.
    in_order(
        html,
        &[
            "padding:26px 30px",
            "max-width:720px",
            "display:flex;justify-content:space-between;border-bottom:3px solid #2563eb",
            "ESTIMATE</div>",
            ">CANCELLED</div>",
            "<b>No:</b> 1</div>",
            "<b>Date:</b> 21-Feb-2025</div>",
            "Bill To:</span> <b>Synthetic Buyer</b>",
            "<table class=\"estbl\"",
            ">Item</th>",
            ">Pack</th>",
            ">MRP</th>",
            ">Pcs/Pkt</th>",
            ">Rate</th>",
            ">Pkt</th>",
            ">Amount</th>",
            "<td>Synthetic A</td>",
            r#"<td class="num">177</td><td class="num">2</td><td class="num">₹354</td>"#,
            "<td>Synthetic B</td>",
            r#"<td class="num">56</td><td class="num">1</td><td class="num">₹56</td>"#,
            "Items Total",
            "display:flex;justify-content:flex-end;margin-top:10px",
            r#"Loading/Delivery</td><td style="padding:3px 10px;text-align:right">₹0</td>"#,
            r#"Bill Amount</td><td style="padding:3px 10px;text-align:right;font-weight:700">₹410</td>"#,
            r#"Paid on this bill</td><td style="padding:3px 10px;text-align:right;color:#15803d">₹100</td>"#,
            r#"Total Due <span style="font-size:11px;font-weight:600">(as on 01-Mar-2025)</span></td><td style="padding:7px 10px;text-align:right;font-weight:800;color:#15803d">₹-50</td>"#,
            "Go paperless",
            "Proprietor",
        ],
    );
    assert!(!html.contains("<script"));
}
