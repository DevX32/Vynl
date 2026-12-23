use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use serde_json::Value;
use tokio::sync::Mutex;

use crate::commands::types::*;

use super::process::run_yt_json;
use super::resolve_tool;
use super::{clean_title, filter_and_rank_candidates};

pub(super) static CANCELLED_FIND: AtomicBool = AtomicBool::new(false);
static MATCH_BUSY: AtomicBool = AtomicBool::new(false);

struct MatchBusyGuard;

impl Drop for MatchBusyGuard {
    fn drop(&mut self) {
        MATCH_BUSY.store(false, Ordering::SeqCst);
    }
}

pub(super) fn build_query(track: &TrackMeta) -> String {
    let title = clean_title(&track.title);
    let mut parts = vec![title.clone(), track.artist.clone()];
    if !track.album.is_empty() && track.album != track.title && track.album != track.artist {
        let album = clean_title(&track.album);
        if !album.is_empty() && album != title {
            parts.push(album);
        }
    }
    parts.join(" ")
}

pub(super) fn build_query_simple(track: &TrackMeta, suffix: &str) -> String {
    let title = clean_title(&track.title);
    format!("{} {}{}", track.artist, title, suffix)
}

const YTM_SEARCH_COUNT: usize = 12;

const YT_SEARCH_COUNT: usize = 12;

const MIN_SEARCH_CANDIDATES: usize = 5;

const MATCH_WORKERS: usize = 6;

const VYNLMUSIC_SEARCH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(12);

const SEARCH_QUERY_BUDGET: std::time::Duration = std::time::Duration::from_secs(20);

const MATCH_CACHE_FILE: &str = "match-cache.json";

const YTM_SONGS_FILTER: &str = "EgWKAQIIAWoKEAoQAxAEEAkQBQ%3D%3D";

const JS_RUNTIMES: &str = "deno,node,quickjs,bun";

pub(super) fn common_yt_args() -> Vec<String> {
    vec![
        "--no-warnings".into(),
        "--color".into(),
        "never".into(),
        "--socket-timeout".into(),
        "15".into(),
        "--js-runtimes".into(),
        JS_RUNTIMES.into(),
    ]
}

fn yt_search_args(query: &str, count: usize) -> Vec<String> {
    let mut args = vec![
        "--flat-playlist".into(),
        "--dump-single-json".into(),
        "--quiet".into(),
    ];
    args.extend(common_yt_args());
    args.push(format!("ytsearch{count}:{query}"));
    args
}

fn ytm_search_args(query: &str, count: usize) -> Vec<String> {
    let mut args = vec!["--dump-single-json".into(), "--quiet".into()];
    args.extend(common_yt_args());
    args.push("--playlist-items".into());
    args.push(format!("1-{count}"));
    args.push(format!(
        "https://music.youtube.com/search?q={}&sp={YTM_SONGS_FILTER}",
        urlencoding::encode(query)
    ));
    args
}

fn source_search_args(source: &MatchSource, query: &str, count: usize) -> Vec<String> {
    match source {
        MatchSource::YouTubeMusic => ytm_search_args(query, count),
        MatchSource::YouTube => yt_search_args(query, count),
    }
}

fn parse_search_entries(data: &Value, source: &MatchSource, out: &mut Vec<SearchCandidate>) {
    let Some(entries) = data.get("entries").and_then(|e| e.as_array()) else {
        return;
    };

    for entry in entries {
        let Some(url) = entry
            .get("url")
            .and_then(|v| v.as_str())
            .or_else(|| entry.get("webpage_url").and_then(|v| v.as_str()))
        else {
            continue;
        };
        let title = entry
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if title.is_empty() {
            continue;
        }

        out.push(SearchCandidate {
            url: url.to_string(),
            title,
            duration: entry
                .get("duration")
                .and_then(|v| v.as_f64())
                .map(|d| d.round()),
            channel: entry
                .get("channel")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            source: source.clone(),
            view_count: entry.get("view_count").and_then(|v| v.as_i64()),
            channel_verified: entry.get("channel_is_verified").and_then(|v| v.as_bool()),
        });
    }
}

fn search_source(
    ytdlp: &str,
    source: &MatchSource,
    total: usize,
    queries: &[&str],
    deadline: &std::time::Instant,
) -> Vec<SearchCandidate> {
    let mut out: Vec<SearchCandidate> = Vec::new();
    let per_query = total.div_ceil(queries.len().max(1));

    for q in queries {
        if out.len() >= total {
            break;
        }
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        if remaining.is_zero() {
            break;
        }

        let query_timeout = remaining.min(SEARCH_QUERY_BUDGET);
        let args = source_search_args(source, q, per_query);

        if let Some(data) = run_yt_json(ytdlp, &args, query_timeout) {
            parse_search_entries(&data, source, &mut out);
        }
    }

    out
}

fn dedup_candidates(mut candidates: Vec<SearchCandidate>) -> Vec<SearchCandidate> {
    let mut seen: HashSet<String> = HashSet::new();
    candidates.retain(|c| seen.insert(c.url.clone()));
    candidates
}

