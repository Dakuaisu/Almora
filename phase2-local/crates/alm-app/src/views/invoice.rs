//! The saved bill (HTML `showInvoice` L4360-4434): the estimate with "Balance to print" when the
//! customer has a running balance, and Close, Print, Save PDF, WhatsApp (and the bill image)
//! and, straight after posting, Next Bill. Sales' View opens it for any bill.
use alm_core::confirmation::BalanceMode;
use alm_core::{BillDate, DraftId, Money};

use super::money_r;
use crate::gst_print::esc;

pub struct InvoiceView<'a> {
    pub id: DraftId,
    pub invoice: u64,
    pub customer: &'a str,
    pub date: BillDate,
    /// The estimate as printed.
    pub html: &'a str,
    /// Straight after posting: Next Bill is offered.
    pub fresh: bool,
    /// `invLiveOk`: the mode shown, the balance on the bill date and the running total today.
    pub balance: Option<(BalanceMode, Money, Money)>,
}

pub fn invoice_screen(view: &InvoiceView<'_>) -> String {
    let id = view.id;
    let title = esc(&format!("Estimate-{}-{}", view.invoice, view.customer));
    let mut html = String::from(
        r#"<div class="help no-print" style="margin-bottom:10px">Estimate (not a tax invoice).</div>"#,
    );
    if let Some((mode, snap, latest)) = view.balance {
        let on = |m: BalanceMode| if m == mode { " class=\"on\"" } else { "" };
        let help = match mode {
            BalanceMode::Latest => format!("Running total today — {}", money_r(latest)),
            BalanceMode::AsOnBillDate => format!(
                "What they owed on {} — {}",
                view.date.display(),
                money_r(snap)
            ),
        };
        html += &format!(
            r#"<div class="row no-print" style="gap:8px;margin-bottom:10px;align-items:center"><span class="help" style="margin:0">Balance to print:</span><div class="seg"><button type="button"{} data-action="invoice_balance" data-q="bill">As on bill date</button><button type="button"{} data-action="invoice_balance" data-q="latest">Latest due</button></div><span class="help" style="margin:0;flex:1;min-width:170px">{help}</span></div>"#,
            on(BalanceMode::AsOnBillDate),
            on(BalanceMode::Latest),
        );
    }
    let next = if view.fresh {
        r#"<button class="btn primary" type="button" data-action="bill_fresh">＋ Next Bill</button>"#
    } else {
        ""
    };
    html += &format!(
        r#"<div class="row no-print" style="gap:9px;margin-bottom:10px;flex-wrap:wrap"><button class="btn" type="button" data-action="invoice_close">Close</button><button class="btn" type="button" data-action="print" data-title="{title}">🖨️ Print</button><button class="btn" type="button" data-action="print" data-title="{title}">📄 Save PDF</button><button class="btn wa" type="button" data-action="share_file" data-command="bill_image_share" data-id="{id}" data-chat="bill_chat_url" data-fallback="bill_whatsapp_url">💬 WhatsApp</button><button class="btn" type="button" data-action="share_file" data-command="bill_image_share" data-id="{id}">🖼 Image</button>{next}</div><div id="printable">{}</div>"#,
        view.html
    );
    html
}
