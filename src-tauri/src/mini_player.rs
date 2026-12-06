use std::sync::Mutex;

use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize};

use crate::{tray, AppState};

pub const NORMAL_MIN_WIDTH: f64 = 680.0;
pub const NORMAL_MIN_HEIGHT: f64 = 560.0;
pub const NORMAL_DEFAULT_WIDTH: f64 = 1280.0;
pub const NORMAL_DEFAULT_HEIGHT: f64 = 820.0;

pub const MINI_WIDTH: f64 = 440.0;
pub const MINI_HEIGHT: f64 = 148.0;
pub const MINI_MIN_WIDTH: f64 = 360.0;
pub const MINI_MIN_HEIGHT: f64 = 124.0;

const MINI_MARGIN_RIGHT_LOGICAL: f64 = 24.0;
const MINI_MARGIN_BOTTOM_LOGICAL: f64 = 64.0;

const MINI_PLAYER_CSS: &str = r#"/* KMusic Mini-Player Mode */
html,
body {
  overflow: hidden !important;
}

ytmusic-nav-bar,
#nav-bar-background,
#guide-wrapper.ytmusic-app-layout,
ytmusic-guide-renderer,
#browse-page,
ytmusic-browse-response,
ytmusic-search-page,
#mini-guide-background {
  display: none !important;
}

ytmusic-player-page {
  visibility: hidden !important;
  pointer-events: none !important;
  opacity: 0 !important;
  height: 0 !important;
  overflow: hidden !important;
}

ytmusic-player-bar {
  position: fixed !important;
  inset: 0 !important;
  width: 100vw !important;
  height: 100vh !important;
  min-height: 0 !important;
  display: grid !important;
  grid-template-columns: 1fr !important;
  grid-template-rows: auto 1fr !important;
  grid-template-areas: none !important;
  align-content: center !important;
  column-gap: 0 !important;
  row-gap: 0 !important;
  padding: 12px 14px 10px !important;
  box-sizing: border-box !important;
  border-top: none !important;
}

ytmusic-player-bar .middle-controls {
  grid-column: 1 !important;
  grid-row: 1 !important;
  justify-self: stretch !important;
  width: 100% !important;
  margin: 0 !important;
}

ytmusic-player-bar .left-controls {
  grid-column: 1 !important;
  grid-row: 2 !important;
  justify-self: center !important;
  width: auto !important;
  margin: 0 !important;
}

ytmusic-player-bar .right-controls,
ytmusic-player-bar .time-info {
  display: none !important;
}

#progress-bar.ytmusic-player-bar {
  position: fixed !important;
  grid-column: auto !important;
  grid-row: auto !important;
  left: 0 !important;
  right: 0 !important;
  bottom: 0 !important;
  top: auto !important;
  width: 100vw !important;
  max-width: none !important;
  margin: 0 !important;
}
"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavedGeometry {
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub maximized: bool,
}

#[derive(Default)]
struct Inner {
    active: bool,
    saved: Option<SavedGeometry>,
}

#[derive(Default)]
pub struct MiniPlayerState {
    inner: Mutex<Inner>,
}

impl MiniPlayerState {
    pub fn is_active(&self) -> bool {
        self.inner.lock().map(|g| g.active).unwrap_or(false)
    }

    pub fn current_css(&self) -> &'static str {
        if self.is_active() {
            MINI_PLAYER_CSS
        } else {
            ""
        }
    }

    fn enter(&self, saved: Option<SavedGeometry>) -> bool {
        let Ok(mut guard) = self.inner.lock() else {
            return false;
        };
        guard.active = true;
        if guard.saved.is_none() {
            guard.saved = saved;
        }
        true
    }

    fn exit(&self) -> Option<SavedGeometry> {
        let Ok(mut guard) = self.inner.lock() else {
            return None;
        };
        guard.active = false;
        guard.saved.take()
    }
}

pub fn compute_mini_position(
    mon_pos: (i32, i32),
    mon_size: (u32, u32),
    mini_size: (u32, u32),
    margin_right: u32,
    margin_bottom: u32,
) -> (i32, i32) {
    let offset_x = mon_size.0.saturating_sub(mini_size.0.saturating_add(margin_right));
    let offset_y = mon_size.1.saturating_sub(mini_size.1.saturating_add(margin_bottom));
    let x = mon_pos.0.saturating_add(i32::try_from(offset_x).unwrap_or(i32::MAX));
    let y = mon_pos.1.saturating_add(i32::try_from(offset_y).unwrap_or(i32::MAX));
    (x, y)
}

pub fn apply_css_to_main(app: &AppHandle, active: bool) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let css = if active { MINI_PLAYER_CSS } else { "" };
    let Ok(json) = serde_json::to_string(css) else {
        return;
    };
    let js = format!("window.__KMUSIC_APPLY_MINI_PLAYER__?.({json});");
    if let Err(e) = win.eval(&js) {
        tracing::debug!(error = %e, "failed to apply mini-player css");
    }
}

pub fn reapply(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    apply_css_to_main(app, state.mini_player.is_active());
}

