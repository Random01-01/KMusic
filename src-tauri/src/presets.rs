use serde::Serialize;

use crate::config::AppConfig;

#[derive(Clone, Copy, Debug)]
pub struct BloatPresetDef {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub category: &'static str,
    pub default_enabled: bool,
    pub css: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BloatPresetEntry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub enabled: bool,
    pub default_enabled: bool,
}

const HIDE_UPGRADE_PROMPTS_CSS: &str = r#"ytmusic-mealbar-promo-renderer,
ytmusic-statement-banner-renderer,
ytmusic-popup-container tp-yt-paper-dialog ytd-mealbar-promo-renderer,
ytmusic-guide-entry-renderer:has(a[href*="premium"]),
ytmusic-guide-entry-renderer:has(a[href*="music_premium"]),
ytmusic-pivot-bar-item-renderer[tab-id="SPunlimited"],
ytmusic-nav-bar a[href*="premium"] {
  display: none !important;
}"#;

const HIDE_SHORTS_SAMPLES_CSS: &str = r#"ytmusic-pivot-bar-item-renderer[tab-id="FEmusic_immersive"],
ytmusic-guide-entry-renderer:has(a[href="/samples"]),
ytmusic-carousel-shelf-renderer:has(a[href^="/samples"]),
ytmusic-shelf-renderer:has(a[href^="/samples"]),
ytmusic-carousel-shelf-renderer:has(a[href*="shorts"]) {
  display: none !important;
}"#;

const COMPACT_SIDEBAR_CSS: &str = r#"ytmusic-app-layout {
  --ytmusic-guide-width: 72px !important;
}

#guide-wrapper.ytmusic-app-layout,
ytmusic-guide-renderer {
  width: 72px !important;
  min-width: 72px !important;
}

ytmusic-guide-section-renderer:nth-of-type(n+2),
#divider.ytmusic-guide-renderer,
ytmusic-guide-entry-renderer .title,
ytmusic-guide-entry-renderer .subtitle {
  display: none !important;
}

ytmusic-guide-entry-renderer tp-yt-paper-item {
  justify-content: center !important;
  padding-inline: 0 !important;
}"#;

const COMPACT_SEARCH_BAR_CSS: &str = r#"ytmusic-search-box:not([opened]):not(:focus-within) {
  max-width: 240px !important;
}

ytmusic-search-box:not([opened]):not(:focus-within) .search-box.ytmusic-search-box {
  background-color: rgba(255, 255, 255, 0.08) !important;
}

ytmusic-search-box[opened],
ytmusic-search-box:focus-within {
  max-width: 480px !important;
}"#;

const HIDE_PODCASTS_CSS: &str = r#"ytmusic-guide-entry-renderer:has(a[href*="podcasts"]),
ytmusic-carousel-shelf-renderer:has(a[href*="podcast"]),
ytmusic-shelf-renderer:has(a[href*="podcast"]),
ytmusic-chip-cloud-chip-renderer:has(a[href*="podcast"]) {
  display: none !important;
}"#;

const HIDE_MOOD_CHIPS_CSS: &str = r#"ytmusic-browse-response[page-type="MUSIC_PAGE_TYPE_HOME"] ytmusic-chip-cloud-renderer {
  display: none !important;
}"#;

const HIDE_CAST_BUTTON_CSS: &str = r#"ytmusic-cast-button,
.cast-button.ytmusic-nav-bar,
ytmusic-player-bar .cast-button {
  display: none !important;
}"#;

const HIDE_VIDEO_SWITCHER_CSS: &str = r#"ytmusic-av-toggle,
.av-toggle.ytmusic-player-page {
  display: none !important;
}"#;

