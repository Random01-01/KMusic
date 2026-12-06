use std::fs;
use std::path::{Path, PathBuf};

use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use tauri::{AppHandle, Manager};

use crate::config::AppConfig;
use crate::{tray, AppState};

pub const MAX_CSS_BYTES: usize = 512 * 1024;
const THEMES_DIR_NAME: &str = "themes";
const QUICK_CSS_NAME: &str = "quick.css";

const DEFAULT_CLEAN_CSS: &str = include_str!("../themes/kmusic-clean.css");
const DEFAULT_AMOLED_CSS: &str = include_str!("../themes/midnight-amoled.css");
const DEFAULT_QUICK_CSS: &str = "/* KMusic QuickCSS — edits apply live on save */\n";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeEntry {
    pub filename: String,
    pub enabled: bool,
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

    seed_if_missing(&tdir.join("kmusic-clean.css"), DEFAULT_CLEAN_CSS);
    seed_if_missing(&tdir.join("midnight-amoled.css"), DEFAULT_AMOLED_CSS);
    seed_if_missing(&quick_css_path(config_dir), DEFAULT_QUICK_CSS);
}

fn seed_if_missing(path: &Path, content: &str) {
    if !path.exists() {
        if let Err(e) = fs::write(path, content) {
            tracing::warn!(path = %path.display(), error = %e, "failed to seed css file");
        }
    }
}

pub fn list_themes(config_dir: &Path, cfg: &AppConfig) -> Vec<ThemeEntry> {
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
        .into_iter()
        .map(|filename| ThemeEntry {
            enabled: cfg.enabled_themes.iter().any(|t| t == &filename),
            filename,
        })
        .collect()
}

fn read_css_bounded(path: &Path) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() as usize > MAX_CSS_BYTES {
        tracing::warn!(path = %path.display(), size = meta.len(), "skipping oversized css file");
        return None;
    }
    fs::read_to_string(path).ok()
}

pub fn build_css_bundle(config_dir: &Path, cfg: &AppConfig) -> String {
    let tdir = themes_dir(config_dir);
    let mut out = String::new();

    for theme in list_themes(config_dir, cfg) {
        if !theme.enabled || !is_valid_theme_filename(&theme.filename) {
            continue;
        }
        if let Some(css) = read_css_bounded(&tdir.join(&theme.filename)) {
            out.push_str(&format!("/* theme: {} */\n", theme.filename));
            out.push_str(&css);
            out.push('\n');
        }
    }

    if cfg.quick_css_enabled {
        if let Some(quick) = read_css_bounded(&quick_css_path(config_dir)) {
            out.push_str("/* quick.css */\n");
            out.push_str(&quick);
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
    let cfg = state.config.lock().map(|g| g.clone()).unwrap_or_default();
    let css = build_css_bundle(&state.config_dir, &cfg);
    apply_to_webview(app, &css);
}

pub fn start_watcher(
    app: AppHandle,
    config_dir: PathBuf,
) -> notify::Result<RecommendedWatcher> {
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
        let dir = std::env::temp_dir()
            .join(format!("kmusic_themes_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        ensure_seeded(&dir);
        let cfg = AppConfig::default();
        let listed = list_themes(&dir, &cfg);

        assert_eq!(listed.len(), 2);
        assert_eq!(
            listed[0],
            ThemeEntry { filename: "kmusic-clean.css".into(), enabled: true }
        );
        assert_eq!(
            listed[1],
            ThemeEntry { filename: "midnight-amoled.css".into(), enabled: false }
        );

        let bundle = build_css_bundle(&dir, &cfg);
        assert!(bundle.contains("/* theme: kmusic-clean.css */"));
        assert!(!bundle.contains("/* theme: midnight-amoled.css */"));
        assert!(bundle.contains("/* quick.css */"));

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
}
