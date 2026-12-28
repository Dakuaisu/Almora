use crate::ipc::State;
use alm_core::confirmation::BalanceMode;
use alm_core::preferences::{Preference, Theme};
use alm_core::synthetic_read_model::{ProfileInput, parse_reorder_default};

use crate::{AppState, Trial, refusal, with};

/// The device name recorded with shared profile changes.
pub const DEVICE: &str = "this-device";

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
    #[serde(default)]
    pub loading_was: Option<String>,
    pub gstin: String,
    pub fssai: String,
    #[serde(default)]
    pub show_fssai: String,
    #[serde(default)]
    pub show_gstin: String,
    pub reorder: String,
    #[serde(default)]
    pub reorder_was: Option<String>,
}

impl Trial {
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

    /// Sends a changed default reorder level to the authority, like every other posted setting.
    pub(crate) fn send_reorder_default(&mut self, level: u32) -> Result<(), String> {
        if self.held_reorder_default() != level {
            self.send(&alm_sync::Intent::SetReorderDefault { level })?;
        }
        Ok(())
    }

    pub(crate) fn settings_profile(&mut self, form: &Profile, now: u64) -> Result<(), String> {
        let role = self.require_owner()?;
        let reorder = parse_reorder_default(&form.reorder)
            .ok_or("Default Reorder Level must be a whole number.")?;
        let profile = self
            .shop
            .business_profile(role)
            .map_err(refusal)?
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
        let reorder_changed = form
            .reorder_was
            .as_deref()
            .is_none_or(|was| was.trim() != form.reorder.trim());
        let loading_changed = form
            .loading_was
            .as_deref()
            .is_none_or(|was| was.trim() != form.loading.trim());
        let loading = alm_sync::Intent::SetLoadingDefault {
            rate: profile.loading_charge(),
        };
        if self.rest.is_some() {
            let level = alm_sync::Intent::SetReorderDefault { level: reorder };
            let asked = (reorder_changed && self.unanswered(&level)?)
                || (loading_changed && self.unanswered(&loading)?);
            self.session_token()
                .map_err(|error| crate::device::still_unknown(asked, error))?;
        }
        // Send shared defaults before storing locally so a refused send never leaves the form
        // believing the authority accepted the new value.
        let mut saved_reorder = false;
        if reorder_changed {
            let before = self.held_reorder_default();
            self.send_reorder_default(reorder)?;
            saved_reorder = before != reorder;
        }
        if loading_changed && let Err(error) = self.send(&loading) {
            if saved_reorder && error == crate::device::NOT_SENT_MSG {
                return Err(
                    "Default Reorder Level was saved, but there was no connection to save Default Loading. Press again when it is back."
                        .into(),
                );
            }
            return Err(error);
        }
        self.shop
            .save_business_profile(role, &profile, now, DEVICE)
            .map_err(refusal)?;
        if reorder_changed {
            self.shop
                .set_reorder_default(role, reorder)
                .map_err(refusal)?;
        }
        self.message = "Profile saved ✓".into();
        Ok(())
    }

    pub(crate) fn settings_preference(&mut self, preference: Preference) -> Result<(), String> {
        self.require(alm_core::permissions::Capability::DeviceAppearance)?;
        self.prefs.set(preference);
        Ok(())
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

#[tauri::command(async)]
pub fn settings_profile(state: State<'_, AppState>, terms: Profile) -> Result<String, String> {
    with(&state, "settings", |trial| {
        trial.settings_profile(&terms, now())
    })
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
