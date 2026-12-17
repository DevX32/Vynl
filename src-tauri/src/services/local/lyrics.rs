use crate::commands::types::{LyricsKind, LyricsLookup, LyricsResult};
use crate::services::common::lru::LruCache;
use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const FAIL_CACHE_MAX: usize = 500;
const DISK_CACHE_MAX: usize = 1000;
const REMOTE_CACHE_MAX: usize = 500;
const DISK_CACHE_FILE: &str = "lyrics-cache.json";

const NEGATIVE_CACHE_TTL_MS: u64 = 10 * 60 * 1000;
static LRC_TIMESTAMP_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^[ \t]*\[[ \t]*\d{1,3}:\d{1,2}(?::\d{1,4})?(?:[.,]\d{1,4})?[ \t]*\]").unwrap()
});
static META_EXTRA_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\([^)]*\)|\[[^]]*\]").unwrap());

static REMOTE_CACHE: OnceLock<tokio::sync::RwLock<LruCache<Option<LyricsResult>>>> =
    OnceLock::new();

fn remote_cache() -> &'static tokio::sync::RwLock<LruCache<Option<LyricsResult>>> {
    REMOTE_CACHE.get_or_init(|| tokio::sync::RwLock::new(LruCache::new(REMOTE_CACHE_MAX)))
}

static FAIL_CACHE: OnceLock<tokio::sync::RwLock<HashMap<String, u64>>> = OnceLock::new();

fn fail_cache() -> &'static tokio::sync::RwLock<HashMap<String, u64>> {
    FAIL_CACHE.get_or_init(|| tokio::sync::RwLock::new(HashMap::new()))
}

pub fn clear_memory_caches() {
    remote_cache().blocking_write().clear();
    fail_cache().blocking_write().clear();
}

static DISK_MUTEX: OnceLock<Mutex<()>> = OnceLock::new();

fn disk_mutex() -> &'static Mutex<()> {
    DISK_MUTEX.get_or_init(|| Mutex::new(()))
}

static HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

fn http_client() -> &'static reqwest::Client {
    HTTP_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent("Vynl/1.0 (https://github.com/DevX32/Vynl)")
            .connect_timeout(std::time::Duration::from_secs(5))
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

pub fn sidecar_path(file: &str, ext: &str) -> PathBuf {
    let p = Path::new(file);
    let parent = p.parent().unwrap_or(Path::new("."));
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("unknown");
    parent.join("lyrics").join(format!("{}.{}", stem, ext))
}

pub fn legacy_sidecar_path(file: &str, ext: &str) -> PathBuf {
    let p = Path::new(file);
    let parent = p.parent().unwrap_or(Path::new("."));
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("unknown");
    parent.join(format!("{}.{}", stem, ext))
}

pub fn is_ttml(text: &str) -> bool {
    let bytes = text.as_bytes();
    for i in 0..bytes.len().saturating_sub(3) {
        if bytes[i] != b'<' {
            continue;
        }
        let (b1, b2, b3) = (bytes[i + 1], bytes[i + 2], bytes[i + 3]);
        if !b1.eq_ignore_ascii_case(&b't') || !b2.eq_ignore_ascii_case(&b't') {
            continue;
        }
        if matches!(b3, b' ' | b'\t' | b'\r' | b'\n' | b'>' | b'/') {
            return true;
        }
        if b3.eq_ignore_ascii_case(&b'm') || b3.eq_ignore_ascii_case(&b'l') {
            return true;
        }
    }
    false
}

pub fn is_lrc(text: &str) -> bool {
    text.lines()
        .any(|line| LRC_TIMESTAMP_RE.is_match(line.trim_start()))
}

pub fn lyrics_kind(text: &str) -> LyricsKind {
    if is_ttml(text) {
        LyricsKind::Ttml
    } else if is_lrc(text) {
        LyricsKind::Lrc
    } else {
        LyricsKind::Txt
    }
}

pub fn local_lyrics(file: &str) -> Option<LyricsResult> {
    for kind in &["ttml", "lrc", "txt"] {
        for p in [sidecar_path(file, kind), legacy_sidecar_path(file, kind)] {
            match fs::read_to_string(&p) {
                Ok(text) if !text.trim().is_empty() => {
                    let lyrics_kind = match *kind {
                        "lrc" => crate::commands::types::LyricsKind::Lrc,
                        "ttml" => crate::commands::types::LyricsKind::Ttml,
                        _ => crate::commands::types::LyricsKind::Txt,
                    };
                    return Some(LyricsResult {
                        kind: lyrics_kind,
                        text,
                        source: crate::commands::types::LyricsSource::Local,
                        file: Some(p.to_string_lossy().to_string()),
                        translation: None,
                    });
                }
                _ => continue,
            }
        }
    }
    None
}

pub fn remove_stale_sidecars(file: &str, ext: &str) {
    for other in ["ttml", "lrc", "txt"] {
        if other == ext {
            continue;
        }
        let _ = fs::remove_file(sidecar_path(file, other));
    }
}

