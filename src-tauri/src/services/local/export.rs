use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::commands::types::{LibraryTrack, PlaylistMeta, Settings};
use crate::services::{
    common::util,
    local::{history, library, playlists},
};

pub const BACKUP_VERSION: u32 = 2;
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub const EXPORT_EXTENSION: &str = "zip";
pub const EXPORT_LABEL: &str = "Vynl backup";
const MANIFEST_NAME: &str = "manifest.json";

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub taste: Vec<crate::services::local::taste::TasteEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now_playing: Option<crate::commands::types::NowPlayingState>,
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
        cover: track.cover_url.clone().or_else(|| {
            track
                .cover
                .as_ref()
                .filter(|c| c.starts_with("https://"))
                .cloned()
        }),
        added_at: track.added_at,
    }
}

fn exported_stream_track(track: &crate::catalogue::types::CatalogueTrack) -> ExportedTrack {
    let id = track.id.trim();
    ExportedTrack {
        title: track.title.clone(),
        artist: track.artist.clone(),
        album: track
            .album
            .as_ref()
            .map(|a| a.name.clone())
            .unwrap_or_default(),
        year: None,
        track_number: None,
        duration: round_secs(track.duration.unwrap_or(0.0)),
        format: "stream".to_string(),
        file: format!("catalogue://{id}"),
        source_url: Some(format!("https://music.youtube.com/watch?v={id}")),
        cover: track.cover.clone(),
        added_at: None,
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

    let metas = playlists::list_playlists(user_data_dir);
    let metas: Vec<PlaylistMeta> = metas
        .into_iter()
        .filter(|meta| meta.id != crate::services::local::playlists::LIKED_PLAYLIST_ID)
        .collect();
    let mut extra_tracks: Vec<ExportedTrack> = Vec::new();
    let playlists = metas
        .iter()
        .map(|meta: &PlaylistMeta| {
            let full = playlists::get_playlist(user_data_dir, &meta.id);
            let paths = full.as_ref().map(|p| p.paths.clone()).unwrap_or_default();
            let streams = full.as_ref().map(|p| p.streams.clone()).unwrap_or_default();
            let by_stream: std::collections::HashMap<String, ExportedTrack> = streams
                .iter()
                .map(|s| {
                    (
                        format!("catalogue://{}", s.id.trim()),
                        exported_stream_track(s),
                    )
                })
                .collect();
            let playlist_tracks = paths
                .iter()
                .filter_map(|p| {
                    by_path
                        .get(p)
                        .map(|t| (*t).clone())
                        .or_else(|| by_stream.get(p).cloned())
                })
                .collect::<Vec<_>>();
            for st in by_stream.values() {
                if !by_path.contains_key(&st.file)
                    && !tracks.iter().any(|t: &ExportedTrack| t.file == st.file)
                    && !extra_tracks.iter().any(|t| t.file == st.file)
                {
                    extra_tracks.push(st.clone());
                }
            }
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

    let mut all_tracks = tracks;
    all_tracks.extend(extra_tracks);

    let mut missing = std::collections::BTreeSet::new();
    let all_by_file: std::collections::HashSet<String> =
        all_tracks.iter().map(|t| t.file.clone()).collect();
    for playlist in &playlists {
        for path in &playlist.paths {
            if !all_by_file.contains(path) {
                missing.insert(path.clone());
            }
        }
    }
    let missing: Vec<String> = missing.into_iter().collect();

    let stats = crate::services::local::stats::load(user_data_dir);
    let taste = crate::services::local::taste::load(user_data_dir);

    LibraryBackup {
        app: "vynl".to_string(),
        app_version: APP_VERSION.to_string(),
        backup_version: BACKUP_VERSION,
        exported_at: util::now_ms(),
        output_dir: settings.output_dir.clone(),
        track_count: all_tracks.len(),
        playlist_count: playlists.len(),
        settings: settings.clone(),
        tracks: all_tracks,
        playlists,
        missing,
        stats,
        taste,
        now_playing: None,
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
    let (hour, minute, _) = (rem / 3600, (rem % 3600) / 60, rem % 60);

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

    let hour12 = match hour {
        0 => 12,
        1..=12 => hour,
        _ => hour - 12,
    };
    format!("{y:04}-{m:02}-{d:02}_{hour12:02}-{minute:02}")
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
    if !bytes.starts_with(b"PK") {
        return Err("That file is not a Vynl backup.".into());
    }

    let backup = read_zip_backup(&bytes)?;
    if backup.app != "vynl" {
        return Err("That file is not a Vynl backup.".into());
    }
    if backup.backup_version > BACKUP_VERSION {
        return Err("That backup was made by a newer version of Vynl.".into());
    }
    Ok(backup)
}

fn read_zip_backup(bytes: &[u8]) -> Result<LibraryBackup, String> {
    let reader = std::io::Cursor::new(bytes);
    let mut archive =
        zip::ZipArchive::new(reader).map_err(|_| "That file is not a Vynl backup.".to_string())?;
    let mut entry = archive
        .by_name(MANIFEST_NAME)
        .map_err(|_| "That file is not a Vynl backup.".to_string())?;
    if entry.size() > 64 * 1024 * 1024 {
        return Err("That file is too large to be a backup.".into());
    }
    let mut buf = Vec::new();
    entry
        .read_to_end(&mut buf)
        .map_err(|_| "That file is not a Vynl backup.".to_string())?;
    serde_json::from_slice(&buf).map_err(|_| "That file is not a Vynl backup.".to_string())
}

pub fn write_backup(manifest_json: &str, path: &Path) -> Result<u64, String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| format!("Failed to create folder: {e}"))?;
    }

    let mut temp = path.to_path_buf();
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("backup.zip");
    temp.set_file_name(format!(".{name}.tmp-{}", std::process::id()));

    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options
        .open(&temp)
        .map_err(|e| format!("Failed to create backup: {e}"))?;

    let mut zip = zip::ZipWriter::new(file);
    let zip_opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file(MANIFEST_NAME, zip_opts)
        .map_err(|e| format!("Failed to write backup: {e}"))?;
    zip.write_all(manifest_json.as_bytes())
        .map_err(|e| format!("Failed to write backup: {e}"))?;
    let file = zip
        .finish()
        .map_err(|e| format!("Failed to write backup: {e}"))?;
    file.sync_all()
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

    std::fs::metadata(path)
        .map(|m| m.len())
        .map_err(|e| format!("Failed to save backup: {e}"))
}

pub fn backup_dir(settings: &Settings, user_data_dir: &Path) -> PathBuf {
    if !settings.backup_dir.trim().is_empty() {
        return PathBuf::from(&settings.backup_dir);
    }
    let output = PathBuf::from(&settings.output_dir);
    if output.as_os_str().is_empty() {
        return user_data_dir.join("backups");
    }
    output.join("backups")
}

pub fn list_auto_backups(dir: &Path) -> Result<Vec<PathBuf>, String> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut autos: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("Failed to read backup folder: {e}"))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("vynl-auto-") && n.ends_with(".zip"))
        })
        .collect();
    autos.sort();
    Ok(autos)
}

