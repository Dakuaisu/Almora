//! Standalone GST fragment. HTML source: ALM_Business_Manager.html L4989–5163.
use crate::gst_print::esc;

/// `showGstInvoice` (L5135-5163): the GST 2.0 note, the invoice, Close, Print and Save PDF,
/// and the app's Share (the invoice's summary as text).
pub fn gst_screen(invoice_html: &str, print_title: &str) -> String {
    let title = esc(print_title);
    format!(
        "<div class=\"help no-print\" style=\"margin-bottom:10px\">Tally-style tax invoice — <b>GST 2.0 rates (Sept 2025)</b>, per product, reverse-computed from your GST-inclusive prices: soft/aerated drinks <b>40%</b> (CGST 20% + SGST 20%), juices/water/snacks/dairy <b>5%</b>. Verify per item and override in <b>Products → edit</b>.</div>\
         <div class=\"row no-print\" style=\"gap:8px;margin-bottom:10px\"><button class=\"btn\" data-action=\"screen\" data-tab=\"gstsales\">Close</button><button class=\"btn\" data-action=\"print\" data-title=\"{title}\">🖨️ Print</button><button class=\"btn\" data-action=\"print\" data-title=\"{title}\">📄 Save PDF</button><button class=\"btn\" data-action=\"share\">Share</button></div>\
         <div id=\"printable\">{invoice_html}</div>"
    )
}

/// A printable page with Print and Save PDF (the rate list's and the purchase order's, which
/// have no Share, as the HTML's have none). `plain` paper is the rate list's print window, which
/// has no margin rule or padding (L11535). `close` is the button that goes back, if it has one.
pub fn print_page(html: &str, print_title: &str, help: &str, plain: bool, close: &str) -> String {
    let title = esc(print_title);
    format!(
        "<div class=\"help no-print\" style=\"margin-bottom:10px\">{}</div>\
         <div class=\"row no-print\" style=\"gap:8px;margin-bottom:10px\"><button class=\"btn\" data-action=\"print\" data-title=\"{title}\">🖨️ Print</button><button class=\"btn\" data-action=\"print\" data-title=\"{title}\">📄 Save PDF</button>{close}</div>\
         <div id=\"printable\" data-paper=\"{}\">{html}</div>",
        esc(help),
        if plain { "plain" } else { "window" }
    )
}
