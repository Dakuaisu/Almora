//! The shop's details (`DB.meta`): what the Owner saves in Settings and every bill prints. The
//! authority keeps one set for all devices, and a save names the version it was made from.
use serde_json::{Value, json};

use crate::Role;
use crate::synthetic_read_model::{BusinessProfile, MAX_REORDER_DEFAULT};

/// The shop's details as the authority holds them.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ShopDetails {
    /// An Owner has saved them; until then only the version and the loading charge are set.
    pub saved: bool,
    pub profile: BusinessProfile,
}

/// Why an authority does not save the details.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShopDetailsError {
    LoadingCharge,
    ReorderLevel,
    /// They were changed after the version the save was made from.
    Outdated,
}

impl ShopDetails {
    /// The details after a save of `profile`, whose version is the one it was made from, with the
    /// default reorder level `reorder`. GSTIN and FSSAI are trimmed, the rest is kept as typed.
    ///
    /// # Errors
    /// Rejects a loading charge below zero, a reorder level no product can have, and details made
    /// from another version than the one held.
    pub fn save(&self, profile: BusinessProfile, reorder: u32) -> Result<Self, ShopDetailsError> {
        if profile.loading_charge_minor < 0 {
            return Err(ShopDetailsError::LoadingCharge);
        }
        if reorder > MAX_REORDER_DEFAULT {
            return Err(ShopDetailsError::ReorderLevel);
        }
        if profile.version != self.profile.version {
            return Err(ShopDetailsError::Outdated);
        }
        let mut saved = Self {
            saved: true,
            profile: BusinessProfile {
                gstin: profile.gstin.trim().to_owned(),
                fssai: profile.fssai.trim().to_owned(),
                ..profile
            },
        };
        saved.advance();
        Ok(saved)
    }

    /// Makes every form opened before now outdated. The loading charge and the reorder level can
    /// also be saved on their own, and the form holds both.
    pub const fn advance(&mut self) {
        self.profile.version = self.profile.version.saturating_add(1);
    }

    /// What `role` is sent: a Manager gets what is printed, so neither the proprietor's name nor
    /// what only the form needs (its loading charge comes with its own rows).
    #[must_use]
    pub fn for_role(mut self, role: Role) -> Self {
        if role != Role::Owner {
            self.profile.owner.clear();
            self.profile.loading_charge_minor = 0;
            self.profile.version = 0;
        }
        self
    }

    /// The rows' `shop` object for `role`.
    pub(super) fn to_json(&self, role: Role) -> Value {
        let p = &self.profile;
        let mut out = json!({"saved": self.saved});
        if role == Role::Owner {
            out["version"] = json!(p.version);
            out["loading"] = json!(p.loading_charge_minor);
        }
        if self.saved {
            let (fssai, gstin) = p.shows();
            for (key, value) in [
                ("name", json!(p.name)),
                ("tagline", json!(p.tagline)),
                ("mobile", json!(p.mobile)),
                ("address", json!(p.address)),
                ("gstin", json!(p.gstin)),
                ("fssai", json!(p.fssai)),
                ("show_fssai", json!(fssai)),
                ("show_gstin", json!(gstin)),
            ] {
                out[key] = value;
            }
            if role == Role::Owner {
                out["owner"] = json!(p.owner);
            }
        }
        out
    }

    /// The `shop` object of the rows sent to `role`; `None` from an authority without one.
    pub(super) fn from_json(value: &Value, role: Role) -> Option<Self> {
        let text = |key: &str| value[key].as_str().unwrap_or_default().to_owned();
        value.is_object().then(|| {
            Self {
                saved: value["saved"].as_bool().unwrap_or(false),
                profile: BusinessProfile {
                    name: text("name"),
                    tagline: text("tagline"),
                    owner: text("owner"),
                    mobile: text("mobile"),
                    address: text("address"),
                    gstin: text("gstin"),
                    fssai: text("fssai"),
                    show_fssai: value["show_fssai"].as_bool(),
                    show_gstin: value["show_gstin"].as_bool(),
                    loading_charge_minor: value["loading"].as_i64().unwrap_or(0),
                    version: value["version"].as_u64().unwrap_or(0),
                    ..BusinessProfile::default()
                },
            }
            .for_role(role)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{ShopDetails, ShopDetailsError};
    use crate::Role;
    use crate::synthetic_read_model::BusinessProfile;

    fn typed(version: u64) -> BusinessProfile {
        BusinessProfile {
            name: " Synthetic Drinks ".into(),
            tagline: "Chilled".into(),
            owner: "Synthetic Proprietor".into(),
            mobile: "9000000002".into(),
            address: "Shop 7\nSynthetic Chowk".into(),
            loading_charge_minor: 150,
            gstin: " 09ZZZZZ9999Z1Z9\u{a0}".into(),
            fssai: "\t12345678901234".into(),
            show_fssai: Some(false),
            show_gstin: Some(true),
            version,
            ..BusinessProfile::default()
        }
    }

    #[test]
    fn a_save_names_the_version_it_was_made_from_and_is_refused_on_another() {
        let none = ShopDetails::default();
        let first = none.save(typed(0), 5).unwrap();
        assert!(first.saved && first.profile.version == 1);
        assert_eq!(first.profile.name, " Synthetic Drinks ", "kept as typed");
        assert_eq!(first.profile.gstin, "09ZZZZZ9999Z1Z9");
        assert_eq!(first.profile.fssai, "12345678901234");
        assert_eq!(first.save(typed(0), 5), Err(ShopDetailsError::Outdated));
        let mut moved = first;
        moved.advance();
        assert_eq!(moved.save(typed(1), 5), Err(ShopDetailsError::Outdated));
        assert_eq!(moved.save(typed(2), 5).unwrap().profile.version, 3);
    }

    #[test]
    fn a_charge_below_zero_and_a_level_no_product_can_have_are_refused() {
        let none = ShopDetails::default();
        let charge = BusinessProfile {
            loading_charge_minor: -1,
            ..typed(0)
        };
        assert_eq!(none.save(charge, 5), Err(ShopDetailsError::LoadingCharge));
        assert_eq!(
            none.save(typed(0), 2_147_483_648),
            Err(ShopDetailsError::ReorderLevel)
        );
        assert!(none.save(typed(0), 2_147_483_647).is_ok());
    }

    #[test]
    fn a_manager_is_sent_what_is_printed_and_no_more() {
        let held = ShopDetails::default().save(typed(0), 5).unwrap();
        let owner = held.to_json(Role::Owner);
        assert_eq!(
            ShopDetails::from_json(&owner, Role::Owner),
            Some(held.clone())
        );
        let sent = held.to_json(Role::Manager);
        for key in ["owner", "loading", "version"] {
            assert!(sent.get(key).is_none(), "{key}");
        }
        // Whatever was sent, a Manager's device keeps the same.
        for rows in [&sent, &owner] {
            let read = ShopDetails::from_json(rows, Role::Manager).unwrap();
            assert_eq!(read, held.clone().for_role(Role::Manager));
            assert_eq!(read.profile.header(), held.profile.header());
            assert_eq!(read.profile.estimate_lines(), ["GSTIN: 09ZZZZZ9999Z1Z9"]);
        }
        assert_eq!(
            ShopDetails::from_json(&serde_json::Value::Null, Role::Owner),
            None
        );
    }
}
