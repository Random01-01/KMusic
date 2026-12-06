use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, SubmenuBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_opener::OpenerExt;

use crate::config::AppConfig;
use crate::theme_profiles::ProfileVariant;
use crate::{theme_profiles, themes, AppState};

const TRAY_ID: &str = "main";
const THEME_PREFIX: &str = "theme:";

pub fn init(app: &AppHandle) -> tauri::Result<()> {
    let menu = build_menu(app)?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("KMusic")
        .on_menu_event(|app, event| handle_menu_event(app, event.id.as_ref()))
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::DoubleClick { button: MouseButton::Left, .. }
            | TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

pub fn refresh_menu(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    if let Ok(menu) = build_menu(app) {
        let _ = tray.set_menu(Some(menu));
    }
}

pub fn show_main(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

fn toggle_main(app: &AppHandle) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let visible = win.is_visible().unwrap_or(true) && !win.is_minimized().unwrap_or(false);
    if visible {
        let _ = win.hide();
    } else {
        show_main(app);
    }
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let (config_dir, cfg, mini_player_active, theater_active) = match app.try_state::<AppState>() {
        Some(state) => {
            let cfg = state.config.lock().map(|g| g.clone()).unwrap_or_default();
            (
                state.config_dir.clone(),
                cfg,
                state.mini_player.is_active(),
                state.theater.is_active(),
            )
        }
        None => (std::path::PathBuf::new(), AppConfig::default(), false, false),
    };
    let fullscreen_active = crate::theater::is_fullscreen(app);

    let show = MenuItem::with_id(app, "show", "Show / Hide KMusic", true, None::<&str>)?;
    let mini_player = CheckMenuItem::with_id(
        app,
        "mini_player",
        "Mini-Player (Always-on-Top)  Ctrl+Shift+M",
        true,
        mini_player_active,
        None::<&str>,
    )?;
    let theater_mode = CheckMenuItem::with_id(
        app,
        "theater_mode",
        "Theater / Lyrics Mode  Ctrl+Shift+L",
        true,
        theater_active,
        None::<&str>,
    )?;
    let fullscreen = CheckMenuItem::with_id(
        app,
        "fullscreen",
        "Fullscreen  F11",
        true,
        fullscreen_active,
        None::<&str>,
    )?;
    let custom_titlebar = CheckMenuItem::with_id(
        app,
        "custom_titlebar",
        "Integrated Titlebar (Limusic)",
        true,
        cfg.custom_titlebar_enabled,
        None::<&str>,
    )?;

    let open_themes_panel = MenuItem::with_id(
        app,
        "open_themes_panel",
        "Manage Themes... (Ctrl+Shift+T)",
        true,
        None::<&str>,
    )?;
    let open_quick_css_editor = MenuItem::with_id(
        app,
        "open_quick_css_editor",
        "QuickCSS Editor... (Ctrl+Shift+Q)",
        true,
        None::<&str>,
    )?;
    let open_presets_panel =
        MenuItem::with_id(app, "open_presets_panel", "Bloat Presets...", true, None::<&str>)?;
    let mut themes_sub = SubmenuBuilder::new(app, "Themes")
        .item(&open_themes_panel)
        .item(&open_quick_css_editor)
        .item(&open_presets_panel)
        .separator();
    let variant = theme_profiles::current_variant(app);
    let effective_cfg = theme_profiles::effective_config(&cfg, variant);
    let entries = themes::list_themes(&config_dir, &effective_cfg);
    if entries.is_empty() {
        let empty = MenuItem::with_id(app, "no_themes", "(No .css themes)", false, None::<&str>)?;
        themes_sub = themes_sub.item(&empty);
    } else {
        for entry in entries {
            let id = format!("{THEME_PREFIX}{}", entry.filename);
            let base = entry.metadata.name.as_deref().unwrap_or(&entry.filename);
            let label = if entry.validation.blocked_count > 0 {
                format!("{base} [!]")
            } else {
                base.to_string()
            };
            let item = CheckMenuItem::with_id(app, id, label, true, entry.enabled, None::<&str>)?;
            themes_sub = themes_sub.item(&item);
        }
    }

    let quick_css = CheckMenuItem::with_id(
        app,
        "quick_css",
        "QuickCSS (quick.css)",
        true,
        cfg.quick_css_enabled,
        None::<&str>,
    )?;
    let open_themes =
        MenuItem::with_id(app, "open_themes", "Open Themes Folder", true, None::<&str>)?;
    let open_quick_css =
        MenuItem::with_id(app, "open_quick_css", "Open quick.css (External)", true, None::<&str>)?;
    let reload_themes =
        MenuItem::with_id(app, "reload_themes", "Reload Themes", true, None::<&str>)?;

    let themes_menu = themes_sub
        .separator()
        .item(&quick_css)
        .item(&open_themes)
        .item(&open_quick_css)
        .item(&reload_themes)
        .build()?;

    let adaptive_colors = CheckMenuItem::with_id(
        app,
        "adaptive_colors",
        "Adaptive Colors (Album Art)",
        true,
        cfg.adaptive_colors_enabled,
        None::<&str>,
    )?;
    let profiles_label = match (cfg.theme_profiles_enabled, variant) {
        (true, Some(ProfileVariant::Light)) => "Auto Theme Profiles (Light active)",
        (true, Some(ProfileVariant::Dark)) => "Auto Theme Profiles (Dark active)",
        _ => "Auto Theme Profiles (Light/Dark)",
    };
    let auto_theme_profiles = CheckMenuItem::with_id(
        app,
        "auto_theme_profiles",
        profiles_label,
        true,
        cfg.theme_profiles_enabled,
        None::<&str>,
    )?;
    let discord_rpc = CheckMenuItem::with_id(
        app,
        "discord_rpc",
        "Discord Rich Presence",
        true,
        cfg.discord_rpc_enabled,
        None::<&str>,
    )?;
    let lastfm_scrobble = CheckMenuItem::with_id(
        app,
        "lastfm_scrobble",
        "Last.fm Scrobbling",
        true,
        cfg.lastfm_scrobbling_enabled,
        None::<&str>,
    )?;
    let listenbrainz_scrobble = CheckMenuItem::with_id(
        app,
        "listenbrainz_scrobble",
        "ListenBrainz Scrobbling",
        true,
        cfg.listenbrainz_scrobbling_enabled,
        None::<&str>,
    )?;
    let open_scrobbling =
        MenuItem::with_id(app, "open_scrobbling", "Scrobbling Settings...", true, None::<&str>)?;
    let global_shortcuts = CheckMenuItem::with_id(
        app,
        "global_media_shortcuts",
        "Global Media Shortcuts",
        true,
        cfg.global_media_shortcuts_enabled,
        None::<&str>,
    )?;
    let autostart = CheckMenuItem::with_id(
        app,
        "autostart",
        "Start with Windows",
        true,
        cfg.autostart_enabled,
        None::<&str>,
    )?;
    let minimize_to_tray = CheckMenuItem::with_id(
        app,
        "minimize_to_tray",
        "Close to Tray",
        true,
        cfg.minimize_to_tray,
        None::<&str>,
    )?;
    let clear_session = MenuItem::with_id(
        app,
        "clear_session",
        "Clear Session Data / Sign Out...",
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", "Quit KMusic", true, None::<&str>)?;

    Menu::with_items(
        app,
        &[
            &show,
            &mini_player,
            &theater_mode,
            &fullscreen,
            &custom_titlebar,
            &PredefinedMenuItem::separator(app)?,
            &themes_menu,
            &PredefinedMenuItem::separator(app)?,
            &adaptive_colors,
            &auto_theme_profiles,
            &discord_rpc,
            &lastfm_scrobble,
            &listenbrainz_scrobble,
            &open_scrobbling,
            &global_shortcuts,
            &autostart,
            &minimize_to_tray,
            &PredefinedMenuItem::separator(app)?,
            &clear_session,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )
}

fn handle_menu_event(app: &AppHandle, id: &str) {
    match id {
        "show" => toggle_main(app),
        "mini_player" => {
            crate::mini_player::toggle(app);
        }
        "theater_mode" => {
            crate::theater::toggle(app);
        }
        "fullscreen" => {
            crate::theater::toggle_fullscreen(app);
        }
        "custom_titlebar" => {
            crate::chrome::toggle_custom_titlebar(app);
        }
        "clear_session" => {
            crate::session::request_clear_session(app.clone());
        }
        "quit" => app.exit(0),
        "open_themes_panel" => crate::open_themes_panel(app),
        "open_presets_panel" => crate::open_presets_panel(app),
        "open_quick_css_editor" => crate::open_quick_css_editor(app),
        "open_scrobbling" => crate::open_scrobbling_panel(app),
        "open_themes" => {
            if let Some(state) = app.try_state::<AppState>() {
                let path = themes::themes_dir(&state.config_dir);
                let _ = app.opener().open_path(path.to_string_lossy().as_ref(), None::<&str>);
            }
        }
        "open_quick_css" => {
            if let Some(state) = app.try_state::<AppState>() {
                let path = themes::quick_css_path(&state.config_dir);
                let _ = app.opener().open_path(path.to_string_lossy().as_ref(), None::<&str>);
            }
        }
        "reload_themes" => {
            themes::reload_and_apply(app);
            refresh_menu(app);
            themes::notify_panel_refresh(app);
        }
        "quick_css" => {
            crate::update_config(app, |cfg| cfg.quick_css_enabled = !cfg.quick_css_enabled);
            themes::reload_and_apply(app);
            refresh_menu(app);
            themes::notify_panel_refresh(app);
        }
        "adaptive_colors" => {
            let updated = crate::update_config(app, |cfg| {
                cfg.adaptive_colors_enabled = !cfg.adaptive_colors_enabled;
            });
            if let (Some(state), Some(cfg)) = (app.try_state::<AppState>(), updated) {
                state.adaptive.set_enabled(cfg.adaptive_colors_enabled);
            }
            refresh_menu(app);
            themes::notify_panel_refresh(app);
        }
        "auto_theme_profiles" => {
            crate::update_config(app, |cfg| {
                cfg.theme_profiles_enabled = !cfg.theme_profiles_enabled;
            });
            theme_profiles::reevaluate(app, true);
        }
        "discord_rpc" => {
            let updated = crate::update_config(app, |cfg| {
                cfg.discord_rpc_enabled = !cfg.discord_rpc_enabled;
            });
            if let (Some(state), Some(cfg)) = (app.try_state::<AppState>(), updated) {
                state.discord.configure(cfg.discord_rpc_enabled, cfg.discord_app_id);
            }
            refresh_menu(app);
        }
        "lastfm_scrobble" => {
            let updated = crate::update_config(app, |cfg| {
                cfg.lastfm_scrobbling_enabled = !cfg.lastfm_scrobbling_enabled;
            });
            if let (Some(state), Some(cfg)) = (app.try_state::<AppState>(), updated) {
                let secrets = crate::dpapi::load_secrets(&state.config_dir);
                state.scrobbler.configure(
                    cfg.lastfm_scrobbling_enabled,
                    cfg.listenbrainz_scrobbling_enabled,
                    secrets,
                );
            }
            refresh_menu(app);
            themes::notify_panel_refresh(app);
        }
        "listenbrainz_scrobble" => {
            let updated = crate::update_config(app, |cfg| {
                cfg.listenbrainz_scrobbling_enabled = !cfg.listenbrainz_scrobbling_enabled;
            });
            if let (Some(state), Some(cfg)) = (app.try_state::<AppState>(), updated) {
                let secrets = crate::dpapi::load_secrets(&state.config_dir);
                state.scrobbler.configure(
                    cfg.lastfm_scrobbling_enabled,
                    cfg.listenbrainz_scrobbling_enabled,
                    secrets,
                );
            }
            refresh_menu(app);
            themes::notify_panel_refresh(app);
        }
        "global_media_shortcuts" => {
            let updated = crate::update_config(app, |cfg| {
                cfg.global_media_shortcuts_enabled = !cfg.global_media_shortcuts_enabled;
            });
            if let Some(cfg) = updated {
                crate::shortcuts::sync_enabled(app, cfg.global_media_shortcuts_enabled);
            }
            refresh_menu(app);
        }
        "autostart" => {
            let current = app
                .try_state::<AppState>()
                .and_then(|s| s.config.lock().ok().map(|g| g.autostart_enabled))
                .unwrap_or(false);
            let next = !current;
            match crate::autostart::sync_enabled(app, next) {
                Ok(()) => {
                    crate::update_config(app, |cfg| cfg.autostart_enabled = next);
                }
                Err(e) => {
                    tracing::warn!(error = %e, "failed to toggle autostart");
                }
            }
            refresh_menu(app);
        }
        "minimize_to_tray" => {
            crate::update_config(app, |cfg| cfg.minimize_to_tray = !cfg.minimize_to_tray);
            refresh_menu(app);
        }
        other => {
            if let Some(filename) = other.strip_prefix(THEME_PREFIX) {
                if !themes::is_valid_theme_filename(filename) {
                    return;
                }
                let variant = theme_profiles::current_variant(app);
                crate::update_config(app, |cfg| {
                    theme_profiles::toggle_in_list(
                        theme_profiles::active_list_mut(cfg, variant),
                        filename,
                    );
                });
                themes::reload_and_apply(app);
                refresh_menu(app);
                themes::notify_panel_refresh(app);
            }
        }
    }
}