pub fn save_manual_lyrics(file: &str, kind: LyricsKind, text: &str) -> Result<(), String> {
    let ext = match kind {
        LyricsKind::Lrc => "lrc",
        LyricsKind::Ttml => "ttml",
        LyricsKind::Txt => "txt",
    };

    let path = sidecar_path(file, ext);
    if text.trim().is_empty() {
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(legacy_sidecar_path(file, ext));
        return Ok(());
    }
    let Some(parent) = path.parent() else {
        return Err("Could not resolve lyrics directory".into());
    };
    fs::create_dir_all(parent).map_err(|e| format!("Could not create lyrics directory: {e}"))?;

    let temp = path.with_extension(format!(
        "{ext}.{}.{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    fs::write(&temp, text).map_err(|e| format!("Could not save lyrics: {e}"))?;
    if let Err(err) = fs::rename(&temp, &path) {
        let _ = fs::remove_file(&temp);
        return Err(format!("Could not save lyrics: {err}"));
    }

    remove_stale_sidecars(file, ext);

    Ok(())
}

pub fn clear_manual_lyrics(file: &str) -> Result<(), String> {
    for ext in ["lrc", "ttml", "txt"] {
        let _ = fs::remove_file(sidecar_path(file, ext));
        let _ = fs::remove_file(legacy_sidecar_path(file, ext));
    }
    Ok(())
}

pub fn embed_lyrics(file: &str, text: &str) -> Result<(), String> {
    crate::services::media::audio::embed_lyrics(Path::new(file), text)
}

fn cache_key(lookup: &LyricsLookup) -> String {
    format!("v5:{}", serde_json::to_string(lookup).unwrap_or_default())
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct DiskCacheEntry {
    key: String,
    result: Option<LyricsResult>,
    accessed_at: u64,
}

fn disk_cache_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join(DISK_CACHE_FILE)
}

fn disk_cache_touch(user_data_dir: &Path, key: &str) -> Option<DiskCacheEntry> {
    let now = now_millis();
    let _lock = disk_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let path = disk_cache_path(user_data_dir);
    let entries: Vec<DiskCacheEntry> = fs::read_to_string(&path)
        .ok()
        .and_then(|d| serde_json::from_str(&d).ok())
        .unwrap_or_default();
    let mut map: HashMap<String, DiskCacheEntry> =
        entries.into_iter().map(|e| (e.key.clone(), e)).collect();
    let entry = map.get_mut(key)?;
    entry.accessed_at = now;
    let touched = entry.clone();
    let mut entries: Vec<&DiskCacheEntry> = map.values().collect();
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.accessed_at));
    entries.truncate(DISK_CACHE_MAX);
    let _ = crate::services::common::util::write_json(&path, &entries);
    Some(touched)
}

fn load_disk_cache(user_data_dir: &Path) -> (HashMap<String, DiskCacheEntry>, Option<SystemTime>) {
    let _lock = disk_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let path = disk_cache_path(user_data_dir);
    let mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
    let entries: Vec<DiskCacheEntry> = fs::read_to_string(&path)
        .ok()
        .and_then(|d| serde_json::from_str(&d).ok())
        .unwrap_or_default();
    let map = entries.into_iter().map(|e| (e.key.clone(), e)).collect();
    (map, mtime)
}

pub async fn fetch_lyrics_with_cache(
    lookup: &LyricsLookup,
    user_data_dir: &Path,
    force: bool,
) -> Result<Option<LyricsResult>, String> {
    let key = cache_key(lookup);

    if force {
        remote_cache().write().await.remove(&key);
        fail_cache().write().await.remove(&key);
        disk_cache_remove(user_data_dir, &key);
    } else {
        {
            let mut cache = remote_cache().write().await;
            if let Some(cached) = cache.get(&key) {
                return Ok(cached.clone());
            }
        }

        {
            let mut fails = fail_cache().write().await;
            if let Some(at) = fails.get(&key) {
                if now_millis().saturating_sub(*at) < NEGATIVE_CACHE_TTL_MS {
                    return Ok(None);
                }
                fails.remove(&key);
            }
        }

        let now = now_millis();
        let disk = load_disk_cache(user_data_dir).0;
        if let Some(entry) = disk.get(&key).cloned() {
            if let Some(hit) = entry.result {
                disk_cache_touch(user_data_dir, &key);
                let mut mem_cache = remote_cache().write().await;
                mem_cache.insert(key, Some(hit.clone()));
                return Ok(Some(hit));
            }
            if now.saturating_sub(entry.accessed_at) < NEGATIVE_CACHE_TTL_MS {
                return Ok(None);
            }
            disk_cache_remove(user_data_dir, &key);
        }
    }

    let result = do_fetch(lookup).await?;

    {
        let mut cache = remote_cache().write().await;
        if let Some(hit) = &result {
            cache.insert(key.clone(), Some(hit.clone()));
        } else {
            let mut fails = fail_cache().write().await;
            if fails.len() >= FAIL_CACHE_MAX {
                fails.clear();
            }
            fails.insert(key.clone(), now_millis());
        }
    }

    disk_cache_update(user_data_dir, &key, result.clone());

    Ok(result)
}

fn path_cache_key(path: &str) -> String {
    format!("path:{path}")
}

fn disk_cache_update(user_data_dir: &Path, key: &str, result: Option<LyricsResult>) {
    let now = now_millis();
    let _lock = disk_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let path = disk_cache_path(user_data_dir);
    let entries: Vec<DiskCacheEntry> = fs::read_to_string(&path)
        .ok()
        .and_then(|d| serde_json::from_str(&d).ok())
        .unwrap_or_default();
    let mut map: HashMap<String, DiskCacheEntry> =
        entries.into_iter().map(|e| (e.key.clone(), e)).collect();
    map.insert(
        key.to_string(),
        DiskCacheEntry {
            key: key.to_string(),
            result,
            accessed_at: now,
        },
    );
    let mut entries: Vec<&DiskCacheEntry> = map.values().collect();
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.accessed_at));
    entries.truncate(DISK_CACHE_MAX);
    let _ = crate::services::common::util::write_json(&path, &entries);
}

fn disk_cache_remove(user_data_dir: &Path, key: &str) {
    let _lock = disk_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let path = disk_cache_path(user_data_dir);
    let entries: Vec<DiskCacheEntry> = fs::read_to_string(&path)
        .ok()
        .and_then(|d| serde_json::from_str(&d).ok())
        .unwrap_or_default();
    let mut map: HashMap<String, DiskCacheEntry> =
        entries.into_iter().map(|e| (e.key.clone(), e)).collect();
    map.remove(key);
    let mut entries: Vec<&DiskCacheEntry> = map.values().collect();
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.accessed_at));
    entries.truncate(DISK_CACHE_MAX);
    let _ = crate::services::common::util::write_json(&path, &entries);
}

pub fn save_path_lyrics(user_data_dir: &Path, path: &str, text: &str, kind: LyricsKind) {
    let key = path_cache_key(path);
    if text.trim().is_empty() {
        disk_cache_remove(user_data_dir, &key);
        return;
    }
    disk_cache_update(
        user_data_dir,
        &key,
        Some(LyricsResult {
            kind,
            text: text.to_string(),
            source: crate::commands::types::LyricsSource::Local,
            file: Some(path.to_string()),
            translation: None,
        }),
    );
}

pub fn clear_path_lyrics(user_data_dir: &Path, path: &str) {
    disk_cache_remove(user_data_dir, &path_cache_key(path));
}

