use std::sync::Mutex;

use tauri::{AppHandle, Manager};

use crate::{mini_player, tray, AppState};

pub const THEATER_CSS: &str = r#"/* KMusic Theater / Lyrics Focus Mode */
ytmusic-app-layout[player-page-open] {
  --ytmusic-nav-bar-height: 0px !important;
  --ytmusic-guide-width: 0px !important;
}

ytmusic-app-layout[player-page-open] ytmusic-nav-bar,
ytmusic-app-layout[player-page-open] #nav-bar-background,
ytmusic-app-layout[player-page-open] #guide-wrapper.ytmusic-app-layout,
ytmusic-app-layout[player-page-open] ytmusic-guide-renderer,
ytmusic-app-layout[player-page-open] #mini-guide-background {
  display: none !important;
}

ytmusic-app-layout[player-page-open] ytmusic-player-page {
  position: fixed !important;
  top: var(--kmusic-titlebar-height, 0px) !important;
  left: 0 !important;
  right: 0 !important;
  bottom: var(--ytmusic-player-bar-height, 72px) !important;
  width: 100vw !important;
  height: calc(
    100vh - var(--kmusic-titlebar-height, 0px) - var(--ytmusic-player-bar-height, 72px)
  ) !important;
  margin: 0 !important;
  padding: 0 !important;
  z-index: 2 !important;
  background: radial-gradient(
      ellipse at 28% 35%,
      var(--kmusic-bg-tint, rgba(var(--kmusic-accent-rgb, 152, 144, 255), 0.14)) 0%,
      transparent 65%
    ),
    var(--kmusic-bg, #09090d) !important;
}

ytmusic-app-layout[player-page-open] ytmusic-player-page .content.ytmusic-player-page {
  display: grid !important;
  grid-template-columns: minmax(280px, 40%) minmax(0, 1fr) !important;
  gap: clamp(20px, 3vw, 56px) !important;
  align-items: center !important;
  width: 100% !important;
  max-width: 1680px !important;
  height: 100% !important;
  margin: 0 auto !important;
  padding: clamp(20px, 3vh, 44px) clamp(24px, 4vw, 64px) !important;
  box-sizing: border-box !important;
}

ytmusic-app-layout[player-page-open] ytmusic-player-page #main-panel.ytmusic-player-page {
  display: flex !important;
  flex-direction: column !important;
  align-items: center !important;
  justify-content: center !important;
  width: 100% !important;
  max-width: 560px !important;
  height: auto !important;
  max-height: 100% !important;
  margin: 0 auto !important;
  padding: 0 !important;
}

ytmusic-app-layout[player-page-open] ytmusic-player-page #main-panel ytmusic-player#player {
  width: 100% !important;
  max-height: min(62vh, 520px) !important;
  border-radius: 16px !important;
  overflow: hidden !important;
  box-shadow: 0 24px 64px rgba(0, 0, 0, 0.55) !important;
}

ytmusic-app-layout[player-page-open] ytmusic-player-page #side-panel.ytmusic-player-page {
  display: flex !important;
  flex-direction: column !important;
  width: 100% !important;
  max-width: 100% !important;
  min-width: 0 !important;
  height: 100% !important;
  max-height: 100% !important;
  margin: 0 !important;
  padding: 0 !important;
  overflow: hidden !important;
}

ytmusic-app-layout[player-page-open] ytmusic-player-page tp-yt-paper-tabs.tab-header-container {
  opacity: 0.72 !important;
  transition: opacity 180ms ease !important;
}

ytmusic-app-layout[player-page-open] ytmusic-player-page tp-yt-paper-tabs.tab-header-container:hover {
  opacity: 1 !important;
}

ytmusic-app-layout[player-page-open] ytmusic-player-page #tab-renderer,
ytmusic-app-layout[player-page-open] ytmusic-player-page ytmusic-tab-renderer {
  flex: 1 1 auto !important;
  overflow-y: auto !important;
  scroll-behavior: smooth !important;
  padding: 12px 16px 64px 4px !important;
}

ytmusic-app-layout[player-page-open]
  ytmusic-player-page
  ytmusic-description-shelf-renderer
  .description.ytmusic-description-shelf-renderer,
ytmusic-app-layout[player-page-open]
  ytmusic-player-page
  ytmusic-tab-renderer
  yt-formatted-string.non-expandable.description {
  font-size: clamp(1.25rem, 2.05vw, 2rem) !important;
  line-height: 1.65 !important;
  font-weight: 500 !important;
  letter-spacing: -0.01em !important;
  color: var(--kmusic-text, rgba(255, 255, 255, 0.94)) !important;
  max-width: 36ch !important;
  white-space: pre-line !important;
}

ytmusic-app-layout[player-page-open]
  ytmusic-player-page
  ytmusic-description-shelf-renderer
  .footer.ytmusic-description-shelf-renderer {
  margin-top: 28px !important;
  font-size: 0.85rem !important;
  opacity: 0.52 !important;
}

ytmusic-app-layout[player-page-open] ytmusic-player-page ytmusic-message-renderer {
  font-size: 1.1rem !important;
  opacity: 0.72 !important;
}

ytmusic-app-layout[player-page-open] ytmusic-player-bar {
  background: var(--kmusic-bar, rgba(14, 14, 20, 0.84)) !important;
  backdrop-filter: blur(20px) saturate(140%) !important;
  border-top: 1px solid var(--kmusic-border, rgba(255, 255, 255, 0.08)) !important;
}

