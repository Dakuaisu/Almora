//! WhatsApp chat links as the HTML opens them (`window.open("https://wa.me/…")`): the number
//! is `cleanPhone` (L4819-4823) behind India's 91, the text is `encodeURIComponent`d.
use super::image_handoff::append_uri_component;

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

#[cfg(test)]
mod tests {
    use super::{chat_url, clean_phone};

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
