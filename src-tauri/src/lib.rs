mod adaptive;
mod autostart;
mod chrome;
mod config;
mod css_sanitize;
mod discord;
mod dpapi;
mod mini_player;
mod presets;
mod scrobbler;
mod session;
mod shortcuts;
mod taskbar;
mod theater;
mod theme_profiles;
mod themes;
mod tray;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use notify::RecommendedWatcher;
use tauri::webview::PageLoadEvent;
use tauri::window::Color;
use tauri::{
    AppHandle, Manager, State, Webview, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};
use tauri_plugin_opener::OpenerExt;

use adaptive::AdaptiveHandle;
use chrome::{ChromePayload, ChromeState};
use config::AppConfig;
use css_sanitize::CssValidationReport;
use discord::{DiscordHandle, MediaSnapshot};
use mini_player::MiniPlayerState;
use scrobbler::{ScrobblerHandle, ScrobblerStatus};
use taskbar::TaskbarHandle;
use theater::TheaterState;
use theme_profiles::{ProfileSource, ProfileVariant, ThemeProfilesState};
use themes::{QuickCssState, ThemesPanelState};

pub(crate) const YTM_URL: &str = "https://music.youtube.com/";
const BRIDGE_JS: &str = include_str!("../assets/bridge.js");

pub struct AppState {
    pub config_dir: PathBuf,
    pub config: Mutex<AppConfig>,
    pub adaptive: AdaptiveHandle,
    pub chrome: ChromeState,
    pub discord: DiscordHandle,
    pub scrobbler: ScrobblerHandle,
    pub mini_player: MiniPlayerState,
    pub taskbar: TaskbarHandle,
    pub theater: TheaterState,
    pub theme_profiles: ThemeProfilesState,
    pub _watcher: Mutex<Option<RecommendedWatcher>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MediaAction {
    Previous,
    PlayPause,
    Next,
}

impl MediaAction {
    fn as_str(self) -> &'static str {
        match self {
            Self::Previous => "prev",
            Self::PlayPause => "play_pause",
            Self::Next => "next",
        }
    }
}

pub(crate) fn dispatch_media_action(app: &AppHandle, action: MediaAction) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let js = format!("window.__KMUSIC_MEDIA_ACTION__?.(\"{}\");", action.as_str());
    if let Err(e) = win.eval(&js) {
        tracing::debug!(error = %e, "failed to dispatch media action to main webview");
    }
}

fn is_ytm_url(url: &tauri::Url) -> bool {
    url.scheme() == "https" && url.host_str() == Some("music.youtube.com")
}

fn is_ytm_origin(webview: &Webview) -> bool {
    webview.label() == "main" && webview.url().ok().as_ref().is_some_and(is_ytm_url)
}

fn is_local_app_url(url: &tauri::Url) -> bool {
    match url.scheme() {
        "tauri" => url.host_str() == Some("localhost"),
        "http" | "https" => url.host_str() == Some("tauri.localhost"),
        _ => false,
    }
}

fn is_themes_window(webview: &Webview) -> bool {
    webview.label() == "themes" && webview.url().ok().as_ref().is_some_and(is_local_app_url)
}

pub(crate) fn update_config(
    app: &AppHandle,
    mutate: impl FnOnce(&mut AppConfig),
) -> Option<AppConfig> {
    let state = app.try_state::<AppState>()?;
    let snapshot = {
        let mut guard = state.config.lock().ok()?;
        mutate(&mut guard);
        guard.clone()
    };
    if let Err(e) = config::save(&state.config_dir, &snapshot) {
        tracing::warn!(error = %e, "failed to save config.json");
    }
    Some(snapshot)
}

#[derive(Clone, Copy)]
enum PanelTab {
    Themes,
    Presets,
    QuickCss,
    Scrobbling,
}

impl PanelTab {
    fn as_str(self) -> &'static str {
        match self {
            Self::Themes => "themes",
            Self::Presets => "presets",
            Self::QuickCss => "quickcss",
            Self::Scrobbling => "scrobbling",
        }
    }
}

pub(crate) fn open_themes_panel(app: &AppHandle) {
    open_themes_panel_tab(app, PanelTab::Themes);
}

pub(crate) fn open_presets_panel(app: &AppHandle) {
    open_themes_panel_tab(app, PanelTab::Presets);
}

pub(crate) fn open_quick_css_editor(app: &AppHandle) {
    open_themes_panel_tab(app, PanelTab::QuickCss);
}

pub(crate) fn open_scrobbling_panel(app: &AppHandle) {
    open_themes_panel_tab(app, PanelTab::Scrobbling);
}

static THEMES_WINDOW_OPENING: AtomicBool = AtomicBool::new(false);

struct ThemesWindowOpeningGuard;