pub fn path_lyrics(user_data_dir: &Path, path: &str) -> Option<LyricsResult> {
    let key = path_cache_key(path);
    disk_cache_touch(user_data_dir, &key).and_then(|entry| entry.result)
}

const LRCLIB_BASE: &str = "https://lrclib.net";
const LRCRED_BASE: &str = "https://lrc.red";

fn is_synced_kind(kind: &crate::commands::types::LyricsKind) -> bool {
    matches!(
        kind,
        crate::commands::types::LyricsKind::Lrc | crate::commands::types::LyricsKind::Ttml
    )
}

fn lyric_lookup_variants(lookup: &LyricsLookup) -> Vec<LyricsLookup> {
    let clean_title = META_EXTRA_RE
        .replace_all(&lookup.title, " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let mut variants: Vec<LyricsLookup> = Vec::new();
    let mut push = |artist: &str| {
        let artist = artist.trim();
        if artist.is_empty()
            || variants
                .iter()
                .any(|v| v.title == clean_title && v.artist == artist)
            || (clean_title == lookup.title.trim() && artist == lookup.artist.trim())
        {
            return;
        }
        variants.push(LyricsLookup {
            title: clean_title.clone(),
            artist: artist.to_string(),
            album: lookup.album.clone(),
            duration: lookup.duration,
        });
    };
    for artist in lookup.artist.split([',', ';']) {
        push(artist);
    }
    if clean_title != lookup.title.trim() {
        push(&lookup.artist);
    }
    variants.truncate(3);
    variants
}

async fn fetch_all_providers(lookup: &LyricsLookup) -> Option<LyricsResult> {
    let mut set = tokio::task::JoinSet::new();
    macro_rules! spawn_provider {
        ($idx:expr, $f:ident) => {{
            let owned = lookup.clone();
            set.spawn(async move { ($idx, $f(&owned).await) });
        }};
    }
    spawn_provider!(0, do_fetch_lrclib);
    spawn_provider!(1, do_fetch_lrcred);
    spawn_provider!(2, do_fetch_netease);
    spawn_provider!(3, do_fetch_kugou);
    spawn_provider!(4, do_fetch_apple);
    let mut results: Vec<Option<LyricsResult>> = (0..5).map(|_| None).collect();
    while let Some(joined) = set.join_next().await {
        if let Ok((idx, hit)) = joined {
            results[idx] = hit;
        }
    }
    for idx in [0, 4, 1, 2, 3] {
        if results[idx]
            .as_ref()
            .is_some_and(|h| is_synced_kind(&h.kind))
        {
            return results[idx].take();
        }
    }
    for idx in [0, 4, 1, 2, 3] {
        if let Some(hit) = results[idx].take() {
            return Some(hit);
        }
    }
    None
}

async fn do_fetch(lookup: &LyricsLookup) -> Result<Option<LyricsResult>, String> {
    if let Some(hit) = fetch_all_providers(lookup).await {
        return Ok(Some(hit));
    }
    for variant in lyric_lookup_variants(lookup) {
        if let Some(hit) = fetch_all_providers(&variant).await {
            return Ok(Some(hit));
        }
    }
    Ok(None)
}

const MIN_LYRICS_SCORE: i32 = 5;
const DURATION_EXACT_SECS: f64 = 2.0;
const DURATION_TOLERANCE_SECS: f64 = 5.0;
const DURATION_HARD_REJECT_SECS: f64 = 12.0;

struct Hit {
    title: String,
    artist: String,
    duration: Option<f64>,
}

fn lrclib_hit(data: &serde_json::Value) -> Hit {
    Hit {
        title: data["trackName"].as_str().unwrap_or("").to_string(),
        artist: data["artistName"].as_str().unwrap_or("").to_string(),
        duration: item_duration(data),
    }
}

fn lrcred_hit(data: &serde_json::Value) -> Hit {
    Hit {
        title: data["title"].as_str().unwrap_or("").to_string(),
        artist: data["artist"].as_str().unwrap_or("").to_string(),
        duration: item_duration(data),
    }
}

fn item_duration(data: &serde_json::Value) -> Option<f64> {
    data.get("duration")
        .and_then(|v| v.as_f64())
        .filter(|d| d.is_finite() && *d > 0.0)
}

fn duration_acceptable(data: &serde_json::Value, lookup: &LyricsLookup) -> bool {
    if lookup.duration <= 0.0 {
        return true;
    }
    match item_duration(data) {
        Some(candidate) => (candidate - lookup.duration).abs() <= DURATION_HARD_REJECT_SECS,
        None => true,
    }
}

fn normalize_meta(text: &str) -> String {
    let cleaned = META_EXTRA_RE.replace_all(text, " ");
    cleaned
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .filter(|word| {
            !matches!(
                word.to_ascii_lowercase().as_str(),
                "feat"
                    | "ft"
                    | "official"
                    | "video"
                    | "lyrics"
                    | "lyric"
                    | "audio"
                    | "visualizer"
                    | "hd"
                    | "hq"
                    | "remaster"
                    | "remastered"
            )
        })
        .map(|word| word.to_ascii_lowercase())
        .collect::<Vec<_>>()
        .join(" ")
}

fn score_hit(hit: &Hit, lookup: &LyricsLookup) -> i32 {
    let title_lower = normalize_meta(&hit.title);
    let artist_lower = normalize_meta(&hit.artist);
    let lookup_title = normalize_meta(&lookup.title);
    let lookup_artist = normalize_meta(&lookup.artist);

    let title_match = if !lookup_title.is_empty() && !title_lower.is_empty() {
        if title_lower == lookup_title {
            10
        } else if title_lower.contains(&lookup_title) || lookup_title.contains(&title_lower) {
            5
        } else {
            0
        }
    } else {
        0
    };

    let artist_match = if !lookup_artist.is_empty() && !artist_lower.is_empty() {
        if artist_lower == lookup_artist {
            10
        } else if artist_lower.contains(&lookup_artist) || lookup_artist.contains(&artist_lower) {
            5
        } else {
            0
        }
    } else {
        0
    };

    let duration_match = match (hit.duration, lookup.duration > 0.0) {
        (Some(candidate), true) => {
            let diff = (candidate - lookup.duration).abs();
            if diff <= DURATION_EXACT_SECS {
                10
            } else if diff <= DURATION_TOLERANCE_SECS {
                5
            } else {
                -20
            }
        }
        _ => 0,
    };

    if !lookup_title.is_empty() && title_match == 0 {
        return -100;
    }
    if !lookup_artist.is_empty() && artist_match == 0 {
        return -100;
    }

    title_match + artist_match + duration_match
}

async fn do_fetch_lrclib(lookup: &LyricsLookup) -> Option<LyricsResult> {
    let mut params = vec![
        ("track_name", lookup.title.clone()),
        ("artist_name", lookup.artist.clone()),
        ("album_name", lookup.album.clone()),
    ];
    if lookup.duration > 0.0 {
        params.push(("duration", format!("{}", lookup.duration.round() as i64)));
    }

    let query: String = params
        .iter()
        .map(|(k, v)| format!("{}={}", k, urlencoding::encode(v)))
        .collect::<Vec<_>>()
        .join("&");

    let url = format!("https://lrclib.net/api/get?{}", query);
    let client = http_client();

    let mut fallback: Option<LyricsResult> = None;
    match client.get(&url).send().await {
        Ok(resp) if resp.status().as_u16() == 200 => {
            if let Ok(data) = resp.json::<serde_json::Value>().await
                && duration_acceptable(&data, lookup)
                && let Some(r) = parse_lrclib_response(Some(&data))
            {
                if is_synced_kind(&r.kind) {
                    return Some(r);
                }
                fallback = Some(r);
            }
        }
        _ => {}
    }

    let mut search_params: Vec<String> = Vec::new();
    if !lookup.title.is_empty() {
        search_params.push(format!("track_name={}", urlencoding::encode(&lookup.title)));
    }
    if !lookup.artist.is_empty() {
        search_params.push(format!(
            "artist_name={}",
            urlencoding::encode(&lookup.artist)
        ));
    }
    if search_params.is_empty() {
        return None;
    }

    let search_url = format!("https://lrclib.net/api/search?{}", search_params.join("&"));
    match client.get(&search_url).send().await {
        Ok(resp) if resp.status().as_u16() == 200 => {
            let items: Vec<serde_json::Value> = resp.json().await.unwrap_or_default();
            let mut best_synced: Option<(i32, LyricsResult)> = None;
            let mut best_plain: Option<(i32, LyricsResult)> = None;
            for item in &items {
                if !duration_acceptable(item, lookup) {
                    continue;
                }
                let Some(result) = parse_lrclib_response(Some(item)) else {
                    continue;
                };
                let score = score_hit(&lrclib_hit(item), lookup);
                let slot = if is_synced_kind(&result.kind) {
                    &mut best_synced
                } else {
                    &mut best_plain
                };
                if slot.as_ref().is_none_or(|(best, _)| score > *best) {
                    *slot = Some((score, result));
                }
            }
            if let Some((score, hit)) = best_synced
                && score >= MIN_LYRICS_SCORE
            {
                return Some(hit);
            }
            if let Some((score, hit)) = best_plain
                && score >= MIN_LYRICS_SCORE
            {
                fallback.get_or_insert(hit);
            }
            fallback
        }
        _ => fallback,
    }
}

fn search_result_key(result: &crate::commands::types::LrcSearchResult) -> (String, String) {
    (
        result.track_name.to_lowercase(),
        result.artist_name.to_lowercase(),
    )
}

fn push_search_result(
    results: &mut Vec<crate::commands::types::LrcSearchResult>,
    seen: &mut HashMap<(String, String), bool>,
    result: crate::commands::types::LrcSearchResult,
) {
    let key = search_result_key(&result);
    let synced = result.synced_lyrics.is_some();
    match seen.get(&key) {
        Some(true) => return,
        Some(false) if !synced => return,
        _ => {}
    }
    seen.insert(key, synced);
    results.push(result);
}

async fn do_fetch_lrcred(lookup: &LyricsLookup) -> Option<LyricsResult> {
    let query = format!("{} {}", lookup.artist, lookup.title);
    let search_url = format!(
        "{LRCRED_BASE}/search.json?q={}",
        urlencoding::encode(&query)
    );

    let hits: serde_json::Value = match http_client().get(&search_url).send().await {
        Ok(resp) if resp.status().as_u16() == 200 => resp.json().await.ok()?,
        _ => return None,
    };

    let items = hits.get("hits")?.as_array()?;
    let mut best: Option<(i32, String)> = None;
    for item in items {
        if !duration_acceptable(item, lookup) {
            continue;
        }
        let Some(isrc) = item["isrc"].as_str() else {
            continue;
        };
        let score = score_hit(&lrcred_hit(item), lookup);
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, isrc.to_string()));
        }
    }

    let (score, isrc) = best?;
    if score < MIN_LYRICS_SCORE {
        return None;
    }
    fetch_lrcred_isrc(&isrc).await
}

