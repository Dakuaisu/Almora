//! `GST_STATES`, `gstStateCodeOf` and `gstStateName` (HTML L4933-4987): the state a GSTIN's
//! first two digits name.

/// The HTML's `GST_STATES`, in its order.
pub const GST_STATES: [(&str, &str); 40] = [
    ("01", "Jammu & Kashmir"),
    ("02", "Himachal Pradesh"),
    ("03", "Punjab"),
    ("04", "Chandigarh"),
    ("05", "Uttarakhand"),
    ("06", "Haryana"),
    ("07", "Delhi"),
    ("08", "Rajasthan"),
    ("09", "Uttar Pradesh"),
    ("10", "Bihar"),
    ("11", "Sikkim"),
    ("12", "Arunachal Pradesh"),
    ("13", "Nagaland"),
    ("14", "Manipur"),
    ("15", "Mizoram"),
    ("16", "Tripura"),
    ("17", "Meghalaya"),
    ("18", "Assam"),
    ("19", "West Bengal"),
    ("20", "Jharkhand"),
    ("21", "Odisha"),
    ("22", "Chhattisgarh"),
    ("23", "Madhya Pradesh"),
    ("24", "Gujarat"),
    ("25", "Daman & Diu"),
    ("26", "Dadra & Nagar Haveli and Daman & Diu"),
    ("27", "Maharashtra"),
    ("28", "Andhra Pradesh (Old)"),
    ("29", "Karnataka"),
    ("30", "Goa"),
    ("31", "Lakshadweep"),
    ("32", "Kerala"),
    ("33", "Tamil Nadu"),
    ("34", "Puducherry"),
    ("35", "Andaman & Nicobar Islands"),
    ("36", "Telangana"),
    ("37", "Andhra Pradesh"),
    ("38", "Ladakh"),
    ("97", "Other Territory"),
    ("99", "Centre Jurisdiction"),
];

/// `gstStateCodeOf`: the trimmed GSTIN's first two characters when they are digits naming a
/// state in [`GST_STATES`].
pub fn gst_state_code_of(gstin: &str) -> Option<&'static str> {
    let code = gstin.trim().get(..2)?;
    if !code.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    GST_STATES
        .iter()
        .find(|(known, _)| *known == code)
        .map(|(known, _)| *known)
}

/// `gstStateName`: the state a code names, `""` for any other code.
pub fn gst_state_name(code: &str) -> &'static str {
    GST_STATES
        .iter()
        .find(|(known, _)| *known == code)
        .map_or("", |(_, name)| *name)
}

#[cfg(test)]
mod tests {
    use super::{GST_STATES, gst_state_code_of, gst_state_name};

    #[test]
    fn a_gstin_names_its_state_by_its_first_two_digits() {
        assert_eq!(gst_state_code_of("27AAAPL1234C1ZV"), Some("27"));
        assert_eq!(gst_state_code_of("  09ABCDE1234F1Z5 "), Some("09"));
        assert_eq!(gst_state_code_of("2"), None);
        assert_eq!(gst_state_code_of("40ABCDE1234F1Z5"), None);
        assert_eq!(gst_state_code_of("AB12"), None);
        assert_eq!(gst_state_code_of(""), None);
        assert_eq!(gst_state_code_of("९९"), None);
        assert_eq!(gst_state_name("27"), "Maharashtra");
        assert_eq!(gst_state_name("99"), "Centre Jurisdiction");
        assert_eq!(gst_state_name("00"), "");
        assert_eq!(GST_STATES.len(), 40);
    }
}
