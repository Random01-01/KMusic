use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use reqwest::blocking::Client;
use reqwest::redirect::Policy;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::discord::MediaSnapshot;
use crate::dpapi::{self, ScrobbleSecrets};

const LASTFM_API_URL: &str = "https://ws.audioscrobbler.com/2.0/";
const LASTFM_AUTH_BASE: &str = "https://www.last.fm/api/auth/";
const LISTENBRAINZ_SUBMIT_URL: &str = "https://api.listenbrainz.org/1/submit-listens";

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const TICK_INTERVAL: Duration = Duration::from_secs(2);
const MAX_TICK_STEP_SECS: f64 = 15.0;
const MIN_SCROBBLE_DURATION_SECS: f64 = 30.0;
const MAX_SCROBBLE_THRESHOLD_SECS: f64 = 240.0;
const AUTH_PENDING_TTL: Duration = Duration::from_secs(15 * 60);
const MAX_RESPONSE_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ScrobblerStatus {
    pub lastfm_enabled: bool,
    pub lastfm_configured: bool,
    pub lastfm_auth_pending: bool,
    pub listenbrainz_enabled: bool,
    pub listenbrainz_configured: bool,
    pub dpapi_supported: bool,
    pub last_scrobble: Option<String>,
    pub last_error: Option<String>,
}

struct PendingLastfmAuth {
    api_key: String,
    api_secret: String,
    token: String,
    created_at: Instant,
}

enum Msg {
    Snapshot(MediaSnapshot),
    Configure { lastfm_enabled: bool, listenbrainz_enabled: bool, secrets: ScrobbleSecrets },
    ClearPlayback,
}

pub struct ScrobblerHandle {
    tx: Sender<Msg>,
    status: Arc<Mutex<ScrobblerStatus>>,
    pending_auth: Mutex<Option<PendingLastfmAuth>>,
}

impl ScrobblerHandle {
    pub fn start(
        lastfm_enabled: bool,
        listenbrainz_enabled: bool,
        secrets: ScrobbleSecrets,
    ) -> Self {
        let initial = ScrobblerStatus {
            lastfm_enabled,
            lastfm_configured: secrets.has_lastfm(),
            lastfm_auth_pending: false,
            listenbrainz_enabled,
            listenbrainz_configured: secrets.has_listenbrainz(),
            dpapi_supported: dpapi::is_supported(),
            last_scrobble: None,
            last_error: None,
        };
        let status = Arc::new(Mutex::new(initial));
        let shared_status = Arc::clone(&status);
        let (tx, rx) = channel();

        thread::Builder::new()
            .name("kmusic-scrobbler".into())
            .spawn(move || {
                worker_loop(rx, lastfm_enabled, listenbrainz_enabled, secrets, shared_status);
            })
            .ok();

        Self { tx, status, pending_auth: Mutex::new(None) }
    }

    pub fn update_media(&self, snapshot: MediaSnapshot) {
        let _ = self.tx.send(Msg::Snapshot(snapshot));
    }

    pub fn configure(
        &self,
        lastfm_enabled: bool,
        listenbrainz_enabled: bool,
        secrets: ScrobbleSecrets,
    ) {
        if let Ok(mut guard) = self.status.lock() {
            guard.lastfm_enabled = lastfm_enabled;
            guard.lastfm_configured = secrets.has_lastfm();
            guard.listenbrainz_enabled = listenbrainz_enabled;
            guard.listenbrainz_configured = secrets.has_listenbrainz();
            guard.last_error = None;
        }
        let _ = self.tx.send(Msg::Configure { lastfm_enabled, listenbrainz_enabled, secrets });
    }

    pub fn clear_playback(&self) {
        self.clear_lastfm_auth_pending();
        if let Ok(mut guard) = self.status.lock() {
            guard.last_scrobble = None;
            guard.last_error = None;
        }
        let _ = self.tx.send(Msg::ClearPlayback);
    }

