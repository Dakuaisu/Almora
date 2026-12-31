//! Settings: ALM_Business_Manager.html L8981–9400 (Appearance, Business Profile, Data Safety,
//! Backup, Activity Log). Device-local preferences come from `alm_core::preferences`; the
//! Business Profile form is the shop's and kept by the authority, as `SettingScope` marks them.
//! DEC-038 removed Cloud Sync, Google Sheets and Clear All.
use alm_core::Role;
use alm_core::confirmation::BalanceMode;
use alm_core::preferences::Theme;
use alm_core::synthetic_read_model::{BusinessProfile, SettingScope};

use crate::gst_print::esc;

mod hosted;
pub use hosted::FolderView;

/// What the Business Profile form is drawn from.
pub struct ProfileForm {
    pub profile: BusinessProfile,
    /// The version of the shop's details this device holds, which Save Profile names.
    pub version: Option<u64>,
    /// The details are typed on this device alone.
    pub unsent: bool,
    pub reorder_default: u32,
}

pub struct SettingsView<'a> {
    pub role: Role,
    pub theme: Theme,
    pub balance: BalanceMode,
    pub privacy: bool,
    /// This app's own version, for both roles.
    pub update: &'a super::UpdateView,
    /// The server's number for the data this device holds, for both roles: a server put back from
    /// its own backup must go on above every device's.
    pub held: Option<u64>,
    /// The Owner's form.
    pub profile: Option<&'a ProfileForm>,
    /// The Owner's backup folder, on a computer.
    pub folder: Option<&'a FolderView>,
    /// The Backup & Restore card, placed where the HTML has it.
    pub backup: &'a str,
    /// The authority's activity log (Owner rows only).
    pub activity: &'a [alm_core::projection::book::ActivityRow],
    /// The device's offset from UTC in minutes, for the log's local times.
    pub utc_offset_minutes: i32,
}

fn scope_note(scope: SettingScope) -> &'static str {
    match scope {
        SettingScope::DeviceLocal => "This device only — not saved in backups or the shop archive.",
        SettingScope::Shared => {
            "The shop's, on every device: saved on the server, included in backups and restores."
        }
    }
}