pub fn exit_if_active(app: &AppHandle) -> bool {
    let Some(win) = app.get_webview_window("main") else {
        return false;
    };
    let Some(state) = app.try_state::<AppState>() else {
        return false;
    };
    if !state.mini_player.is_active() {
        return false;
    }

    let saved = state.mini_player.exit();
    apply_css_to_main(app, false);
    crate::chrome::sync_main_window(app);
    let _ = win.set_always_on_top(false);
    let _ = win.set_min_size(Some(LogicalSize::new(NORMAL_MIN_WIDTH, NORMAL_MIN_HEIGHT)));

    if let Some(geom) = saved {
        let _ = win.set_size(PhysicalSize::new(geom.width, geom.height));
        let _ = win.set_position(PhysicalPosition::new(geom.x, geom.y));
        if geom.maximized {
            let _ = win.maximize();
        }
    } else {
        let _ = win.set_size(LogicalSize::new(NORMAL_DEFAULT_WIDTH, NORMAL_DEFAULT_HEIGHT));
    }

    tray::refresh_menu(app);
    true
}

pub fn toggle(app: &AppHandle) -> bool {
    if exit_if_active(app) {
        return false;
    }

    let Some(win) = app.get_webview_window("main") else {
        return false;
    };
    let Some(state) = app.try_state::<AppState>() else {
        return false;
    };

    crate::theater::exit_if_active(app);
    crate::theater::exit_fullscreen_if_active(app);

    let maximized = win.is_maximized().unwrap_or(false);
    let saved = match (win.inner_size(), win.outer_position()) {
        (Ok(size), Ok(pos)) => Some(SavedGeometry {
            width: size.width.max(1),
            height: size.height.max(1),
            x: pos.x,
            y: pos.y,
            maximized,
        }),
        _ => None,
    };

    state.mini_player.enter(saved);
    crate::chrome::sync_main_window(app);

    let _ = win.show();
    let _ = win.unminimize();
    if maximized {
        let _ = win.unmaximize();
    }

    let _ = win.set_min_size(Some(LogicalSize::new(MINI_MIN_WIDTH, MINI_MIN_HEIGHT)));
    let _ = win.set_size(LogicalSize::new(MINI_WIDTH, MINI_HEIGHT));
    let _ = win.set_always_on_top(true);

    if let Ok(Some(mon)) = win.current_monitor() {
        let scale = mon.scale_factor();
        let mini_phys = (
            (MINI_WIDTH * scale).round().max(1.0) as u32,
            (MINI_HEIGHT * scale).round().max(1.0) as u32,
        );
        let margin_r = (MINI_MARGIN_RIGHT_LOGICAL * scale).round().max(0.0) as u32;
        let margin_b = (MINI_MARGIN_BOTTOM_LOGICAL * scale).round().max(0.0) as u32;
        let (x, y) = compute_mini_position(
            (mon.position().x, mon.position().y),
            (mon.size().width, mon.size().height),
            mini_phys,
            margin_r,
            margin_b,
        );
        let _ = win.set_position(PhysicalPosition::new(x, y));
    }

    apply_css_to_main(app, true);
    tray::refresh_menu(app);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_enter_exit_round_trip() {
        let state = MiniPlayerState::default();
        assert!(!state.is_active());
        assert!(state.current_css().is_empty());

        let initial = SavedGeometry { width: 1280, height: 820, x: 100, y: 80, maximized: true };
        assert!(state.enter(Some(initial)));
        assert!(state.is_active());
        assert!(!state.current_css().is_empty());

        // Re-entering preserves the first saved geometry
        let overwrite = SavedGeometry { width: 440, height: 148, x: 0, y: 0, maximized: false };
        assert!(state.enter(Some(overwrite)));
        assert_eq!(state.exit(), Some(initial));
        assert!(!state.is_active());
        assert!(state.current_css().is_empty());
        assert_eq!(state.exit(), None);
    }

    #[test]
    fn compute_mini_position_places_bottom_right_and_clamps() {
        // Primary 1920x1080 monitor at origin
        assert_eq!(compute_mini_position((0, 0), (1920, 1080), (440, 148), 24, 64), (1456, 868));

        // Secondary monitor to the left with negative X
        assert_eq!(
            compute_mini_position((-1920, 0), (1920, 1080), (440, 148), 24, 64),
            (-464, 868)
        );

        // Tiny monitor smaller than mini window + margins clamps cleanly to monitor origin
        assert_eq!(compute_mini_position((50, 40), (300, 120), (440, 148), 24, 64), (50, 40));
    }

    #[test]
    fn mini_player_css_preserves_player_page_mount() {
        assert!(MINI_PLAYER_CSS.contains("ytmusic-player-bar"));
        assert!(MINI_PLAYER_CSS.contains("ytmusic-player-page"));
        assert!(MINI_PLAYER_CSS.contains("visibility: hidden"));
        assert!(MINI_PLAYER_CSS.contains("grid-column: 1"));
        assert!(MINI_PLAYER_CSS.contains("grid-template-areas: none"));

        let sanitized = crate::css_sanitize::sanitize_css(MINI_PLAYER_CSS);
        assert_eq!(sanitized.report.blocked_count, 0);
        assert_eq!(sanitized.report.warning_count, 0);

        // Verify ytmusic-player-page block does not set display: none (keeps <video> mounted)
        let page_start = MINI_PLAYER_CSS.find("ytmusic-player-page").expect("player page rule");
        let page_end = MINI_PLAYER_CSS[page_start..].find('}').expect("closing brace");
        let page_rule = &MINI_PLAYER_CSS[page_start..page_start + page_end];
        assert!(!page_rule.contains("display: none"));
    }
}