impl ThemesWindowOpeningGuard {
    fn try_acquire() -> Option<Self> {
        THEMES_WINDOW_OPENING
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| Self)
    }
}

impl Drop for ThemesWindowOpeningGuard {
    fn drop(&mut self) {
        THEMES_WINDOW_OPENING.store(false, Ordering::SeqCst);
    }
}

fn focus_themes_window(app: &AppHandle, win: &WebviewWindow, tab_name: &str) {
    let _ = win.show();
    let _ = win.unminimize();
    let _ = win.set_focus();
    themes::notify_panel_refresh(app);
    let js = format!("window.__KMUSIC_SELECT_TAB__?.(\"{tab_name}\");");
    let _ = win.eval(&js);
}

fn open_themes_panel_tab(app: &AppHandle, tab: PanelTab) {
    let tab_name = tab.as_str();
    if let Some(win) = app.get_webview_window("themes") {
        focus_themes_window(app, &win, tab_name);
        return;
    }

    let Some(guard) = ThemesWindowOpeningGuard::try_acquire() else {
        return;
    };

    let app_handle = app.clone();
    let is_default_tab = matches!(tab, PanelTab::Themes);
    let spawned = std::thread::Builder::new().name("kmusic-open-themes".into()).spawn(move || {
        let _guard = guard;
        if let Some(win) = app_handle.get_webview_window("themes") {
            focus_themes_window(&app_handle, &win, tab_name);
            return;
        }

        let url = WebviewUrl::App("themes.html".into());
        let mut builder = WebviewWindowBuilder::new(&app_handle, "themes", url)
            .title("KMusic — Themes & QuickCSS")
            .inner_size(740.0, 660.0)
            .min_inner_size(500.0, 440.0)
            .background_color(Color(11, 17, 26, 255))
            .center()
            .on_navigation(is_local_app_url);

        if !is_default_tab {
            let script = format!("window.__KMUSIC_INITIAL_TAB__ = \"{tab_name}\";");
            builder = builder.initialization_script(script);
        }

        if let Err(e) = builder.build() {
            tracing::warn!(error = %e, "failed to open themes panel window");
        }
    });

    if let Err(e) = spawned {
        tracing::warn!(error = %e, "failed to spawn themes window thread");
    }
}

fn current_panel_state(app: &AppHandle) -> Result<ThemesPanelState, String> {
    let state = app.try_state::<AppState>().ok_or_else(|| "app state unavailable".to_string())?;
    let raw = state.config.lock().map(|g| g.clone()).unwrap_or_default();
    let variant = theme_profiles::current_variant(app);
    let effective = theme_profiles::effective_config(&raw, variant);
    let mut panel = themes::panel_state(&state.config_dir, &effective);
    panel.profiles = theme_profiles::status(&raw, variant, state.theme_profiles.system());
    Ok(panel)
}

fn sync_themes_everywhere(app: &AppHandle) {
    themes::reload_and_apply(app);
    tray::refresh_menu(app);
}