async fn fetch_lrcred_isrc(isrc: &str) -> Option<LyricsResult> {
    for ext in ["ttml", "lrc"] {
        let url = format!("{LRCRED_BASE}/s/{}.{ext}", urlencoding::encode(isrc));
        let resp = match http_client().get(url).send().await {
            Ok(resp) if resp.status().as_u16() == 200 => resp,
            _ => continue,
        };
        let Ok(text) = resp.text().await else {
            continue;
        };
        if text.trim().is_empty() {
            continue;
        }
        let kind = if ext == "ttml" {
            crate::commands::types::LyricsKind::Ttml
        } else {
            crate::commands::types::LyricsKind::Lrc
        };
        return Some(LyricsResult {
            kind,
            text: text.trim().to_string(),
            source: crate::commands::types::LyricsSource::Remote,
            file: None,
            translation: None,
        });
    }
    None
}

fn parse_lrclib_response(data: Option<&serde_json::Value>) -> Option<LyricsResult> {
    let data = data?;
    let synced = data["syncedLyrics"]
        .as_str()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let plain = data["plainLyrics"]
        .as_str()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());

    if let Some(t) = synced {
        return Some(LyricsResult {
            kind: crate::commands::types::LyricsKind::Lrc,
            text: t,
            source: crate::commands::types::LyricsSource::Remote,
            file: None,
            translation: None,
        });
    }
    plain.map(|t| LyricsResult {
        kind: crate::commands::types::LyricsKind::Txt,
        text: t,
        source: crate::commands::types::LyricsSource::Remote,
        file: None,
        translation: None,
    })
}

