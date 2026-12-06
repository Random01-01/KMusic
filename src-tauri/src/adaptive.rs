use std::collections::{HashMap, VecDeque};
use std::io::{Cursor, Read};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use image::{ImageFormat, ImageReader, Limits};
use reqwest::blocking::Client;
use reqwest::redirect::Policy;
use tauri::{AppHandle, Manager};

const MAX_ARTWORK_URL_LEN: usize = 512;
const MAX_IMAGE_BYTES: usize = 2 * 1024 * 1024;
const MAX_IMAGE_DIMENSION: u32 = 2048;
const MAX_IMAGE_ALLOC_BYTES: u64 = 16 * 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(4);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(6);
const PALETTE_CACHE_CAPACITY: usize = 64;
const SAMPLE_THUMB_DIM: u32 = 64;

const ALLOWED_ARTWORK_HOSTS: &[&str] = &[
    "lh1.googleusercontent.com",
    "lh2.googleusercontent.com",
    "lh3.googleusercontent.com",
    "lh4.googleusercontent.com",
    "lh5.googleusercontent.com",
    "lh6.googleusercontent.com",
    "yt3.googleusercontent.com",
    "yt3.ggpht.com",
    "yt4.ggpht.com",
    "i.ytimg.com",
    "i1.ytimg.com",
    "i2.ytimg.com",
    "i3.ytimg.com",
    "i4.ytimg.com",
    "i9.ytimg.com",
    "img.youtube.com",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdaptivePalette {
    pub accent: Rgb,
    pub bg_tint: Rgb,
}

impl AdaptivePalette {
    pub fn to_css(self) -> String {
        let Rgb { r: ar, g: ag, b: ab } = self.accent;
        let Rgb { r: tr, g: tg, b: tb } = self.bg_tint;
        let accent_hex = self.accent.to_hex();
        let hover_hex = Rgb {
            r: ar.saturating_add((255 - ar) / 5),
            g: ag.saturating_add((255 - ag) / 5),
            b: ab.saturating_add((255 - ab) / 5),
        }
        .to_hex();
        format!(
            "/* KMusic Adaptive Colors */\n\
             :root,\n\
             html[dark] {{\n\
               --kmusic-accent: {accent_hex};\n\
               --kmusic-accent-hover: {hover_hex};\n\
               --kmusic-accent-rgb: {ar}, {ag}, {ab};\n\
               --kmusic-bg-tint: rgba({tr}, {tg}, {tb}, 0.42);\n\
               --kmusic-bg-tint-rgb: {tr}, {tg}, {tb};\n\
             }}\n\
             #layout.ytmusic-app-layout,\n\
             ytmusic-player-page {{\n\
               background-image: radial-gradient(ellipse at 50% 0%, rgba({tr}, {tg}, {tb}, 0.36) 0%, transparent 72%) !important;\n\
             }}\n\
             ytmusic-player-bar {{\n\
               background-image: linear-gradient(90deg, rgba({tr}, {tg}, {tb}, 0.42), rgba({ar}, {ag}, {ab}, 0.10) 50%, rgba({tr}, {tg}, {tb}, 0.32)) !important;\n\
               border-top-color: rgba({ar}, {ag}, {ab}, 0.28) !important;\n\
             }}\n\
             #progress-bar.ytmusic-player-bar {{\n\
               --paper-slider-active-color: var(--kmusic-accent) !important;\n\
               --paper-slider-knob-color: var(--kmusic-accent-hover) !important;\n\
             }}\n"
        )
    }
}

enum Msg {
    Artwork(Option<String>),
    SetEnabled(bool),
    Reapply,
    ClearSession,
}

pub struct AdaptiveHandle {
    tx: Sender<Msg>,
    current_css: Arc<Mutex<String>>,
}

impl AdaptiveHandle {
    pub fn start(app: AppHandle, enabled: bool) -> Self {
        let (tx, rx) = channel();
        let current_css = Arc::new(Mutex::new(String::new()));
        let shared_css = Arc::clone(&current_css);

        thread::Builder::new()
            .name("kmusic-adaptive".into())
            .spawn(move || worker_loop(rx, app, enabled, shared_css))
            .ok();

        Self { tx, current_css }
    }

    pub fn update_artwork(&self, artwork_url: Option<String>) {
        let _ = self.tx.send(Msg::Artwork(artwork_url));
    }

    pub fn set_enabled(&self, enabled: bool) {
        let _ = self.tx.send(Msg::SetEnabled(enabled));
    }

    pub fn reapply(&self) {
        let _ = self.tx.send(Msg::Reapply);
    }

    pub fn clear_session(&self) {
        let _ = self.tx.send(Msg::ClearSession);
    }

    pub fn current_css(&self) -> String {
        self.current_css.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

struct PaletteCache {
    entries: HashMap<String, AdaptivePalette>,
    order: VecDeque<String>,
}

impl PaletteCache {
    fn new() -> Self {
        Self {
            entries: HashMap::with_capacity(PALETTE_CACHE_CAPACITY),
            order: VecDeque::with_capacity(PALETTE_CACHE_CAPACITY),
        }
    }

    fn get(&self, key: &str) -> Option<AdaptivePalette> {
        self.entries.get(key).copied()
    }

    fn insert(&mut self, key: String, palette: AdaptivePalette) {
        if let Some(slot) = self.entries.get_mut(&key) {
            *slot = palette;
            return;
        }
        if self.order.len() >= PALETTE_CACHE_CAPACITY {
            if let Some(oldest) = self.order.pop_front() {
                self.entries.remove(&oldest);
            }
        }
        self.order.push_back(key.clone());
        self.entries.insert(key, palette);
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
    }
}

struct WorkerState {
    enabled: bool,
    last_url: Option<String>,
    applied_url: Option<String>,
    cache: PaletteCache,
}

fn push_adaptive_css(app: &AppHandle, shared_css: &Arc<Mutex<String>>, css: String) {
    if let Ok(mut guard) = shared_css.lock() {
        *guard = css.clone();
    }
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let Ok(json) = serde_json::to_string(&css) else {
        return;
    };
    let js =
        format!("window.__KMUSIC_APPLY_ADAPTIVE__ && window.__KMUSIC_APPLY_ADAPTIVE__({json});");
    if let Err(e) = win.eval(&js) {
        tracing::debug!(error = %e, "failed to apply adaptive css to main webview");
    }
}

fn worker_loop(rx: Receiver<Msg>, app: AppHandle, enabled: bool, shared_css: Arc<Mutex<String>>) {
    let mut state =
        WorkerState { enabled, last_url: None, applied_url: None, cache: PaletteCache::new() };

    while let Ok(first) = rx.recv() {
        let mut reapply = false;
        apply_msg(&mut state, first, &mut reapply);
        while let Ok(next) = rx.try_recv() {
            apply_msg(&mut state, next, &mut reapply);
        }

        if !state.enabled {
            let had_css = shared_css.lock().map(|g| !g.is_empty()).unwrap_or(false);
            if had_css || state.applied_url.is_some() || reapply {
                state.applied_url = None;
                push_adaptive_css(&app, &shared_css, String::new());
            }
            continue;
        }

        let Some(url) = state.last_url.clone() else {
            if state.applied_url.is_some() || reapply {
                state.applied_url = None;
                push_adaptive_css(&app, &shared_css, String::new());
            }
            continue;
        };

        if !reapply && state.applied_url.as_deref() == Some(url.as_str()) {
            continue;
        }

        if let Some(cached) = state.cache.get(&url) {
            state.applied_url = Some(url);
            push_adaptive_css(&app, &shared_css, cached.to_css());
            continue;
        }

        match fetch_and_extract_palette(&url) {
            Ok(palette) => {
                state.cache.insert(url.clone(), palette);
                state.applied_url = Some(url);
                push_adaptive_css(&app, &shared_css, palette.to_css());
            }
            Err(err) => {
                tracing::debug!(error = %err, "adaptive palette extraction skipped");
                state.applied_url = Some(url);
                push_adaptive_css(&app, &shared_css, String::new());
            }
        }
    }
}

fn apply_msg(state: &mut WorkerState, msg: Msg, reapply: &mut bool) {
    match msg {
        Msg::Artwork(url) => {
            let normalized = url.and_then(|u| {
                let trimmed = u.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_string())
                }
            });
            state.last_url = normalized;
        }
        Msg::SetEnabled(enabled) => {
            if state.enabled != enabled {
                state.enabled = enabled;
                *reapply = true;
            }
        }
        Msg::Reapply => {
            *reapply = true;
        }
        Msg::ClearSession => {
            state.last_url = None;
            state.applied_url = None;
            state.cache.clear();
            *reapply = true;
        }
    }
}

pub fn validate_artwork_url(raw: &str) -> Result<tauri::Url, &'static str> {
    if raw.is_empty() || raw.len() > MAX_ARTWORK_URL_LEN {
        return Err("invalid artwork url length");
    }
    if raw.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("artwork url contains disallowed characters");
    }
    let url = tauri::Url::parse(raw).map_err(|_| "malformed artwork url")?;
    if url.scheme() != "https" {
        return Err("artwork url must use https");
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("artwork url cannot contain credentials");
    }
    if !matches!(url.port(), None | Some(443)) {
        return Err("artwork url uses non-standard port");
    }
    let host = url.host_str().ok_or("artwork url missing host")?;
    if !ALLOWED_ARTWORK_HOSTS.iter().any(|allowed| host.eq_ignore_ascii_case(allowed)) {
        return Err("artwork host not in allowlist");
    }
    Ok(url)
}