fn open_local_path(app: &AppHandle, path: &std::path::Path) -> Result<(), String> {
    let target = path.to_string_lossy();
    app.opener().open_path(target.as_ref(), None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn kmusic_get_css(app: AppHandle, webview: Webview) -> Result<String, String> {
    if !is_ytm_origin(&webview) {
        return Err("forbidden origin".into());
    }
    let state = app.try_state::<AppState>().ok_or_else(|| "app state unavailable".to_string())?;
    let cfg = theme_profiles::effective_config_for(&app);
    Ok(themes::build_css_bundle(&state.config_dir, &cfg))
}

#[tauri::command]
fn kmusic_get_adaptive_css(webview: Webview, state: State<'_, AppState>) -> Result<String, String> {
    if !is_ytm_origin(&webview) {
        return Err("forbidden origin".into());
    }
    Ok(state.adaptive.current_css())
}

#[tauri::command]
fn kmusic_get_mini_player_css(
    webview: Webview,
    state: State<'_, AppState>,
) -> Result<String, String> {
    if !is_ytm_origin(&webview) {
        return Err("forbidden origin".into());
    }
    Ok(state.mini_player.current_css().to_string())
}

#[tauri::command]
fn kmusic_toggle_mini_player(app: AppHandle, webview: Webview) -> Result<bool, String> {
    if !is_ytm_origin(&webview) {
        return Err("forbidden origin".into());
    }
    Ok(mini_player::toggle(&app))
}

#[tauri::command]
fn kmusic_get_theater_css(webview: Webview, state: State<'_, AppState>) -> Result<String, String> {
    if !is_ytm_origin(&webview) {
        return Err("forbidden origin".into());
    }
    Ok(state.theater.current_css().to_string())
}

#[tauri::command]
fn kmusic_toggle_theater(app: AppHandle, webview: Webview) -> Result<bool, String> {
    if !is_ytm_origin(&webview) {
        return Err("forbidden origin".into());
    }
    Ok(theater::toggle(&app))
}

#[tauri::command]
fn kmusic_toggle_fullscreen(app: AppHandle, webview: Webview) -> Result<bool, String> {
    if !is_ytm_origin(&webview) {
        return Err("forbidden origin".into());
    }
    Ok(theater::toggle_fullscreen(&app))
}

#[tauri::command]
fn kmusic_update_media(
    webview: Webview,
    state: State<'_, AppState>,
    snapshot: MediaSnapshot,
) -> Result<(), String> {
    if !is_ytm_origin(&webview) {
        return Err("forbidden origin".into());
    }
    state.taskbar.set_playing(snapshot.playing);
    state.adaptive.update_artwork(snapshot.artwork_url.clone());
    state.scrobbler.update_media(snapshot.clone());
    state.discord.update_media(snapshot);
    Ok(())
}

fn main_window(app: &AppHandle) -> Result<WebviewWindow, String> {
    app.get_webview_window("main").ok_or_else(|| "main window unavailable".to_string())
}

#[tauri::command]
fn kmusic_get_chrome_state(app: AppHandle, webview: Webview) -> Result<ChromePayload, String> {
    if !is_ytm_origin(&webview) {
        return Err("forbidden origin".into());
    }
    Ok(chrome::current_payload(&app))
}

#[tauri::command]
fn kmusic_window_minimize(app: AppHandle, webview: Webview) -> Result<(), String> {
    if !is_ytm_origin(&webview) {
        return Err("forbidden origin".into());
    }
    main_window(&app)?.minimize().map_err(|e| e.to_string())
}

#[tauri::command]
fn kmusic_window_toggle_maximize(app: AppHandle, webview: Webview) -> Result<bool, String> {
    if !is_ytm_origin(&webview) {
        return Err("forbidden origin".into());
    }
    let win = main_window(&app)?;
    let currently_maximized = win.is_maximized().unwrap_or(false);
    if currently_maximized {
        win.unmaximize().map_err(|e| e.to_string())?;
    } else {
        win.maximize().map_err(|e| e.to_string())?;
    }
    chrome::sync_main_window(&app);
    Ok(win.is_maximized().unwrap_or(!currently_maximized))
}

#[tauri::command]
fn kmusic_window_close(
    app: AppHandle,
    webview: Webview,
    state: State<'_, AppState>,
) -> Result<(), String> {
    if !is_ytm_origin(&webview) {
        return Err("forbidden origin".into());
    }
    let win = main_window(&app)?;
    let minimize_to_tray = state.config.lock().map(|g| g.minimize_to_tray).unwrap_or(true);
    if minimize_to_tray {
        win.hide().map_err(|e| e.to_string())
    } else {
        win.close().map_err(|e| e.to_string())
    }
}

#[tauri::command]
fn kmusic_window_start_dragging(app: AppHandle, webview: Webview) -> Result<(), String> {
    if !is_ytm_origin(&webview) {
        return Err("forbidden origin".into());
    }
    main_window(&app)?.start_dragging().map_err(|e| e.to_string())
}

#[tauri::command]
fn kmusic_open_scrobbling_panel(app: AppHandle, webview: Webview) -> Result<(), String> {
    if !is_ytm_origin(&webview) {
        return Err("forbidden origin".into());
    }
    open_scrobbling_panel(&app);
    Ok(())
}

#[tauri::command]
fn kmusic_open_themes_panel(app: AppHandle, webview: Webview) -> Result<(), String> {
    if !is_ytm_origin(&webview) {
        return Err("forbidden origin".into());
    }
    open_themes_panel(&app);
    Ok(())
}

#[tauri::command]
fn kmusic_open_quick_css_editor(app: AppHandle, webview: Webview) -> Result<(), String> {
    if !is_ytm_origin(&webview) {
        return Err("forbidden origin".into());
    }
    open_quick_css_editor(&app);
    Ok(())
}

#[tauri::command]
fn kmusic_quick_css_get(
    webview: Webview,
    state: State<'_, AppState>,
) -> Result<QuickCssState, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    let cfg = state.config.lock().map(|g| g.clone()).unwrap_or_default();
    Ok(themes::read_quick_css(&state.config_dir, &cfg))
}

#[tauri::command]
fn kmusic_quick_css_preview(
    app: AppHandle,
    webview: Webview,
    css: String,
) -> Result<CssValidationReport, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    themes::apply_quick_css_preview(&app, &css)
}