@media (max-width: 900px) {
  ytmusic-app-layout[player-page-open] ytmusic-player-page .content.ytmusic-player-page {
    grid-template-columns: 1fr !important;
    grid-template-rows: auto minmax(0, 1fr) !important;
    padding: 16px 20px !important;
    gap: 16px !important;
  }

  ytmusic-app-layout[player-page-open] ytmusic-player-page #main-panel ytmusic-player#player {
    max-height: 30vh !important;
    max-width: 320px !important;
  }

  ytmusic-app-layout[player-page-open]
    ytmusic-player-page
    ytmusic-description-shelf-renderer
    .description.ytmusic-description-shelf-renderer,
  ytmusic-app-layout[player-page-open]
    ytmusic-player-page
    ytmusic-tab-renderer
    yt-formatted-string.non-expandable.description {
    font-size: clamp(1.1rem, 3.6vw, 1.45rem) !important;
    max-width: 100% !important;
  }
}
"#;

#[derive(Default)]
pub struct TheaterState {
    inner: Mutex<bool>,
}

impl TheaterState {
    pub fn is_active(&self) -> bool {
        self.inner.lock().map(|g| *g).unwrap_or(false)
    }

    pub fn current_css(&self) -> &'static str {
        if self.is_active() {
            THEATER_CSS
        } else {
            ""
        }
    }

    fn set_active(&self, active: bool) -> bool {
        let Ok(mut guard) = self.inner.lock() else {
            return false;
        };
        let prev = *guard;
        *guard = active;
        prev
    }
}

pub fn apply_css_to_main(app: &AppHandle, active: bool, focus_lyrics: bool) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let css = if active { THEATER_CSS } else { "" };
    let Ok(json) = serde_json::to_string(css) else {
        return;
    };
    let js = format!("window.__KMUSIC_APPLY_THEATER__?.({json}, {focus_lyrics});");
    if let Err(e) = win.eval(&js) {
        tracing::debug!(error = %e, "failed to apply theater css");
    }
}

pub fn reapply(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    apply_css_to_main(app, state.theater.is_active(), false);
}

pub fn exit_if_active(app: &AppHandle) -> bool {
    let Some(state) = app.try_state::<AppState>() else {
        return false;
    };
    if !state.theater.is_active() {
        return false;
    }
    state.theater.set_active(false);
    apply_css_to_main(app, false, false);
    crate::chrome::sync_main_window(app);
    tray::refresh_menu(app);
    true
}

pub fn toggle(app: &AppHandle) -> bool {
    let Some(win) = app.get_webview_window("main") else {
        return false;
    };
    let Some(state) = app.try_state::<AppState>() else {
        return false;
    };

    if state.theater.is_active() {
        state.theater.set_active(false);
        apply_css_to_main(app, false, false);
        crate::chrome::sync_main_window(app);
        tray::refresh_menu(app);
        return false;
    }

    mini_player::exit_if_active(app);
    let _ = win.show();
    let _ = win.unminimize();

    state.theater.set_active(true);
    apply_css_to_main(app, true, true);
    crate::chrome::sync_main_window(app);
    tray::refresh_menu(app);
    true
}

pub fn is_fullscreen(app: &AppHandle) -> bool {
    app.get_webview_window("main").and_then(|w| w.is_fullscreen().ok()).unwrap_or(false)
}

pub fn exit_fullscreen_if_active(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        if win.is_fullscreen().unwrap_or(false) {
            let _ = win.set_fullscreen(false);
            crate::chrome::sync_main_window_with_fullscreen(app, Some(false));
        }
    }
}

pub fn toggle_fullscreen(app: &AppHandle) -> bool {
    let Some(win) = app.get_webview_window("main") else {
        return false;
    };

    if win.is_fullscreen().unwrap_or(false) {
        let _ = win.set_fullscreen(false);
        crate::chrome::sync_main_window_with_fullscreen(app, Some(false));
        tray::refresh_menu(app);
        return false;
    }

    mini_player::exit_if_active(app);
    let _ = win.show();
    let _ = win.unminimize();
    let _ = win.set_fullscreen(true);
    crate::chrome::sync_main_window_with_fullscreen(app, Some(true));
    tray::refresh_menu(app);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_toggle_and_css_round_trip() {
        let state = TheaterState::default();
        assert!(!state.is_active());
        assert!(state.current_css().is_empty());

        assert!(!state.set_active(true));
        assert!(state.is_active());
        assert_eq!(state.current_css(), THEATER_CSS);

        assert!(state.set_active(false));
        assert!(!state.is_active());
        assert!(state.current_css().is_empty());
    }

    #[test]
    fn theater_css_passes_strict_css_sanitizer() {
        let sanitized = crate::css_sanitize::sanitize_css(THEATER_CSS);
        assert_eq!(sanitized.report.blocked_count, 0);
        assert_eq!(sanitized.report.warning_count, 0);
    }

    #[test]
    fn theater_css_scopes_hiding_to_open_player_and_styles_lyrics() {
        assert!(THEATER_CSS.contains("ytmusic-app-layout[player-page-open]"));
        assert!(THEATER_CSS.contains("ytmusic-player-page"));
        assert!(THEATER_CSS.contains("#main-panel"));
        assert!(THEATER_CSS.contains("#side-panel"));
        assert!(THEATER_CSS.contains("ytmusic-description-shelf-renderer"));
        assert!(THEATER_CSS.contains("@media (max-width: 900px)"));
        assert!(THEATER_CSS.contains("--kmusic-bg-tint"));

        let page_start = THEATER_CSS
            .find("ytmusic-app-layout[player-page-open] ytmusic-player-page {")
            .expect("player page rule");
        let page_end = THEATER_CSS[page_start..].find('}').expect("closing brace");
        let page_rule = &THEATER_CSS[page_start..page_start + page_end];
        assert!(!page_rule.contains("display: none"));
    }
}