pub fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_ipv4(v4),
        IpAddr::V6(v6) => is_public_ipv6(v6),
    }
}

fn is_public_ipv4(ip: Ipv4Addr) -> bool {
    if ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_unspecified()
    {
        return false;
    }

    let [a, b, c, _] = ip.octets();
    // 0.0.0.0/8 ("this network")
    if a == 0 {
        return false;
    }
    // 100.64.0.0/10 (Carrier-Grade NAT / RFC 6598)
    if a == 100 && (64..=127).contains(&b) {
        return false;
    }
    // 192.0.0.0/24 (IETF Protocol Assignments)
    if a == 192 && b == 0 && c == 0 {
        return false;
    }
    // 198.18.0.0/15 (Benchmarking)
    if a == 198 && (b == 18 || b == 19) {
        return false;
    }
    // 240.0.0.0/4 (Reserved for future use)
    if a >= 240 {
        return false;
    }

    true
}

fn is_public_ipv6(ip: Ipv6Addr) -> bool {
    if let Some(mapped) = ip.to_ipv4_mapped() {
        return is_public_ipv4(mapped);
    }
    if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() {
        return false;
    }

    let segs = ip.segments();
    // Unique local addresses (fc00::/7)
    if (segs[0] & 0xfe00) == 0xfc00 {
        return false;
    }
    // Link-local unicast (fe80::/10)
    if (segs[0] & 0xffc0) == 0xfe80 {
        return false;
    }
    // Deprecated site-local (fec0::/10)
    if (segs[0] & 0xffc0) == 0xfec0 {
        return false;
    }
    // Documentation prefix (2001:db8::/32)
    if segs[0] == 0x2001 && segs[1] == 0x0db8 {
        return false;
    }

    true
}