fn vynlmusic_client() -> &'static vynlmusic::YtMusic {
    static CLIENT: std::sync::OnceLock<vynlmusic::YtMusic> = std::sync::OnceLock::new();
    CLIENT.get_or_init(vynlmusic::YtMusic::anonymous)
}

async fn search_via_vynlmusic(query: &str) -> Vec<SearchCandidate> {
    let result = tokio::time::timeout(
        VYNLMUSIC_SEARCH_TIMEOUT,
        vynlmusic_client().search_songs(query),
    )
    .await;
    let Ok(Ok(tracks)) = result else {
        return vec![];
    };

    tracks
        .into_iter()
        .filter(|t| t.video_id.is_some() && t.available && t.kind == vynlmusic::TrackKind::Song)
        .map(|t| SearchCandidate {
            url: format!(
                "https://www.youtube.com/watch?v={}",
                t.video_id.unwrap_or_default()
            ),
            title: t.title,
            duration: t.duration.map(|d| d.as_secs_f64()),
            channel: Some(
                t.artists
                    .iter()
                    .map(|a| a.name.clone())
                    .collect::<Vec<_>>()
                    .join(", "),
            ),
            source: MatchSource::YouTubeMusic,
            view_count: None,
            channel_verified: None,
        })
        .collect()
}

async fn resolve_candidates(
    ytdlp: Option<&str>,
    track: &TrackMeta,
    user_data_dir: &Path,
) -> Vec<SearchCandidate> {
    let cache_key = match_cache_key(track);
    if let Some(cached) = match_cache_get(user_data_dir, &cache_key) {
        return cached;
    }

    let query = build_query(track);
    let found = search_via_vynlmusic(&query).await;
    if !found.is_empty() {
        match_cache_put(user_data_dir, &cache_key, found.clone());
        return found;
    }

    let Some(ytdlp) = ytdlp else {
        return Vec::new();
    };

    let query_alt = build_query_simple(track, "");
    let query_lyrics = build_query_simple(track, " lyrics");
    let ytdlp = ytdlp.to_string();
    let found = tokio::task::spawn_blocking(move || {
        search_candidates(&ytdlp, &query, &query_alt, &query_lyrics)
    })
    .await
    .unwrap_or_default();

    match_cache_put(user_data_dir, &cache_key, found.clone());
    found
}

pub(super) fn search_candidates(
    ytdlp: &str,
    query: &str,
    query_alt: &str,
    query_lyrics: &str,
) -> Vec<SearchCandidate> {
    let queries = [query, query_alt, query_lyrics];
    let deadline = std::time::Instant::now() + super::SEARCH_BUDGET;

    let music = dedup_candidates(search_source(
        ytdlp,
        &MatchSource::YouTubeMusic,
        YTM_SEARCH_COUNT,
        &queries,
        &deadline,
    ));
    if music.len() >= MIN_SEARCH_CANDIDATES {
        return music;
    }

    let mut all = music;
    all.extend(search_source(
        ytdlp,
        &MatchSource::YouTube,
        YT_SEARCH_COUNT,
        &queries,
        &deadline,
    ));
    dedup_candidates(all)
}

fn match_cache_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join(MATCH_CACHE_FILE)
}

struct MatchCacheState {
    path: Option<PathBuf>,
    entries: HashMap<String, Vec<SearchCandidate>>,
    dirty: bool,
    last_saved: Option<std::time::Instant>,
}

static MATCH_CACHE: once_cell::sync::Lazy<std::sync::Mutex<MatchCacheState>> =
    once_cell::sync::Lazy::new(|| {
        std::sync::Mutex::new(MatchCacheState {
            path: None,
            entries: HashMap::new(),
            dirty: false,
            last_saved: None,
        })
    });

pub fn clear_memory_cache() {
    let mut guard = MATCH_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    guard.entries.clear();
    guard.dirty = false;
    guard.path = None;
    guard.last_saved = None;
}

fn with_match_cache<R>(user_data_dir: &Path, f: impl FnOnce(&mut MatchCacheState) -> R) -> R {
    let mut guard = MATCH_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let path = match_cache_path(user_data_dir);
    if guard.path.as_ref() != Some(&path) {
        guard.entries = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        guard.path = Some(path);
        guard.dirty = false;
        guard.last_saved = None;
    }
    f(&mut guard)
}

const MATCH_CACHE_SAVE_INTERVAL: std::time::Duration = std::time::Duration::from_secs(5);
const MAX_MATCH_CACHE_ENTRIES: usize = 4096;