fn seg(action: &str, field: &str, options: &[(&str, &str, bool)]) -> String {
    let mut html = String::from(r#"<div class="seg" style="margin:6px 0">"#);
    for (value, label, on) in options {
        let class = if *on { "on" } else { "" };
        html += &format!(
            r#"<button class="{class}" type="button" data-action="{action}" data-q="{value}" aria-label="{field} {label}">{label}</button>"#
        );
    }
    html + "</div>"
}

fn field(label: &str, name: &str, value: &str, extra: &str) -> String {
    format!(
        r#"<div><label>{label} <input class="inp{}" name="{name}"{extra} value="{}"></label></div>"#,
        if extra.contains("inputmode") && !extra.contains("autocapitalize") {
            " num"
        } else {
            ""
        },
        esc(value)
    )
}

fn profile_card(form: &ProfileForm) -> String {
    let p = &form.profile;
    let (fssai_on, gstin_on) = p.shows();
    let check = |on: bool| if on { " checked" } else { "" };
    let state = if form.unsent {
        r#"<div class="card" role="status" style="margin-bottom:14px;border-left:3px solid var(--warn)"><b>Not yet on the server</b><div class="help">These details were typed on this device alone, so other devices print bills without them. Check them and press Save Profile to save them for every device.</div></div>"#
    } else {
        ""
    };
    let loading = if p.loading_charge().is_zero() {
        "0".to_owned()
    } else {
        p.loading_charge().to_rupee_text()
    };
    format!(
        r#"<div class="card" style="margin-bottom:14px"><div class="sectit">🏢 Business Profile</div><form data-action="settings_profile" data-payload="terms">{state}<input type="hidden" name="version" value="{version}"><div class="f2">{}{}</div><div class="f2">{}{}</div><div class="field"><label>Address <textarea class="inp" name="address" rows="2">{}</textarea></label></div><div class="f2">{}{}</div><div class="row" style="gap:18px;margin-bottom:14px"><label style="display:flex;align-items:center;gap:7px;margin:0"><input type="checkbox" name="show_fssai" value="on"{}> Show FSSAI on bill</label><label style="display:flex;align-items:center;gap:7px;margin:0"><input type="checkbox" name="show_gstin" value="on"{}> Show GSTIN on bill</label></div><div class="f2">{}{}</div><div class="help">Profile version {}</div><button class="btn primary" data-once type="submit">Save Profile</button><div class="help" style="margin-top:8px">{}</div></form></div>"#,
        field("Business Name", "name", &p.name, ""),
        field("Tagline", "tagline", &p.tagline, ""),
        field("Owner", "owner", &p.owner, ""),
        field("Mobile", "mobile", &p.mobile, ""),
        esc(&p.address),
        field("GSTIN", "gstin", &p.gstin, super::widgets::CODE_INPUT),
        field(
            "FSSAI License No.",
            "fssai",
            &p.fssai,
            &format!(
                r#"{} placeholder="e.g. 10012345678901""#,
                super::widgets::DIGITS_CODE_INPUT
            )
        ),
        check(fssai_on),
        check(gstin_on),
        field(
            "Default Loading ₹/pkt",
            "loading",
            &loading,
            r#" inputmode="decimal""#
        ),
        field(
            "Default Reorder Level",
            "reorder",
            &form.reorder_default.to_string(),
            r#" inputmode="numeric""#
        ),
        p.version,
        scope_note(SettingScope::Shared),
        version = (form.version).map_or_else(String::new, |version| version.to_string()),
    )
}

pub fn settings_screen(view: &SettingsView<'_>) -> String {
    let local = scope_note(SettingScope::DeviceLocal);
    let system = if view.theme == Theme::System {
        // The page shows the one that is true now (app.css), as the palette follows the device.
        r#"<span class="when-light"> Your device is currently set to light.</span><span class="when-dark"> Your device is currently set to dark.</span>"#
    } else {
        ""
    };
    let mut html = format!(
        r#"<div class="card" style="margin-bottom:14px"><div class="sectit">🎨 Appearance</div>{}<div class="help">This device only — appearance is a screen preference, so it is not synced to your other device. Printed bills and PDFs always come out on white paper regardless.{system} {local}</div></div>"#,
        seg(
            "settings_theme",
            "Theme",
            &[
                ("light", "Light", view.theme == Theme::Light),
                ("dark", "Dark", view.theme == Theme::Dark),
                ("system", "Match device", view.theme == Theme::System),
            ]
        )
    );
    html += &format!(
        r#"<div class="card" style="margin-bottom:14px"><div class="sectit">🧾 Estimate balance</div>{}<div class="help">Which balance bills and bill images show. {local}</div><div class="sectit" style="margin-top:10px">🔒 Privacy</div>{}<div class="help">{local}</div></div>"#,
        seg(
            "settings_balance",
            "Balance",
            &[
                (
                    "bill-date",
                    "As on bill date",
                    view.balance == BalanceMode::AsOnBillDate
                ),
                ("latest", "Latest", view.balance == BalanceMode::Latest),
            ]
        ),
        seg(
            "settings_privacy",
            "Privacy",
            &[
                ("off", "Show amounts", !view.privacy),
                ("on", "Hide amounts", view.privacy)
            ]
        )
    );
    html += &super::updates::update_card(view.update);
    if let Some(number) = view.held {
        html += &format!(
            r#"<div class="help" style="margin:0 4px 14px">The shop's data on this device has the number <b>{number}</b>. It is asked for when the server is put back from its own backup.</div>"#
        );
    }
    let Some(form) = view.profile else {
        return html;
    };
    html += &profile_card(form);
    html += &hosted::data_safety_card(view.folder);
    html += view.backup;
    html += &hosted::activity_card(view.role, view.activity, view.utc_offset_minutes);
    html
}
