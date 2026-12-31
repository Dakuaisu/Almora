use crate::ipc::State;
use alm_core::confirmation::BalanceMode;
use alm_core::permissions::Capability;
use alm_core::preferences::{Preference, Theme};
use alm_core::projection::ShopDetails;
use alm_core::synthetic_read_model::{BusinessProfile, ProfileInput, parse_reorder_default};
use alm_core::{Money, Role};
use alm_sync::{Intent, ShopDetailsTerms};

use crate::{AppState, Trial, refusal, with};

#[derive(serde::Deserialize, Default)]
pub struct Profile {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub tagline: String,
    #[serde(default)]
    pub owner: String,
    #[serde(default)]
    pub mobile: String,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub loading: String,
    pub gstin: String,
    pub fssai: String,
    #[serde(default)]
    pub show_fssai: String,
    #[serde(default)]
    pub show_gstin: String,
    pub reorder: String,
    /// The version of the shop's details the form was drawn from; blank when this device held
    /// none.
    #[serde(default)]
    pub version: String,
}

/// The shop's details as everything printed, sent and backed up shows them: the ones the server
/// keeps, or, until an Owner saves them there, the ones `typed` on this device.
pub(crate) fn shop_details(held: Option<&ShopDetails>, typed: &BusinessProfile) -> BusinessProfile {
    if let Some(held) = held.filter(|held| held.saved) {
        return held.profile.clone();
    }
    let mut typed = typed.clone();
    // The loading charge was the server's before the rest of the form.
    if let Some(held) = held.filter(|held| !held.profile.loading_charge().is_zero()) {
        typed.loading_charge_minor = held.profile.loading_charge_minor;
    }
    typed
}

impl Trial {
    /// [`shop_details`] of the rows this device shows.
    pub(crate) fn shop_profile(&self) -> Result<BusinessProfile, String> {
        let typed = (self.shop.business_profile(self.role())).map_err(refusal)?;
        let held = self.held_stored().snapshot.shop.as_ref();
        Ok(shop_details(held, typed))
    }

    /// The loading charge a new bill starts with: from the shop's details for the Owner, from its
    /// own rows for a Manager (DEC-034).
    pub(crate) fn shop_loading(&self) -> Result<Money, String> {
        match self.role() {
            Role::Owner => Ok(self.shop_profile()?.loading_charge()),
            Role::Manager => Ok(self.manager_loading()),
        }
    }

    /// The version of the shop's details this device holds; `None` before the server sent any.
    pub(crate) fn shop_version(&self) -> Option<u64> {
        let held = self.held_stored().snapshot.shop.as_ref();
        held.map(|held| held.profile.version)
    }

    /// Whether the details shown are typed on this device and not yet on the server.
    pub(crate) fn shop_unsent(&self) -> Result<bool, String> {
        let held = self.held_stored().snapshot.shop.as_ref();
        Ok(!held.is_some_and(|held| held.saved) && self.shop_profile()?.version > 0)
    }

    /// The authority's default reorder level, from this account's cached book rows.
    pub(crate) fn held_reorder_default(&self) -> u32 {
        self.held_stored()
            .snapshot
            .owner
            .as_ref()
            .map_or(5, |owner| owner.book.settings.reorder_default)
    }

    /// The authority's default reorder level, from this account's book rows.
    #[cfg(test)]
    pub(crate) fn reorder_default(&mut self) -> Result<u32, String> {
        Ok(self
            .projected()?
            .snapshot
            .owner
            .map_or(5, |owner| owner.book.settings.reorder_default))
    }

    /// Puts a restored backup's details and default reorder level on the server as one save, on
    /// the version pulled for the restore. A backup from before a profile was saved holds the
    /// level alone, and what the server already holds is not saved again.
    pub(crate) fn restore_shop_details(
        &mut self,
        profile: &BusinessProfile,
        level: u32,
    ) -> Result<(), String> {
        if profile.version == 0 {
            if self.held_reorder_default() != level {
                self.send(&Intent::SetReorderDefault { level })?;
            }
            return Ok(());
        }
        let on = |profile: &BusinessProfile, level| {
            let version = self.shop_version().unwrap_or(0);
            let profile = BusinessProfile {
                version,
                ..profile.clone()
            };
            ShopDetailsTerms::new(&profile, level)
        };
        let terms = on(profile, level);
        let held = self.held_stored().snapshot.shop.as_ref();
        if held.is_some_and(|held| {
            held.saved && on(&held.profile, self.held_reorder_default()) == terms
        }) {
            return Ok(());
        }
        self.send(&Intent::SaveShopDetails(terms)).map(|_| ())
    }

    /// Save Profile: the whole form to the server, for every device, as one save on the version it
    /// was drawn from.
    pub(crate) fn settings_profile(&mut self, form: &Profile) -> Result<(), String> {
        self.require(Capability::SaveShopDetails)?;
        let reorder = parse_reorder_default(&form.reorder)
            .ok_or("Default Reorder Level must be a whole number.")?;
        let version = (form.version.parse())
            .map_err(|_| "This device has not received the shop's details from the server yet: nothing was saved. Open Settings again in a moment.")?;
        let profile = BusinessProfile {
            version,
            ..BusinessProfile::default()
        }
        .with_input(&ProfileInput {
            name: &form.name,
            tagline: &form.tagline,
            owner: &form.owner,
            mobile: &form.mobile,
            address: &form.address,
            gstin: &form.gstin,
            fssai: &form.fssai,
            show_fssai: &form.show_fssai,
            show_gstin: &form.show_gstin,
            loading: &form.loading,
        })
        .map_err(|_| "Default Loading must be a non-negative amount.".to_owned())?;
        let save = Intent::SaveShopDetails(ShopDetailsTerms::new(&profile, reorder));
        if let Err(error) = self.send(&save) {
            // Settings opened again starts from what the server holds now.
            if self.refused_last(&save)? && self.refresh().is_err() {
                self.mark_sync_problem();
            }
            return Err(error);
        }
        self.message = "Profile saved ✓".into();
        Ok(())
    }

    pub(crate) fn settings_preference(&mut self, preference: Preference) -> Result<(), String> {
        self.require(Capability::DeviceAppearance)?;
        self.prefs.set(preference);
        Ok(())
    }
}

#[tauri::command(async)]
pub fn settings_profile(state: State<'_, AppState>, terms: Profile) -> Result<String, String> {
    with(&state, "settings", |trial| trial.settings_profile(&terms))
}

#[tauri::command(async)]
pub fn settings_theme(state: State<'_, AppState>, q: String) -> Result<String, String> {
    let theme = Theme::parse(&q);
    with(&state, "settings", |trial| {
        trial.settings_preference(Preference::Theme(theme))
    })
}

#[tauri::command(async)]
pub fn settings_balance(state: State<'_, AppState>, q: String) -> Result<String, String> {
    let mode = if q == "latest" {
        BalanceMode::Latest
    } else {
        BalanceMode::AsOnBillDate
    };
    with(&state, "settings", |trial| {
        trial.settings_preference(Preference::Balance(mode))
    })
}

#[tauri::command(async)]
pub fn settings_privacy(state: State<'_, AppState>, q: String) -> Result<String, String> {
    with(&state, "settings", |trial| {
        trial.settings_preference(Preference::Privacy(q == "on"))
    })
}
