use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};
use serde::Deserialize;

const SEND_FLOOR: Duration = Duration::from_secs(2);
const CONNECT_RETRY_MIN: Duration = Duration::from_secs(3);
const CONNECT_RETRY_MAX: Duration = Duration::from_secs(30);
const MAX_FIELD_LEN: usize = 128;
const MAX_URL_LEN: usize = 256;

#[derive(Clone, Debug, Deserialize)]
pub struct MediaSnapshot {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub artwork_url: Option<String>,
    pub playing: bool,
    pub position_secs: f64,
    pub duration_secs: f64,
}

enum Msg {
    Snapshot(MediaSnapshot),
    Configure { enabled: bool, app_id: String },
    Clear,
}

pub struct DiscordHandle {
    tx: Sender<Msg>,
}

impl DiscordHandle {
    pub fn start(enabled: bool, app_id: String) -> Self {
        let (tx, rx) = channel();
        thread::Builder::new()
            .name("kmusic-discord-rpc".into())
            .spawn(move || worker_loop(rx, enabled, app_id))
            .ok();
        Self { tx }
    }

    pub fn update_media(&self, snapshot: MediaSnapshot) {
        let _ = self.tx.send(Msg::Snapshot(snapshot));
    }

    pub fn configure(&self, enabled: bool, app_id: String) {
        let _ = self.tx.send(Msg::Configure { enabled, app_id });
    }

    pub fn clear_media(&self) {
        let _ = self.tx.send(Msg::Clear);
    }
}

struct Worker {
    enabled: bool,
    app_id: String,
    client: Option<DiscordIpcClient>,
    latest: Option<MediaSnapshot>,
    dirty: bool,
    last_send: Option<Instant>,
    last_connect: Option<Instant>,
    backoff: Duration,
}

impl Worker {
    fn new(enabled: bool, app_id: String) -> Self {
        Self {
            enabled,
            app_id: app_id.trim().to_string(),
            client: None,
            latest: None,
            dirty: false,
            last_send: None,
            last_connect: None,
            backoff: CONNECT_RETRY_MIN,
        }
    }

    fn is_active(&self) -> bool {
        self.enabled && !self.app_id.is_empty()
    }

    fn disconnect(&mut self) {
        if let Some(mut client) = self.client.take() {
            let _ = client.clear_activity();
            let _ = client.close();
        }
        self.last_connect = None;
        self.backoff = CONNECT_RETRY_MIN;
    }

    fn clear_session(&mut self) {
        self.latest = None;
        self.dirty = false;
        if let Some(mut client) = self.client.take() {
            if client.clear_activity().is_ok() {
                self.client = Some(client);
            }
        }
    }

    fn ensure_connected(&mut self) -> bool {
        if self.client.is_some() {
            return true;
        }
        if !self.is_active() {
            return false;
        }
        if let Some(last) = self.last_connect {
            if last.elapsed() < self.backoff {
                return false;
            }
        }
        self.last_connect = Some(Instant::now());
        let mut client = DiscordIpcClient::new(&self.app_id);
        match client.connect() {
            Ok(()) => {
                tracing::info!("discord rich presence connected");
                self.client = Some(client);
                self.backoff = CONNECT_RETRY_MIN;
                true
            }
            Err(e) => {
                tracing::debug!(error = %e, "discord ipc unavailable");
                self.backoff = (self.backoff * 2).min(CONNECT_RETRY_MAX);
                false
            }
        }
    }

    fn flush(&mut self) {
        if !self.dirty {
            return;
        }
        if !self.is_active() {
            self.disconnect();
            self.dirty = false;
            return;
        }
        if let Some(last) = self.last_send {
            if last.elapsed() < SEND_FLOOR {
                return;
            }
        }
        let Some(snap) = self.latest.clone() else {
            self.dirty = false;
            return;
        };
        if !self.ensure_connected() {
            return;
        }
        let Some(mut client) = self.client.take() else {
            return;
        };

        self.last_send = Some(Instant::now());
        if !snap.playing {
            if client.clear_activity().is_ok() {
                self.client = Some(client);
            }
            self.dirty = false;
            return;
        }

        let mut act = activity::Activity::new()
            .activity_type(activity::ActivityType::Listening)
            .details(truncate(&snap.title, MAX_FIELD_LEN));

        let artist =
            if snap.artist.trim().is_empty() { "YouTube Music" } else { snap.artist.trim() };
        act = act.state(truncate(artist, MAX_FIELD_LEN));

        if snap.duration_secs > 0.0 && snap.position_secs >= 0.0 {
            let now_ms = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            let start_ms = now_ms - (snap.position_secs * 1000.0) as i64;
            let end_ms = start_ms + (snap.duration_secs * 1000.0) as i64;
            let ts = activity::Timestamps::new().start(start_ms).end(end_ms);
            act = act.timestamps(ts);
        }

        if let Some(url) = snap
            .artwork_url
            .as_deref()
            .filter(|u| u.starts_with("https://") && u.len() <= MAX_URL_LEN)
        {
            let mut assets = activity::Assets::new().large_image(url);
            if let Some(album) = snap.album.as_deref().filter(|a| !a.trim().is_empty()) {
                assets = assets.large_text(truncate(album, MAX_FIELD_LEN));
            }
            act = act.assets(assets);
        }

        match client.set_activity(act) {
            Ok(()) => {
                self.client = Some(client);
                self.dirty = false;
            }
            Err(e) => {
                tracing::debug!(error = %e, "discord set_activity failed");
            }
        }
    }
}

fn worker_loop(rx: Receiver<Msg>, enabled: bool, app_id: String) {
    let mut worker = Worker::new(enabled, app_id);
    loop {
        match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(Msg::Snapshot(snap)) => {
                worker.latest = Some(snap);
                worker.dirty = true;
                worker.flush();
            }
            Ok(Msg::Configure { enabled, app_id }) => {
                let next_id = app_id.trim().to_string();
                if worker.app_id != next_id || !enabled {
                    worker.disconnect();
                }
                worker.enabled = enabled;
                worker.app_id = next_id;
                worker.dirty = true;
                worker.flush();
            }
            Ok(Msg::Clear) => {
                worker.clear_session();
            }
            Err(RecvTimeoutError::Timeout) => {
                worker.flush();
            }
            Err(RecvTimeoutError::Disconnected) => {
                worker.disconnect();
                break;
            }
        }
    }
}

fn truncate(input: &str, max_chars: usize) -> String {
    let trimmed = input.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    let mut out: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_resets_latest_and_dirty_state() {
        let mut worker = Worker::new(true, "1234567890".into());
        worker.latest = Some(MediaSnapshot {
            title: "Song".into(),
            artist: "Artist".into(),
            album: Some("Album".into()),
            artwork_url: None,
            playing: true,
            position_secs: 10.0,
            duration_secs: 180.0,
        });
        worker.dirty = true;

        worker.clear_session();
        assert!(worker.latest.is_none());
        assert!(!worker.dirty);
        assert!(worker.is_active());
    }
}
