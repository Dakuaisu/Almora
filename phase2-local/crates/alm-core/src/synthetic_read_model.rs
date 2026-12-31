//! Synthetic, Owner-scoped read model; it cannot post sales or authorize transactions.
pub(crate) mod date;
mod estimate;
mod export;
mod gst;
mod purchase_order;
mod scope;
mod storage;

use serde::{Deserialize, Serialize};

pub use crate::confirmation::estimate::{EstimateDocument, EstimateRow};
pub use gst::{GstArchiveError, HistoricalGst, HistoricalGstLine};
pub(crate) use purchase_order::money;
#[doc(hidden)]
pub use purchase_order::validate_orders;
pub use purchase_order::{
    ArchivedPurchaseBusiness, ArchivedPurchaseLine, ArchivedPurchaseOrder, ArchivedPurchaseReceipt,
    ArchivedPurchaseStatus, PurchaseCapture, PurchaseDisplay, ScopedArchiveInput,
};
pub use scope::{AccountId, AccountScope, ReceiptId, SaleId};
pub use storage::{Error, HeldBook, ReadModel};

/// Local synthetic profile and legacy-shaped metadata; not a sync authority.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct BusinessProfile {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tagline: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub owner: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub mobile: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub address: String,
    /// "Default Loading ₹/pkt" (`loadingCharge`), in paise.
    #[serde(skip_serializing_if = "is_zero")]
    pub loading_charge_minor: i64,
    pub fssai: String,
    pub gstin: String,
    pub show_fssai: Option<bool>,
    pub show_gstin: Option<bool>,
    pub version: u64,
    pub modified_at: u64,
    pub device: String,
}

const fn is_zero(value: &i64) -> bool {
    *value == 0
}

/// The Settings "Business Profile" form as typed (checkboxes are `"on"` when ticked).
#[derive(Clone, Copy, Debug, Default)]
pub struct ProfileInput<'a> {
    pub name: &'a str,
    pub tagline: &'a str,
    pub owner: &'a str,
    pub mobile: &'a str,
    pub address: &'a str,
    pub gstin: &'a str,
    pub fssai: &'a str,
    pub show_fssai: &'a str,
    pub show_gstin: &'a str,
    pub loading: &'a str,
}

/// A profile form field the core rejects.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProfileError {
    LoadingCharge,
}

/// The highest reorder level the authority can hold for a product.
pub const MAX_REORDER_DEFAULT: u32 = i32::MAX.unsigned_abs();

/// Settings "Default Reorder Level": blank means 5, otherwise a whole number of packets
/// (`String(ro.value).trim() === "" ? 5 : Math.max(0, +ro.value || 0)`).
pub fn parse_reorder_default(text: &str) -> Option<u32> {
    let text = text.trim();
    if text.is_empty() {
        return Some(5);
    }
    text.bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| text.parse().ok())
        .flatten()
        .filter(|level| *level <= MAX_REORDER_DEFAULT)
}

/// Which settings stay on this device and which are the shop's.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SettingScope {
    /// `alm_core::preferences` keys (theme, privacy, balance display): never in the archive.
    DeviceLocal,
    /// The Business Profile form, with the loading charge and the default reorder level: kept by
    /// the authority for every device, backed up and restored.
    Shared,
}

impl BusinessProfile {
    /// The form's checkbox defaults: FSSAI shown unless turned off, GSTIN hidden unless on.
    pub const fn shows(&self) -> (bool, bool) {
        (
            !matches!(self.show_fssai, Some(false)),
            matches!(self.show_gstin, Some(true)),
        )
    }

    /// Applies the Save Profile form (`Object.assign(m, {...})`): text fields are kept as typed
    /// except that GSTIN/FSSAI are trimmed; the loading charge is blank-as-zero rupees.
    ///
    /// # Errors
    /// Rejects a loading charge that is not exact non-negative rupees.
    pub fn with_input(&self, input: &ProfileInput<'_>) -> Result<Self, ProfileError> {
        let loading = if input.loading.trim().is_empty() {
            0
        } else {
            crate::Money::parse_rupees(input.loading)
                .map_err(|_| ProfileError::LoadingCharge)?
                .minor_units()
        };
        Ok(Self {
            name: input.name.to_owned(),
            tagline: input.tagline.to_owned(),
            owner: input.owner.to_owned(),
            mobile: input.mobile.to_owned(),
            address: input.address.to_owned(),
            loading_charge_minor: loading,
            gstin: input.gstin.trim().to_owned(),
            fssai: input.fssai.trim().to_owned(),
            show_fssai: Some(input.show_fssai == "on"),
            show_gstin: Some(input.show_gstin == "on"),
            ..self.clone()
        })
    }

