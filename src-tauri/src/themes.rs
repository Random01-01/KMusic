use std::cmp::Ordering;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::config::AppConfig;
use crate::css_sanitize::{self, CssValidationReport};
use crate::presets::{self, BloatPresetEntry};
use crate::{tray, AppState};

pub const MAX_CSS_BYTES: usize = 512 * 1024;
const MAX_HEADER_BYTES: usize = 8 * 1024;
const MAX_META_SHORT_CHARS: usize = 80;
const MAX_META_VERSION_CHARS: usize = 32;
const MAX_META_DESC_CHARS: usize = 240;
const MAX_REORDER_ITEMS: usize = 256;
const THEMES_DIR_NAME: &str = "themes";
const QUICK_CSS_NAME: &str = "quick.css";

const DEFAULT_CLEAN_CSS: &str = include_str!("../themes/kmusic-clean.css");
const DEFAULT_DAYLIGHT_CSS: &str = include_str!("../themes/kmusic-daylight.css");
const DEFAULT_LIMUSIC_CSS: &str = include_str!("../themes/kmusic-limusic.css");
const DEFAULT_AMOLED_CSS: &str = include_str!("../themes/midnight-amoled.css");
const DEFAULT_QUICK_CSS: &str = "/* KMusic QuickCSS — edits apply live on save */\n";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ThemeMetadata {
    pub name: Option<String>,
    pub author: Option<String>,
    pub description: Option<String>,
    pub version: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ThemeEntry {
    pub filename: String,
    pub enabled: bool,
    pub size_bytes: u64,
    pub oversized: bool,
    pub metadata: ThemeMetadata,
    pub validation: CssValidationReport,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ThemesPanelState {
    pub themes: Vec<ThemeEntry>,
    pub presets: Vec<BloatPresetEntry>,
    pub quick_css_enabled: bool,
    pub adaptive_colors_enabled: bool,
    pub custom_titlebar_enabled: bool,
    pub max_css_bytes: usize,
    pub profiles: crate::theme_profiles::ThemeProfilesStatus,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct QuickCssState {
    pub content: String,
    pub size_bytes: u64,
    pub oversized: bool,
    pub max_css_bytes: usize,
    pub enabled: bool,
    pub validation: CssValidationReport,
}

pub fn themes_dir(config_dir: &Path) -> PathBuf {
    config_dir.join(THEMES_DIR_NAME)
}

pub fn quick_css_path(config_dir: &Path) -> PathBuf {
    config_dir.join(QUICK_CSS_NAME)
}

pub fn is_valid_theme_filename(name: &str) -> bool {
    !name.is_empty()
        && !name.contains("..")
        && !name.contains('/')
        && !name.contains('\\')
        && name.ends_with(".css")
}

pub fn ensure_seeded(config_dir: &Path) {
    let tdir = themes_dir(config_dir);
    if let Err(e) = fs::create_dir_all(&tdir) {
        tracing::warn!(error = %e, "failed to create themes directory");
        return;
    }

    seed_or_upgrade_builtin(&tdir.join("kmusic-clean.css"), DEFAULT_CLEAN_CSS);
    seed_or_upgrade_builtin(&tdir.join("kmusic-daylight.css"), DEFAULT_DAYLIGHT_CSS);
    seed_or_upgrade_builtin(&tdir.join("kmusic-limusic.css"), DEFAULT_LIMUSIC_CSS);
    seed_or_upgrade_builtin(&tdir.join("midnight-amoled.css"), DEFAULT_AMOLED_CSS);
    seed_if_missing(&quick_css_path(config_dir), DEFAULT_QUICK_CSS);
}

fn parse_semver_tuple(version: Option<&str>) -> Option<(u32, u32, u32)> {
    let raw = version?.trim();
    let mut parts = raw.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

fn seed_or_upgrade_builtin(path: &Path, bundled_css: &str) {
    if !path.exists() {
        seed_if_missing(path, bundled_css);
        return;
    }

    let existing_meta = read_metadata_bounded(path);
    if existing_meta.author.as_deref() != Some("KMusic") {
        return;
    }

    let bundled_meta = parse_metadata(bundled_css);
    let Some(bundled_ver) = parse_semver_tuple(bundled_meta.version.as_deref()) else {
        return;
    };
    let existing_ver = parse_semver_tuple(existing_meta.version.as_deref()).unwrap_or((0, 0, 0));
    if existing_ver >= bundled_ver {
        return;
    }
    if let Err(e) = fs::write(path, bundled_css) {
        tracing::warn!(
            path = %path.display(),
            error = %e,
            "failed to upgrade built-in theme"
        );
    }
}

fn seed_if_missing(path: &Path, content: &str) {
    if !path.exists() {
        if let Err(e) = fs::write(path, content) {
            tracing::warn!(path = %path.display(), error = %e, "failed to seed css file");
        }
    }
}

fn sanitize_meta_value(raw: &str, max_chars: usize) -> Option<String> {
    let mut out = String::new();
    let mut prev_space = true;

    for ch in raw.chars() {
        if ch.is_whitespace() || ch.is_control() {
            if !prev_space && out.chars().count() < max_chars {
                out.push(' ');
            }
            prev_space = true;
        } else {
            if out.chars().count() >= max_chars {
                break;
            }
            out.push(ch);
            prev_space = false;
        }
    }

    let trimmed = out.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub fn parse_metadata(css: &str) -> ThemeMetadata {
    let trimmed = css.trim_start_matches('\u{feff}').trim_start();
    let Some(rest) = trimmed.strip_prefix("/*") else {
        return ThemeMetadata::default();
    };
    let Some(end_idx) = rest.find("*/") else {
        return ThemeMetadata::default();
    };

    let header = &rest[..end_idx];
    let mut meta = ThemeMetadata::default();

    for raw_line in header.lines() {
        let line = raw_line.trim_start().trim_start_matches('*').trim_start();
        let Some(tag_rest) = line.strip_prefix('@') else {
            continue;
        };
        let mut parts = tag_rest.splitn(2, char::is_whitespace);
        let Some(tag) = parts.next() else {
            continue;
        };
        let Some(value) = parts.next() else {
            continue;
        };

        if tag.eq_ignore_ascii_case("name") && meta.name.is_none() {
            meta.name = sanitize_meta_value(value, MAX_META_SHORT_CHARS);
        } else if tag.eq_ignore_ascii_case("author") && meta.author.is_none() {
            meta.author = sanitize_meta_value(value, MAX_META_SHORT_CHARS);
        } else if tag.eq_ignore_ascii_case("description") && meta.description.is_none() {
            meta.description = sanitize_meta_value(value, MAX_META_DESC_CHARS);
        } else if tag.eq_ignore_ascii_case("version") && meta.version.is_none() {
            meta.version = sanitize_meta_value(value, MAX_META_VERSION_CHARS);
        }
    }

    meta
}

fn read_metadata_bounded(path: &Path) -> ThemeMetadata {
    let Ok(file) = fs::File::open(path) else {
        return ThemeMetadata::default();
    };
    let mut buf = Vec::new();
    if file.take(MAX_HEADER_BYTES as u64).read_to_end(&mut buf).is_err() {
        return ThemeMetadata::default();
    }
    parse_metadata(&String::from_utf8_lossy(&buf))
}

fn read_theme_filenames(config_dir: &Path) -> Vec<String> {
    let tdir = themes_dir(config_dir);
    let Ok(entries) = fs::read_dir(&tdir) else {
        return Vec::new();
    };

    let mut files: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_file() {
                return None;
            }
            let name = entry.file_name().to_str()?.to_string();
            is_valid_theme_filename(&name).then_some(name)
        })
        .collect();

    files.sort_unstable();
    files
}

pub fn list_themes(config_dir: &Path, cfg: &AppConfig) -> Vec<ThemeEntry> {
    let tdir = themes_dir(config_dir);
    let mut files = read_theme_filenames(config_dir);

    files.sort_by(|a, b| {
        let pos_a = cfg.theme_order.iter().position(|t| t == a);
        let pos_b = cfg.theme_order.iter().position(|t| t == b);
        match (pos_a, pos_b) {
            (Some(ia), Some(ib)) => ia.cmp(&ib).then_with(|| a.cmp(b)),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => a.cmp(b),
        }
    });

    files
        .into_iter()
        .map(|filename| {
            let path = tdir.join(&filename);
            let size_bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            let oversized = size_bytes > MAX_CSS_BYTES as u64;
            let (metadata, validation) = if !oversized {
                if let Some(css) = read_css_bounded(&path) {
                    (parse_metadata(&css), css_sanitize::analyze_css(&css))
                } else {
                    (read_metadata_bounded(&path), CssValidationReport::default())
                }
            } else {
                (read_metadata_bounded(&path), CssValidationReport::default())
            };
            ThemeEntry {
                enabled: cfg.enabled_themes.iter().any(|t| t == &filename),
                oversized,
                size_bytes,
                metadata,
                validation,
                filename,
            }
        })
        .collect()
}

pub fn normalize_theme_order(config_dir: &Path, requested: &[String]) -> Vec<String> {
    let available = read_theme_filenames(config_dir);
    let mut out = Vec::with_capacity(available.len());

    for name in requested.iter().take(MAX_REORDER_ITEMS) {
        if is_valid_theme_filename(name)
            && available.iter().any(|a| a == name)
            && !out.iter().any(|o| o == name)
        {
            out.push(name.clone());
        }
    }

    for name in available {
        if !out.iter().any(|o| o == &name) {
            out.push(name);
        }
    }

    out
}

pub fn panel_state(config_dir: &Path, cfg: &AppConfig) -> ThemesPanelState {
    ThemesPanelState {
        themes: list_themes(config_dir, cfg),
        presets: presets::list_presets(cfg),
        quick_css_enabled: cfg.quick_css_enabled,
        adaptive_colors_enabled: cfg.adaptive_colors_enabled,
        custom_titlebar_enabled: cfg.custom_titlebar_enabled,
        max_css_bytes: MAX_CSS_BYTES,
        profiles: crate::theme_profiles::ThemeProfilesStatus::default(),
    }
}

pub fn validate_quick_css(content: &str) -> Result<(), String> {
    if content.len() > MAX_CSS_BYTES {
        return Err(format!("QuickCSS exceeds the {} KiB limit", MAX_CSS_BYTES / 1024));
    }
    if content.contains('\0') {
        return Err("QuickCSS cannot contain NUL characters".into());
    }
    Ok(())
}

pub fn validate_and_analyze_quick_css(content: &str) -> Result<CssValidationReport, String> {
    validate_quick_css(content)?;
    Ok(css_sanitize::analyze_css(content))
}

pub fn read_quick_css(config_dir: &Path, cfg: &AppConfig) -> QuickCssState {
    ensure_seeded(config_dir);
    let path = quick_css_path(config_dir);
    let size_bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let oversized = size_bytes > MAX_CSS_BYTES as u64;
    let content =
        if oversized { String::new() } else { fs::read_to_string(&path).unwrap_or_default() };
    let validation = if oversized {
        CssValidationReport::default()
    } else {
        css_sanitize::analyze_css(&content)
    };
    QuickCssState {
        content,
        size_bytes,
        oversized,
        max_css_bytes: MAX_CSS_BYTES,
        enabled: cfg.quick_css_enabled,
        validation,
    }
}

pub fn write_quick_css(config_dir: &Path, content: &str) -> Result<u64, String> {
    validate_quick_css(content)?;
    fs::create_dir_all(config_dir).map_err(|e| e.to_string())?;
    let target = quick_css_path(config_dir);
    let tmp = config_dir.join(format!("{QUICK_CSS_NAME}.tmp"));
    fs::write(&tmp, content).map_err(|e| e.to_string())?;
    fs::rename(tmp, target).map_err(|e| e.to_string())?;
    Ok(content.len() as u64)
}

fn read_css_bounded(path: &Path) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_CSS_BYTES as u64 {
        tracing::warn!(path = %path.display(), size = meta.len(), "skipping oversized css file");
        return None;
    }
    fs::read_to_string(path).ok()
}

pub fn build_css_bundle(config_dir: &Path, cfg: &AppConfig) -> String {
    build_css_bundle_with_quick_css(config_dir, cfg, None)
}

pub fn build_css_bundle_with_quick_css(
    config_dir: &Path,
    cfg: &AppConfig,
    quick_override: Option<&str>,
) -> String {
    let tdir = themes_dir(config_dir);
    let mut out = String::new();

    for theme in list_themes(config_dir, cfg) {
        if !theme.enabled || !is_valid_theme_filename(&theme.filename) {
            continue;
        }
        if let Some(css) = read_css_bounded(&tdir.join(&theme.filename)) {
            let sanitized = css_sanitize::sanitize_css(&css);
            if sanitized.report.blocked_count > 0 || sanitized.report.warning_count > 0 {
                tracing::warn!(
                    theme = %theme.filename,
                    blocked = sanitized.report.blocked_count,
                    warnings = sanitized.report.warning_count,
                    "sanitized CSS findings in enabled theme"
                );
            }
            out.push_str(&format!("/* theme: {} */\n", theme.filename));
            out.push_str(&sanitized.css);
            out.push('\n');
        }
    }

    let presets_css = presets::build_presets_css(cfg);
    if !presets_css.is_empty() {
        out.push_str(&presets_css);
    }

    if cfg.quick_css_enabled {
        let quick = match quick_override {
            Some(css) => validate_quick_css(css).is_ok().then(|| css.to_string()),
            None => read_css_bounded(&quick_css_path(config_dir)),
        };
        if let Some(quick) = quick {
            let sanitized = css_sanitize::sanitize_css(&quick);
            if sanitized.report.blocked_count > 0 || sanitized.report.warning_count > 0 {
                tracing::warn!(
                    blocked = sanitized.report.blocked_count,
                    warnings = sanitized.report.warning_count,
                    "sanitized CSS findings in quick.css"
                );
            }
            out.push_str("/* quick.css */\n");
            out.push_str(&sanitized.css);
            out.push('\n');
        }
    }

    out
}

pub fn apply_to_webview(app: &AppHandle, css: &str) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let Ok(json) = serde_json::to_string(css) else {
        return;
    };
    let js = format!("window.__KMUSIC_APPLY_CSS__ && window.__KMUSIC_APPLY_CSS__({json});");
    if let Err(e) = win.eval(&js) {
        tracing::debug!(error = %e, "failed to inject css into main webview");
    }
}

pub fn reload_and_apply(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let cfg = crate::theme_profiles::effective_config_for(app);
    let css = build_css_bundle(&state.config_dir, &cfg);
    apply_to_webview(app, &css);
}

pub fn apply_quick_css_preview(
    app: &AppHandle,
    preview_css: &str,
) -> Result<CssValidationReport, String> {
    validate_quick_css(preview_css)?;
    let state = app.try_state::<AppState>().ok_or_else(|| "app state unavailable".to_string())?;
    let cfg = crate::theme_profiles::effective_config_for(app);
    let css = build_css_bundle_with_quick_css(&state.config_dir, &cfg, Some(preview_css));
    apply_to_webview(app, &css);
    Ok(css_sanitize::analyze_css(preview_css))
}

pub fn notify_panel_refresh(app: &AppHandle) {
    let Some(win) = app.get_webview_window("themes") else {
        return;
    };
    if let Err(e) = win.eval("window.__KMUSIC_REFRESH_THEMES__?.();") {
        tracing::debug!(error = %e, "failed to refresh themes panel window");
    }
}

pub fn start_watcher(app: AppHandle, config_dir: PathBuf) -> notify::Result<RecommendedWatcher> {
    let tdir = themes_dir(&config_dir);
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
        let Ok(event) = res else {
            return;
        };
        let touches_css = event.paths.iter().any(|p| {
            p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("css"))
        });
        if !touches_css {
            return;
        }
        reload_and_apply(&app);
        tray::refresh_menu(&app);
        notify_panel_refresh(&app);
    })?;

    watcher.watch(&tdir, RecursiveMode::NonRecursive)?;
    watcher.watch(&config_dir, RecursiveMode::NonRecursive)?;
    Ok(watcher)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_list_and_bundle() {
        let dir = std::env::temp_dir().join(format!("kmusic_themes_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        ensure_seeded(&dir);
        let cfg = AppConfig::default();
        let listed = list_themes(&dir, &cfg);

        assert_eq!(listed.len(), 4);
        assert_eq!(listed[0].filename, "kmusic-clean.css");
        assert!(!listed[0].enabled);
        assert!(!listed[0].oversized);
        assert_eq!(listed[0].metadata.name.as_deref(), Some("KMusic Clean"));
        assert!(listed[0].metadata.description.is_some());

        assert_eq!(listed[1].filename, "kmusic-daylight.css");
        assert!(!listed[1].enabled);
        assert!(!listed[1].oversized);
        assert_eq!(listed[1].metadata.name.as_deref(), Some("KMusic Daylight"));

        assert_eq!(listed[2].filename, "kmusic-limusic.css");
        assert!(listed[2].enabled);
        assert!(!listed[2].oversized);
        assert_eq!(listed[2].metadata.name.as_deref(), Some("KMusic Limusic"));
        assert!(listed[2].metadata.description.is_some());

        assert_eq!(listed[3].filename, "midnight-amoled.css");
        assert!(!listed[3].enabled);
        assert!(!listed[3].oversized);
        assert_eq!(listed[3].metadata.name.as_deref(), Some("Midnight AMOLED"));

        let bundle = build_css_bundle(&dir, &cfg);
        assert!(bundle.contains("/* theme: kmusic-limusic.css */"));
        assert!(!bundle.contains("/* theme: kmusic-clean.css */"));
        assert!(!bundle.contains("/* theme: kmusic-daylight.css */"));
        assert!(!bundle.contains("/* theme: midnight-amoled.css */"));
        assert!(bundle.contains("/* quick.css */"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_and_sanitizes_metadata() {
        let css = concat!(
            "\u{feff}/**\n",
            " * @NAME  My\tCustom\x07 Theme \n",
            " * @Author  Jane Doe\n",
            " * @version 2.1.0\n",
            " * @description  Line one\n",
            " * @name IgnoredDuplicate\n",
            " */\n",
            "body { color: #fff; }",
        );
        let meta = parse_metadata(css);
        assert_eq!(meta.name.as_deref(), Some("My Custom Theme"));
        assert_eq!(meta.author.as_deref(), Some("Jane Doe"));
        assert_eq!(meta.version.as_deref(), Some("2.1.0"));
        assert_eq!(meta.description.as_deref(), Some("Line one"));

        let long_name = format!("/* @name {} */", "a".repeat(120));
        let capped = parse_metadata(&long_name);
        assert_eq!(capped.name.as_ref().map(|s| s.chars().count()), Some(MAX_META_SHORT_CHARS));

        assert_eq!(parse_metadata("body { color: red; }"), ThemeMetadata::default());
    }

    #[test]
    fn respects_cascade_order_and_normalizes_reorder() {
        let dir = std::env::temp_dir().join(format!("kmusic_order_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        ensure_seeded(&dir);
        let cfg = AppConfig {
            enabled_themes: vec!["kmusic-clean.css".into(), "midnight-amoled.css".into()],
            theme_order: vec!["midnight-amoled.css".into(), "kmusic-clean.css".into()],
            ..AppConfig::default()
        };

        let listed = list_themes(&dir, &cfg);
        assert_eq!(listed[0].filename, "midnight-amoled.css");
        assert_eq!(listed[1].filename, "kmusic-clean.css");

        let bundle = build_css_bundle(&dir, &cfg);
        let pos_amoled = bundle.find("/* theme: midnight-amoled.css */").expect("amoled marker");
        let pos_clean = bundle.find("/* theme: kmusic-clean.css */").expect("clean marker");
        assert!(pos_amoled < pos_clean);

        let normalized = normalize_theme_order(
            &dir,
            &[
                "../evil.css".into(),
                "missing.css".into(),
                "midnight-amoled.css".into(),
                "midnight-amoled.css".into(),
            ],
        );
        assert_eq!(
            normalized,
            vec![
                "midnight-amoled.css",
                "kmusic-clean.css",
                "kmusic-daylight.css",
                "kmusic-limusic.css",
            ]
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn quick_css_read_write_preview_and_validation() {
        let dir = std::env::temp_dir().join(format!("kmusic_quick_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        let mut cfg = AppConfig::default();
        let initial = read_quick_css(&dir, &cfg);
        assert!(initial.enabled);
        assert!(!initial.oversized);
        assert!(initial.content.contains("KMusic QuickCSS"));

        let custom = "body { --kmusic-test: 1; }\n";
        let bytes = write_quick_css(&dir, custom).expect("write quick.css");
        assert_eq!(bytes, custom.len() as u64);
        assert_eq!(read_quick_css(&dir, &cfg).content, custom);

        let preview = "ytmusic-app { opacity: 0.99; }";
        let with_preview = build_css_bundle_with_quick_css(&dir, &cfg, Some(preview));
        assert!(with_preview.contains(preview));
        assert!(!with_preview.contains("--kmusic-test"));

        cfg.quick_css_enabled = false;
        let disabled_bundle = build_css_bundle_with_quick_css(&dir, &cfg, Some(preview));
        assert!(!disabled_bundle.contains(preview));

        let too_big = "a".repeat(MAX_CSS_BYTES + 1);
        assert!(validate_quick_css(&too_big).is_err());
        assert!(write_quick_css(&dir, &too_big).is_err());
        assert!(validate_quick_css("body { }\0").is_err());

        fs::write(quick_css_path(&dir), &too_big).expect("write oversized quick.css");
        let oversized_state = read_quick_css(&dir, &cfg);
        assert!(oversized_state.oversized);
        assert!(oversized_state.content.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn applies_presets_between_themes_and_quick_css() {
        let dir = std::env::temp_dir().join(format!("kmusic_presets_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        ensure_seeded(&dir);
        let cfg = AppConfig::default();
        let bundle = build_css_bundle(&dir, &cfg);

        let pos_theme = bundle.find("/* theme: kmusic-limusic.css */").expect("theme marker");
        let pos_preset = bundle.find("/* preset: hide_upgrade_prompts */").expect("preset marker");
        let pos_quick = bundle.find("/* quick.css */").expect("quick marker");
        assert!(pos_theme < pos_preset);
        assert!(pos_preset < pos_quick);

        let no_presets = AppConfig { enabled_presets: Vec::new(), ..cfg };
        let without_presets = build_css_bundle(&dir, &no_presets);
        assert!(!without_presets.contains("/* preset:"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_path_traversal_filenames() {
        assert!(is_valid_theme_filename("clean.css"));
        assert!(!is_valid_theme_filename(""));
        assert!(!is_valid_theme_filename("../evil.css"));
        assert!(!is_valid_theme_filename("sub/theme.css"));
        assert!(!is_valid_theme_filename("sub\\theme.css"));
        assert!(!is_valid_theme_filename("notes.txt"));
    }

    #[test]
    fn sanitizes_themes_and_quick_css_and_reports_validation() {
        let dir = std::env::temp_dir().join(format!("kmusic_sanitize_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        ensure_seeded(&dir);
        let evil_theme = concat!(
            "/* @name Evil Test */\n",
            "@import url(\"http://evil.example/a.css\");\n",
            "@font-face { font-family: X; src: url(\"https://fonts.gstatic.com/x.woff2\"); }\n",
            "body { background: url(\"https://cdn.example.com/bg.png\"); }\n",
        );
        fs::write(themes_dir(&dir).join("evil.css"), evil_theme).expect("write evil theme");

        let cfg = AppConfig {
            enabled_themes: vec!["kmusic-clean.css".into(), "evil.css".into()],
            ..AppConfig::default()
        };

        let listed = list_themes(&dir, &cfg);
        let evil_entry = listed.iter().find(|t| t.filename == "evil.css").expect("evil entry");
        assert_eq!(evil_entry.validation.blocked_count, 2);
        assert_eq!(evil_entry.validation.warning_count, 1);

        let evil_quick = "body { background: url(javascript:alert(1)); }";
        write_quick_css(&dir, evil_quick).expect("write quick.css");
        let quick_state = read_quick_css(&dir, &cfg);
        assert_eq!(quick_state.validation.blocked_count, 1);

        let bundle = build_css_bundle_with_quick_css(&dir, &cfg, None);
        assert!(!bundle.contains("evil.example"));
        assert!(!bundle.contains("fonts.gstatic.com"));
        assert!(!bundle.contains("javascript:alert(1)"));
        assert!(bundle.contains("https://cdn.example.com/bg.png"));

        let preview_report = validate_and_analyze_quick_css("@import \"http://bad.test/x.css\";")
            .expect("analyze valid-size quick css");
        assert_eq!(preview_report.blocked_count, 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn limusic_theme_passes_sanitizer_metadata_and_layout_markers() {
        let sanitized = css_sanitize::sanitize_css(DEFAULT_LIMUSIC_CSS);
        assert_eq!(sanitized.report.blocked_count, 0);
        assert_eq!(sanitized.report.warning_count, 0);
        assert_eq!(sanitized.css, DEFAULT_LIMUSIC_CSS);

        let meta = parse_metadata(DEFAULT_LIMUSIC_CSS);
        assert_eq!(meta.name.as_deref(), Some("KMusic Limusic"));
        assert_eq!(meta.version.as_deref(), Some("1.1.0"));
        assert!(meta.description.is_some());

        for marker in [
            "color-scheme: dark",
            "--kmusic-bg",
            "--kmusic-sidebar",
            "--kmusic-accent",
            "--kmusic-accent-rgb",
            ".background-gradient.ytmusic-browse-response",
            "ytmusic-chip-cloud-renderer #chips",
            "sign-in-link",
            "#mini-guide",
            "ytmusic-guide-renderer",
            "ytmusic-responsive-header-renderer",
            "ytmusic-responsive-list-item-renderer",
            "ytmusic-search-suggestion",
            "#kmusic-playlist-filter",
            "data-kmusic-filtered",
        ] {
            assert!(DEFAULT_LIMUSIC_CSS.contains(marker), "missing marker: {marker}");
        }

        let daylight = css_sanitize::sanitize_css(DEFAULT_DAYLIGHT_CSS);
        assert_eq!(daylight.report.blocked_count, 0);
        assert_eq!(daylight.report.warning_count, 0);
        assert_eq!(parse_metadata(DEFAULT_DAYLIGHT_CSS).version.as_deref(), Some("1.2.0"));

        let clean = css_sanitize::sanitize_css(DEFAULT_CLEAN_CSS);
        assert_eq!(clean.report.blocked_count, 0);
        assert_eq!(clean.report.warning_count, 0);
        assert_eq!(parse_metadata(DEFAULT_CLEAN_CSS).version.as_deref(), Some("1.2.0"));

        let amoled = css_sanitize::sanitize_css(DEFAULT_AMOLED_CSS);
        assert_eq!(amoled.report.blocked_count, 0);
        assert_eq!(amoled.report.warning_count, 0);
        assert_eq!(parse_metadata(DEFAULT_AMOLED_CSS).version.as_deref(), Some("1.1.0"));

        for (label, css, scheme) in [
            ("clean", DEFAULT_CLEAN_CSS, "color-scheme: dark"),
            ("daylight", DEFAULT_DAYLIGHT_CSS, "color-scheme: light"),
            ("amoled", DEFAULT_AMOLED_CSS, "color-scheme: dark"),
        ] {
            assert!(css.contains(scheme), "{label} missing {scheme}");
            for marker in [
                "--kmusic-sidebar",
                "--kmusic-border",
                "--kmusic-accent-rgb",
                ".background-gradient.ytmusic-browse-response",
                "ytmusic-chip-cloud-renderer",
                "#mini-guide",
            ] {
                assert!(css.contains(marker), "{label} missing marker: {marker}");
            }
        }
    }

    #[test]
    fn upgrades_outdated_builtin_theme_without_touching_custom_edits() {
        let dir = std::env::temp_dir().join(format!("kmusic_upgrade_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let tdir = themes_dir(&dir);
        fs::create_dir_all(&tdir).expect("create themes dir");

        let old_limusic = concat!(
            "/*\n",
            " * @name KMusic Limusic\n",
            " * @author KMusic\n",
            " * @version 1.0.0\n",
            " */\n",
            "body {}\n",
        );
        let old_amoled = concat!(
            "/*\n",
            " * @name Midnight AMOLED\n",
            " * @author KMusic\n",
            " * @version 1.0.0\n",
            " */\n",
            "body {}\n",
        );
        let custom_author = concat!(
            "/*\n",
            " * @name KMusic Clean\n",
            " * @author CustomUser\n",
            " * @version 1.0.0\n",
            " */\n",
            "body { color: red; }\n",
        );
        let newer_version = concat!(
            "/*\n",
            " * @name KMusic Daylight\n",
            " * @author KMusic\n",
            " * @version 9.9.0\n",
            " */\n",
            "body { color: blue; }\n",
        );
        let custom_quick = "/* custom user quickcss */\n";

        fs::write(tdir.join("kmusic-limusic.css"), old_limusic).expect("write old limusic");
        fs::write(tdir.join("midnight-amoled.css"), old_amoled).expect("write old amoled");
        fs::write(tdir.join("kmusic-clean.css"), custom_author).expect("write custom author");
        fs::write(tdir.join("kmusic-daylight.css"), newer_version).expect("write newer version");
        fs::write(quick_css_path(&dir), custom_quick).expect("write custom quickcss");

        ensure_seeded(&dir);

        assert_eq!(
            fs::read_to_string(tdir.join("kmusic-limusic.css")).expect("read limusic"),
            DEFAULT_LIMUSIC_CSS
        );
        assert_eq!(
            fs::read_to_string(tdir.join("midnight-amoled.css")).expect("read amoled"),
            DEFAULT_AMOLED_CSS
        );
        assert_eq!(
            fs::read_to_string(tdir.join("kmusic-clean.css")).expect("read clean"),
            custom_author
        );
        assert_eq!(
            fs::read_to_string(tdir.join("kmusic-daylight.css")).expect("read daylight"),
            newer_version
        );
        assert_eq!(fs::read_to_string(quick_css_path(&dir)).expect("read quickcss"), custom_quick);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn limusic_player_bar_has_three_column_layout_and_responsive_rules() {
        let sanitized = css_sanitize::sanitize_css(DEFAULT_LIMUSIC_CSS);
        assert_eq!(sanitized.report.blocked_count, 0);
        assert_eq!(sanitized.report.warning_count, 0);
        assert_eq!(sanitized.css, DEFAULT_LIMUSIC_CSS);

        for marker in [
            "--ytmusic-player-bar-height",
            "grid-template-columns",
            "ytmusic-player-bar .middle-controls",
            "ytmusic-player-bar .left-controls",
            "ytmusic-player-bar .right-controls",
            "ytmusic-player-bar #play-pause-button",
            "#progress-bar.ytmusic-player-bar",
            "#volume-slider.ytmusic-player-bar",
            "@media (max-width: 900px)",
        ] {
            assert!(DEFAULT_LIMUSIC_CSS.contains(marker), "missing player bar marker: {marker}");
        }
    }
}
