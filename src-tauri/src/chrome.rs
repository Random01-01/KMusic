use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::{themes, tray, AppState};

pub const CHROME_CSS: &str = r#"/* KMusic Integrated Frameless Titlebar (Limusic Style) */
:root {
  --kmusic-titlebar-height: 36px;
}

ytmusic-app {
  padding-top: var(--kmusic-titlebar-height, 36px) !important;
  box-sizing: border-box !important;
}

ytmusic-nav-bar,
#nav-bar-background {
  top: var(--kmusic-titlebar-height, 36px) !important;
}

#nav-bar-divider.ytmusic-app-layout {
  top: calc(var(--ytmusic-nav-bar-height, 64px) + var(--kmusic-titlebar-height, 36px)) !important;
}

#guide-wrapper.ytmusic-app-layout,
tp-yt-app-drawer#guide,
#mini-guide-background {
  top: var(--kmusic-titlebar-height, 36px) !important;
  height: calc(100vh - var(--kmusic-titlebar-height, 36px)) !important;
}

#mini-guide.ytmusic-app-layout,
ytmusic-app-layout #mini-guide {
  top: calc(var(--ytmusic-nav-bar-height, 64px) + var(--kmusic-titlebar-height, 36px)) !important;
  padding-top: 8px !important;
}

ytmusic-player-page {
  top: calc(
    var(--ytmusic-nav-bar-height, 64px) + var(--kmusic-titlebar-height, 36px)
  ) !important;
  height: calc(
    100vh - var(--ytmusic-nav-bar-height, 64px) - var(--kmusic-titlebar-height, 36px) -
      var(--ytmusic-player-bar-height, 72px)
  ) !important;
}