fn ms_lrc_ts(ms: f64) -> String {
    if !ms.is_finite() || ms < 0.0 {
        return "[00:00.00]".into();
    }
    let total_cs = (ms / 10.0).round() as u64;
    let cs = total_cs % 100;
    let s = (total_cs / 100) % 60;
    let m = total_cs / 6000;
    format!("[{m:02}:{s:02}.{cs:02}]")
}

fn translation_lrc_from_paxsenix(meta: &serde_json::Value) -> Option<String> {
    let lines = meta.pointer("/translations/0/lines")?.as_array()?;
    let mut out = Vec::new();
    for l in lines {
        let text = l.get("text").and_then(|v| v.as_str()).unwrap_or("").trim();
        if text.is_empty() {
            continue;
        }
        let ts = l
            .get("timestamp")
            .and_then(|v| v.as_f64())
            .or_else(|| l.get("starttime").and_then(|v| v.as_f64()))
            .unwrap_or(0.0);
        out.push(format!("{}{}", ms_lrc_ts(ts), text));
    }
    if out.is_empty() {
        None
    } else {
        Some(out.join("\n"))
    }
}

async fn do_fetch_netease(lookup: &LyricsLookup) -> Option<LyricsResult> {
    let q = format!("{} {}", lookup.title.trim(), lookup.artist.trim())
        .trim()
        .to_string();
    if q.is_empty() {
        return None;
    }
    let url = format!(
        "https://music.163.com/api/cloudsearch/pc?s={}&type=1&limit=5&offset=0",
        urlencoding::encode(&q)
    );
    let resp = http_client()
        .get(&url)
        .header("Referer", "https://music.163.com/")
        .send()
        .await
        .ok()?;
    if resp.status().as_u16() != 200 {
        return None;
    }
    let data: serde_json::Value = resp.json().await.ok()?;
    let songs = data.pointer("/result/songs")?.as_array()?;
    let mut best: Option<(i32, i64)> = None;
    for s in songs {
        let id = s.get("id").and_then(|v| v.as_i64())?;
        let title = s.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let artist = s
            .pointer("/ar/0/name")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let dur = s.get("dt").and_then(|v| v.as_f64()).map(|d| d / 1000.0);
        let hit = Hit {
            title: title.into(),
            artist: artist.into(),
            duration: dur,
        };
        let score = score_hit(&hit, lookup);
        if lookup.duration > 0.0
            && let Some(d) = dur
            && (d - lookup.duration).abs() > DURATION_HARD_REJECT_SECS
        {
            continue;
        }
        if best.as_ref().is_none_or(|(sc, _)| score > *sc) {
            best = Some((score, id));
        }
    }
    let (score, id) = best?;
    if score < MIN_LYRICS_SCORE {
        return None;
    }
    let lurl = format!("https://music.163.com/api/song/lyric?id={id}&lv=1&kv=1&tv=-1");
    let lresp = http_client()
        .get(&lurl)
        .header("Referer", "https://music.163.com/")
        .send()
        .await
        .ok()?;
    if lresp.status().as_u16() != 200 {
        return None;
    }
    let ldata: serde_json::Value = lresp.json().await.ok()?;
    let lrc = ldata
        .pointer("/lrc/lyric")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let tlyric = ldata
        .pointer("/tlyric/lyric")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let translation = if tlyric.is_empty() {
        None
    } else {
        Some(tlyric.to_string())
    };
    if !lrc.is_empty() {
        return Some(LyricsResult {
            kind: crate::commands::types::LyricsKind::Lrc,
            text: lrc.to_string(),
            source: crate::commands::types::LyricsSource::Remote,
            file: None,
            translation,
        });
    }
    None
}

async fn do_fetch_kugou(lookup: &LyricsLookup) -> Option<LyricsResult> {
    let kw = format!("{} - {}", lookup.artist.trim(), lookup.title.trim());
    if kw.trim() == "-" {
        return None;
    }
    let dur_ms = if lookup.duration > 0.0 {
        (lookup.duration * 1000.0).round() as i64
    } else {
        0
    };
    let url = format!(
        "https://lyrics.kugou.com/search?ver=1&man=yes&client=pc&keyword={}&duration={dur_ms}&hash=",
        urlencoding::encode(&kw)
    );
    let resp = http_client().get(&url).send().await.ok()?;
    if resp.status().as_u16() != 200 {
        return None;
    }
    let data: serde_json::Value = resp.json().await.ok()?;
    let cands = data.get("candidates")?.as_array()?;
    let mut best: Option<(i32, String, String)> = None;
    for c in cands {
        let id = c.get("id").and_then(|v| {
            v.as_i64()
                .map(|n| n.to_string())
                .or_else(|| v.as_str().map(|s| s.to_string()))
        })?;
        let accesskey = c
            .get("accesskey")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if accesskey.is_empty() {
            continue;
        }
        let title = c.get("song").and_then(|v| v.as_str()).unwrap_or("");
        let artist = c.get("singer").and_then(|v| v.as_str()).unwrap_or("");
        let dur = c
            .get("duration")
            .and_then(|v| v.as_f64())
            .map(|d| d / 1000.0);
        let hit = Hit {
            title: title.into(),
            artist: artist.into(),
            duration: dur,
        };
        let score = score_hit(&hit, lookup);
        if lookup.duration > 0.0
            && let Some(d) = dur
            && (d - lookup.duration).abs() > DURATION_HARD_REJECT_SECS
        {
            continue;
        }
        if best.as_ref().is_none_or(|(sc, _, _)| score > *sc) {
            best = Some((score, id, accesskey));
        }
    }
    let (score, id, accesskey) = best?;
    if score < MIN_LYRICS_SCORE {
        return None;
    }
    let dl = format!(
        "https://lyrics.kugou.com/download?ver=1&client=pc&id={}&accesskey={}&fmt=lrc&charset=utf8",
        urlencoding::encode(&id),
        urlencoding::encode(&accesskey)
    );
    let dresp = http_client().get(&dl).send().await.ok()?;
    if dresp.status().as_u16() != 200 {
        return None;
    }
    let ddata: serde_json::Value = dresp.json().await.ok()?;
    let b64 = ddata.get("content").and_then(|v| v.as_str()).unwrap_or("");
    if b64.is_empty() {
        return None;
    }
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    let text = String::from_utf8(bytes).ok()?;
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    Some(LyricsResult {
        kind: if is_lrc(text) {
            crate::commands::types::LyricsKind::Lrc
        } else {
            lyrics_kind(text)
        },
        text: text.to_string(),
        source: crate::commands::types::LyricsSource::Remote,
        file: None,
        translation: None,
    })
}

