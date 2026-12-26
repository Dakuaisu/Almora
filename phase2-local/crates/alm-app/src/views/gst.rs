//! Standalone GST fragment. HTML source: ALM_Business_Manager.html L4989–5134.
use crate::gst_print::esc;

pub fn gst_screen(invoice_html: &str, print_title: &str) -> String {
    print_page(
        invoice_html,
        print_title,
        "Standalone GST tax invoice — not linked to stock or dues.",
        true,
    )
}

/// A printable page with Print and Save PDF; the GST invoice's also has Share (its summary as
/// text), which the rate list and purchase order pages do not (the HTML's have none).
pub fn print_page(html: &str, print_title: &str, help: &str, share: bool) -> String {
    let title = esc(print_title);
    let share = if share {
        r#"<button class="btn" data-action="share">Share</button>"#
    } else {
        ""
    };
    format!(
        "<div class=\"help no-print\" style=\"margin-bottom:10px\">{}</div>\
         <div class=\"row no-print\" style=\"gap:8px;margin-bottom:10px\"><button class=\"btn\" data-action=\"print\" data-title=\"{title}\">🖨️ Print</button><button class=\"btn\" data-action=\"print\" data-title=\"{title}\">📄 Save PDF</button>{share}</div>\
         <div id=\"printable\">{html}</div>",
        esc(help)
    )
}