    pub fn status(&self) -> ScrobblerStatus {
        self.status.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn set_lastfm_auth_pending(&self, api_key: String, api_secret: String, token: String) {
        if let Ok(mut guard) = self.pending_auth.lock() {
            *guard = Some(PendingLastfmAuth {
                api_key,
                api_secret,
                token,
                created_at: Instant::now(),
            });
        }
        if let Ok(mut guard) = self.status.lock() {
            guard.lastfm_auth_pending = true;
            guard.last_error = None;
        }
    }

    pub fn take_lastfm_auth_pending(&self) -> Result<(String, String, String), String> {
        let pending = self
            .pending_auth
            .lock()
            .map_err(|_| "auth state unavailable".to_string())?
            .take()
            .ok_or_else(|| "No pending Last.fm authorization. Click Authorize first.".to_string())?;

        if let Ok(mut guard) = self.status.lock() {
            guard.lastfm_auth_pending = false;
        }

        if pending.created_at.elapsed() > AUTH_PENDING_TTL {
            return Err("Last.fm authorization token expired. Please start again.".into());
        }

        Ok((pending.api_key, pending.api_secret, pending.token))
    }

    pub fn clear_lastfm_auth_pending(&self) {
        if let Ok(mut guard) = self.pending_auth.lock() {
            *guard = None;
        }
        if let Ok(mut guard) = self.status.lock() {
            guard.lastfm_auth_pending = false;
        }
    }

    pub fn record_error(&self, err: String) {
        if let Ok(mut guard) = self.status.lock() {
            guard.last_error = Some(err);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackKey {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScrobbleTrack {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_secs: f64,
    pub started_at_unix: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrackerActions {
    pub send_now_playing: Option<ScrobbleTrack>,
    pub send_scrobble: Option<ScrobbleTrack>,
}

struct ActiveTrack {
    key: TrackKey,
    duration_secs: f64,
    started_at_unix: u64,
    accumulated_secs: f64,
    playing: bool,
    now_playing_sent: bool,
    scrobbled: bool,
    last_tick: Instant,
}

#[derive(Default)]
pub struct PlaybackTracker {
    current: Option<ActiveTrack>,
}

impl PlaybackTracker {
    pub fn clear(&mut self) {
        self.current = None;
    }

    pub fn on_snapshot(
        &mut self,
        snap: &MediaSnapshot,
        now: Instant,
        now_unix: u64,
    ) -> TrackerActions {
        let title = snap.title.trim();
        let artist = snap.artist.trim();
        if title.is_empty() || artist.is_empty() {
            return TrackerActions::default();
        }
        let album = snap
            .album
            .as_deref()
            .map(str::trim)
            .filter(|a| !a.is_empty())
            .map(str::to_string);
        let key = TrackKey { title: title.to_string(), artist: artist.to_string(), album };
        let duration_secs =
            if snap.duration_secs.is_finite() && snap.duration_secs > 0.0 {
                snap.duration_secs
            } else {
                0.0
            };

        let is_same_track = self.current.as_ref().is_some_and(|c| c.key == key);
        let restarted = self.current.as_ref().is_some_and(|c| {
            c.key == key && c.scrobbled && snap.position_secs >= 0.0 && snap.position_secs < 5.0
        });

        if !is_same_track || restarted {
            self.current = Some(ActiveTrack {
                key,
                duration_secs,
                started_at_unix: now_unix,
                accumulated_secs: 0.0,
                playing: snap.playing,
                now_playing_sent: false,
                scrobbled: false,
                last_tick: now,
            });
        } else if let Some(cur) = self.current.as_mut() {
            if cur.playing {
                let dt = now.saturating_duration_since(cur.last_tick).as_secs_f64();
                cur.accumulated_secs += dt.min(MAX_TICK_STEP_SECS);
            }
            if duration_secs > 0.0 {
                cur.duration_secs = duration_secs;
            }
            cur.playing = snap.playing;
            cur.last_tick = now;
        }

        self.collect_actions()
    }

    pub fn on_tick(&mut self, now: Instant) -> TrackerActions {
        if let Some(cur) = self.current.as_mut() {
            if cur.playing {
                let dt = now.saturating_duration_since(cur.last_tick).as_secs_f64();
                cur.accumulated_secs += dt.min(MAX_TICK_STEP_SECS);
            }
            cur.last_tick = now;
        }
        self.collect_actions()
    }

    fn collect_actions(&mut self) -> TrackerActions {
        let Some(cur) = self.current.as_mut() else {
            return TrackerActions::default();
        };
        let mut actions = TrackerActions::default();
        if !cur.playing {
            return actions;
        }

        if !cur.now_playing_sent {
            cur.now_playing_sent = true;
            actions.send_now_playing = Some(cur.to_track());
        }

        if !cur.scrobbled {
            if let Some(threshold) = scrobble_threshold(cur.duration_secs) {
                if cur.accumulated_secs >= threshold {
                    cur.scrobbled = true;
                    actions.send_scrobble = Some(cur.to_track());
                }
            }
        }

        actions
    }
}

impl ActiveTrack {
    fn to_track(&self) -> ScrobbleTrack {
        ScrobbleTrack {
            title: self.key.title.clone(),
            artist: self.key.artist.clone(),
            album: self.key.album.clone(),
            duration_secs: self.duration_secs,
            started_at_unix: self.started_at_unix,
        }
    }
}

pub fn scrobble_threshold(duration_secs: f64) -> Option<f64> {
    if !duration_secs.is_finite() || duration_secs < MIN_SCROBBLE_DURATION_SECS {
        return None;
    }
    Some((duration_secs * 0.5).min(MAX_SCROBBLE_THRESHOLD_SECS))
}

struct WorkerState {
    lastfm_enabled: bool,
    listenbrainz_enabled: bool,
    secrets: ScrobbleSecrets,
    tracker: PlaybackTracker,
    client: Option<Client>,
}

impl WorkerState {
    fn is_any_active(&self) -> bool {
        (self.lastfm_enabled && self.secrets.has_lastfm())
            || (self.listenbrainz_enabled && self.secrets.has_listenbrainz())
    }

    fn ensure_client(&mut self) -> Result<&Client, String> {
        if self.client.is_none() {
            let client = build_http_client()?;
            self.client = Some(client);
        }
        self.client.as_ref().ok_or_else(|| "http client unavailable".to_string())
    }
}

fn worker_loop(
    rx: Receiver<Msg>,
    lastfm_enabled: bool,
    listenbrainz_enabled: bool,
    secrets: ScrobbleSecrets,
    status: Arc<Mutex<ScrobblerStatus>>,
) {
    let mut state = WorkerState {
        lastfm_enabled,
        listenbrainz_enabled,
        secrets,
        tracker: PlaybackTracker::default(),
        client: None,
    };

    loop {
        match rx.recv_timeout(TICK_INTERVAL) {
            Ok(Msg::Snapshot(snap)) => {
                let actions = state.tracker.on_snapshot(&snap, Instant::now(), unix_now_secs());
                dispatch_actions(&mut state, actions, &status);
            }
            Ok(Msg::Configure { lastfm_enabled, listenbrainz_enabled, secrets }) => {
                state.lastfm_enabled = lastfm_enabled;
                state.listenbrainz_enabled = listenbrainz_enabled;
                state.secrets = secrets;
                if !state.is_any_active() {
                    state.tracker.clear();
                }
            }
            Ok(Msg::ClearPlayback) => {
                state.tracker.clear();
            }
            Err(RecvTimeoutError::Timeout) => {
                if state.is_any_active() {
                    let actions = state.tracker.on_tick(Instant::now());
                    dispatch_actions(&mut state, actions, &status);
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

fn dispatch_actions(
    state: &mut WorkerState,
    actions: TrackerActions,
    status: &Arc<Mutex<ScrobblerStatus>>,
) {
    if !state.is_any_active() {
        return;
    }

    if let Some(track) = actions.send_now_playing {
        send_to_enabled_providers(state, &track, true, status);
    }
    if let Some(track) = actions.send_scrobble {
        let label = format!("{} — {}", track.artist, track.title);
        if send_to_enabled_providers(state, &track, false, status) {
            if let Ok(mut guard) = status.lock() {
                guard.last_scrobble = Some(label);
                guard.last_error = None;
            }
        }
    }
}

fn send_to_enabled_providers(
    state: &mut WorkerState,
    track: &ScrobbleTrack,
    playing_now: bool,
    status: &Arc<Mutex<ScrobblerStatus>>,
) -> bool {
    let do_lastfm = state.lastfm_enabled && state.secrets.has_lastfm();
    let do_lb = state.listenbrainz_enabled && state.secrets.has_listenbrainz();
    if !do_lastfm && !do_lb {
        return false;
    }

    let secrets = state.secrets.clone();
    let client = match state.ensure_client() {
        Ok(c) => c,
        Err(e) => {
            if let Ok(mut guard) = status.lock() {
                guard.last_error = Some(e);
            }
            return false;
        }
    };

    let mut any_ok = false;
    if do_lastfm {
        let res = if playing_now {
            submit_lastfm_now_playing(client, &secrets, track)
        } else {
            submit_lastfm_scrobble(client, &secrets, track)
        };
        match res {
            Ok(()) => any_ok = true,
            Err(e) => {
                tracing::debug!(error = %e, "last.fm submission failed");
                if let Ok(mut guard) = status.lock() {
                    guard.last_error = Some(format!("Last.fm: {e}"));
                }
            }
        }
    }

    if do_lb {
        match submit_listenbrainz(client, &secrets.listenbrainz_token, track, playing_now) {
            Ok(()) => any_ok = true,
            Err(e) => {
                tracing::debug!(error = %e, "listenbrainz submission failed");
                if let Ok(mut guard) = status.lock() {
                    guard.last_error = Some(format!("ListenBrainz: {e}"));
                }
            }
        }
    }

    any_ok
}

fn unix_now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn build_http_client() -> Result<Client, String> {
    Client::builder()
        .https_only(true)
        .redirect(Policy::none())
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .user_agent(concat!("KMusic/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| format!("failed to build HTTPS client: {e}"))
}

pub fn validate_secret_field(label: &str, value: &str, max_len: usize) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(format!("{label} cannot be empty"));
    }
    if trimmed.len() > max_len {
        return Err(format!("{label} exceeds maximum length"));
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(format!("{label} cannot contain whitespace or control characters"));
    }
    Ok(trimmed.to_string())
}

pub fn validate_ascii_token_field(
    label: &str,
    value: &str,
    max_len: usize,
) -> Result<String, String> {
    let clean = validate_secret_field(label, value, max_len)?;
    if !clean.chars().all(|c| c.is_ascii_graphic()) {
        return Err(format!("{label} must contain only ASCII characters"));
    }
    Ok(clean)
}

pub fn lastfm_request_auth_token(
    api_key: &str,
    api_secret: &str,
) -> Result<(String, String), String> {
    let client = build_http_client()?;
    let signed_params = [("api_key", api_key), ("method", "auth.getToken")];
    let api_sig = lastfm_sign(&signed_params, api_secret);
    let url = format!(
        "{LASTFM_API_URL}?{}",
        encode_form_body(&[
            ("method", "auth.getToken"),
            ("api_key", api_key),
            ("api_sig", &api_sig),
            ("format", "json"),
        ])
    );

    let resp = client.get(&url).send().map_err(|e| format!("Last.fm request failed: {e}"))?;
    let json = read_lastfm_json(resp)?;
    let token = json
        .get("token")
        .and_then(Value::as_str)
        .ok_or_else(|| "Last.fm response missing auth token".to_string())?;
    let clean_token = validate_ascii_token_field("Last.fm auth token", token, 128)?;
    let auth_url = format!(
        "{LASTFM_AUTH_BASE}?{}",
        encode_form_body(&[("api_key", api_key), ("token", &clean_token)])
    );
    Ok((clean_token, auth_url))
}

pub fn lastfm_exchange_session(
    api_key: &str,
    api_secret: &str,
    token: &str,
) -> Result<String, String> {
    let client = build_http_client()?;
    let signed_params = [("api_key", api_key), ("method", "auth.getSession"), ("token", token)];
    let api_sig = lastfm_sign(&signed_params, api_secret);
    let url = format!(
        "{LASTFM_API_URL}?{}",
        encode_form_body(&[
            ("method", "auth.getSession"),
            ("api_key", api_key),
            ("token", token),
            ("api_sig", &api_sig),
            ("format", "json"),
        ])
    );

    let resp = client.get(&url).send().map_err(|e| format!("Last.fm session request failed: {e}"))?;
    let json = read_lastfm_json(resp)?;
    let key = json
        .get("session")
        .and_then(|s| s.get("key"))
        .and_then(Value::as_str)
        .ok_or_else(|| "Last.fm session key missing (did you approve in browser?)".to_string())?;
    validate_ascii_token_field("Last.fm session key", key, 128)
}

fn submit_lastfm_now_playing(
    client: &Client,
    secrets: &ScrobbleSecrets,
    track: &ScrobbleTrack,
) -> Result<(), String> {
    let dur_str = track.duration_secs.round().max(0.0) as u64;
    let dur_buf = dur_str.to_string();
    let mut params: Vec<(&str, &str)> = vec![
        ("api_key", secrets.lastfm_api_key.trim()),
        ("artist", &track.artist),
        ("method", "track.updateNowPlaying"),
        ("sk", secrets.lastfm_session_key.trim()),
        ("track", &track.title),
    ];
    if let Some(album) = track.album.as_deref() {
        params.push(("album", album));
    }
    if dur_str > 0 {
        params.push(("duration", &dur_buf));
    }
    post_lastfm_signed(client, &params, secrets.lastfm_api_secret.trim())
}

fn submit_lastfm_scrobble(
    client: &Client,
    secrets: &ScrobbleSecrets,
    track: &ScrobbleTrack,
) -> Result<(), String> {
    let ts_buf = track.started_at_unix.to_string();
    let dur_str = track.duration_secs.round().max(0.0) as u64;
    let dur_buf = dur_str.to_string();
    let mut params: Vec<(&str, &str)> = vec![
        ("api_key", secrets.lastfm_api_key.trim()),
        ("artist", &track.artist),
        ("method", "track.scrobble"),
        ("sk", secrets.lastfm_session_key.trim()),
        ("timestamp", &ts_buf),
        ("track", &track.title),
    ];
    if let Some(album) = track.album.as_deref() {
        params.push(("album", album));
    }
    if dur_str > 0 {
        params.push(("duration", &dur_buf));
    }
    post_lastfm_signed(client, &params, secrets.lastfm_api_secret.trim())
}

fn post_lastfm_signed(
    client: &Client,
    signed_params: &[(&str, &str)],
    api_secret: &str,
) -> Result<(), String> {
    let api_sig = lastfm_sign(signed_params, api_secret);
    let mut all_params = Vec::with_capacity(signed_params.len() + 2);
    all_params.extend_from_slice(signed_params);
    all_params.push(("api_sig", &api_sig));
    all_params.push(("format", "json"));

    let body = encode_form_body(&all_params);
    let resp = client
        .post(LASTFM_API_URL)
        .header(reqwest::header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(body)
        .send()
        .map_err(|e| format!("HTTP error: {e}"))?;
    let _ = read_lastfm_json(resp)?;
    Ok(())
}

fn read_lastfm_json(resp: reqwest::blocking::Response) -> Result<Value, String> {
    let status = resp.status();
    let text = resp.text().map_err(|e| format!("failed to read response: {e}"))?;
    if text.len() > MAX_RESPONSE_BYTES {
        return Err("Last.fm response exceeded size limit".into());
    }
    let parsed: Value =
        serde_json::from_str(&text).map_err(|_| format!("unexpected Last.fm response ({status})"))?;
    if let Some(err_code) = parsed.get("error").and_then(Value::as_i64) {
        let msg = parsed.get("message").and_then(Value::as_str).unwrap_or("API error");
        return Err(format!("error {err_code}: {msg}"));
    }
    if !status.is_success() {
        return Err(format!("HTTP {status}"));
    }
    Ok(parsed)
}

#[derive(Serialize)]
struct ListenBrainzSubmission<'a> {
    listen_type: &'static str,
    payload: [ListenBrainzPayload<'a>; 1],
}

#[derive(Serialize)]
struct ListenBrainzPayload<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    listened_at: Option<u64>,
    track_metadata: ListenBrainzMetadata<'a>,
}

#[derive(Serialize)]
struct ListenBrainzMetadata<'a> {
    artist_name: &'a str,
    track_name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    release_name: Option<&'a str>,
    additional_info: Value,
}

pub fn build_listenbrainz_payload(
    track: &ScrobbleTrack,
    playing_now: bool,
) -> Result<String, String> {
    let duration_ms = (track.duration_secs.round().max(0.0) as u64).saturating_mul(1000);
    let additional_info = if duration_ms > 0 {
        json!({
            "media_player": "KMusic",
            "submission_client": "KMusic",
            "submission_client_version": env!("CARGO_PKG_VERSION"),
            "duration_ms": duration_ms,
        })
    } else {
        json!({
            "media_player": "KMusic",
            "submission_client": "KMusic",
            "submission_client_version": env!("CARGO_PKG_VERSION"),
        })
    };

    let body = ListenBrainzSubmission {
        listen_type: if playing_now { "playing_now" } else { "single" },
        payload: [ListenBrainzPayload {
            listened_at: if playing_now { None } else { Some(track.started_at_unix) },
            track_metadata: ListenBrainzMetadata {
                artist_name: &track.artist,
                track_name: &track.title,
                release_name: track.album.as_deref(),
                additional_info,
            },
        }],
    };
    serde_json::to_string(&body).map_err(|e| e.to_string())
}

fn submit_listenbrainz(
    client: &Client,
    token: &str,
    track: &ScrobbleTrack,
    playing_now: bool,
) -> Result<(), String> {
    let body = build_listenbrainz_payload(track, playing_now)?;
    let auth_header = format!("Token {}", token.trim());
    let resp = client
        .post(LISTENBRAINZ_SUBMIT_URL)
        .header(reqwest::header::AUTHORIZATION, auth_header)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(body)
        .send()
        .map_err(|e| format!("HTTP error: {e}"))?;

    let status = resp.status();
    if !status.is_success() {
        return Err(format!("HTTP {status}"));
    }
    Ok(())
}

pub fn lastfm_sign(params: &[(&str, &str)], api_secret: &str) -> String {
    let mut filtered: Vec<(&str, &str)> = params
        .iter()
        .copied()
        .filter(|(k, _)| *k != "format" && *k != "callback")
        .collect();
    filtered.sort_by(|a, b| a.0.cmp(b.0));

    let mut raw = String::new();
    for (k, v) in filtered {
        raw.push_str(k);
        raw.push_str(v);
    }
    raw.push_str(api_secret);
    md5_hex(raw.as_bytes())
}

pub fn encode_form_body(params: &[(&str, &str)]) -> String {
    let mut out = String::new();
    for (idx, (k, v)) in params.iter().enumerate() {
        if idx > 0 {
            out.push('&');
        }
        percent_encode_component(k, &mut out);
        out.push('=');
        percent_encode_component(v, &mut out);
    }
    out
}

fn percent_encode_component(input: &str, out: &mut String) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0f) as usize] as char);
        }
    }
}

pub fn md5_hex(input: &[u8]) -> String {
    #[rustfmt::skip]
    const SHIFTS: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
        5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    #[rustfmt::skip]
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee,
        0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
        0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be,
        0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa,
        0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c,
        0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
        0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05,
        0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039,
        0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1,
        0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
    ];

    let mut msg = input.to_vec();
    let bit_len = (input.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    let mut a0: u32 = 0x6745_2301;
    let mut b0: u32 = 0xefcd_ab89;
    let mut c0: u32 = 0x98ba_dcfe;
    let mut d0: u32 = 0x1032_5476;

    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for (idx, word) in m.iter_mut().enumerate() {
            let off = idx * 4;
            *word = u32::from_le_bytes([
                chunk[off],
                chunk[off + 1],
                chunk[off + 2],
                chunk[off + 3],
            ]);
        }

        let mut a = a0;
        let mut b = b0;
        let mut c = c0;
        let mut d = d0;

        for (i, (&k_val, &shift)) in K.iter().zip(SHIFTS.iter()).enumerate() {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            let sum = a.wrapping_add(f).wrapping_add(k_val).wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(shift));
            a = temp;
        }

        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut out = String::with_capacity(32);
    for word in [a0, b0, c0, d0] {
        for byte in word.to_le_bytes() {
            out.push_str(&format!("{byte:02x}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(title: &str, artist: &str, playing: bool, pos: f64, dur: f64) -> MediaSnapshot {
        MediaSnapshot {
            title: title.into(),
            artist: artist.into(),
            album: Some("Album".into()),
            artwork_url: None,
            playing,
            position_secs: pos,
            duration_secs: dur,
        }
    }

    #[test]
    fn md5_matches_rfc1321_vectors() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"a"), "0cc175b9c0f1b6a831c399e269772661");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(md5_hex(b"message digest"), "f96b697d7cb7938d525a2f31aaf161d0");
        assert_eq!(
            md5_hex(b"abcdefghijklmnopqrstuvwxyz"),
            "c3fcd3d76192e4007dfb496cca67e13b"
        );
    }

    #[test]
    fn lastfm_signature_sorts_params_and_ignores_format() {
        let sig = lastfm_sign(
            &[
                ("track", "Believe"),
                ("api_key", "KEY"),
                ("artist", "Cher"),
                ("method", "track.scrobble"),
                ("format", "json"),
            ],
            "SECRET",
        );
        let expected = md5_hex(b"api_keyKEYartistChermethodtrack.scrobbletrackBelieveSECRET");
        assert_eq!(sig, expected);
    }

    #[test]
    fn encodes_form_body_and_listenbrainz_payloads() {
        let form = encode_form_body(&[("artist", "AC/DC"), ("track", "Back In Black & Co.")]);
        assert_eq!(form, "artist=AC%2FDC&track=Back%20In%20Black%20%26%20Co.");

        let track = ScrobbleTrack {
            title: "Song".into(),
            artist: "Artist".into(),
            album: Some("Album".into()),
            duration_secs: 185.0,
            started_at_unix: 1_700_000_000,
        };
        let np: Value =
            serde_json::from_str(&build_listenbrainz_payload(&track, true).unwrap()).unwrap();
        assert_eq!(np["listen_type"], "playing_now");
        assert!(np["payload"][0].get("listened_at").is_none());
        assert_eq!(np["payload"][0]["track_metadata"]["additional_info"]["duration_ms"], 185_000);

        let single: Value =
            serde_json::from_str(&build_listenbrainz_payload(&track, false).unwrap()).unwrap();
        assert_eq!(single["listen_type"], "single");
        assert_eq!(single["payload"][0]["listened_at"], 1_700_000_000);
    }

    #[test]
    fn scrobble_threshold_respects_bounds() {
        assert_eq!(scrobble_threshold(0.0), None);
        assert_eq!(scrobble_threshold(29.9), None);
        assert_eq!(scrobble_threshold(30.0), Some(15.0));
        assert_eq!(scrobble_threshold(120.0), Some(60.0));
        assert_eq!(scrobble_threshold(600.0), Some(240.0));
    }

    #[test]
    fn playback_tracker_accumulates_while_playing_and_scrobbles_once() {
        let mut tracker = PlaybackTracker::default();
        let t0 = Instant::now();

        let a1 = tracker.on_snapshot(&snap("Track A", "Artist A", true, 0.0, 40.0), t0, 1000);
        assert!(a1.send_now_playing.is_some());
        assert!(a1.send_scrobble.is_none());

        // Pause at 10s: does not scrobble yet (threshold is 20s)
        let a2 = tracker.on_snapshot(
            &snap("Track A", "Artist A", false, 10.0, 40.0),
            t0 + Duration::from_secs(10),
            1010,
        );
        assert!(a2.send_now_playing.is_none());
        assert!(a2.send_scrobble.is_none());

        // Paused time does not accumulate even after 30s
        let a3 = tracker.on_tick(t0 + Duration::from_secs(40));
        assert!(a3.send_scrobble.is_none());

        // Resume at t0+40s, then tick 11s later -> accumulated = 10 + 11 = 21 >= 20 -> scrobble!
        let a4 = tracker.on_snapshot(
            &snap("Track A", "Artist A", true, 10.0, 40.0),
            t0 + Duration::from_secs(40),
            1040,
        );
        assert!(a4.send_scrobble.is_none());

        let a5 = tracker.on_tick(t0 + Duration::from_secs(51));
        assert_eq!(a5.send_scrobble.as_ref().map(|t| t.started_at_unix), Some(1000));

        // Subsequent ticks do not double-scrobble
        let a6 = tracker.on_tick(t0 + Duration::from_secs(60));
        assert!(a6.send_scrobble.is_none());

        // Replaying the same track from position < 5s starts a fresh scrobble cycle
        let a7 = tracker.on_snapshot(
            &snap("Track A", "Artist A", true, 0.5, 40.0),
            t0 + Duration::from_secs(70),
            1070,
        );
        assert!(a7.send_now_playing.is_some());

        tracker.clear();
        assert!(tracker.on_tick(t0 + Duration::from_secs(90)).send_scrobble.is_none());
    }
}