fn backup_age_due(path: &Path, interval_hours: u32) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return true;
    };
    let Ok(modified) = meta.modified() else {
        return true;
    };
    let Ok(age) = std::time::SystemTime::now().duration_since(modified) else {
        return true;
    };
    age.as_secs() >= (interval_hours.max(1) as u64) * 3600
}

pub fn maybe_auto_backup(
    settings: &Settings,
    user_data_dir: &Path,
) -> Result<Option<PathBuf>, String> {
    if !settings.auto_backup {
        return Ok(None);
    }
    let dir = backup_dir(settings, user_data_dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create backup folder: {e}"))?;
    let autos = list_auto_backups(&dir)?;
    if let Some(last) = autos.last()
        && !backup_age_due(last, settings.backup_interval_hours)
    {
        return Ok(None);
    }
    run_backup_to_dir(
        settings,
        user_data_dir,
        &dir,
        "vynl-auto",
        settings.backup_keep,
    )
    .map(Some)
}

pub fn run_backup_to_dir(
    settings: &Settings,
    user_data_dir: &Path,
    dir: &Path,
    prefix: &str,
    keep: u32,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Failed to create backup folder: {e}"))?;
    let backup = build_backup(settings, user_data_dir);
    let stamp = iso_stamp(backup.exported_at);
    let path = dir.join(format!("{prefix}-{stamp}.{EXPORT_EXTENSION}"));
    let manifest = render(&backup)?;
    write_backup(&manifest, &path)?;

    let mut autos = list_auto_backups(dir)?;
    if !autos.iter().any(|p| p == &path) {
        autos.push(path.clone());
        autos.sort();
    }
    let keep = (keep.max(1) as usize).min(50);
    if prefix == "vynl-auto" && autos.len() > keep {
        for old in &autos[..autos.len() - keep] {
            let _ = std::fs::remove_file(old);
        }
    }
    Ok(path)
}