#kmusic-titlebar {
  position: fixed !important;
  top: 0 !important;
  left: 0 !important;
  right: 0 !important;
  height: var(--kmusic-titlebar-height, 36px) !important;
  z-index: 2147483000 !important;
  display: grid !important;
  grid-template-columns: 1fr auto 1fr !important;
  align-items: center !important;
  padding: 0 0 0 8px !important;
  box-sizing: border-box !important;
  background: var(--kmusic-sidebar, var(--kmusic-bg, #080d14)) !important;
  color: var(--kmusic-text, #eef2ff) !important;
  border-bottom: 1px solid var(--kmusic-border, rgba(128, 138, 160, 0.16)) !important;
  font-family: "Segoe UI", system-ui, -apple-system, sans-serif !important;
  cursor: default !important;
  pointer-events: auto !important;
  isolation: isolate !important;
  user-select: none !important;
  -webkit-user-select: none !important;
}

.kmusic-tb-left,
.kmusic-tb-right {
  display: flex !important;
  align-items: center !important;
  min-width: 0 !important;
  height: 100% !important;
}

.kmusic-tb-left {
  gap: 4px !important;
}

.kmusic-tb-right {
  justify-content: flex-end !important;
}

.kmusic-tb-center {
  display: flex !important;
  align-items: center !important;
  justify-content: center !important;
  padding: 0 12px !important;
  font-size: 12px !important;
  font-weight: 600 !important;
  letter-spacing: 0.02em !important;
  color: var(--kmusic-text-muted, #8b97ad) !important;
  pointer-events: none !important;
  white-space: nowrap !important;
}

.kmusic-tb-drag {
  flex: 1 1 auto !important;
  height: 100% !important;
  min-width: 12px !important;
}

.kmusic-tb-group {
  display: inline-flex !important;
  align-items: center !important;
  gap: 4px !important;
  padding-right: 6px !important;
}

.kmusic-tb-sep {
  width: 1px !important;
  height: 16px !important;
  margin: 0 4px !important;
  background: var(--kmusic-border, rgba(128, 138, 160, 0.2)) !important;
  flex-shrink: 0 !important;
}

.kmusic-tb-btn {
  appearance: none !important;
  -webkit-appearance: none !important;
  display: inline-flex !important;
  align-items: center !important;
  justify-content: center !important;
  width: 32px !important;
  height: 28px !important;
  padding: 0 !important;
  margin: 0 !important;
  border: none !important;
  border-radius: 6px !important;
  background: transparent !important;
  color: var(--kmusic-text-muted, #8b97ad) !important;
  cursor: pointer !important;
  pointer-events: auto !important;
  transition: background-color 120ms ease, color 120ms ease !important;
  flex-shrink: 0 !important;
}

.kmusic-tb-btn:hover {
  background: rgba(var(--kmusic-accent-rgb, 152, 144, 255), 0.14) !important;
  color: var(--kmusic-text, #eef2ff) !important;
}

.kmusic-tb-btn:focus-visible {
  outline: 1.5px solid var(--kmusic-accent, #9890ff) !important;
  outline-offset: -2px !important;
}

.kmusic-tb-btn[data-active="true"] {
  background: rgba(var(--kmusic-accent-rgb, 152, 144, 255), 0.2) !important;
  color: var(--kmusic-accent, #9890ff) !important;
}

.kmusic-tb-win-btn {
  width: 46px !important;
  height: var(--kmusic-titlebar-height, 36px) !important;
  border-radius: 0 !important;
  color: var(--kmusic-text, #eef2ff) !important;
}

.kmusic-tb-win-btn:hover {
  background: rgba(128, 138, 160, 0.16) !important;
  color: var(--kmusic-text, #eef2ff) !important;
}

.kmusic-tb-close:hover {
  background: #e81123 !important;
  color: #ffffff !important;
}

#kmusic-titlebar svg {
  width: 15px !important;
  height: 15px !important;
  display: block !important;
  pointer-events: none !important;
}

.kmusic-tb-win-btn svg {
  width: 12px !important;
  height: 12px !important;
}

@media (max-width: 680px) {
  .kmusic-tb-center {
    display: none !important;
  }
}
"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChromeDecision {
    pub show_custom_titlebar: bool,
    pub native_decorations: bool,
}

pub fn compute_chrome_decision(
    custom_titlebar_enabled: bool,
    on_ytm: bool,
    fullscreen: bool,
    mini_player: bool,
) -> ChromeDecision {
    let show_custom_titlebar = custom_titlebar_enabled && on_ytm && !fullscreen && !mini_player;
    let native_decorations = !custom_titlebar_enabled || !on_ytm || mini_player;
    ChromeDecision { show_custom_titlebar, native_decorations }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ChromePayload {
    pub visible: bool,
    pub maximized: bool,
    pub theater_active: bool,
    pub mini_player_active: bool,
    pub css: String,
}

struct Inner {
    on_ytm: bool,
    last_decorations: Option<bool>,
    last_maximized: Option<bool>,
}

impl Default for Inner {
    fn default() -> Self {
        Self { on_ytm: true, last_decorations: None, last_maximized: None }
    }
}

#[derive(Default)]
pub struct ChromeState {
    inner: Mutex<Inner>,
}

impl ChromeState {
    fn is_on_ytm(&self) -> bool {
        self.inner.lock().map(|g| g.on_ytm).unwrap_or(true)
    }

    fn set_on_ytm(&self, on_ytm: bool) -> bool {
        let Ok(mut guard) = self.inner.lock() else {
            return false;
        };
        let changed = guard.on_ytm != on_ytm;
        guard.on_ytm = on_ytm;
        changed
    }

    fn take_last_decorations_mismatch(&self, desired: bool) -> bool {
        let Ok(mut guard) = self.inner.lock() else {
            return true;
        };
        if guard.last_decorations == Some(desired) {
            return false;
        }
        guard.last_decorations = Some(desired);
        true
    }

    fn set_last_decorations(&self, desired: bool) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.last_decorations = Some(desired);
        }
    }

    fn update_maximized(&self, maximized: bool) -> bool {
        let Ok(mut guard) = self.inner.lock() else {
            return false;
        };
        if guard.last_maximized == Some(maximized) {
            return false;
        }
        guard.last_maximized = Some(maximized);
        true
    }
}

fn build_payload(
    app: &AppHandle,
    fullscreen_override: Option<bool>,
) -> (ChromeDecision, ChromePayload) {
    let win = app.get_webview_window("main");
    let fullscreen = fullscreen_override
        .unwrap_or_else(|| win.as_ref().and_then(|w| w.is_fullscreen().ok()).unwrap_or(false));
    let maximized = win.as_ref().and_then(|w| w.is_maximized().ok()).unwrap_or(false);

    let (custom_enabled, on_ytm, mini_player_active, theater_active) =
        match app.try_state::<AppState>() {
            Some(state) => {
                let custom_enabled =
                    state.config.lock().map(|g| g.custom_titlebar_enabled).unwrap_or(true);
                state.chrome.update_maximized(maximized);
                (
                    custom_enabled,
                    state.chrome.is_on_ytm(),
                    state.mini_player.is_active(),
                    state.theater.is_active(),
                )
            }
            None => (true, true, false, false),
        };

    let decision = compute_chrome_decision(custom_enabled, on_ytm, fullscreen, mini_player_active);
    let css = if decision.show_custom_titlebar { CHROME_CSS.to_string() } else { String::new() };
    let payload = ChromePayload {
        visible: decision.show_custom_titlebar,
        maximized,
        theater_active,
        mini_player_active,
        css,
    };
    (decision, payload)
}

pub fn current_payload(app: &AppHandle) -> ChromePayload {
    build_payload(app, None).1
}

pub fn sync_main_window(app: &AppHandle) {
    sync_main_window_with_fullscreen(app, None);
}

pub fn sync_main_window_with_fullscreen(app: &AppHandle, fullscreen_override: Option<bool>) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let fullscreen = fullscreen_override.unwrap_or_else(|| win.is_fullscreen().unwrap_or(false));
    let (decision, payload) = build_payload(app, Some(fullscreen));

    if !fullscreen {
        let state_differs = app
            .try_state::<AppState>()
            .map(|s| s.chrome.take_last_decorations_mismatch(decision.native_decorations))
            .unwrap_or(true);
        let window_differs = win.is_decorated().ok() != Some(decision.native_decorations);
        if state_differs || window_differs {
            if let Err(e) = win.set_decorations(decision.native_decorations) {
                tracing::debug!(error = %e, "failed to update window decorations");
            } else if let Some(state) = app.try_state::<AppState>() {
                state.chrome.set_last_decorations(decision.native_decorations);
            }
        }
    }

    let Ok(json) = serde_json::to_string(&payload) else {
        return;
    };
    let js = format!("window.__KMUSIC_APPLY_CHROME__?.({json});");
    if let Err(e) = win.eval(&js) {
        tracing::debug!(error = %e, "failed to apply chrome payload to main webview");
    }
}

pub fn on_navigation_origin_changed(app: &AppHandle, on_ytm: bool) {
    let changed = app.try_state::<AppState>().map(|s| s.chrome.set_on_ytm(on_ytm)).unwrap_or(true);
    if changed || !on_ytm {
        sync_main_window(app);
    }
}

pub fn on_window_resized(app: &AppHandle) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let maximized = win.is_maximized().unwrap_or(false);
    let changed =
        app.try_state::<AppState>().map(|s| s.chrome.update_maximized(maximized)).unwrap_or(false);
    if changed {
        sync_main_window(app);
    }
}

pub fn toggle_custom_titlebar(app: &AppHandle) -> Option<bool> {
    let updated = crate::update_config(app, |cfg| {
        cfg.custom_titlebar_enabled = !cfg.custom_titlebar_enabled;
    })?;
    sync_main_window(app);
    tray::refresh_menu(app);
    themes::notify_panel_refresh(app);
    Some(updated.custom_titlebar_enabled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chrome_decision_truth_table() {
        assert_eq!(
            compute_chrome_decision(true, true, false, false),
            ChromeDecision { show_custom_titlebar: true, native_decorations: false }
        );
        assert_eq!(
            compute_chrome_decision(true, false, false, false),
            ChromeDecision { show_custom_titlebar: false, native_decorations: true }
        );
        assert_eq!(
            compute_chrome_decision(true, true, true, false),
            ChromeDecision { show_custom_titlebar: false, native_decorations: false }
        );
        assert_eq!(
            compute_chrome_decision(true, true, false, true),
            ChromeDecision { show_custom_titlebar: false, native_decorations: true }
        );
        assert_eq!(
            compute_chrome_decision(false, true, false, false),
            ChromeDecision { show_custom_titlebar: false, native_decorations: true }
        );
        assert_eq!(
            compute_chrome_decision(false, false, false, false),
            ChromeDecision { show_custom_titlebar: false, native_decorations: true }
        );
    }

    #[test]
    fn chrome_css_passes_strict_css_sanitizer() {
        let sanitized = crate::css_sanitize::sanitize_css(CHROME_CSS);
        assert_eq!(sanitized.report.blocked_count, 0);
        assert_eq!(sanitized.report.warning_count, 0);
    }

    #[test]
    fn chrome_css_defines_titlebar_and_layout_offsets() {
        assert!(CHROME_CSS.contains("--kmusic-titlebar-height: 36px;"));
        assert!(CHROME_CSS.contains("#kmusic-titlebar"));
        assert!(CHROME_CSS.contains("ytmusic-nav-bar"));
        assert!(CHROME_CSS.contains("#nav-bar-divider.ytmusic-app-layout"));
        assert!(CHROME_CSS.contains("#guide-wrapper.ytmusic-app-layout"));
        assert!(CHROME_CSS.contains("#mini-guide.ytmusic-app-layout"));
        assert!(CHROME_CSS.contains("ytmusic-player-page"));
        assert!(CHROME_CSS.contains(".kmusic-tb-close:hover"));
    }
}
