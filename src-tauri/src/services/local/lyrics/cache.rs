use crate::commands::types::{LyricsKind, LyricsLookup, LyricsResult};
use crate::services::common::lru::LruCache;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) const FAIL_CACHE_MAX: usize = 500;
const DISK_CACHE_MAX: usize = 1000;
const REMOTE_CACHE_MAX: usize = 500;
const DISK_CACHE_FILE: &str = "lyrics-cache.json";
pub(super) const NEGATIVE_CACHE_TTL_MS: u64 = 10 * 60 * 1000;

static REMOTE_CACHE: OnceLock<tokio::sync::RwLock<LruCache<Option<LyricsResult>>>> =
    OnceLock::new();

pub(super) fn remote_cache() -> &'static tokio::sync::RwLock<LruCache<Option<LyricsResult>>> {
    REMOTE_CACHE.get_or_init(|| tokio::sync::RwLock::new(LruCache::new(REMOTE_CACHE_MAX)))
}

static FAIL_CACHE: OnceLock<tokio::sync::RwLock<HashMap<String, u64>>> = OnceLock::new();

pub(super) fn fail_cache() -> &'static tokio::sync::RwLock<HashMap<String, u64>> {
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

pub(super) fn cache_key(lookup: &LyricsLookup) -> String {
    format!("v5:{}", serde_json::to_string(lookup).unwrap_or_default())
}

pub(super) fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct DiskCacheEntry {
    key: String,
    pub(super) result: Option<LyricsResult>,
    pub(super) accessed_at: u64,
}

fn disk_cache_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join(DISK_CACHE_FILE)
}

pub(super) fn disk_cache_touch(user_data_dir: &Path, key: &str) -> Option<DiskCacheEntry> {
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

pub(super) fn load_disk_cache(
    user_data_dir: &Path,
) -> (HashMap<String, DiskCacheEntry>, Option<SystemTime>) {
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

pub(super) fn disk_cache_update(user_data_dir: &Path, key: &str, result: Option<LyricsResult>) {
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

pub(super) fn disk_cache_remove(user_data_dir: &Path, key: &str) {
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

fn path_cache_key(path: &str) -> String {
    format!("path:{path}")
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
