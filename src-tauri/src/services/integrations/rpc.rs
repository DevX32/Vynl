use discord_rich_presence::activity::{Activity, ActivityType, Assets, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use once_cell::sync::Lazy;
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::commands::types::RpcPresence;

const APP_ID: u64 = 1538939101225427014;
const RECONNECT_MIN: Duration = Duration::from_secs(1);
const RECONNECT_MAX: Duration = Duration::from_secs(30);
const WORKER_TICK: Duration = Duration::from_secs(2);

static WORKER_TX: Lazy<Mutex<Option<mpsc::Sender<Option<RpcPresence>>>>> =
    Lazy::new(|| Mutex::new(None));
static LAST_PRESENCE: Lazy<Mutex<Option<RpcPresence>>> = Lazy::new(|| Mutex::new(None));

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn is_public_v4(ip: &std::net::Ipv4Addr) -> bool {
    if ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
    {
        return false;
    }
    let octets = ip.octets();
    if octets[0] == 0 {
        return false;
    }
    if octets[0] == 100 && (octets[1] & 0b1100_0000) == 0b0100_0000 {
        return false;
    }
    if octets[0] == 192 && octets[1] == 0 && octets[2] == 0 {
        return false;
    }
    if octets[0] == 198 && (octets[1] & 0b1111_1110) == 0b0001_0010 {
        return false;
    }
    true
}

fn is_public_v6_embedded_v4(ip: &std::net::Ipv6Addr) -> Option<std::net::IpAddr> {
    let segments = ip.segments();
    if segments[0] == 0x64 && segments[1] == 0xff9b {
        let embedded = std::net::Ipv4Addr::new(
            ((segments[6] >> 8) & 0xff) as u8,
            (segments[6] & 0xff) as u8,
            ((segments[7] >> 8) & 0xff) as u8,
            (segments[7] & 0xff) as u8,
        );
        return Some(std::net::IpAddr::V4(embedded));
    }
    if segments[0] == 0x2002 {
        let embedded = std::net::Ipv4Addr::new(
            ((segments[1] >> 8) & 0xff) as u8,
            (segments[1] & 0xff) as u8,
            ((segments[2] >> 8) & 0xff) as u8,
            (segments[2] & 0xff) as u8,
        );
        return Some(std::net::IpAddr::V4(embedded));
    }
    None
}

pub fn is_public_ip(ip: &std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(ip) => is_public_v4(ip),
        std::net::IpAddr::V6(ip) => {
            if let Some(embedded) = is_public_v6_embedded_v4(ip) {
                return is_public_ip(&embedded);
            }
            if let Some(mapped) = ip.to_ipv4_mapped() {
                return is_public_v4(&mapped);
            }
            let segments = ip.segments();
            let unique_local = (segments[0] & 0xfe00) == 0xfc00;
            let link_local = (segments[0] & 0xffc0) == 0xfe80;
            let multicast = (segments[0] & 0xff00) == 0xff00;
            !(ip.is_loopback() || ip.is_unspecified() || unique_local || link_local || multicast)
        }
    }
}

pub fn is_public_host(host: &str) -> bool {
    let trimmed = host.trim();
    let trimmed = trimmed.trim_start_matches('[').trim_end_matches(']');
    let normalized = trimmed.trim_end_matches('.');
    if let Ok(ip) = normalized.parse::<std::net::IpAddr>() {
        return is_public_ip(&ip);
    }

    let normalized = normalized.to_lowercase();
    !(normalized.eq_ignore_ascii_case("localhost")
        || normalized.ends_with(".local")
        || normalized.ends_with(".localhost")
        || !normalized.contains('.'))
}

pub fn is_public_cover(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }

    let Some(host) = parsed.host_str() else {
        return false;
    };
    is_public_host(host)
}

static COVER_CACHE: Lazy<Mutex<std::collections::HashMap<String, String>>> =
    Lazy::new(|| Mutex::new(std::collections::HashMap::new()));

