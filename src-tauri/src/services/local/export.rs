use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::commands::types::{LibraryTrack, PlaylistMeta, Settings};
use crate::services::{
    common::util,
    local::{history, library, playlists},
};

pub const BACKUP_VERSION: u32 = 1;
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub const EXPORT_EXTENSION: &str = "json";
pub const EXPORT_LABEL: &str = "Vynl backup (JSON)";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedTrack {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub year: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_number: Option<i64>,
    pub duration: f64,
    pub format: String,
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub added_at: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedPlaylist {
    pub id: String,
    pub name: String,
    pub track_count: usize,
    pub cover: Option<String>,
    pub paths: Vec<String>,
    pub tracks: Vec<ExportedTrack>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryBackup {
    pub app: String,
    pub app_version: String,
    pub backup_version: u32,
    pub exported_at: i64,
    pub output_dir: String,
    pub track_count: usize,
    pub playlist_count: usize,
    pub settings: Settings,
    pub tracks: Vec<ExportedTrack>,
    pub playlists: Vec<ExportedPlaylist>,
    #[serde(default)]
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportSummary {
    pub path: String,
    pub format: String,
    pub track_count: usize,
    pub playlist_count: usize,
    pub bytes: u64,
}

fn exported_track(track: &LibraryTrack, source_url: Option<String>) -> ExportedTrack {
    ExportedTrack {
        title: track.title.clone(),
        artist: track.artist.clone(),
        album: track.album.clone(),
        year: track.year,
        track_number: track.track_number,
        duration: round_secs(track.duration),
        format: track.ext.clone(),
        file: track.path.clone(),
        source_url,
        added_at: track.added_at,
    }
}

fn round_secs(value: f64) -> f64 {
    if !value.is_finite() || value < 0.0 {
        return 0.0;
    }
    (value * 1000.0).round() / 1000.0
}

pub fn build_backup(settings: &Settings, user_data_dir: &Path) -> LibraryBackup {
    let output_dir = PathBuf::from(&settings.output_dir);
    let (tracks, _) = library::scan_cached_library(&output_dir, user_data_dir);

    let mut url_by_file: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    for entry in history::ok_entries(user_data_dir) {
        url_by_file.entry(entry.file).or_insert(entry.url);
    }

    let tracks = tracks
        .iter()
        .map(|t| {
            let url = url_by_file.get(&t.path).cloned();
            exported_track(t, url)
        })
        .collect::<Vec<_>>();

    let by_path: std::collections::HashMap<String, &ExportedTrack> =
        tracks.iter().map(|t| (t.file.clone(), t)).collect();

    let metas = playlists::list_playlists(&output_dir);
    let metas: Vec<PlaylistMeta> = metas
        .into_iter()
        .filter(|meta| meta.id != crate::services::local::playlists::LIKED_PLAYLIST_ID)
        .collect();
    let playlists = metas
        .iter()
        .map(|meta: &PlaylistMeta| {
            let full = playlists::get_playlist(&output_dir, &meta.id);
            let paths = full.as_ref().map(|p| p.paths.clone()).unwrap_or_default();
            let playlist_tracks = paths
                .iter()
                .filter_map(|p| by_path.get(p).map(|t| (*t).clone()))
                .collect::<Vec<_>>();
            ExportedPlaylist {
                id: meta.id.clone(),
                name: meta.name.clone(),
                track_count: paths.len(),
                cover: full.as_ref().and_then(|p| p.cover.clone()),
                paths,
                tracks: playlist_tracks,
            }
        })
        .collect::<Vec<_>>();

    let mut missing = std::collections::BTreeSet::new();
    for playlist in &playlists {
        for path in &playlist.paths {
            if !by_path.contains_key(path) {
                missing.insert(path.clone());
            }
        }
    }
    let missing: Vec<String> = missing.into_iter().collect();

    LibraryBackup {
        app: "vynl".to_string(),
        app_version: APP_VERSION.to_string(),
        backup_version: BACKUP_VERSION,
        exported_at: util::now_ms(),
        output_dir: settings.output_dir.clone(),
        track_count: tracks.len(),
        playlist_count: playlists.len(),
        settings: settings.clone(),
        tracks,
        playlists,
        missing,
    }
}

pub fn suggested_filename(backup: &LibraryBackup) -> String {
    let stamp = iso_stamp(backup.exported_at);
    format!("vynl-{stamp}.{EXPORT_EXTENSION}")
}

fn iso_stamp(ms: i64) -> String {
    let secs = (ms / 1000).max(0) as u64;
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let (hour, minute, second) = (rem / 3600, (rem % 3600) / 60, rem % 60);

    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };

    format!("{y:04}{m:02}{d:02}-{hour:02}{minute:02}{second:02}")
}

pub fn render(backup: &LibraryBackup) -> Result<String, String> {
    serde_json::to_string_pretty(backup).map_err(|e| e.to_string())
}

pub fn read_backup(path: &Path) -> Result<LibraryBackup, String> {
    const MAX_BYTES: u64 = 64 * 1024 * 1024;
    let size = std::fs::metadata(path)
        .map_err(|e| format!("Could not open that file: {e}"))?
        .len();
    if size > MAX_BYTES {
        return Err("That file is too large to be a backup.".into());
    }
    let bytes = std::fs::read(path).map_err(|e| format!("Could not read that file: {e}"))?;
    let backup: LibraryBackup = serde_json::from_slice(&bytes)
        .map_err(|_| "That file is not a Vynl backup.".to_string())?;
    if backup.app != "vynl" {
        return Err("That file is not a Vynl backup.".into());
    }
    if backup.backup_version > BACKUP_VERSION {
        return Err("That backup was made by a newer version of Vynl.".into());
    }
    Ok(backup)
}

pub fn write_backup(content: &str, path: &Path) -> Result<u64, String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| format!("Failed to create folder: {e}"))?;
    }

    let mut temp = path.to_path_buf();
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("backup.json");
    temp.set_file_name(format!(".{name}.tmp-{}", std::process::id()));

    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&temp)
        .map_err(|e| format!("Failed to create backup: {e}"))?;
    file.write_all(content.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|e| format!("Failed to write backup: {e}"))?;
    drop(file);

    #[cfg(not(unix))]
    if path.exists() {
        std::fs::remove_file(path).map_err(|e| format!("Failed to replace backup: {e}"))?;
    }
    std::fs::rename(&temp, path).map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        format!("Failed to save backup: {e}")
    })?;
    Ok(content.len() as u64)
}