pub const PRESETS: &[BloatPresetDef] = &[
    BloatPresetDef {
        id: "hide_upgrade_prompts",
        name: "Hide Upgrade & Promo Prompts",
        description: "Hides Premium upsell banners, Upgrade tab, and promotional dialogs.",
        category: "clutter",
        default_enabled: true,
        css: HIDE_UPGRADE_PROMPTS_CSS,
    },
    BloatPresetDef {
        id: "hide_shorts_samples",
        name: "Hide Shorts & Samples",
        description:
            "Removes the Samples tab and hides Shorts or Samples shelves on the Home feed.",
        category: "navigation",
        default_enabled: false,
        css: HIDE_SHORTS_SAMPLES_CSS,
    },
    BloatPresetDef {
        id: "compact_sidebar",
        name: "Compact Sidebar",
        description:
            "Keeps the left navigation rail slim and hides expanded playlist drawer labels.",
        category: "layout",
        default_enabled: false,
        css: COMPACT_SIDEBAR_CSS,
    },
    BloatPresetDef {
        id: "compact_search_bar",
        name: "Compact Search Bar",
        description:
            "Shrinks the wide top search bar into a compact pill until focused or clicked.",
        category: "layout",
        default_enabled: false,
        css: COMPACT_SEARCH_BAR_CSS,
    },
    BloatPresetDef {
        id: "hide_podcasts",
        name: "Hide Podcasts & Episodes",
        description: "Hides Podcasts navigation links, filter chips, and podcast shelves.",
        category: "navigation",
        default_enabled: false,
        css: HIDE_PODCASTS_CSS,
    },
    BloatPresetDef {
        id: "hide_mood_chips",
        name: "Hide Home Filter Chips",
        description: "Removes the mood and activity filter chips bar at the top of the Home page.",
        category: "clutter",
        default_enabled: false,
        css: HIDE_MOOD_CHIPS_CSS,
    },
    BloatPresetDef {
        id: "hide_cast_button",
        name: "Hide Cast Button",
        description: "Hides the Cast-to-device button from the navigation and player bars.",
        category: "player",
        default_enabled: false,
        css: HIDE_CAST_BUTTON_CSS,
    },
    BloatPresetDef {
        id: "hide_video_switcher",
        name: "Hide Song / Video Switcher",
        description: "Hides the Song/Video toggle in the Now Playing view for an audio-first UI.",
        category: "player",
        default_enabled: false,
        css: HIDE_VIDEO_SWITCHER_CSS,
    },
];

pub fn is_valid_preset_id(id: &str) -> bool {
    PRESETS.iter().any(|p| p.id == id)
}

pub fn default_enabled_ids() -> Vec<String> {
    PRESETS.iter().filter(|p| p.default_enabled).map(|p| p.id.to_string()).collect()
}

pub fn list_presets(cfg: &AppConfig) -> Vec<BloatPresetEntry> {
    PRESETS
        .iter()
        .map(|p| BloatPresetEntry {
            id: p.id.to_string(),
            name: p.name.to_string(),
            description: p.description.to_string(),
            category: p.category.to_string(),
            enabled: cfg.enabled_presets.iter().any(|id| id == p.id),
            default_enabled: p.default_enabled,
        })
        .collect()
}

pub fn build_presets_css(cfg: &AppConfig) -> String {
    let mut out = String::new();
    for preset in PRESETS {
        if cfg.enabled_presets.iter().any(|id| id == preset.id) {
            out.push_str(&format!("/* preset: {} */\n", preset.id));
            out.push_str(preset.css);
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn catalog_entries_have_unique_ids_and_non_empty_css() {
        let mut seen = HashSet::new();
        for preset in PRESETS {
            assert!(!preset.id.is_empty());
            assert!(!preset.name.is_empty());
            assert!(!preset.description.is_empty());
            assert!(!preset.css.trim().is_empty());
            assert!(seen.insert(preset.id), "duplicate preset id: {}", preset.id);
        }
        assert!(default_enabled_ids().iter().any(|id| id == "hide_upgrade_prompts"));
    }

    #[test]
    fn build_presets_css_is_deterministic_and_ignores_unknown_ids() {
        let cfg = AppConfig {
            enabled_presets: vec![
                "compact_sidebar".into(),
                "unknown_evil".into(),
                "hide_upgrade_prompts".into(),
            ],
            ..AppConfig::default()
        };

        let css = build_presets_css(&cfg);
        let pos_upgrade = css.find("/* preset: hide_upgrade_prompts */").expect("upgrade");
        let pos_sidebar = css.find("/* preset: compact_sidebar */").expect("sidebar");
        assert!(pos_upgrade < pos_sidebar);
        assert!(!css.contains("unknown_evil"));
    }

    #[test]
    fn list_presets_reflects_config_state() {
        let cfg =
            AppConfig { enabled_presets: vec!["hide_cast_button".into()], ..AppConfig::default() };
        let list = list_presets(&cfg);
        assert_eq!(list.len(), PRESETS.len());
        let cast = list.iter().find(|p| p.id == "hide_cast_button").expect("cast");
        assert!(cast.enabled);
        let upgrade = list.iter().find(|p| p.id == "hide_upgrade_prompts").expect("upgrade");
        assert!(!upgrade.enabled);
        assert!(upgrade.default_enabled);
    }
}