    /// The loading charge as money, for display.
    pub const fn loading_charge(&self) -> crate::Money {
        crate::Money::from_minor_units(self.loading_charge_minor)
    }

    /// The seller header (name, tagline, address, mobile) as saved: a blank field stays blank, so
    /// nothing goes out under another shop's name (L4282-4286, L4462).
    pub fn header(&self) -> [&str; 4] {
        [&self.name, &self.tagline, &self.address, &self.mobile].map(|own| {
            if own.trim().is_empty() {
                ""
            } else {
                own.as_str()
            }
        })
    }

    pub fn estimate_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if !self.fssai.is_empty() && self.show_fssai != Some(false) {
            lines.push(format!("FSSAI: {}", self.fssai));
        }
        if !self.gstin.is_empty() && self.show_gstin == Some(true) {
            lines.push(format!("GSTIN: {}", self.gstin));
        }
        lines
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Records {
    pub reorder_default: u32,
    pub products: Vec<Product>,
    pub customers: Vec<Customer>,
    pub sales: Vec<Sale>,
    pub receipts: Vec<Receipt>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Product {
    pub item: String,
    pub company: String,
    pub pack: String,
    pub uom: String,
    pub packet_quantity: u32,
    pub mrp_minor: i64,
    pub buy_minor: i64,
    pub sell_minor: i64,
    pub purchased: u32,
    pub sold: u32,
    pub on_hand: i64,
    pub reorder: u32,
    /// Exact stock for new live backups; older archives keep their original packet fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inventory: Option<ArchivedInventory>,
    /// Avg Cost, Opening Stock Cost, GST %, Cess % and HSN when set (Owner backups only);
    /// absent from archives made before them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avg_cost_minor: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening_cost_minor: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gst_basis_points: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cess_basis_points: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hsn: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ArchivedInventory {
    pub pack: std::num::NonZeroU32,
    pub on_hand_pieces: i64,
    pub purchased_pieces: Option<i64>,
    pub sold_pieces: Option<i64>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Customer {
    pub name: String,
    pub mobile: String,
    pub address: String,
    pub balance_minor: i64,
    /// GSTIN (DEC-042); absent in older archives and when blank.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub gstin: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Sale {
    pub id: String,
    #[serde(with = "date")]
    pub date: crate::BillDate,
    pub number: u64,
    pub customer: String,
    pub mode: String,
    pub lines: Vec<Line>,
    pub total_minor: i64,
    pub paid_minor: i64,
    pub cancelled: bool,
    /// The Reason a cancelled bill was cancelled with (`s.cancelReason`); absent without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancel_reason: Option<String>,
    /// What the bill printed "as on bill date" when it was archived: copied, not recalculated.
    /// Archives written before it existed regenerate the Latest balance only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_on_bill_date: Option<AsOnBillDate>,
    /// The bill's loading charge per packet (`s.loadingRate`), copied; absent in older archives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loading_rate_minor: Option<i64>,
    /// DEC-039: the lines carry the pack, unit and MRP they were sold with (blank when the bill
    /// recorded none). Older archives take a line's MRP from its product, as they did.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub line_labels: bool,
    /// The bill's note (`s.note`); absent from archives of bills without one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// A bill's balance before itself (`custBalanceBefore`, rounded to whole rupees) and the date
/// of the latest earlier bill or receipt (`prevDate`).
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AsOnBillDate {
    pub previous_minor: i64,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "date::optional"
    )]
    pub previous_date: Option<crate::BillDate>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub item: String,
    pub pack: String,
    pub uom: String,
    pub packet_quantity: u32,
    pub kind: LineKind,
    pub rate_minor: i64,
    /// In the line's unit: pieces for a Piece line. Below zero for goods that came back.
    #[serde(deserialize_with = "crate::quantity::signed")]
    pub quantity: crate::Quantity,
    pub amount_minor: i64,
    /// Sold by Piece (DEC-039); absent (by the packet) in older archives.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub piece: bool,
    /// The MRP per piece the line was sold with (DEC-039).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mrp_minor: Option<i64>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum LineKind {
    Item,
    Crate { components: Vec<Component> },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Component {
    pub item: String,
    pub quantity: crate::Quantity,
    /// Sold by the piece (`unit === "Piece"`); absent (by the case) in older archives.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub piece: bool,
}

impl Line {
    /// Whether the amount is the rate for the quantity, as a bill rounds it.
    fn amount_agrees(&self) -> bool {
        let rate = crate::Money::from_minor_units(self.rate_minor);
        self.quantity.amount(rate) == Some(crate::Money::from_minor_units(self.amount_minor))
    }

    fn display_item(&self) -> String {
        match self.kind {
            LineKind::Item => self.item.clone(),
            LineKind::Crate { .. } => format!("Crate: {}", self.item),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub id: String,
    #[serde(with = "date")]
    pub date: crate::BillDate,
    pub mode: String,
    pub customer: String,
    pub amount_minor: i64,
    /// Receive Payment's note (`p.note`); absent from archives of payments without one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

#[cfg(test)]
mod settings_tests {
    use super::{BusinessProfile, parse_reorder_default};

    #[test]
    fn reorder_default_and_profile_checkbox_defaults_follow_the_html() {
        assert_eq!(parse_reorder_default(" "), Some(5));
        assert_eq!(parse_reorder_default("0"), Some(0));
        assert_eq!(parse_reorder_default("12"), Some(12));
        assert_eq!(parse_reorder_default("-1"), None);
        assert_eq!(parse_reorder_default("1.5"), None);
        assert_eq!(parse_reorder_default("2147483647"), Some(2_147_483_647));
        assert_eq!(parse_reorder_default("2147483648"), None);
        assert_eq!(BusinessProfile::default().shows(), (true, false));
        let set = BusinessProfile {
            show_fssai: Some(false),
            show_gstin: Some(true),
            ..BusinessProfile::default()
        };
        assert_eq!(set.shows(), (false, true));
    }

    #[test]
    fn profile_form_saves_every_html_field_and_keeps_blank_fields_out_of_the_archive() {
        use super::{ProfileError, ProfileInput};
        let base = BusinessProfile {
            version: 3,
            ..BusinessProfile::default()
        };
        assert_eq!(
            serde_json::to_string(&base).unwrap(),
            r#"{"fssai":"","gstin":"","show_fssai":null,"show_gstin":null,"version":3,"modified_at":0,"device":""}"#
        );
        let input = ProfileInput {
            name: "ALM Test",
            tagline: "Cold drinks",
            owner: "Owner A",
            mobile: "9000000000",
            address: "Line 1\nLine 2",
            gstin: " 09AAAAA0000A1Z5 ",
            fssai: "",
            show_fssai: "",
            show_gstin: "on",
            loading: "1.50",
        };
        let saved = base.with_input(&input).unwrap();
        assert_eq!(saved.version, 3);
        assert_eq!(saved.gstin, "09AAAAA0000A1Z5");
        assert_eq!(saved.loading_charge().minor_units(), 150);
        assert_eq!(saved.shows(), (false, true));
        assert_eq!(
            saved.header(),
            ["ALM Test", "Cold drinks", "Line 1\nLine 2", "9000000000"]
        );
        assert_eq!(BusinessProfile::default().header(), ["", "", "", ""]);
        let json = serde_json::to_string(&saved).unwrap();
        let back: BusinessProfile = serde_json::from_str(&json).unwrap();
        assert_eq!(back, saved);
        for bad in ["-1", "x", "1.234"] {
            let input = ProfileInput {
                loading: bad,
                ..input
            };
            assert_eq!(base.with_input(&input), Err(ProfileError::LoadingCharge));
        }
        let blank = ProfileInput::default();
        assert_eq!(base.with_input(&blank).unwrap().loading_charge_minor, 0);
    }
}