async fn do_fetch_apple(lookup: &LyricsLookup) -> Option<LyricsResult> {
    let term = format!("{} {}", lookup.title.trim(), lookup.artist.trim())
        .trim()
        .to_string();
    if term.is_empty() {
        return None;
    }
    let url = format!(
        "https://itunes.apple.com/search?term={}&entity=song&limit=5",
        urlencoding::encode(&term)
    );
    let resp = http_client().get(&url).send().await.ok()?;
    if resp.status().as_u16() != 200 {
        return None;
    }
    let data: serde_json::Value = resp.json().await.ok()?;
    let results = data.get("results")?.as_array()?;
    let mut best: Option<(i32, i64)> = None;
    for r in results {
        let id = r.get("trackId").and_then(|v| v.as_i64())?;
        let title = r.get("trackName").and_then(|v| v.as_str()).unwrap_or("");
        let artist = r.get("artistName").and_then(|v| v.as_str()).unwrap_or("");
        let dur = r
            .get("trackTimeMillis")
            .and_then(|v| v.as_f64())
            .map(|d| d / 1000.0);
        let hit = Hit {
            title: title.into(),
            artist: artist.into(),
            duration: dur,
        };
        let score = score_hit(&hit, lookup);
        if lookup.duration > 0.0
            && let Some(d) = dur
            && (d - lookup.duration).abs() > DURATION_HARD_REJECT_SECS
        {
            continue;
        }
        if best.as_ref().is_none_or(|(sc, _)| score > *sc) {
            best = Some((score, id));
        }
    }
    let (score, id) = best?;
    if score < MIN_LYRICS_SCORE {
        return None;
    }
    let purl = format!("https://lyrics.paxsenix.org/apple-music/lyrics?id={id}");
    let presp = http_client().get(&purl).send().await.ok()?;
    if presp.status().as_u16() != 200 {
        return None;
    }
    let pdata: serde_json::Value = presp.json().await.ok()?;
    let ttml = pdata
        .get("ttmlContent")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let translation = translation_lrc_from_paxsenix(
        &pdata
            .get("metadata")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    );
    if !ttml.is_empty() {
        return Some(LyricsResult {
            kind: crate::commands::types::LyricsKind::Ttml,
            text: ttml.to_string(),
            source: crate::commands::types::LyricsSource::Remote,
            file: None,
            translation,
        });
    }
    let plain = pdata
        .get("plain")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    if !plain.is_empty() {
        return Some(LyricsResult {
            kind: crate::commands::types::LyricsKind::Txt,
            text: plain.to_string(),
            source: crate::commands::types::LyricsSource::Remote,
            file: None,
            translation,
        });
    }
    None
}

async fn search_netease(
    query: &str,
    track_name: Option<&str>,
    artist_name: Option<&str>,
) -> Vec<crate::commands::types::LrcSearchResult> {
    let q = if !query.trim().is_empty() {
        query.trim().to_string()
    } else {
        format!("{} {}", track_name.unwrap_or(""), artist_name.unwrap_or(""))
            .trim()
            .to_string()
    };
    if q.is_empty() {
        return vec![];
    }
    let url = format!(
        "https://music.163.com/api/cloudsearch/pc?s={}&type=1&limit=5&offset=0",
        urlencoding::encode(&q)
    );
    let resp = match http_client()
        .get(&url)
        .header("Referer", "https://music.163.com/")
        .send()
        .await
    {
        Ok(r) if r.status().as_u16() == 200 => r,
        _ => return vec![],
    };
    let data: serde_json::Value = match resp.json().await {
        Ok(v) => v,
        _ => return vec![],
    };
    let Some(songs) = data.pointer("/result/songs").and_then(|v| v.as_array()) else {
        return vec![];
    };
    let mut out = Vec::new();
    for s in songs.iter().take(5) {
        let Some(id) = s.get("id").and_then(|v| v.as_i64()) else {
            continue;
        };
        let lurl = format!("https://music.163.com/api/song/lyric?id={id}&lv=1&kv=1&tv=-1");
        let lresp = match http_client()
            .get(&lurl)
            .header("Referer", "https://music.163.com/")
            .send()
            .await
        {
            Ok(r) if r.status().as_u16() == 200 => r,
            _ => continue,
        };
        let ldata: serde_json::Value = match lresp.json().await {
            Ok(v) => v,
            _ => continue,
        };
        let lrc = ldata
            .pointer("/lrc/lyric")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if lrc.is_empty() {
            continue;
        }
        let tlyric = ldata
            .pointer("/tlyric/lyric")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let synced = is_lrc(&lrc);
        out.push(crate::commands::types::LrcSearchResult {
            id: format!("netease:{id}"),
            track_name: s
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            artist_name: s
                .pointer("/ar/0/name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            album_name: s
                .pointer("/al/name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            duration: s.get("dt").and_then(|v| v.as_f64()).unwrap_or(0.0) / 1000.0,
            instrumental: false,
            plain_lyrics: if synced { None } else { Some(lrc.clone()) },
            synced_lyrics: if synced { Some(lrc) } else { None },
            translation: if tlyric.is_empty() {
                None
            } else {
                Some(tlyric)
            },
        });
    }
    out
}

async fn search_kugou(
    query: &str,
    track_name: Option<&str>,
    artist_name: Option<&str>,
) -> Vec<crate::commands::types::LrcSearchResult> {
    let q = if !query.trim().is_empty() {
        query.trim().to_string()
    } else {
        format!(
            "{} - {}",
            artist_name.unwrap_or(""),
            track_name.unwrap_or("")
        )
        .trim()
        .trim_matches('-')
        .trim()
        .to_string()
    };
    if q.is_empty() {
        return vec![];
    }
    let url = format!(
        "https://lyrics.kugou.com/search?ver=1&man=yes&client=pc&keyword={}&duration=&hash=",
        urlencoding::encode(&q)
    );
    let resp = match http_client().get(&url).send().await {
        Ok(r) if r.status().as_u16() == 200 => r,
        _ => return vec![],
    };
    let data: serde_json::Value = match resp.json().await {
        Ok(v) => v,
        _ => return vec![],
    };
    let Some(cands) = data.get("candidates").and_then(|v| v.as_array()) else {
        return vec![];
    };
    let mut out = Vec::new();
    for c in cands.iter().take(5) {
        let id = c
            .get("id")
            .and_then(|v| {
                v.as_i64()
                    .map(|n| n.to_string())
                    .or_else(|| v.as_str().map(|s| s.to_string()))
            })
            .unwrap_or_default();
        let accesskey = c.get("accesskey").and_then(|v| v.as_str()).unwrap_or("");
        if id.is_empty() || accesskey.is_empty() {
            continue;
        }
        let dl = format!(
            "https://lyrics.kugou.com/download?ver=1&client=pc&id={}&accesskey={}&fmt=lrc&charset=utf8",
            urlencoding::encode(&id),
            urlencoding::encode(accesskey)
        );
        let dresp = match http_client().get(&dl).send().await {
            Ok(r) if r.status().as_u16() == 200 => r,
            _ => continue,
        };
        let ddata: serde_json::Value = match dresp.json().await {
            Ok(v) => v,
            _ => continue,
        };
        let b64 = ddata.get("content").and_then(|v| v.as_str()).unwrap_or("");
        if b64.is_empty() {
            continue;
        }
        use base64::Engine;
        let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b64) else {
            continue;
        };
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };
        let text = text.trim().to_string();
        if text.is_empty() {
            continue;
        }
        let synced = is_lrc(&text);
        out.push(crate::commands::types::LrcSearchResult {
            id: format!("kugou:{id}"),
            track_name: c
                .get("song")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            artist_name: c
                .get("singer")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            album_name: String::new(),
            duration: c.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0) / 1000.0,
            instrumental: false,
            plain_lyrics: if synced { None } else { Some(text.clone()) },
            synced_lyrics: if synced { Some(text) } else { None },
            translation: None,
        });
    }
    out
}