fn square_cover_url(url: &str) -> String {
    let Some(start) = url.find("=w") else {
        return url.to_string();
    };
    let bytes = url.as_bytes();
    let mut w_end = start + 2;
    while bytes.get(w_end).is_some_and(|b| b.is_ascii_digit()) {
        w_end += 1;
    }
    if !url[w_end..].starts_with("-h") {
        return url.to_string();
    }
    let mut h_end = w_end + 2;
    while bytes.get(h_end).is_some_and(|b| b.is_ascii_digit()) {
        h_end += 1;
    }
    let mut out = String::with_capacity(url.len() + 8);
    out.push_str(&url[..start]);
    out.push_str("=w512-h512");
    out.push_str(&url[h_end..]);
    out
}

fn normalize_cover(cover: &str) -> Option<String> {
    if !is_public_cover(cover) {
        return None;
    }
    let mut cache = COVER_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(cached) = cache.get(cover) {
        return Some(cached.clone());
    }
    let normalized = crate::services::media::cover_cache::normalize_cover_url(cover).into_owned();
    let normalized = square_cover_url(&normalized);
    if cache.len() >= 200 {
        cache.clear();
    }
    cache.insert(cover.to_string(), normalized.clone());
    Some(normalized)
}

fn youtube_id(s: &str) -> Option<String> {
    let id = s.trim();
    let ok = id.len() >= 6
        && id.len() <= 20
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    ok.then(|| id.to_string())
}

fn youtube_id_from_source(url: &str) -> Option<String> {
    let parsed = reqwest::Url::parse(url).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    if host == "youtu.be" {
        return youtube_id(parsed.path_segments()?.next()?);
    }
    if matches!(
        host.as_str(),
        "www.youtube.com" | "youtube.com" | "music.youtube.com" | "m.youtube.com"
    ) {
        if let Some(v) = parsed
            .query_pairs()
            .find(|(k, _)| k == "v")
            .map(|(_, v)| v.to_string())
        {
            return youtube_id(&v);
        }
        let mut segs = parsed.path_segments()?;
        let first = segs.next()?;
        if matches!(first, "shorts" | "embed" | "v") {
            return youtube_id(segs.next()?);
        }
    }
    None
}

fn youtube_cover(source_url: Option<&str>, id: Option<&str>) -> Option<String> {
    let vid = source_url
        .and_then(youtube_id_from_source)
        .or_else(|| id.and_then(youtube_id));
    vid.map(|id| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"))
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max.saturating_sub(1)).collect::<String>() + "…"
    }
}

type AppliedKey = (
    Option<String>,
    String,
    String,
    String,
    i64,
    bool,
    Option<String>,
);

fn content_key(p: &RpcPresence) -> AppliedKey {
    (
        p.id.clone(),
        p.title.clone(),
        p.artist.clone(),
        p.album.clone(),
        (p.duration * 1000.0) as i64,
        p.playing,
        p.cover.clone(),
    )
}

fn build_activity(p: &RpcPresence) -> Activity<'static> {
    let title = if p.title.is_empty() {
        "Vynl".to_string()
    } else {
        truncate(&p.title, 128)
    };
    let state = if p.artist.is_empty() {
        if p.album.is_empty() {
            "Vynl".to_string()
        } else {
            truncate(&p.album, 128)
        }
    } else {
        truncate(&p.artist, 128)
    };

    let mut activity = Activity::new()
        .details(title.clone())
        .state(state)
        .activity_type(ActivityType::Listening);

    if p.playing {
        let start = (now_secs() as i64 - p.time as i64).max(0);
        if p.duration > 0.0 {
            activity = activity.timestamps(
                Timestamps::new()
                    .start(start)
                    .end(start + p.duration as i64),
            );
        } else {
            activity = activity.timestamps(Timestamps::new().start(start));
        }
    }

    let public_cover = p
        .cover
        .as_deref()
        .and_then(normalize_cover)
        .or_else(|| youtube_cover(p.source_url.as_deref(), p.id.as_deref()));
    let has_cover = public_cover.is_some();
    let img = public_cover.unwrap_or_else(|| "vynl".to_string());
    let mut assets = Assets::new().large_image(img);

    if has_cover {
        assets = assets.small_image("vynl").small_text("Vynl");
    }
    if !p.album.is_empty() {
        assets = assets.large_text(truncate(&p.album, 128));
    }
    activity = activity.assets(assets);

    activity
}

