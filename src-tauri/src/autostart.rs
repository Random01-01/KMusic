use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Wry};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

pub const AUTOSTART_ARG: &str = "--autostart";

pub fn build_plugin() -> TauriPlugin<Wry> {
    tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec![AUTOSTART_ARG]))
}

pub fn is_autostart_launch<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter().skip(1).any(|arg| arg.as_ref() == AUTOSTART_ARG)
}

pub fn should_start_hidden(autostart_launch: bool, minimize_to_tray: bool) -> bool {
    autostart_launch && minimize_to_tray
}

pub fn sync_enabled(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let mgr = app.autolaunch();
    let currently = mgr.is_enabled().unwrap_or(false);
    if enabled && !currently {
        mgr.enable().map_err(|e| e.to_string())?;
    } else if !enabled && currently {
        mgr.disable().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_autostart_flag_only_in_arguments() {
        assert!(!is_autostart_launch(["kmusic.exe"]));
        assert!(!is_autostart_launch(["--autostart"]));
        assert!(!is_autostart_launch(["kmusic.exe", "--autostart=true"]));
        assert!(!is_autostart_launch(["kmusic.exe", "--minimized"]));
        assert!(is_autostart_launch(["kmusic.exe", "--autostart"]));
        assert!(is_autostart_launch(["kmusic.exe", "--foo", "--autostart", "--bar"]));
    }

    #[test]
    fn starts_hidden_only_when_autostart_and_tray_enabled() {
        assert!(should_start_hidden(true, true));
        assert!(!should_start_hidden(true, false));
        assert!(!should_start_hidden(false, true));
        assert!(!should_start_hidden(false, false));
    }
}