async fn search_apple(
    query: &str,
    track_name: Option<&str>,
    artist_name: Option<&str>,
) -> Vec<crate::commands::types::LrcSearchResult> {
    let q = if !query.trim().is_empty() {
        query.trim().to_string()
    } else {
        format!("{} {}", track_name.unwrap_or(""), artist_name.unwrap_or(""))
            .trim()
            .to_string()
    };
    if q.is_empty() {
        return vec![];
    }
    let url = format!(
        "https://itunes.apple.com/search?term={}&entity=song&limit=5",
        urlencoding::encode(&q)
    );
    let resp = match http_client().get(&url).send().await {
        Ok(r) if r.status().as_u16() == 200 => r,
        _ => return vec![],
    };
    let data: serde_json::Value = match resp.json().await {
        Ok(v) => v,
        _ => return vec![],
    };
    let Some(results) = data.get("results").and_then(|v| v.as_array()) else {
        return vec![];
    };
    let mut out = Vec::new();
    for r in results.iter().take(5) {
        let Some(id) = r.get("trackId").and_then(|v| v.as_i64()) else {
            continue;
        };
        let purl = format!("https://lyrics.paxsenix.org/apple-music/lyrics?id={id}");
        let presp = match http_client().get(&purl).send().await {
            Ok(r) if r.status().as_u16() == 200 => r,
            _ => continue,
        };
        let pdata: serde_json::Value = match presp.json().await {
            Ok(v) => v,
            _ => continue,
        };
        let ttml = pdata
            .get("ttmlContent")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let plain = pdata
            .get("plain")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let translation = translation_lrc_from_paxsenix(
            &pdata
                .get("metadata")
                .cloned()
                .unwrap_or(serde_json::Value::Null),
        );
        let (synced_lyrics, plain_lyrics) = if !ttml.is_empty() {
            (Some(ttml), None)
        } else if !plain.is_empty() {
            (None, Some(plain))
        } else {
            continue;
        };
        out.push(crate::commands::types::LrcSearchResult {
            id: format!("apple:{id}"),
            track_name: r
                .get("trackName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            artist_name: r
                .get("artistName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            album_name: r
                .get("collectionName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            duration: r
                .get("trackTimeMillis")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0)
                / 1000.0,
            instrumental: false,
            plain_lyrics,
            synced_lyrics,
            translation,
        });
    }
    out
}

pub async fn search_lyrics(
    query: &str,
    track_name: Option<&str>,
    artist_name: Option<&str>,
) -> Vec<crate::commands::types::LrcSearchResult> {
    let mut params: Vec<String> = Vec::new();
    if let Some(t) = track_name {
        params.push(format!("track_name={}", urlencoding::encode(t)));
    }
    if let Some(a) = artist_name {
        params.push(format!("artist_name={}", urlencoding::encode(a)));
    }
    if !query.is_empty() {
        params.push(format!("q={}", urlencoding::encode(query)));
    }
    if params.is_empty() {
        return vec![];
    }

    let url = format!("{LRCLIB_BASE}/api/search?{}", params.join("&"));
    let client = http_client();

    let mut results = match client.get(&url).send().await {
        Ok(resp) if resp.status().as_u16() == 200 => {
            match resp
                .json::<Vec<crate::commands::types::LrcSearchResult>>()
                .await
            {
                Ok(results) => results,
                Err(err) => {
                    log::warn!("LRCLIB search response could not be parsed: {err}");
                    Vec::new()
                }
            }
        }
        _ => vec![],
    };

    let mut seen: HashMap<(String, String), bool> = HashMap::new();
    for r in results.iter() {
        let entry = seen.entry(search_result_key(r)).or_insert(false);
        *entry |= r.synced_lyrics.is_some();
    }

    for r in search_lrcred(query, track_name, artist_name).await {
        push_search_result(&mut results, &mut seen, r);
    }
    for r in search_netease(query, track_name, artist_name).await {
        push_search_result(&mut results, &mut seen, r);
    }
    for r in search_kugou(query, track_name, artist_name).await {
        push_search_result(&mut results, &mut seen, r);
    }
    for r in search_apple(query, track_name, artist_name).await {
        push_search_result(&mut results, &mut seen, r);
    }
    results
}

const LRCRED_SEARCH_LIMIT: usize = 10;

async fn search_lrcred(
    query: &str,
    track_name: Option<&str>,
    artist_name: Option<&str>,
) -> Vec<crate::commands::types::LrcSearchResult> {
    let mut q = String::new();
    if let Some(t) = track_name.filter(|s| !s.is_empty()) {
        q.push_str(t);
    }
    if let Some(a) = artist_name.filter(|s| !s.is_empty()) {
        if !q.is_empty() {
            q.push(' ');
        }
        q.push_str(a);
    }
    if q.trim().is_empty() {
        if query.is_empty() {
            return vec![];
        }
        q = query.to_string();
    }

    let url = format!(
        "{LRCRED_BASE}/search.json?q={}",
        urlencoding::encode(q.trim())
    );
    let hits: serde_json::Value = match http_client().get(&url).send().await {
        Ok(resp) if resp.status().as_u16() == 200 => match resp.json().await {
            Ok(v) => v,
            Err(_) => return vec![],
        },
        _ => return vec![],
    };

    let Some(items) = hits.get("hits").and_then(|h| h.as_array()) else {
        return vec![];
    };

    let top: Vec<&serde_json::Value> = items.iter().take(LRCRED_SEARCH_LIMIT).collect::<Vec<_>>();

    let mut fetched = futures_util::future::join_all(top.iter().map(|item| async move {
        let isrc = item["isrc"].as_str()?;
        for ext in ["ttml", "lrc"] {
            let url = format!("{LRCRED_BASE}/s/{}.{ext}", urlencoding::encode(isrc));
            let resp = match http_client().get(&url).send().await {
                Ok(resp) if resp.status().as_u16() == 200 => resp,
                _ => continue,
            };
            let text = match resp.text().await {
                Ok(text) if !text.trim().is_empty() => text,
                _ => continue,
            };
            return Some((text, isrc.to_string(), ext == "ttml"));
        }
        None
    }))
    .await;

    let mut out = Vec::new();
    for (item, pair) in top.iter().zip(fetched.drain(..)) {
        let Some((text, isrc, is_ttml)) = pair else {
            continue;
        };
        let synced = is_ttml || is_lrc(&text);
        out.push(crate::commands::types::LrcSearchResult {
            id: isrc,
            track_name: item["title"].as_str().unwrap_or("").to_string(),
            artist_name: item["artist"].as_str().unwrap_or("").to_string(),
            album_name: item["album"].as_str().unwrap_or("").to_string(),
            duration: item_duration(item).unwrap_or(0.0),
            instrumental: false,
            plain_lyrics: if synced { None } else { Some(text.clone()) },
            synced_lyrics: if synced { Some(text) } else { None },
            translation: None,
        });
    }
    out
}

fn is_instrumental_line(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() {
        return true;
    }
    let stripped = t
        .trim_matches(|c: char| {
            matches!(
                c,
                '[' | ']'
                    | '('
                    | ')'
                    | '{'
                    | '}'
                    | '<'
                    | '>'
                    | '*'
                    | ' '
                    | '\t'
                    | ':'
                    | ';'
                    | ','
                    | '.'
                    | '\''
                    | '"'
                    | '`'
                    | '~'
                    | '-'
                    | '_'
                    | '!'
                    | '?'
                    | '/'
                    | '\\'
                    | '|'
                    | '#'
                    | '%'
                    | '\u{3010}'
                    | '\u{3011}'
                    | '\u{ff08}'
                    | '\u{ff09}'
                    | '\u{00b7}'
                    | '\u{2026}'
                    | '\u{ff5e}'
                    | '\u{2013}'
                    | '\u{2014}'
                    | '\u{266a}'
                    | '\u{266b}'
                    | '\u{2669}'
                    | '\u{266c}'
            )
        })
        .trim();
    if stripped.is_empty() {
        return true;
    }
    let lower = stripped.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "instrumental"
            | "inst"
            | "intro"
            | "outro"
            | "interlude"
            | "solo"
            | "break"
            | "bridge"
            | "silence"
            | "music"
            | "no lyrics"
            | "end of song"
    ) || lower.starts_with("instrumental ")
        || lower.starts_with("music ")
        || lower.ends_with(" solo")
        || lower.ends_with(" break")
        || lower.ends_with(" interlude")
}

pub async fn translate_lines(
    lines: &[String],
    target_lang: &str,
) -> Result<Vec<Option<String>>, String> {
    if lines.is_empty() {
        return Ok(vec![]);
    }
    let target = target_lang.trim();
    if target.is_empty() {
        return Err("missing target language".into());
    }
    let client = http_client();
    let mut out: Vec<Option<String>> = vec![None; lines.len()];
    let mut idx: Vec<usize> = Vec::new();
    let mut qs: Vec<String> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        if t.is_empty() || is_instrumental_line(t) {
            continue;
        }
        idx.push(i);
        qs.push(t.to_string());
    }
    for (batch_pos, batch_idx) in idx.chunks(40).enumerate() {
        let batch_qs = &qs[batch_pos * 40..batch_pos * 40 + batch_idx.len()];
        let mut params: Vec<(String, String)> = vec![
            ("client".into(), "dict-chrome-ex".into()),
            ("sl".into(), "auto".into()),
            ("tl".into(), target.into()),
        ];
        for q in batch_qs {
            params.push(("q".into(), q.clone()));
        }
        let resp = client
            .get("https://clients5.google.com/translate_a/t")
            .query(&params)
            .send()
            .await
            .map_err(|e| format!("translation request failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!(
                "translation request failed: HTTP {}",
                resp.status().as_u16()
            ));
        }
        let body = resp
            .json::<serde_json::Value>()
            .await
            .map_err(|e| format!("translation response could not be parsed: {e}"))?;
        let Some(arr) = body.as_array() else {
            continue;
        };
        for (j, item) in arr.iter().enumerate() {
            let Some(line_i) = batch_idx.get(j).copied() else {
                continue;
            };
            let translated = item
                .get(0)
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let detected = item.get(1).and_then(|v| v.as_str()).unwrap_or("");
            if detected.eq_ignore_ascii_case(target) {
                continue;
            }
            if let Some(t) = translated
                && t != lines[line_i].trim()
            {
                out[line_i] = Some(t);
            }
        }
    }
    Ok(out)
}