fn resolve_public_addrs(host: &str) -> Result<Vec<SocketAddr>, String> {
    let resolved: Vec<SocketAddr> =
        (host, 443).to_socket_addrs().map_err(|e| format!("dns resolution failed: {e}"))?.collect();
    if resolved.is_empty() {
        return Err("dns returned no addresses".into());
    }
    if resolved.iter().any(|addr| !is_public_ip(addr.ip())) {
        return Err("artwork host resolved to non-public ip".into());
    }
    Ok(resolved)
}

fn fetch_artwork_bytes(raw_url: &str) -> Result<Vec<u8>, String> {
    let url = validate_artwork_url(raw_url).map_err(|e| e.to_string())?;
    let host = url.host_str().ok_or_else(|| "missing host".to_string())?;
    let addrs = resolve_public_addrs(host)?;

    let client = Client::builder()
        .https_only(true)
        .redirect(Policy::none())
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .resolve_to_addrs(host, &addrs)
        .build()
        .map_err(|e| format!("http client build failed: {e}"))?;

    let response =
        client.get(url.as_str()).send().map_err(|e| format!("http request failed: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("unexpected status: {}", response.status()));
    }

    if let Some(content_type) = response.headers().get(reqwest::header::CONTENT_TYPE) {
        let ct = content_type.to_str().unwrap_or("").trim().to_ascii_lowercase();
        if !ct.starts_with("image/") {
            return Err("non-image content type".into());
        }
    }

    if let Some(len) = response.content_length() {
        if len > MAX_IMAGE_BYTES as u64 {
            return Err("artwork exceeds content-length limit".into());
        }
    }

    let mut buf = Vec::new();
    response
        .take((MAX_IMAGE_BYTES + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|e| format!("failed reading artwork body: {e}"))?;

    if buf.is_empty() {
        return Err("empty artwork body".into());
    }
    if buf.len() > MAX_IMAGE_BYTES {
        return Err("artwork exceeded max byte limit".into());
    }

    Ok(buf)
}

fn fetch_and_extract_palette(raw_url: &str) -> Result<AdaptivePalette, String> {
    let bytes = fetch_artwork_bytes(raw_url)?;
    extract_palette_from_bytes(&bytes)
}

pub fn extract_palette_from_bytes(bytes: &[u8]) -> Result<AdaptivePalette, String> {
    if bytes.is_empty() {
        return Err("empty image buffer".into());
    }
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err("image buffer exceeds byte limit".into());
    }

    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| format!("failed to inspect image format: {e}"))?;

    match reader.format() {
        Some(ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP) => {}
        _ => return Err("unsupported image format".into()),
    }

    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    limits.max_alloc = Some(MAX_IMAGE_ALLOC_BYTES);
    reader.limits(limits);

    let decoded = reader.decode().map_err(|e| format!("image decode failed: {e}"))?;
    let thumb = decoded.thumbnail(SAMPLE_THUMB_DIM, SAMPLE_THUMB_DIM).to_rgb8();

    let pixels = thumb.pixels().map(|p| Rgb { r: p[0], g: p[1], b: p[2] });
    extract_palette_from_rgb_pixels(pixels).ok_or_else(|| "could not extract dominant color".into())
}