fn match_cache_save(state: &mut MatchCacheState, force: bool) {
    if state.entries.len() > MAX_MATCH_CACHE_ENTRIES {
        let target = MAX_MATCH_CACHE_ENTRIES - MAX_MATCH_CACHE_ENTRIES / 4;
        let keep: std::collections::HashSet<String> =
            state.entries.keys().take(target).cloned().collect();
        state.entries.retain(|key, _| keep.contains(key));
        state.dirty = true;
    }
    if !state.dirty {
        return;
    }
    let due = force
        || state
            .last_saved
            .map(|t| t.elapsed() >= MATCH_CACHE_SAVE_INTERVAL)
            .unwrap_or(true);
    if !due {
        return;
    }
    let Some(path) = state.path.clone() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(bytes) = serde_json::to_vec(&state.entries) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, bytes).is_ok() && std::fs::rename(&tmp, &path).is_ok() {
            state.dirty = false;
            state.last_saved = Some(std::time::Instant::now());
        }
    }
}

fn match_cache_key(track: &TrackMeta) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(track.title.as_bytes());
    hasher.update([0]);
    hasher.update(track.artist.as_bytes());
    hasher.update([0]);
    hasher.update(track.album.as_bytes());
    hasher.update([0]);
    hasher.update(
        track
            .duration
            .map(|d| d.to_bits())
            .unwrap_or(0)
            .to_ne_bytes(),
    );
    {
        let hash = hasher.finalize();
        let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
        format!("{}:{hex}", track.id)
    }
}

fn match_cache_get(user_data_dir: &Path, id: &str) -> Option<Vec<SearchCandidate>> {
    with_match_cache(user_data_dir, |s| {
        s.entries.get(id).filter(|v| !v.is_empty()).cloned()
    })
}

fn match_cache_put(user_data_dir: &Path, id: &str, candidates: Vec<SearchCandidate>) -> bool {
    if candidates.is_empty() {
        return false;
    }
    with_match_cache(user_data_dir, |s| {
        if s.entries.contains_key(id) {
            return false;
        }
        s.entries.insert(id.to_string(), candidates);
        s.dirty = true;
        match_cache_save(s, false);
        true
    })
}

pub async fn find_matches(
    collection: &Collection,
    user_data_dir: &Path,
) -> Result<HashMap<String, Vec<SearchCandidate>>, String> {
    if MATCH_BUSY
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("matching is already in progress".to_string());
    }
    let _match_busy = MatchBusyGuard;
    CANCELLED_FIND.store(false, Ordering::SeqCst);
    let ytdlp = resolve_tool("yt-dlp", user_data_dir);

    let total = collection.tracks.len();
    let result: Arc<Mutex<HashMap<String, Vec<SearchCandidate>>>> =
        Arc::new(Mutex::new(HashMap::new()));
    let index = Arc::new(AtomicUsize::new(0));
    let done = Arc::new(AtomicUsize::new(0));
    let data_dir = user_data_dir.to_path_buf();

    let mut handles = Vec::new();
    for _ in 0..MATCH_WORKERS {
        let ytdlp = ytdlp.clone();
        let collection = collection.clone();
        let result = Arc::clone(&result);
        let index = Arc::clone(&index);
        let done = Arc::clone(&done);
        let data_dir = data_dir.clone();

        handles.push(tokio::spawn(async move {
            loop {
                if CANCELLED_FIND.load(Ordering::Relaxed) {
                    break;
                }
                let i = index.fetch_add(1, Ordering::Relaxed);
                if i >= collection.tracks.len() {
                    break;
                }
                let track = &collection.tracks[i];
                let candidates = resolve_candidates(ytdlp.as_deref(), track, &data_dir).await;
                {
                    let mut res = result.lock().await;
                    res.insert(track.id.clone(), candidates);
                }
                let finished = done.fetch_add(1, Ordering::Relaxed) + 1;
                crate::services::common::progress::emit("match", finished, total);
            }
        }));
    }

    for handle in handles {
        handle.await.map_err(|e| e.to_string())?;
    }

    let final_result = match Arc::try_unwrap(result) {
        Ok(mutex) => mutex.into_inner(),
        Err(arc) => arc.lock().await.clone(),
    };

    with_match_cache(user_data_dir, |s| match_cache_save(s, true));

    Ok(final_result)
}

pub(crate) fn find_cancelled() -> bool {
    CANCELLED_FIND.load(Ordering::SeqCst)
}

pub(crate) fn cancel_find() {
    CANCELLED_FIND.store(true, Ordering::SeqCst);
}

pub(super) async fn search_and_rank_candidates(
    ytdlp: &str,
    track: &TrackMeta,
    precomputed: Option<&HashMap<String, Vec<SearchCandidate>>>,
    picked: Option<usize>,
    user_data_dir: &Path,
) -> Vec<SearchCandidate> {
    if let Some(cands) = precomputed.and_then(|m| m.get(&track.id))
        && !cands.is_empty()
    {
        return match picked {
            Some(_) => cands.clone(),
            None => filter_and_rank_candidates(cands.clone(), track),
        };
    }
    let raw = resolve_candidates((!ytdlp.is_empty()).then_some(ytdlp), track, user_data_dir).await;
    if picked.is_some() {
        return raw;
    }
    filter_and_rank_candidates(raw, track)
}
