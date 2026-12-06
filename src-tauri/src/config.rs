use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::theme_profiles::ProfileSource;

const CONFIG_FILE: &str = "config.json";
const DEFAULT_LIGHT_START_MINUTES: u16 = 420;
const DEFAULT_DARK_START_MINUTES: u16 = 1140;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub enabled_themes: Vec<String>,
    pub theme_order: Vec<String>,
    pub enabled_presets: Vec<String>,
    pub quick_css_enabled: bool,
    pub discord_rpc_enabled: bool,
    pub discord_app_id: String,
    pub global_media_shortcuts_enabled: bool,
    pub adaptive_colors_enabled: bool,
    pub autostart_enabled: bool,
    pub lastfm_scrobbling_enabled: bool,
    pub listenbrainz_scrobbling_enabled: bool,
    pub minimize_to_tray: bool,
    pub custom_titlebar_enabled: bool,
    pub theme_profiles_enabled: bool,
    pub theme_profile_source: ProfileSource,
    pub light_profile_themes: Vec<String>,
    pub dark_profile_themes: Vec<String>,
    pub schedule_light_start_minutes: u16,
    pub schedule_dark_start_minutes: u16,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            enabled_themes: vec!["kmusic-limusic.css".to_string()],
            theme_order: Vec::new(),
            enabled_presets: crate::presets::default_enabled_ids(),
            quick_css_enabled: true,
            discord_rpc_enabled: false,
            discord_app_id: String::new(),
            global_media_shortcuts_enabled: false,
            adaptive_colors_enabled: false,
            autostart_enabled: false,
            lastfm_scrobbling_enabled: false,
            listenbrainz_scrobbling_enabled: false,
            minimize_to_tray: true,
            custom_titlebar_enabled: true,
            theme_profiles_enabled: false,
            theme_profile_source: ProfileSource::System,
            light_profile_themes: vec!["kmusic-daylight.css".to_string()],
            dark_profile_themes: vec!["kmusic-limusic.css".to_string()],
            schedule_light_start_minutes: DEFAULT_LIGHT_START_MINUTES,
            schedule_dark_start_minutes: DEFAULT_DARK_START_MINUTES,
        }
    }
}

pub fn load(dir: &Path) -> AppConfig {
    let path = dir.join(CONFIG_FILE);
    let Ok(raw) = fs::read_to_string(&path) else {
        return AppConfig::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save(dir: &Path, cfg: &AppConfig) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let target = dir.join(CONFIG_FILE);
    let tmp = dir.join(format!("{CONFIG_FILE}.tmp"));
    let json = serde_json::to_string_pretty(cfg).map_err(std::io::Error::other)?;
    fs::write(&tmp, json)?;
    fs::rename(tmp, target)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_round_trip() {
        let dir = std::env::temp_dir().join(format!("kmusic_cfg_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        let initial = load(&dir);
        assert_eq!(initial, AppConfig::default());
        assert!(!initial.discord_rpc_enabled);
        assert!(!initial.global_media_shortcuts_enabled);
        assert!(!initial.adaptive_colors_enabled);
        assert!(!initial.autostart_enabled);
        assert!(!initial.lastfm_scrobbling_enabled);
        assert!(!initial.listenbrainz_scrobbling_enabled);
        assert!(!initial.theme_profiles_enabled);
        assert_eq!(initial.theme_profile_source, ProfileSource::System);
        assert_eq!(initial.light_profile_themes, vec!["kmusic-daylight.css"]);
        assert_eq!(initial.dark_profile_themes, vec!["kmusic-limusic.css"]);
        assert_eq!(initial.schedule_light_start_minutes, 420);
        assert_eq!(initial.schedule_dark_start_minutes, 1140);
        assert!(initial.minimize_to_tray);
        assert!(initial.custom_titlebar_enabled);
        assert!(initial.quick_css_enabled);
        assert_eq!(initial.enabled_themes, vec!["kmusic-limusic.css"]);
        assert!(initial.theme_order.is_empty());
        assert_eq!(initial.enabled_presets, crate::presets::default_enabled_ids());

        let custom = AppConfig {
            enabled_themes: vec!["midnight-amoled.css".to_string()],
            theme_order: vec!["midnight-amoled.css".to_string(), "kmusic-clean.css".to_string()],
            enabled_presets: vec!["hide_shorts_samples".into(), "compact_sidebar".into()],
            quick_css_enabled: false,
            discord_rpc_enabled: true,
            discord_app_id: "1234567890".to_string(),
            global_media_shortcuts_enabled: true,
            adaptive_colors_enabled: true,
            autostart_enabled: true,
            lastfm_scrobbling_enabled: true,
            listenbrainz_scrobbling_enabled: true,
            minimize_to_tray: false,
            custom_titlebar_enabled: false,
            theme_profiles_enabled: true,
            theme_profile_source: ProfileSource::Schedule,
            light_profile_themes: vec!["kmusic-daylight.css".to_string()],
            dark_profile_themes: vec!["midnight-amoled.css".to_string()],
            schedule_light_start_minutes: 360,
            schedule_dark_start_minutes: 1200,
        };
        save(&dir, &custom).expect("save config");
        let reloaded = load(&dir);
        assert_eq!(reloaded, custom);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn backwards_compat_without_new_fields() {
        let legacy = r#"{"enabled_themes":["kmusic-clean.css"],"quick_css_enabled":true}"#;
        let parsed: AppConfig = serde_json::from_str(legacy).expect("parse legacy config");
        assert!(parsed.theme_order.is_empty());
        assert_eq!(parsed.enabled_themes, vec!["kmusic-clean.css"]);
        assert_eq!(parsed.enabled_presets, crate::presets::default_enabled_ids());
        assert!(!parsed.global_media_shortcuts_enabled);
        assert!(!parsed.adaptive_colors_enabled);
        assert!(!parsed.autostart_enabled);
        assert!(!parsed.lastfm_scrobbling_enabled);
        assert!(!parsed.listenbrainz_scrobbling_enabled);
        assert!(!parsed.theme_profiles_enabled);
        assert!(parsed.custom_titlebar_enabled);
        assert_eq!(parsed.theme_profile_source, ProfileSource::System);
    }
}
