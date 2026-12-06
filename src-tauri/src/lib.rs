mod config;
mod discord;
mod themes;
mod tray;

use std::path::PathBuf;
use std::sync::Mutex;

use notify::RecommendedWatcher;
use tauri::webview::PageLoadEvent;
use tauri::{Manager, State, Webview, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use config::AppConfig;
use discord::{DiscordHandle, MediaSnapshot};

const YTM_URL: &str = "https://music.youtube.com/";
const BRIDGE_JS: &str = include_str!("../assets/bridge.js");

pub struct AppState {
    pub config_dir: PathBuf,
    pub config: Mutex<AppConfig>,
    pub discord: DiscordHandle,
    pub _watcher: Mutex<Option<RecommendedWatcher>>,
}

fn is_ytm_origin(webview: &Webview) -> bool {
    webview
        .url()
        .ok()
        .and_then(|u| u.host_str().map(|h| h == "music.youtube.com"))
        .unwrap_or(false)
}

#[tauri::command]
fn kmusic_get_css(webview: Webview, state: State<'_, AppState>) -> Result<String, String> {
    if !is_ytm_origin(&webview) {
        return Err("forbidden origin".into());
    }
    let cfg = state.config.lock().map(|g| g.clone()).unwrap_or_default();
    Ok(themes::build_css_bundle(&state.config_dir, &cfg))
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
    state.discord.update_media(snapshot);
    Ok(())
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
        .invoke_handler(tauri::generate_handler![kmusic_get_css, kmusic_update_media])
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            themes::ensure_seeded(&config_dir);
            let cfg = config::load(&config_dir);

            let discord =
                DiscordHandle::start(cfg.discord_rpc_enabled, cfg.discord_app_id.clone());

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
                discord,
                _watcher: Mutex::new(watcher),
            });

            let ytm_url: tauri::Url = YTM_URL.parse().expect("valid YouTube Music URL");
            let app_handle = app.handle().clone();

            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(ytm_url))
                .title("KMusic")
                .inner_size(1280.0, 820.0)
                .min_inner_size(680.0, 560.0)
                .initialization_script(BRIDGE_JS)
                .on_page_load(move |_win, payload| {
                    if matches!(payload.event(), PageLoadEvent::Finished)
                        && payload.url().host_str() == Some("music.youtube.com")
                    {
                        themes::reload_and_apply(&app_handle);
                    }
                })
                .build()?;

            tray::init(app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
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