#[derive(Default)]
struct Bucket {
    count: u64,
    sum_r: u64,
    sum_g: u64,
    sum_b: u64,
}

pub fn extract_palette_from_rgb_pixels(
    pixels: impl IntoIterator<Item = Rgb>,
) -> Option<AdaptivePalette> {
    let mut buckets: HashMap<u16, Bucket> = HashMap::new();

    for px in pixels {
        let key = (u16::from(px.r >> 4) << 8) | (u16::from(px.g >> 4) << 4) | u16::from(px.b >> 4);
        let entry = buckets.entry(key).or_default();
        entry.count += 1;
        entry.sum_r += u64::from(px.r);
        entry.sum_g += u64::from(px.g);
        entry.sum_b += u64::from(px.b);
    }

    if buckets.is_empty() {
        return None;
    }

    let mut best_vibrant: Option<(f64, Rgb)> = None;
    let mut best_balanced: Option<(u64, Rgb)> = None;
    let mut best_overall: Option<(u64, Rgb)> = None;

    for bucket in buckets.into_values() {
        if bucket.count == 0 {
            continue;
        }
        let avg = Rgb {
            r: (bucket.sum_r / bucket.count) as u8,
            g: (bucket.sum_g / bucket.count) as u8,
            b: (bucket.sum_b / bucket.count) as u8,
        };
        let (_h, s, l) = rgb_to_hsl(avg);

        update_best(&mut best_overall, bucket.count, avg);
        if (0.08..=0.92).contains(&l) {
            update_best(&mut best_balanced, bucket.count, avg);
        }

        if (0.12..=0.90).contains(&l) && s >= 0.15 {
            let pop = (bucket.count as f64).powf(0.65);
            let sat_weight = 0.25 + s * 1.4;
            let lum_weight = (1.0 - (l - 0.55).abs() * 1.1).max(0.2);
            let score = pop * sat_weight * lum_weight;
            update_best(&mut best_vibrant, score, avg);
        }
    }

    let seed = best_vibrant
        .map(|(_, rgb)| rgb)
        .or_else(|| best_balanced.map(|(_, rgb)| rgb))
        .or_else(|| best_overall.map(|(_, rgb)| rgb))?;

    Some(build_dark_ui_palette(seed))
}

fn update_best<T: PartialOrd>(slot: &mut Option<(T, Rgb)>, cand: T, avg: Rgb) {
    let replace = match slot {
        None => true,
        Some((best, _)) => cand > *best,
    };
    if replace {
        *slot = Some((cand, avg));
    }
}

