//! WhatsApp chat links as the HTML opens them (`window.open("https://wa.me/…")`): the number
//! is `cleanPhone` (L4819-4823) behind India's 91, the text is `encodeURIComponent`d.
use super::image_handoff::{append_uri_component, format_amount};
use crate::Money;

/// `cleanPhone`: the last ten digits of a mobile, or empty when it has fewer.
pub fn clean_phone(mobile: &str) -> String {
    let digits: String = mobile.chars().filter(char::is_ascii_digit).collect();
    if digits.len() < 10 {
        return String::new();
    }
    digits[digits.len() - 10..].to_owned()
}

/// `"https://wa.me/" + (num ? "91" + num : "")`, with `?text=` and the text when given.
pub fn chat_url(mobile: &str, text: Option<&str>) -> String {
    let number = clean_phone(mobile);
    let mut url = String::from("https://wa.me/");
    if !number.is_empty() {
        url.push_str("91");
        url.push_str(&number);
    }
    if let Some(text) = text {
        url.push_str("?text=");
        append_uri_component(&mut url, text);
    }
    url
}

/// `waReminder`'s message (L5846-5856): the customer's pending balance, as `fmtN` writes it.
pub fn reminder_text(customer: &str, business: &str, balance: Money) -> String {
    format!(
        "Dear {customer},\nThis is a gentle reminder from *{business}*.\nYour pending balance is *₹{}*.\nKindly clear at your convenience. Thank you! 🙏",
        format_amount(balance)
    )
}

/// `waReminder`: the chat link with the message, or the HTML's warning when the mobile has no
/// ten digits ("No valid mobile for …").
///
/// # Errors
/// The warning, when there is no number to send to.
pub fn reminder_url(
    customer: &str,
    mobile: &str,
    business: &str,
    balance: Money,
) -> Result<String, String> {
    if clean_phone(mobile).is_empty() {
        return Err(format!("No valid mobile for {customer}"));
    }
    Ok(chat_url(
        mobile,
        Some(&reminder_text(customer, business, balance)),
    ))
}

/// `waText` (L4459-4480): the bill as a message, with crate rows as `📦 name`, Piece lines as
/// `pc`, the loading's packets and rate when it has a rate, the old balance on a bill-date bill,
/// the balance as printed, and the MRP savings when there are any.
pub fn bill_text(
    bill: &super::estimate_view::EstimateDocument<'_>,
    party: &super::bill_image::BillImageParty<'_>,
    loading_rate: Option<Money>,
) -> String {
    use super::BalanceMode;
    const DIVIDER: &str = "----------------------";
    let mut text = format!(
        "*{}*\n{}\n{DIVIDER}\n*Estimate #{}*  ({})\nParty: {}\n\n",
        party.business,
        party.tagline,
        bill.invoice,
        super::estimate::display_date(bill.date),
        bill.customer,
    );
    for (index, row) in bill.lines.iter().enumerate() {
        let contents = party
            .lines
            .get(index)
            .is_some_and(|d| !d.contents.is_empty());
        let label = match row.label.strip_prefix("Crate: ") {
            Some(name) => format!("📦 {name}"),
            None if contents => format!("📦 {}", row.label),
            None => row.label.to_string(),
        };
        text.push_str(&format!(
            "{label}  ×{}{} = ₹{}\n",
            super::image_handoff::group_indian_digits(u64::from(row.quantity)),
            if row.piece { "pc" } else { "" },
            format_amount(row.amount),
        ));
    }
    let loading = match loading_rate.filter(|rate| rate.minor_units() > 0) {
        // `Math.round(loading / rate * 100) / 100` packets, in paise.
        Some(rate) => format!(
            " ({} pkt × ₹{}/pkt)",
            format_amount(Money::from_minor_units(
                (i128::from(bill.loading.minor_units()) * 200 / i128::from(rate.minor_units()) + 1)
                    .div_euclid(2)
                    .try_into()
                    .unwrap_or(i64::MAX),
            )),
            format_amount(rate)
        ),
        None => String::new(),
    };
    let live = bill.balance_mode == BalanceMode::Latest;
    text.push_str(&format!(
        "Loading/Delivery{loading}: ₹{}\n{DIVIDER}\n*Bill Amount: ₹{}*\n{}: ₹{}\n",
        format_amount(bill.loading),
        format_amount(bill.total),
        if live { "Paid on this bill" } else { "Paid" },
        format_amount(bill.paid),
    ));
    if let Some(previous) = bill
        .previous_balance
        .filter(|p| !live && p.amount.minor_units() != 0)
    {
        text.push_str(&format!(
            "Old Balance: ₹{}\n",
            format_amount(previous.amount)
        ));
    }
    let balance = if live {
        format!(
            "Total Due (as on {})",
            super::estimate::display_date(bill.today)
        )
    } else {
        "Balance Due".to_owned()
    };
    text.push_str(&format!("*{balance}: ₹{}*\n", format_amount(bill.balance)));
    let save = super::bill_image::mrp_savings(bill, party.lines);
    if save.minor_units() > 0 {
        text.push_str(&format!(
            "\n🎉 *You saved ₹{} on MRP!*\n",
            format_amount(save)
        ));
    }
    text.push_str("\nThank you! 🙏");
    text
}

impl super::ConfirmationFixture {
    /// The bill to its customer as WhatsApp text ([`bill_text`]), for the roles that share
    /// bills (DEC-034).
    ///
    /// # Errors
    /// Denies a role that may not share bills and rejects a bill that cannot be shown.
    pub fn bill_whatsapp_text(
        &self,
        request: super::EstimateRequest<'_>,
        party: &super::bill_image::BillImageParty<'_>,
        loading_rate: Option<Money>,
    ) -> Result<String, super::EstimateError> {
        crate::permissions::require(request.role, crate::permissions::Capability::ShareBill)
            .map_err(|_| super::EstimateError::Preview(super::ConfirmationError::AccessDenied))?;
        let preview = self.preview_estimate(request)?;
        Ok(bill_text(
            &super::estimate::estimate_document(&preview, request.display),
            party,
            loading_rate,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{chat_url, clean_phone, reminder_url};
    use crate::Money;

    #[test]
    fn a_reminder_is_the_html_message_to_the_customer_or_its_warning() {
        assert_eq!(
            reminder_url("A & B", "98765 43210", "Shop", Money::from_minor_units(74_050)),
            Ok("https://wa.me/919876543210?text=Dear%20A%20%26%20B%2C%0AThis%20is%20a%20gentle%20reminder%20from%20*Shop*.%0AYour%20pending%20balance%20is%20*%E2%82%B9740.5*.%0AKindly%20clear%20at%20your%20convenience.%20Thank%20you!%20%F0%9F%99%8F".into())
        );
        assert_eq!(
            reminder_url("Ravi", "1234", "Shop", Money::from_minor_units(100)),
            Err("No valid mobile for Ravi".into())
        );
    }

    #[test]
    fn numbers_and_text_follow_clean_phone_and_encode_uri_component() {
        assert_eq!(clean_phone("+91 98765-43210"), "9876543210");
        assert_eq!(clean_phone("0098765432101"), "8765432101");
        assert_eq!(clean_phone("12345"), "");
        assert_eq!(chat_url("98765 43210", None), "https://wa.me/919876543210");
        assert_eq!(chat_url("", Some("a b")), "https://wa.me/?text=a%20b");
        assert_eq!(
            chat_url("9876543210", Some("*Dear* A & B (1)!\n₹5'")),
            "https://wa.me/919876543210?text=*Dear*%20A%20%26%20B%20(1)!%0A%E2%82%B95'"
        );
    }
}