#[tauri::command]
fn kmusic_quick_css_validate(webview: Webview, css: String) -> Result<CssValidationReport, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    themes::validate_and_analyze_quick_css(&css)
}

#[tauri::command]
fn kmusic_quick_css_save(
    app: AppHandle,
    webview: Webview,
    state: State<'_, AppState>,
    css: String,
) -> Result<QuickCssState, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    themes::write_quick_css(&state.config_dir, &css)?;
    themes::reload_and_apply(&app);
    let cfg = state.config.lock().map(|g| g.clone()).unwrap_or_default();
    Ok(themes::read_quick_css(&state.config_dir, &cfg))
}

#[tauri::command]
fn kmusic_themes_get_state(app: AppHandle, webview: Webview) -> Result<ThemesPanelState, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    current_panel_state(&app)
}

#[tauri::command]
fn kmusic_themes_toggle(
    app: AppHandle,
    webview: Webview,
    state: State<'_, AppState>,
    filename: String,
) -> Result<ThemesPanelState, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    if !themes::is_valid_theme_filename(&filename) {
        return Err("invalid theme filename".into());
    }
    let variant = theme_profiles::current_variant(&app);
    let currently_enabled = state
        .config
        .lock()
        .map(|g| {
            theme_profiles::effective_config(&g, variant)
                .enabled_themes
                .iter()
                .any(|t| t == &filename)
        })
        .unwrap_or(false);
    if !currently_enabled && !themes::themes_dir(&state.config_dir).join(&filename).is_file() {
        return Err("theme not found".into());
    }

    update_config(&app, |cfg| {
        theme_profiles::toggle_in_list(theme_profiles::active_list_mut(cfg, variant), &filename);
    })
    .ok_or_else(|| "app state unavailable".to_string())?;

    sync_themes_everywhere(&app);
    current_panel_state(&app)
}

#[tauri::command]
fn kmusic_themes_reorder(
    app: AppHandle,
    webview: Webview,
    state: State<'_, AppState>,
    order: Vec<String>,
) -> Result<ThemesPanelState, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    let normalized = themes::normalize_theme_order(&state.config_dir, &order);
    update_config(&app, |cfg| cfg.theme_order = normalized)
        .ok_or_else(|| "app state unavailable".to_string())?;

    sync_themes_everywhere(&app);
    current_panel_state(&app)
}

#[tauri::command]
fn kmusic_themes_toggle_quick_css(
    app: AppHandle,
    webview: Webview,
) -> Result<ThemesPanelState, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    update_config(&app, |cfg| cfg.quick_css_enabled = !cfg.quick_css_enabled)
        .ok_or_else(|| "app state unavailable".to_string())?;

    sync_themes_everywhere(&app);
    current_panel_state(&app)
}

#[tauri::command]
fn kmusic_themes_toggle_adaptive_colors(
    app: AppHandle,
    webview: Webview,
    state: State<'_, AppState>,
) -> Result<ThemesPanelState, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    let updated =
        update_config(&app, |cfg| cfg.adaptive_colors_enabled = !cfg.adaptive_colors_enabled)
            .ok_or_else(|| "app state unavailable".to_string())?;

    state.adaptive.set_enabled(updated.adaptive_colors_enabled);
    tray::refresh_menu(&app);
    current_panel_state(&app)
}

#[tauri::command]
fn kmusic_themes_toggle_custom_titlebar(
    app: AppHandle,
    webview: Webview,
) -> Result<ThemesPanelState, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    update_config(&app, |cfg| cfg.custom_titlebar_enabled = !cfg.custom_titlebar_enabled)
        .ok_or_else(|| "app state unavailable".to_string())?;

    chrome::sync_main_window(&app);
    tray::refresh_menu(&app);
    current_panel_state(&app)
}

#[tauri::command]
fn kmusic_themes_reload(app: AppHandle, webview: Webview) -> Result<ThemesPanelState, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    sync_themes_everywhere(&app);
    current_panel_state(&app)
}

#[tauri::command]
fn kmusic_profiles_toggle(app: AppHandle, webview: Webview) -> Result<ThemesPanelState, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    update_config(&app, |cfg| cfg.theme_profiles_enabled = !cfg.theme_profiles_enabled)
        .ok_or_else(|| "app state unavailable".to_string())?;
    theme_profiles::reevaluate(&app, true);
    current_panel_state(&app)
}