fn build_dark_ui_palette(seed: Rgb) -> AdaptivePalette {
    let (h, s, l) = rgb_to_hsl(seed);

    let (accent_s, accent_l, tint_s) = if s < 0.12 {
        (0.0, l.clamp(0.66, 0.80), 0.0)
    } else {
        (s.clamp(0.42, 0.92), l.clamp(0.54, 0.72), (s * 0.65).clamp(0.10, 0.55))
    };

    AdaptivePalette {
        accent: hsl_to_rgb(h, accent_s, accent_l),
        bg_tint: hsl_to_rgb(h, tint_s, 0.16),
    }
}

fn rgb_to_hsl(rgb: Rgb) -> (f64, f64, f64) {
    let r = f64::from(rgb.r) / 255.0;
    let g = f64::from(rgb.g) / 255.0;
    let b = f64::from(rgb.b) / 255.0;

    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;

    let delta = max - min;
    if delta < 1e-6 {
        return (0.0, 0.0, l);
    }

    let s = if l > 0.5 { delta / (2.0 - max - min) } else { delta / (max + min) };

    let mut h = if (max - r).abs() < 1e-9 {
        (g - b) / delta + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() < 1e-9 {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    h /= 6.0;

    (h, s, l)
}

fn hsl_to_rgb(h: f64, s: f64, l: f64) -> Rgb {
    if s <= 1e-6 {
        let v = (l * 255.0).round().clamp(0.0, 255.0) as u8;
        return Rgb { r: v, g: v, b: v };
    }

    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;

    let to_u8 = |c: f64| (c * 255.0).round().clamp(0.0, 255.0) as u8;
    Rgb {
        r: to_u8(hue_to_rgb(p, q, h + 1.0 / 3.0)),
        g: to_u8(hue_to_rgb(p, q, h)),
        b: to_u8(hue_to_rgb(p, q, h - 1.0 / 3.0)),
    }
}

fn hue_to_rgb(p: f64, q: f64, mut t: f64) -> f64 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    if t < 1.0 / 6.0 {
        return p + (q - p) * 6.0 * t;
    }
    if t < 1.0 / 2.0 {
        return q;
    }
    if t < 2.0 / 3.0 {
        return p + (q - p) * (2.0 / 3.0 - t) * 6.0;
    }
    p
}

#[cfg(test)]
mod tests {
    use image::RgbImage;

    use super::*;

    #[test]
    fn validates_artwork_url_allowlist_and_rejects_ssrf_shapes() {
        assert!(validate_artwork_url("https://lh3.googleusercontent.com/abc123=w544-h544-l90-rj")
            .is_ok());
        assert!(validate_artwork_url("https://i.ytimg.com/vi/dQw4w9WgXcQ/sddefault.jpg").is_ok());
        assert!(validate_artwork_url("https://yt3.ggpht.com/ytc/AIdro_example").is_ok());
        assert!(validate_artwork_url("https://lh3.googleusercontent.com:443/cover.jpg").is_ok());

        // Non-HTTPS or non-allowlisted hosts
        assert!(validate_artwork_url("http://lh3.googleusercontent.com/cover.jpg").is_err());
        assert!(validate_artwork_url("https://evil.com/cover.jpg").is_err());
        assert!(validate_artwork_url("https://lh3.googleusercontent.com.evil.com/a.jpg").is_err());
        assert!(validate_artwork_url("https://sub.lh3.googleusercontent.com/a.jpg").is_err());

        // IP literals, local endpoints, credentials, weird ports, control chars, oversized
        assert!(validate_artwork_url("https://127.0.0.1/cover.jpg").is_err());
        assert!(validate_artwork_url("https://169.254.169.254/latest/meta-data").is_err());
        assert!(validate_artwork_url("https://[::1]/cover.jpg").is_err());
        assert!(validate_artwork_url("https://user:pass@lh3.googleusercontent.com/a.jpg").is_err());
        assert!(validate_artwork_url("https://lh3.googleusercontent.com:8443/a.jpg").is_err());
        assert!(validate_artwork_url("https://lh3.googleusercontent.com/a\n.jpg").is_err());
        assert!(validate_artwork_url("").is_err());

        let oversized = format!("https://lh3.googleusercontent.com/{}", "a".repeat(500));
        assert!(validate_artwork_url(&oversized).is_err());
    }

    #[test]
    fn rejects_private_and_non_public_ips() {
        // Public IPs
        assert!(is_public_ip("8.8.8.8".parse().unwrap()));
        assert!(is_public_ip("142.250.190.46".parse().unwrap()));
        assert!(is_public_ip("2607:f8b0:4005:80b::200e".parse().unwrap()));

        // Loopback, private, link-local, metadata, CGNAT, multicast, docs, IPv4-mapped
        assert!(!is_public_ip("127.0.0.1".parse().unwrap()));
        assert!(!is_public_ip("10.0.0.1".parse().unwrap()));
        assert!(!is_public_ip("172.16.5.4".parse().unwrap()));
        assert!(!is_public_ip("192.168.1.1".parse().unwrap()));
        assert!(!is_public_ip("169.254.169.254".parse().unwrap()));
        assert!(!is_public_ip("100.64.0.1".parse().unwrap()));
        assert!(!is_public_ip("0.0.0.0".parse().unwrap()));
        assert!(!is_public_ip("224.0.0.1".parse().unwrap()));
        assert!(!is_public_ip("::1".parse().unwrap()));
        assert!(!is_public_ip("fc00::1".parse().unwrap()));
        assert!(!is_public_ip("fe80::1".parse().unwrap()));
        assert!(!is_public_ip("2001:db8::1".parse().unwrap()));
        assert!(!is_public_ip("::ffff:127.0.0.1".parse().unwrap()));
        assert!(!is_public_ip("::ffff:169.254.169.254".parse().unwrap()));
    }

    #[test]
    fn extracts_vibrant_accent_and_dark_tint_from_pixels() {
        let mut pixels = vec![Rgb { r: 12, g: 12, b: 14 }; 400];
        pixels.extend(vec![Rgb { r: 30, g: 144, b: 255 }; 120]);

        let palette = extract_palette_from_rgb_pixels(pixels).expect("palette extracted");
        assert!(palette.accent.b > palette.accent.r);
        assert!(palette.bg_tint.b >= palette.bg_tint.r);

        let (_, _, accent_l) = rgb_to_hsl(palette.accent);
        let (_, _, tint_l) = rgb_to_hsl(palette.bg_tint);
        assert!(accent_l >= 0.50);
        assert!(tint_l <= 0.25);

        let css = palette.to_css();
        assert!(css.contains("html[dark]"));
        assert!(css.contains("--kmusic-accent: #"));
        assert!(css.contains("--kmusic-accent-hover: #"));
        assert!(css.contains("--kmusic-bg-tint: rgba("));
        assert!(css.contains("ytmusic-player-bar"));
    }

    #[test]
    fn handles_monochrome_artwork_gracefully() {
        let pixels = vec![Rgb { r: 40, g: 40, b: 40 }; 100];
        let palette = extract_palette_from_rgb_pixels(pixels).expect("monochrome palette");
        assert_eq!(palette.accent.r, palette.accent.g);
        assert_eq!(palette.accent.g, palette.accent.b);
        assert!(palette.accent.r >= 150);
    }

    #[test]
    fn decodes_in_memory_png_and_rejects_invalid_bytes() {
        let mut img = RgbImage::new(32, 32);
        for pixel in img.pixels_mut() {
            *pixel = image::Rgb([220, 48, 84]);
        }
        let mut png_bytes = Vec::new();
        img.write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png).expect("encode png");

        let palette = extract_palette_from_bytes(&png_bytes).expect("decode png palette");
        assert!(palette.accent.r > palette.accent.g);
        assert!(palette.accent.r > palette.accent.b);

        assert!(extract_palette_from_bytes(&[]).is_err());
        assert!(extract_palette_from_bytes(b"not an image at all").is_err());
        let oversized = vec![0u8; MAX_IMAGE_BYTES + 1];
        assert!(extract_palette_from_bytes(&oversized).is_err());
    }

    #[test]
    fn palette_cache_clear_empties_entries_and_order() {
        let mut cache = PaletteCache::new();
        let palette = AdaptivePalette {
            accent: Rgb { r: 255, g: 59, b: 92 },
            bg_tint: Rgb { r: 40, g: 16, b: 24 },
        };
        cache.insert("https://lh3.googleusercontent.com/cover".into(), palette);
        assert!(cache.get("https://lh3.googleusercontent.com/cover").is_some());

        cache.clear();
        assert!(cache.get("https://lh3.googleusercontent.com/cover").is_none());
        assert!(cache.entries.is_empty());
        assert!(cache.order.is_empty());
    }
}
