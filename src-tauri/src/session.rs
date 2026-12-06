use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use tauri::{AppHandle, Manager};

use crate::{tray, AppState, YTM_URL};

const CONFIRM_TITLE: &str = "KMusic — Clear Session Data";
const CONFIRM_MESSAGE: &str = "Clear all WebView2 cookies, cache, and site data and sign out of YouTube Music?\n\nYour themes, presets, and QuickCSS will not be affected.";

static CONFIRM_IN_PROGRESS: AtomicBool = AtomicBool::new(false);

struct ConfirmGuard;

impl ConfirmGuard {
    fn try_acquire() -> Option<Self> {
        CONFIRM_IN_PROGRESS
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| Self)
    }
}

impl Drop for ConfirmGuard {
    fn drop(&mut self) {
        CONFIRM_IN_PROGRESS.store(false, Ordering::SeqCst);
    }
}

pub fn encode_wide_null(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(target_os = "windows")]
fn confirm_clear_dialog() -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::{
        MessageBoxW, IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_SETFOREGROUND, MB_YESNO,
    };

    let title = encode_wide_null(CONFIRM_TITLE);
    let message = encode_wide_null(CONFIRM_MESSAGE);
    // SAFETY: Both `title` and `message` are NUL-terminated UTF-16 buffers that outlive the call.
    let result = unsafe {
        MessageBoxW(
            None,
            PCWSTR(message.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_SETFOREGROUND,
        )
    };
    result == IDYES
}

#[cfg(not(target_os = "windows"))]
fn confirm_clear_dialog() -> bool {
    true
}

pub fn request_clear_session(app: AppHandle) {
    let Some(guard) = ConfirmGuard::try_acquire() else {
        return;
    };

    let spawned = thread::Builder::new().name("kmusic-clear-session".into()).spawn(move || {
        let _guard = guard;
        if !confirm_clear_dialog() {
            return;
        }
        match perform_clear_session(&app) {
            Ok(()) => tracing::info!("webview browsing data cleared and session reset"),
            Err(e) => tracing::warn!(error = %e, "failed to clear webview browsing data"),
        }
    });

    if let Err(e) = spawned {
        tracing::warn!(error = %e, "failed to spawn session clear confirmation thread");
    }
}

pub fn perform_clear_session(app: &AppHandle) -> Result<(), String> {
    if let Some(state) = app.try_state::<AppState>() {
        state.taskbar.set_playing(false);
        state.discord.clear_media();
        state.scrobbler.clear_playback();
        state.adaptive.clear_session();
    }
    crate::theater::exit_if_active(app);
    crate::theater::exit_fullscreen_if_active(app);

    let win = app
        .get_webview_window("main")
        .ok_or_else(|| "main webview window unavailable".to_string())?;
    win.clear_all_browsing_data().map_err(|e| e.to_string())?;

    tray::show_main(app);
    tray::refresh_menu(app);
    let ytm_url: tauri::Url = YTM_URL.parse().map_err(|e| format!("invalid YTM_URL: {e}"))?;
    win.navigate(ytm_url).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_wide_null_appends_nul_terminator() {
        let encoded = encode_wide_null("KMusic");
        assert_eq!(encoded.last().copied(), Some(0));
        assert_eq!(encoded.len(), "KMusic".encode_utf16().count() + 1);
    }

    #[test]
    fn confirm_guard_prevents_reentrancy_and_releases_on_drop() {
        let first = ConfirmGuard::try_acquire();
        assert!(first.is_some());
        assert!(ConfirmGuard::try_acquire().is_none());
        drop(first);

        let second = ConfirmGuard::try_acquire();
        assert!(second.is_some());
    }
}