#[tauri::command]
fn kmusic_profiles_configure(
    app: AppHandle,
    webview: Webview,
    source: String,
    light_start_minutes: u16,
    dark_start_minutes: u16,
) -> Result<ThemesPanelState, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    let parsed_source = match source.as_str() {
        "system" => ProfileSource::System,
        "schedule" => ProfileSource::Schedule,
        _ => return Err("invalid profile source".into()),
    };
    if light_start_minutes >= theme_profiles::MINUTES_PER_DAY
        || dark_start_minutes >= theme_profiles::MINUTES_PER_DAY
    {
        return Err("schedule time must be within 00:00..23:59".into());
    }
    update_config(&app, |cfg| {
        cfg.theme_profile_source = parsed_source;
        cfg.schedule_light_start_minutes = light_start_minutes;
        cfg.schedule_dark_start_minutes = dark_start_minutes;
    })
    .ok_or_else(|| "app state unavailable".to_string())?;

    theme_profiles::reevaluate(&app, true);
    current_panel_state(&app)
}

#[tauri::command]
fn kmusic_profiles_toggle_theme(
    app: AppHandle,
    webview: Webview,
    state: State<'_, AppState>,
    profile: String,
    filename: String,
) -> Result<ThemesPanelState, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    let variant = match profile.as_str() {
        "light" => ProfileVariant::Light,
        "dark" => ProfileVariant::Dark,
        _ => return Err("invalid profile name".into()),
    };
    if !themes::is_valid_theme_filename(&filename) {
        return Err("invalid theme filename".into());
    }
    let already_selected = state
        .config
        .lock()
        .map(|g| match variant {
            ProfileVariant::Light => g.light_profile_themes.iter().any(|t| t == &filename),
            ProfileVariant::Dark => g.dark_profile_themes.iter().any(|t| t == &filename),
        })
        .unwrap_or(false);
    if !already_selected && !themes::themes_dir(&state.config_dir).join(&filename).is_file() {
        return Err("theme not found".into());
    }

    update_config(&app, |cfg| {
        theme_profiles::toggle_in_list(
            theme_profiles::active_list_mut(cfg, Some(variant)),
            &filename,
        );
    })
    .ok_or_else(|| "app state unavailable".to_string())?;

    theme_profiles::reevaluate(&app, true);
    current_panel_state(&app)
}

#[tauri::command]
fn kmusic_presets_toggle(
    app: AppHandle,
    webview: Webview,
    id: String,
) -> Result<ThemesPanelState, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    if !presets::is_valid_preset_id(&id) {
        return Err("unknown preset id".into());
    }

    update_config(&app, |cfg| {
        if let Some(pos) = cfg.enabled_presets.iter().position(|p| p == &id) {
            cfg.enabled_presets.remove(pos);
        } else {
            cfg.enabled_presets.push(id);
        }
    })
    .ok_or_else(|| "app state unavailable".to_string())?;

    sync_themes_everywhere(&app);
    current_panel_state(&app)
}

#[tauri::command]
fn kmusic_presets_reset(
    app: AppHandle,
    webview: Webview,
    disable_all: bool,
) -> Result<ThemesPanelState, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }

    let next_ids = if disable_all { Vec::new() } else { presets::default_enabled_ids() };
    update_config(&app, |cfg| cfg.enabled_presets = next_ids)
        .ok_or_else(|| "app state unavailable".to_string())?;

    sync_themes_everywhere(&app);
    current_panel_state(&app)
}

#[tauri::command]
fn kmusic_themes_open_folder(
    app: AppHandle,
    webview: Webview,
    state: State<'_, AppState>,
) -> Result<(), String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    open_local_path(&app, &themes::themes_dir(&state.config_dir))
}

#[tauri::command]
fn kmusic_themes_open_quick_css(
    app: AppHandle,
    webview: Webview,
    state: State<'_, AppState>,
) -> Result<(), String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    themes::ensure_seeded(&state.config_dir);
    open_local_path(&app, &themes::quick_css_path(&state.config_dir))
}

fn configure_scrobbler_from_disk(state: &State<'_, AppState>, cfg: &AppConfig) {
    let secrets = dpapi::load_secrets(&state.config_dir);
    state.scrobbler.configure(
        cfg.lastfm_scrobbling_enabled,
        cfg.listenbrainz_scrobbling_enabled,
        secrets,
    );
}

#[tauri::command]
fn kmusic_scrobbler_get_status(
    webview: Webview,
    state: State<'_, AppState>,
) -> Result<ScrobblerStatus, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    Ok(state.scrobbler.status())
}

#[tauri::command]
fn kmusic_scrobbler_toggle(
    app: AppHandle,
    webview: Webview,
    state: State<'_, AppState>,
    provider: String,
) -> Result<ScrobblerStatus, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    let updated = match provider.as_str() {
        "lastfm" => update_config(&app, |cfg| {
            cfg.lastfm_scrobbling_enabled = !cfg.lastfm_scrobbling_enabled;
        }),
        "listenbrainz" => update_config(&app, |cfg| {
            cfg.listenbrainz_scrobbling_enabled = !cfg.listenbrainz_scrobbling_enabled;
        }),
        _ => return Err("unknown scrobbler provider".into()),
    }
    .ok_or_else(|| "app state unavailable".to_string())?;

    configure_scrobbler_from_disk(&state, &updated);
    tray::refresh_menu(&app);
    Ok(state.scrobbler.status())
}

