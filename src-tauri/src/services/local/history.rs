use std::collections::HashMap;
use std::path::Path;

use crate::commands::types::{HistoryEntry, TrackMeta};
use crate::services::common::util;

const MAX_ENTRIES: usize = 500;

crate::declare_file_mutex!();

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct HistoryFile {
    entries: Option<Vec<HistoryEntry>>,
}

#[derive(serde::Serialize, serde::Deserialize, Default, Clone)]
struct SyncEntry {
    track_ids: Vec<String>,
    at: i64,
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct SyncFile {
    collections: Option<HashMap<String, SyncEntry>>,
}

fn history_file(user_data_dir: &Path) -> std::path::PathBuf {
    user_data_dir.join("history.json")
}

fn sync_file(user_data_dir: &Path) -> std::path::PathBuf {
    user_data_dir.join("sync.json")
}

fn read_history(user_data_dir: &Path) -> HistoryFile {
    util::read_json(&history_file(user_data_dir)).unwrap_or_default()
}

fn write_history(user_data_dir: &Path, data: &HistoryFile) -> Result<(), String> {
    util::write_json_compact(&history_file(user_data_dir), data)
}

fn read_sync(user_data_dir: &Path) -> SyncFile {
    util::read_json(&sync_file(user_data_dir)).unwrap_or_default()
}

fn write_sync(user_data_dir: &Path, data: &SyncFile) -> Result<(), String> {
    util::write_json_compact(&sync_file(user_data_dir), data)
}

pub fn record_download(user_data_dir: &Path, entry: &HistoryEntry) -> Result<(), String> {
    let _lock = file_mutex().lock().map_err(|e| e.to_string())?;
    let mut data = read_history(user_data_dir);
    let mut entries = data.entries.unwrap_or_default();
    entries.insert(0, entry.clone());
    entries.truncate(MAX_ENTRIES);
    data.entries = Some(entries);
    write_history(user_data_dir, &data)
}

pub fn ok_entries(user_data_dir: &Path) -> Vec<HistoryEntry> {
    let _lock = file_mutex().lock().unwrap_or_else(|e| e.into_inner());
    read_history(user_data_dir)
        .entries
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e.ok && !e.url.trim().is_empty())
        .collect()
}

pub fn collection_key(kind: &crate::commands::types::CollectionKind, id: &str) -> String {
    let kind_str = match kind {
        crate::commands::types::CollectionKind::Track => "track",
        crate::commands::types::CollectionKind::Album => "album",
        crate::commands::types::CollectionKind::Playlist => "playlist",
    };
    format!("{}:{}", kind_str, id)
}

pub fn mark_collection_done(user_data_dir: &Path, key: &str, track_id: &str) -> Result<(), String> {
    let _lock = file_mutex().lock().map_err(|e| e.to_string())?;
    let mut data = read_sync(user_data_dir);
    let collections = data.collections.get_or_insert_with(HashMap::new);
    let entry = collections
        .entry(key.to_string())
        .or_insert_with(|| SyncEntry {
            track_ids: Vec::new(),
            at: util::now_ms(),
        });
    if !entry.track_ids.contains(&track_id.to_string()) {
        entry.track_ids.push(track_id.to_string());
    }
    entry.at = util::now_ms();
    write_sync(user_data_dir, &data)
}

pub fn collection_done(user_data_dir: &Path, key: &str) -> Vec<String> {
    let _lock = file_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let data = read_sync(user_data_dir);
    data.collections
        .and_then(|c| c.get(key).cloned())
        .map(|e| e.track_ids)
        .unwrap_or_default()
}

fn file_exists(p: &str) -> bool {
    !p.trim().is_empty() && Path::new(p.trim()).exists()
}

pub struct HistoryLookup {
    entries: Vec<(String, String, String)>,
}

impl HistoryLookup {
    pub fn load(user_data_dir: &Path) -> Self {
        let _lock = file_mutex().lock().unwrap_or_else(|e| e.into_inner());
        let data = read_history(user_data_dir);
        let entries = data
            .entries
            .unwrap_or_default()
            .into_iter()
            .filter(|e| e.ok && file_exists(&e.file))
            .map(|e| {
                (
                    e.title.trim().to_lowercase(),
                    e.artist.trim().to_lowercase(),
                    e.album.trim().to_lowercase(),
                )
            })
            .collect();
        Self { entries }
    }

    pub fn has_downloaded_same_song(&self, title: &str, artist: &str) -> bool {
        self.matches(title, artist, "", None)
    }

    pub fn has_downloaded_same_track(&self, track: &TrackMeta) -> bool {
        self.matches(&track.title, &track.artist, &track.album, track.duration)
    }

    fn matches(&self, title: &str, artist: &str, album: &str, duration: Option<f64>) -> bool {
        // HistoryEntry does not store duration, so a known duration cannot be verified safely.
        if duration.is_some_and(|d| d.is_finite() && d > 0.0) {
            return false;
        }

        let title = title.trim().to_lowercase();
        let artist = artist.trim().to_lowercase();
        let album = album.trim().to_lowercase();
        !title.is_empty()
            && !artist.is_empty()
            && self
                .entries
                .iter()
                .any(|(t, a, al)| *t == title && *a == artist && *al == album)
    }
}
