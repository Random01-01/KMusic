use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Wry};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use crate::MediaAction;

pub fn media_shortcuts() -> [Shortcut; 3] {
    [
        Shortcut::new(None, Code::MediaTrackPrevious),
        Shortcut::new(None, Code::MediaPlayPause),
        Shortcut::new(None, Code::MediaTrackNext),
    ]
}

pub fn shortcut_to_action(shortcut: &Shortcut) -> Option<MediaAction> {
    if shortcut.matches(Modifiers::empty(), Code::MediaTrackPrevious) {
        Some(MediaAction::Previous)
    } else if shortcut.matches(Modifiers::empty(), Code::MediaPlayPause) {
        Some(MediaAction::PlayPause)
    } else if shortcut.matches(Modifiers::empty(), Code::MediaTrackNext) {
        Some(MediaAction::Next)
    } else {
        None
    }
}

pub fn build_plugin() -> TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            if let Some(action) = shortcut_to_action(shortcut) {
                crate::dispatch_media_action(app, action);
            }
        })
        .build()
}

pub fn sync_enabled(app: &AppHandle, enabled: bool) {
    let mgr = app.global_shortcut();
    for shortcut in media_shortcuts() {
        if enabled {
            if !mgr.is_registered(shortcut) {
                if let Err(e) = mgr.register(shortcut) {
                    tracing::warn!(
                        shortcut = ?shortcut,
                        error = %e,
                        "failed to register global media shortcut"
                    );
                }
            }
        } else if mgr.is_registered(shortcut) {
            if let Err(e) = mgr.unregister(shortcut) {
                tracing::debug!(
                    shortcut = ?shortcut,
                    error = %e,
                    "failed to unregister global media shortcut"
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_media_keys_to_expected_actions() {
        assert_eq!(
            shortcut_to_action(&Shortcut::new(None, Code::MediaTrackPrevious)),
            Some(MediaAction::Previous)
        );
        assert_eq!(
            shortcut_to_action(&Shortcut::new(None, Code::MediaPlayPause)),
            Some(MediaAction::PlayPause)
        );
        assert_eq!(
            shortcut_to_action(&Shortcut::new(None, Code::MediaTrackNext)),
            Some(MediaAction::Next)
        );
    }

    #[test]
    fn ignores_modified_or_unrelated_shortcuts() {
        assert_eq!(
            shortcut_to_action(&Shortcut::new(Some(Modifiers::CONTROL), Code::MediaPlayPause)),
            None
        );
        assert_eq!(shortcut_to_action(&Shortcut::new(None, Code::KeyA)), None);
    }
}