#[tauri::command]
fn kmusic_scrobbler_save_listenbrainz(
    app: AppHandle,
    webview: Webview,
    state: State<'_, AppState>,
    token: String,
) -> Result<ScrobblerStatus, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    let clean_token = scrobbler::validate_secret_field("ListenBrainz token", &token, 256)?;
    let mut secrets = dpapi::load_secrets(&state.config_dir);
    secrets.listenbrainz_token = clean_token;
    dpapi::save_secrets(&state.config_dir, &secrets)?;

    let cfg = state.config.lock().map(|g| g.clone()).unwrap_or_default();
    state.scrobbler.configure(
        cfg.lastfm_scrobbling_enabled,
        cfg.listenbrainz_scrobbling_enabled,
        secrets,
    );
    tray::refresh_menu(&app);
    Ok(state.scrobbler.status())
}

#[tauri::command]
fn kmusic_scrobbler_save_lastfm(
    app: AppHandle,
    webview: Webview,
    state: State<'_, AppState>,
    api_key: String,
    api_secret: String,
    session_key: String,
) -> Result<ScrobblerStatus, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    let clean_key = scrobbler::validate_ascii_token_field("Last.fm API key", &api_key, 128)?;
    let clean_secret =
        scrobbler::validate_ascii_token_field("Last.fm API secret", &api_secret, 128)?;
    let clean_sk = scrobbler::validate_ascii_token_field("Last.fm session key", &session_key, 128)?;

    state.scrobbler.clear_lastfm_auth_pending();
    let mut secrets = dpapi::load_secrets(&state.config_dir);
    secrets.lastfm_api_key = clean_key;
    secrets.lastfm_api_secret = clean_secret;
    secrets.lastfm_session_key = clean_sk;
    dpapi::save_secrets(&state.config_dir, &secrets)?;

    let cfg = state.config.lock().map(|g| g.clone()).unwrap_or_default();
    state.scrobbler.configure(
        cfg.lastfm_scrobbling_enabled,
        cfg.listenbrainz_scrobbling_enabled,
        secrets,
    );
    tray::refresh_menu(&app);
    Ok(state.scrobbler.status())
}

#[tauri::command]
fn kmusic_scrobbler_lastfm_start_auth(
    app: AppHandle,
    webview: Webview,
    state: State<'_, AppState>,
    api_key: String,
    api_secret: String,
) -> Result<ScrobblerStatus, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    let clean_key = scrobbler::validate_ascii_token_field("Last.fm API key", &api_key, 128)?;
    let clean_secret =
        scrobbler::validate_ascii_token_field("Last.fm API secret", &api_secret, 128)?;

    let (token, auth_url) = scrobbler::lastfm_request_auth_token(&clean_key, &clean_secret)?;
    if !auth_url.starts_with("https://www.last.fm/api/auth/") {
        return Err("unexpected Last.fm authorization URL".into());
    }
    app.opener().open_url(&auth_url, None::<&str>).map_err(|e| e.to_string())?;
    state.scrobbler.set_lastfm_auth_pending(clean_key, clean_secret, token);
    Ok(state.scrobbler.status())
}

#[tauri::command]
fn kmusic_scrobbler_lastfm_complete_auth(
    app: AppHandle,
    webview: Webview,
    state: State<'_, AppState>,
) -> Result<ScrobblerStatus, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    let (api_key, api_secret, token) = state.scrobbler.take_lastfm_auth_pending()?;
    let session_key = match scrobbler::lastfm_exchange_session(&api_key, &api_secret, &token) {
        Ok(sk) => sk,
        Err(e) => {
            state.scrobbler.record_error(e.clone());
            return Err(e);
        }
    };

    let mut secrets = dpapi::load_secrets(&state.config_dir);
    secrets.lastfm_api_key = api_key;
    secrets.lastfm_api_secret = api_secret;
    secrets.lastfm_session_key = session_key;
    dpapi::save_secrets(&state.config_dir, &secrets)?;

    let cfg = state.config.lock().map(|g| g.clone()).unwrap_or_default();
    state.scrobbler.configure(
        cfg.lastfm_scrobbling_enabled,
        cfg.listenbrainz_scrobbling_enabled,
        secrets,
    );
    tray::refresh_menu(&app);
    Ok(state.scrobbler.status())
}

