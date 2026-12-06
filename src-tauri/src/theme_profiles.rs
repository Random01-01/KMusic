use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Theme};

use crate::config::AppConfig;
use crate::{themes, tray, AppState};

pub const MINUTES_PER_DAY: u16 = 1440;
const SCHEDULE_POLL_INTERVAL: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileSource {
    #[default]
    System,
    Schedule,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileVariant {
    Light,
    Dark,
}

#[derive(Default)]
pub struct ThemeProfilesState {
    system: Mutex<Option<ProfileVariant>>,
    applied: Mutex<Option<ProfileVariant>>,
}

impl ThemeProfilesState {
    pub fn system(&self) -> Option<ProfileVariant> {
        self.system.lock().ok().and_then(|g| *g)
    }

    pub fn set_system(&self, variant: Option<ProfileVariant>) {
        if let Ok(mut guard) = self.system.lock() {
            *guard = variant;
        }
    }

    pub fn swap_applied(&self, next: Option<ProfileVariant>) -> Option<ProfileVariant> {
        let Ok(mut guard) = self.applied.lock() else {
            return None;
        };
        let prev = *guard;
        *guard = next;
        prev
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ThemeProfilesStatus {
    pub enabled: bool,
    pub source: ProfileSource,
    pub active_variant: Option<ProfileVariant>,
    pub system_variant: Option<ProfileVariant>,
    pub light_start_minutes: u16,
    pub dark_start_minutes: u16,
    pub light_themes: Vec<String>,
    pub dark_themes: Vec<String>,
}

pub fn variant_for_minute(now: u16, light_start: u16, dark_start: u16) -> ProfileVariant {
    let max_min = MINUTES_PER_DAY - 1;
    let now = now.min(max_min);
    let light_start = light_start.min(max_min);
    let dark_start = dark_start.min(max_min);

    if light_start == dark_start {
        return ProfileVariant::Dark;
    }

    if light_start < dark_start {
        if now >= light_start && now < dark_start {
            ProfileVariant::Light
        } else {
            ProfileVariant::Dark
        }
    } else if now >= dark_start && now < light_start {
        ProfileVariant::Dark
    } else {
        ProfileVariant::Light
    }
}

pub fn variant_from_theme(theme: Theme) -> ProfileVariant {
    match theme {
        Theme::Light => ProfileVariant::Light,
        _ => ProfileVariant::Dark,
    }
}

pub fn resolve_variant(
    cfg: &AppConfig,
    system: Option<ProfileVariant>,
    now_min: u16,
) -> Option<ProfileVariant> {
    if !cfg.theme_profiles_enabled {
        return None;
    }
    Some(match cfg.theme_profile_source {
        ProfileSource::System => system.unwrap_or(ProfileVariant::Dark),
        ProfileSource::Schedule => variant_for_minute(
            now_min,
            cfg.schedule_light_start_minutes,
            cfg.schedule_dark_start_minutes,
        ),
    })
}

pub fn effective_config(cfg: &AppConfig, variant: Option<ProfileVariant>) -> AppConfig {
    let mut out = cfg.clone();
    match variant {
        Some(ProfileVariant::Light) => out.enabled_themes = cfg.light_profile_themes.clone(),
        Some(ProfileVariant::Dark) => out.enabled_themes = cfg.dark_profile_themes.clone(),
        None => {}
    }
    out
}

pub fn active_list_mut(cfg: &mut AppConfig, variant: Option<ProfileVariant>) -> &mut Vec<String> {
    match variant {
        Some(ProfileVariant::Light) => &mut cfg.light_profile_themes,
        Some(ProfileVariant::Dark) => &mut cfg.dark_profile_themes,
        None => &mut cfg.enabled_themes,
    }
}

pub fn toggle_in_list(list: &mut Vec<String>, filename: &str) {
    if let Some(pos) = list.iter().position(|t| t == filename) {
        list.remove(pos);
    } else {
        list.push(filename.to_string());
    }
}

#[cfg(target_os = "windows")]
pub fn local_minute_of_day() -> u16 {
    let st = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    st.wHour.min(23) * 60 + st.wMinute.min(59)
}

#[cfg(not(target_os = "windows"))]
pub fn local_minute_of_day() -> u16 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    ((secs % 86_400) / 60) as u16
}

pub fn status(
    cfg: &AppConfig,
    active_variant: Option<ProfileVariant>,
    system_variant: Option<ProfileVariant>,
) -> ThemeProfilesStatus {
    ThemeProfilesStatus {
        enabled: cfg.theme_profiles_enabled,
        source: cfg.theme_profile_source,
        active_variant,
        system_variant,
        light_start_minutes: cfg.schedule_light_start_minutes,
        dark_start_minutes: cfg.schedule_dark_start_minutes,
        light_themes: cfg.light_profile_themes.clone(),
        dark_themes: cfg.dark_profile_themes.clone(),
    }
}

pub fn current_variant(app: &AppHandle) -> Option<ProfileVariant> {
    let state = app.try_state::<AppState>()?;
    let cfg = state.config.lock().map(|g| g.clone()).unwrap_or_default();
    let system = state.theme_profiles.system();
    resolve_variant(&cfg, system, local_minute_of_day())
}

pub fn effective_config_for(app: &AppHandle) -> AppConfig {
    let Some(state) = app.try_state::<AppState>() else {
        return AppConfig::default();
    };
    let variant = current_variant(app);
    let cfg = state.config.lock().map(|g| g.clone()).unwrap_or_default();
    effective_config(&cfg, variant)
}

pub fn reevaluate(app: &AppHandle, force: bool) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let next = current_variant(app);
    let prev = state.theme_profiles.swap_applied(next);
    if force || prev != next {
        themes::reload_and_apply(app);
        tray::refresh_menu(app);
        themes::notify_panel_refresh(app);
    }
}

pub fn set_system_theme(app: &AppHandle, theme: Theme) {
    if let Some(state) = app.try_state::<AppState>() {
        state.theme_profiles.set_system(Some(variant_from_theme(theme)));
    }
    reevaluate(app, false);
}

pub fn start_scheduler(app: AppHandle) {
    let builder = std::thread::Builder::new().name("kmusic-theme-schedule".into());
    if let Err(e) = builder.spawn(move || loop {
        std::thread::sleep(SCHEDULE_POLL_INTERVAL);
        let handle = app.clone();
        if app.run_on_main_thread(move || reevaluate(&handle, false)).is_err() {
            break;
        }
    }) {
        tracing::warn!(error = %e, "failed to spawn theme schedule thread");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::css_sanitize;

    #[test]
    fn variant_for_minute_handles_normal_wrapped_equal_and_out_of_range() {
        assert_eq!(variant_for_minute(0, 420, 1140), ProfileVariant::Dark);
        assert_eq!(variant_for_minute(419, 420, 1140), ProfileVariant::Dark);
        assert_eq!(variant_for_minute(420, 420, 1140), ProfileVariant::Light);
        assert_eq!(variant_for_minute(1139, 420, 1140), ProfileVariant::Light);
        assert_eq!(variant_for_minute(1140, 420, 1140), ProfileVariant::Dark);

        assert_eq!(variant_for_minute(1300, 1200, 300), ProfileVariant::Light);
        assert_eq!(variant_for_minute(100, 1200, 300), ProfileVariant::Light);
        assert_eq!(variant_for_minute(400, 1200, 300), ProfileVariant::Dark);

        assert_eq!(variant_for_minute(600, 500, 500), ProfileVariant::Dark);
        assert_eq!(variant_for_minute(5000, 420, 1140), ProfileVariant::Dark);
    }

    #[test]
    fn resolve_variant_respects_opt_in_source_and_fallback() {
        let mut cfg = AppConfig::default();
        assert_eq!(resolve_variant(&cfg, Some(ProfileVariant::Light), 600), None);

        cfg.theme_profiles_enabled = true;
        cfg.theme_profile_source = ProfileSource::System;
        assert_eq!(
            resolve_variant(&cfg, Some(ProfileVariant::Light), 0),
            Some(ProfileVariant::Light)
        );
        assert_eq!(resolve_variant(&cfg, None, 0), Some(ProfileVariant::Dark));

        cfg.theme_profile_source = ProfileSource::Schedule;
        assert_eq!(resolve_variant(&cfg, None, 600), Some(ProfileVariant::Light));
        assert_eq!(resolve_variant(&cfg, None, 1200), Some(ProfileVariant::Dark));
    }

    #[test]
    fn effective_config_and_active_list_keep_manual_list_intact() {
        let mut cfg = AppConfig {
            enabled_themes: vec!["custom.css".into()],
            light_profile_themes: vec!["kmusic-daylight.css".into()],
            dark_profile_themes: vec!["kmusic-clean.css".into(), "midnight-amoled.css".into()],
            ..AppConfig::default()
        };

        let none_eff = effective_config(&cfg, None);
        assert_eq!(none_eff.enabled_themes, vec!["custom.css"]);

        let light_eff = effective_config(&cfg, Some(ProfileVariant::Light));
        assert_eq!(light_eff.enabled_themes, vec!["kmusic-daylight.css"]);

        let dark_eff = effective_config(&cfg, Some(ProfileVariant::Dark));
        assert_eq!(dark_eff.enabled_themes, vec!["kmusic-clean.css", "midnight-amoled.css"]);

        toggle_in_list(active_list_mut(&mut cfg, Some(ProfileVariant::Light)), "extra.css");
        assert_eq!(cfg.light_profile_themes, vec!["kmusic-daylight.css", "extra.css"]);
        toggle_in_list(active_list_mut(&mut cfg, Some(ProfileVariant::Light)), "extra.css");
        assert_eq!(cfg.light_profile_themes, vec!["kmusic-daylight.css"]);
        assert_eq!(cfg.enabled_themes, vec!["custom.css"]);

        toggle_in_list(active_list_mut(&mut cfg, None), "midnight-amoled.css");
        assert_eq!(cfg.enabled_themes, vec!["custom.css", "midnight-amoled.css"]);
    }

    #[test]
    fn serializes_profile_source_and_maps_tauri_theme() {
        let json = serde_json::to_string(&ProfileSource::Schedule).expect("serialize source");
        assert_eq!(json, "\"schedule\"");
        let parsed: ProfileSource = serde_json::from_str("\"schedule\"").expect("parse source");
        assert_eq!(parsed, ProfileSource::Schedule);

        assert_eq!(variant_from_theme(Theme::Light), ProfileVariant::Light);
        assert_eq!(variant_from_theme(Theme::Dark), ProfileVariant::Dark);
    }

    #[test]
    fn daylight_theme_passes_sanitizer_and_metadata() {
        let css = include_str!("../themes/kmusic-daylight.css");
        let sanitized = css_sanitize::sanitize_css(css);
        assert_eq!(sanitized.report.blocked_count, 0);
        assert_eq!(sanitized.report.warning_count, 0);
        let meta = themes::parse_metadata(css);
        assert_eq!(meta.name.as_deref(), Some("KMusic Daylight"));
    }
}