fn rpc_worker(rx: mpsc::Receiver<Option<RpcPresence>>) {
    let mut client: Option<DiscordIpcClient> = None;
    let mut last_presence: Option<RpcPresence> = None;
    let mut applied_key: Option<AppliedKey> = None;
    let mut backoff = RECONNECT_MIN;
    let mut next_retry = Instant::now();

    loop {
        match rx.recv_timeout(WORKER_TICK) {
            Ok(presence) => {
                last_presence = presence;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }

        if client.is_none() && last_presence.is_some() && Instant::now() >= next_retry {
            let mut candidate = DiscordIpcClient::new(APP_ID.to_string());
            if candidate.connect().is_ok() {
                client = Some(candidate);
                backoff = RECONNECT_MIN;
                next_retry = Instant::now();
                applied_key = None;
            } else {
                next_retry = Instant::now() + backoff;
                backoff = (backoff * 2).min(RECONNECT_MAX);
            }
        }

        if let Some(c) = client.as_mut() {
            let desired = last_presence.clone();
            let key = desired.as_ref().map(content_key);
            if applied_key != key {
                let result = match &desired {
                    Some(p) => c.set_activity(build_activity(p)),
                    None => c.clear_activity(),
                };
                match result {
                    Ok(_) => {
                        applied_key = key;
                        backoff = RECONNECT_MIN;
                    }
                    Err(_) => {
                        client = None;
                        applied_key = None;
                        next_retry = Instant::now() + backoff;
                        backoff = (backoff * 2).min(RECONNECT_MAX);
                    }
                }
            }
        } else {
            applied_key = None;
        }

        if last_presence.is_none() && client.is_some() && applied_key.is_some() {
            if let Some(c) = client.as_mut() {
                let _ = c.clear_activity();
            }
            applied_key = None;
        }
    }
}

fn worker_tx() -> Option<mpsc::Sender<Option<RpcPresence>>> {
    let mut guard = WORKER_TX.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        let (tx, rx) = mpsc::channel::<Option<RpcPresence>>();
        match std::thread::Builder::new()
            .name("vynl-discord-rpc".to_string())
            .spawn(move || rpc_worker(rx))
        {
            Ok(_) => *guard = Some(tx),
            Err(error) => {
                log::error!("discord rpc worker failed to start: {error}");
                return None;
            }
        }
    }
    guard.clone()
}

pub fn update_presence(presence: Option<&RpcPresence>) {
    {
        let mut last = LAST_PRESENCE.lock().unwrap_or_else(|e| e.into_inner());
        *last = presence.cloned();
    }
    if let Some(tx) = worker_tx() {
        let _ = tx.send(presence.cloned());
    }
}

pub fn patch_cover(id: Option<String>, artist: &str, album: &str, title: &str, cover: String) {
    let cached = LAST_PRESENCE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(current) = cached.as_ref() else {
        return;
    };
    let id_matches = match (id.as_deref(), current.id.as_deref()) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    };
    if id_matches {
        // ok
    } else if current.artist != artist || current.album != album || current.title != title {
        return;
    }
    if current.cover.as_deref() == Some(cover.as_str()) {
        return;
    }
    let mut next = current.clone();
    next.cover = Some(cover);
    drop(cached);
    update_presence(Some(&next));
}