#[tauri::command]
fn kmusic_scrobbler_clear_credentials(
    app: AppHandle,
    webview: Webview,
    state: State<'_, AppState>,
    provider: String,
) -> Result<ScrobblerStatus, String> {
    if !is_themes_window(&webview) {
        return Err("forbidden origin".into());
    }
    let mut secrets = dpapi::load_secrets(&state.config_dir);
    match provider.as_str() {
        "lastfm" => {
            secrets.lastfm_api_key.clear();
            secrets.lastfm_api_secret.clear();
            secrets.lastfm_session_key.clear();
            state.scrobbler.clear_lastfm_auth_pending();
        }
        "listenbrainz" => {
            secrets.listenbrainz_token.clear();
        }
        "all" => {
            secrets = dpapi::ScrobbleSecrets::default();
            state.scrobbler.clear_lastfm_auth_pending();
        }
        _ => return Err("unknown scrobbler provider".into()),
    }
    dpapi::save_secrets(&state.config_dir, &secrets)?;

    let updated = update_config(&app, |cfg| {
        if provider == "lastfm" || provider == "all" {
            cfg.lastfm_scrobbling_enabled = false;
        }
        if provider == "listenbrainz" || provider == "all" {
            cfg.listenbrainz_scrobbling_enabled = false;
        }
    })
    .ok_or_else(|| "app state unavailable".to_string())?;

    state.scrobbler.configure(
        updated.lastfm_scrobbling_enabled,
        updated.listenbrainz_scrobbling_enabled,
        secrets,
    );
    tray::refresh_menu(&app);
    Ok(state.scrobbler.status())
}

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(shortcuts::build_plugin())
        .plugin(autostart::build_plugin())
        .invoke_handler(tauri::generate_handler![
            kmusic_get_css,
            kmusic_get_adaptive_css,
            kmusic_get_mini_player_css,
            kmusic_toggle_mini_player,
            kmusic_get_theater_css,
            kmusic_toggle_theater,
            kmusic_toggle_fullscreen,
            kmusic_get_chrome_state,
            kmusic_window_minimize,
            kmusic_window_toggle_maximize,
            kmusic_window_close,
            kmusic_window_start_dragging,
            kmusic_open_scrobbling_panel,
            kmusic_update_media,
            kmusic_open_themes_panel,
            kmusic_open_quick_css_editor,
            kmusic_themes_get_state,
            kmusic_themes_toggle,
            kmusic_themes_reorder,
            kmusic_themes_toggle_quick_css,
            kmusic_themes_toggle_adaptive_colors,
            kmusic_themes_toggle_custom_titlebar,
            kmusic_themes_reload,
            kmusic_profiles_toggle,
            kmusic_profiles_configure,
            kmusic_profiles_toggle_theme,
            kmusic_presets_toggle,
            kmusic_presets_reset,
            kmusic_themes_open_folder,
            kmusic_themes_open_quick_css,
            kmusic_quick_css_get,
            kmusic_quick_css_preview,
            kmusic_quick_css_validate,
            kmusic_quick_css_save,
            kmusic_scrobbler_get_status,
            kmusic_scrobbler_toggle,
            kmusic_scrobbler_save_listenbrainz,
            kmusic_scrobbler_save_lastfm,
            kmusic_scrobbler_lastfm_start_auth,
            kmusic_scrobbler_lastfm_complete_auth,
            kmusic_scrobbler_clear_credentials,
        ])
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            themes::ensure_seeded(&config_dir);
            let cfg = config::load(&config_dir);
            let scrobble_secrets = dpapi::load_secrets(&config_dir);

            let adaptive = AdaptiveHandle::start(app.handle().clone(), cfg.adaptive_colors_enabled);
            let discord = DiscordHandle::start(cfg.discord_rpc_enabled, cfg.discord_app_id.clone());
            let scrobbler = ScrobblerHandle::start(
                cfg.lastfm_scrobbling_enabled,
                cfg.listenbrainz_scrobbling_enabled,
                scrobble_secrets,
            );
            let global_shortcuts_enabled = cfg.global_media_shortcuts_enabled;
            let autostart_enabled = cfg.autostart_enabled;
            let initial_decorations = !cfg.custom_titlebar_enabled;
            let start_hidden = autostart::should_start_hidden(
                autostart::is_autostart_launch(std::env::args()),
                cfg.minimize_to_tray,
            );

            let watcher = match themes::start_watcher(app.handle().clone(), config_dir.clone()) {
                Ok(w) => Some(w),
                Err(e) => {
                    tracing::warn!(error = %e, "theme hot-reload watcher disabled");
                    None
                }
            };

            app.manage(AppState {
                config_dir,
                config: Mutex::new(cfg),
                adaptive,
                chrome: ChromeState::default(),
                discord,
                scrobbler,
                mini_player: MiniPlayerState::default(),
                taskbar: TaskbarHandle::new(),
                theater: TheaterState::default(),
                theme_profiles: ThemeProfilesState::default(),
                _watcher: Mutex::new(watcher),
            });

            let ytm_url: tauri::Url = YTM_URL.parse().expect("valid YouTube Music URL");
            let app_handle_nav = app.handle().clone();
            let app_handle = app.handle().clone();

            let main_window = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(ytm_url))
                .title("KMusic")
                .inner_size(mini_player::NORMAL_DEFAULT_WIDTH, mini_player::NORMAL_DEFAULT_HEIGHT)
                .min_inner_size(mini_player::NORMAL_MIN_WIDTH, mini_player::NORMAL_MIN_HEIGHT)
                .background_color(Color(11, 17, 26, 255))
                .resizable(true)
                .decorations(initial_decorations)
                .visible(!start_hidden)
                .initialization_script(BRIDGE_JS)
                .on_navigation(move |url| {
                    let on_ytm = is_ytm_url(url);
                    chrome::on_navigation_origin_changed(&app_handle_nav, on_ytm);
                    true
                })
                .on_page_load(move |_win, payload| {
                    let on_ytm = is_ytm_url(payload.url());
                    if matches!(payload.event(), PageLoadEvent::Started) {
                        chrome::on_navigation_origin_changed(&app_handle, on_ytm);
                    } else if matches!(payload.event(), PageLoadEvent::Finished) {
                        chrome::on_navigation_origin_changed(&app_handle, on_ytm);
                        if on_ytm {
                            themes::reload_and_apply(&app_handle);
                            if let Some(state) = app_handle.try_state::<AppState>() {
                                state.adaptive.reapply();
                            }
                            chrome::sync_main_window(&app_handle);
                            mini_player::reapply(&app_handle);
                            theater::reapply(&app_handle);
                        }
                    }
                })
                .build()?;

            app.state::<AppState>().taskbar.attach(app.handle().clone(), &main_window);
            if let Ok(system_theme) = main_window.theme() {
                app.state::<AppState>()
                    .theme_profiles
                    .set_system(Some(theme_profiles::variant_from_theme(system_theme)));
            }
            theme_profiles::reevaluate(app.handle(), false);
            theme_profiles::start_scheduler(app.handle().clone());
            shortcuts::sync_enabled(app.handle(), global_shortcuts_enabled);
            if let Err(e) = autostart::sync_enabled(app.handle(), autostart_enabled) {
                tracing::warn!(error = %e, "failed to sync autostart state");
            }

            tray::init(app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "themes" {
                if matches!(event, WindowEvent::Destroyed) {
                    themes::reload_and_apply(window.app_handle());
                }
                return;
            }
            if window.label() != "main" {
                return;
            }
            if let WindowEvent::ThemeChanged(theme) = event {
                theme_profiles::set_system_theme(window.app_handle(), *theme);
            }
            if matches!(event, WindowEvent::Resized(_)) {
                chrome::on_window_resized(window.app_handle());
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                let minimize = window
                    .app_handle()
                    .try_state::<AppState>()
                    .and_then(|s| s.config.lock().ok().map(|g| g.minimize_to_tray))
                    .unwrap_or(true);
                if minimize {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running KMusic");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_ytm_urls() {
        assert!(is_ytm_url(&"https://music.youtube.com/".parse().unwrap()));
        assert!(is_ytm_url(&"https://music.youtube.com/explore".parse().unwrap()));
        assert!(!is_ytm_url(&"http://music.youtube.com/".parse().unwrap()));
        assert!(!is_ytm_url(&"https://evil.com/".parse().unwrap()));
        assert!(!is_ytm_url(&"https://music.youtube.com.evil.com/".parse().unwrap()));
    }

    #[test]
    fn validates_local_app_urls() {
        assert!(is_local_app_url(&"tauri://localhost/themes.html".parse().unwrap()));
        assert!(is_local_app_url(&"http://tauri.localhost/themes.html".parse().unwrap()));
        assert!(is_local_app_url(&"https://tauri.localhost/themes.html".parse().unwrap()));
        assert!(!is_local_app_url(&"https://music.youtube.com/".parse().unwrap()));
        assert!(!is_local_app_url(&"http://localhost/themes.html".parse().unwrap()));
        assert!(!is_local_app_url(&"file:///etc/passwd".parse().unwrap()));
    }

    #[test]
    fn themes_opening_guard_prevents_reentrancy_and_releases_on_drop() {
        let first = ThemesWindowOpeningGuard::try_acquire();
        assert!(first.is_some());
        assert!(ThemesWindowOpeningGuard::try_acquire().is_none());
        drop(first);

        let second = ThemesWindowOpeningGuard::try_acquire();
        assert!(second.is_some());
    }
}
