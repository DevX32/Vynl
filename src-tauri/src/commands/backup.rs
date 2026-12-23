use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use super::{load_settings, user_data_dir};
use crate::catalogue::types::{CatalogueAlbumRef, CatalogueArtistRef, CatalogueTrack};
use crate::commands::types::*;
use crate::services::{
    acquisition,
    common::util,
    local::{export, playlists},
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub queued: usize,
    pub playlists: usize,
    pub settings_restored: bool,
    pub stats_restored: bool,
    pub taste_restored: bool,
    pub now_playing_restored: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stats: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub now_playing: Option<NowPlayingState>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupStatus {
    pub dir: String,
    pub last_auto_path: Option<String>,
    pub last_auto_at: Option<i64>,
    pub last_auto_bytes: Option<u64>,
    pub auto_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupPreview {
    pub path: String,
    pub app_version: String,
    pub backup_version: u32,
    pub exported_at: i64,
    pub track_count: usize,
    pub playlist_count: usize,
    pub missing_count: usize,
    pub has_settings: bool,
    pub has_stats: bool,
    pub has_taste: bool,
    pub has_now_playing: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RestoreOptions {
    #[serde(default = "default_true")]
    pub settings: bool,
    #[serde(default = "default_true")]
    pub playlists: bool,
    #[serde(default = "default_true")]
    pub tracks: bool,
    #[serde(default = "default_true")]
    pub stats: bool,
    #[serde(default = "default_true")]
    pub taste: bool,
    #[serde(default = "default_true")]
    #[allow(dead_code)]
    pub now_playing: bool,
}

fn default_true() -> bool {
    true
}

fn backup_track_meta(index: usize, track: &export::ExportedTrack) -> TrackMeta {
    TrackMeta {
        id: format!("backup-{index}"),
        title: track.title.clone(),
        artist: track.artist.clone(),
        album: track.album.clone(),
        year: track.year,
        duration: Some(track.duration),
        cover: track.cover.clone(),
        track_number: track.track_number,
        url: track.source_url.clone().unwrap_or_default(),
    }
}

fn youtube_video_id(url: &str) -> Option<String> {
    let parsed = reqwest::Url::parse(url.trim()).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let host = parsed.host_str()?.to_ascii_lowercase();
    let is_youtube = host == "youtube.com"
        || host.ends_with(".youtube.com")
        || host == "youtube-nocookie.com"
        || host.ends_with(".youtube-nocookie.com");

    let id = if host == "youtu.be" {
        parsed.path_segments()?.next()?.to_string()
    } else if is_youtube {
        if let Some(id) = parsed
            .query_pairs()
            .find(|(key, _)| key == "v")
            .map(|(_, value)| value.into_owned())
        {
            id
        } else {
            let mut segments = parsed.path_segments()?;
            match segments.next()? {
                "shorts" | "embed" | "v" | "live" => segments.next()?.to_string(),
                _ => return None,
            }
        }
    } else {
        return None;
    };

    let id = id.trim();
    (!id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
    .then(|| id.to_string())
}

fn url_less_track_key(track: &TrackMeta) -> String {
    format!(
        "{}||{}||{}||{}",
        track.title.trim().to_lowercase(),
        track.artist.trim().to_lowercase(),
        track.album.trim().to_lowercase(),
        track.duration.unwrap_or_default()
    )
}

fn youtube_id_from_file(file: &str) -> Option<String> {
    let f = file.trim();
    let id = f
        .strip_prefix("catalogue://")
        .or_else(|| f.strip_prefix("ytm:"))?
        .trim();
    if id.is_empty() {
        None
    } else {
        Some(id.to_string())
    }
}

fn norm_key(p: &str) -> String {
    p.trim()
        .trim_start_matches("\\\\?\\")
        .replace('/', "\\")
        .to_lowercase()
}

fn library_track_matches(track: &export::ExportedTrack, local: &LibraryTrack) -> bool {
    let duration = track.duration;
    let local_duration = local.duration;
    track.title.trim().eq_ignore_ascii_case(local.title.trim())
        && track
            .artist
            .trim()
            .eq_ignore_ascii_case(local.artist.trim())
        && (track.album.trim().is_empty()
            || local.album.trim().is_empty()
            || track.album.trim().eq_ignore_ascii_case(local.album.trim()))
        && duration.is_finite()
        && duration > 0.0
        && local_duration.is_finite()
        && local_duration > 0.0
        && (duration - local_duration).abs() <= 5.0
}

fn matching_library_track<'a>(
    track: &export::ExportedTrack,
    scanned: &'a [LibraryTrack],
) -> Option<&'a LibraryTrack> {
    scanned
        .iter()
        .filter(|local| {
            library_track_matches(track, local) && std::path::Path::new(&local.path).is_file()
        })
        .find(|local| norm_key(&local.path) == norm_key(&track.file))
        .or_else(|| {
            scanned.iter().find(|local| {
                library_track_matches(track, local) && std::path::Path::new(&local.path).is_file()
            })
        })
}

fn stream_track(track: &export::ExportedTrack) -> Option<CatalogueTrack> {
    let url = track.source_url.as_deref().unwrap_or("");
    let id = youtube_id_from_file(&track.file).or_else(|| youtube_video_id(url))?;
    Some(CatalogueTrack {
        id,
        title: track.title.clone(),
        artist: track.artist.clone(),
        artists: vec![CatalogueArtistRef {
            name: track.artist.clone(),
            id: None,
        }],
        album: Some(CatalogueAlbumRef {
            name: track.album.clone(),
            id: None,
        }),
        duration: Some(track.duration),
        cover: track.cover.clone(),
        explicit: false,
    })
}

#[tauri::command]
pub async fn export_backup(
    app: AppHandle,
) -> Result<Option<crate::services::local::export::ExportSummary>, String> {
    use tauri_plugin_dialog::DialogExt;

    let user_data = user_data_dir(&app)?;
    let settings = load_settings(&app)?;

    let (default_name, content, track_count, playlist_count) =
        tokio::task::spawn_blocking(move || {
            let backup = crate::services::local::export::build_backup(&settings, &user_data);
            let filename = crate::services::local::export::suggested_filename(&backup);
            let content = crate::services::local::export::render(&backup)?;
            Ok::<_, String>((filename, content, backup.track_count, backup.playlist_count))
        })
        .await
        .map_err(|e| format!("Export task failed: {e}"))??;

    let dialog_app = app.clone();
    let ext = crate::services::local::export::EXPORT_EXTENSION;
    let label = crate::services::local::export::EXPORT_LABEL;
    let picked = tokio::task::spawn_blocking(move || {
        dialog_app
            .dialog()
            .file()
            .set_title("Export library backup")
            .set_file_name(&default_name)
            .add_filter(label, &[ext])
            .blocking_save_file()
    })
    .await
    .map_err(|e| format!("Export task failed: {e}"))?;

    let Some(picked) = picked else {
        return Ok(None);
    };

    let path = match picked {
        tauri_plugin_dialog::FilePath::Path(p) => p,
        tauri_plugin_dialog::FilePath::Url(u) => u
            .to_file_path()
            .map_err(|_| "Could not resolve the chosen location.".to_string())?,
    };
    let path_string = path.to_string_lossy().to_string();

    let bytes = tokio::task::spawn_blocking(move || {
        crate::services::local::export::write_backup(&content, &path)
    })
    .await
    .map_err(|e| format!("Export task failed: {e}"))??;

    Ok(Some(crate::services::local::export::ExportSummary {
        path: path_string,
        format: crate::services::local::export::EXPORT_EXTENSION.to_string(),
        track_count,
        playlist_count,
        bytes,
    }))
}

#[tauri::command]
pub async fn inspect_backup(app: AppHandle) -> Result<Option<BackupPreview>, String> {
    use tauri_plugin_dialog::DialogExt;
    let dialog_app = app.clone();
    let picked = tokio::task::spawn_blocking(move || {
        dialog_app
            .dialog()
            .file()
            .set_title("Import library backup")
            .add_filter(export::EXPORT_LABEL, &[export::EXPORT_EXTENSION])
            .blocking_pick_file()
    })
    .await
    .map_err(|e| format!("Import task failed: {e}"))?;
    let Some(picked) = picked else {
        return Ok(None);
    };
    let path = match picked {
        tauri_plugin_dialog::FilePath::Path(p) => p,
        tauri_plugin_dialog::FilePath::Url(u) => u
            .to_file_path()
            .map_err(|_| "Could not resolve the chosen file.".to_string())?,
    };
    let path_string = path.to_string_lossy().to_string();
    let backup = tokio::task::spawn_blocking(move || export::read_backup(&path))
        .await
        .map_err(|e| format!("Import task failed: {e}"))??;
    Ok(Some(BackupPreview {
        path: path_string,
        app_version: backup.app_version,
        backup_version: backup.backup_version,
        exported_at: backup.exported_at,
        track_count: backup.track_count,
        playlist_count: backup.playlist_count,
        missing_count: backup.missing.len(),
        has_settings: true,
        has_stats: backup.stats.is_some(),
        has_taste: !backup.taste.is_empty(),
        has_now_playing: false,
    }))
}

#[tauri::command]
pub async fn restore_backup(
    path: String,
    options: RestoreOptions,
    app: AppHandle,
) -> Result<ImportSummary, String> {
    let path = PathBuf::from(&path);
    let backup = tokio::task::spawn_blocking(move || export::read_backup(&path))
        .await
        .map_err(|e| format!("Import task failed: {e}"))??;

    let user_data = user_data_dir(&app)?;
    let settings = load_settings(&app)?;
    let mut settings_restored = false;
    let mut stats_restored = false;
    let mut taste_restored = false;

    if options.settings {
        let mut next = backup.settings.clone();
        next.output_dir = settings.output_dir.clone();
        next.backup_dir = settings.backup_dir.clone();
        next.hardware_acceleration = settings.hardware_acceleration;
        next.launch_at_startup = settings.launch_at_startup;
        next.global_media_keys = settings.global_media_keys;
        let _ = crate::services::system::settings::set_settings(&user_data, next.clone());
        {
            let state = app
                .try_state::<super::AppState>()
                .ok_or("Settings not initialized".to_string())?;
            let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
            *guard = Some(next.clone());
        }
        crate::services::player::set_eq(next.eq_enabled, &next.eq_bands);
        settings_restored = true;
    }

    if options.taste && !backup.taste.is_empty() {
        crate::services::local::taste::save(&user_data, &backup.taste)?;
        taste_restored = true;
    }
    if options.stats
        && let Some(stats) = &backup.stats
    {
        crate::services::local::stats::save(&user_data, stats)?;
        stats_restored = true;
    }
    let output = PathBuf::from(&settings.output_dir);
    let mut track_meta_by_file: HashMap<String, &export::ExportedTrack> = HashMap::new();
    for track in &backup.tracks {
        track_meta_by_file.insert(track.file.clone(), track);
    }
    for playlist in &backup.playlists {
        for track in &playlist.tracks {
            track_meta_by_file
                .entry(track.file.clone())
                .or_insert(track);
        }
    }

    let scan_output = output.clone();
    let scan_data = user_data.clone();
    let existing = tokio::task::spawn_blocking(move || {
        crate::services::local::library::scan_cached_library(&scan_output, &scan_data).0
    })
    .await
    .map_err(|e| format!("Import task failed: {e}"))?;

    let mut path_for_file: HashMap<String, String> = HashMap::with_capacity(backup.tracks.len());
    let mut stream_for_file: HashMap<String, CatalogueTrack> = HashMap::new();
    let mut by_video_id: HashMap<String, &export::ExportedTrack> = HashMap::new();
    for track in track_meta_by_file.values() {
        let url = track.source_url.as_deref().unwrap_or("").trim();
        if let Some(id) = youtube_video_id(url).or_else(|| youtube_id_from_file(&track.file)) {
            by_video_id.entry(id).or_insert(track);
        }
    }

    for track in track_meta_by_file.values() {
        let local =
            matching_library_track(track, &existing).map(|local| PathBuf::from(&local.path));
        if let Some(local) = local {
            let path = local.to_string_lossy().to_string();
            path_for_file.insert(track.file.clone(), path.clone());
            path_for_file.insert(norm_key(&track.file), path);
        } else if let Some(stream) = stream_track(track) {
            stream_for_file.insert(track.file.clone(), stream);
        }
    }

    let mut queued = Vec::new();
    for (index, track) in backup.tracks.iter().enumerate() {
        let is_stream = track.file.starts_with("catalogue://")
            || track.file.starts_with("ytm:")
            || track.format == "stream";
        if !is_stream
            && !path_for_file.contains_key(&track.file)
            && !path_for_file.contains_key(&norm_key(&track.file))
        {
            queued.push(backup_track_meta(index, track));
        }
    }

    let mut queued_count = 0usize;
    if options.tracks && !queued.is_empty() {
        let mut seen_urls = std::collections::HashSet::new();
        let mut seen_songs = std::collections::HashSet::new();
        queued.retain(|track| {
            let url = track.url.trim().to_lowercase();
            if !url.is_empty() {
                return seen_urls.insert(url);
            }
            seen_songs.insert(url_less_track_key(track))
        });
        queued_count = queued.len();

        let mut matches: HashMap<String, Vec<SearchCandidate>> = HashMap::new();
        let mut picks: HashMap<String, i64> = HashMap::new();
        for track in &queued {
            let url = track.url.trim();
            if url.starts_with("https://") {
                matches.insert(
                    track.id.clone(),
                    vec![SearchCandidate {
                        url: url.to_string(),
                        title: track.title.clone(),
                        duration: track.duration,
                        channel: Some(track.artist.clone()),
                        source: MatchSource::YouTubeMusic,
                        view_count: None,
                        channel_verified: Some(true),
                    }],
                );
                picks.insert(track.id.clone(), 0);
            }
        }

        let download_settings = settings.clone();

        let collection = Collection {
            kind: CollectionKind::Playlist,
            id: format!("import-{}", util::now_ms()),
            title: "Imported backup".to_string(),
            owner: None,
            cover: None,
            tracks: queued,
        };
        let opts = DownloadOpts {
            matches: Some(matches),
            picks: Some(picks),
            skip_ids: None,
            quiet: true,
        };
        if let Err(e) = acquisition::download_collection_queued(
            collection,
            download_settings,
            &user_data,
            app.clone(),
            opts,
        )
        .await
        {
            log::warn!("[Vynl] backup import download failed: {e}");
        }

        let scan_output = output.clone();
        let scan_data = user_data.clone();
        let existing = tokio::task::spawn_blocking(move || {
            crate::services::local::library::scan_cached_library(&scan_output, &scan_data).0
        })
        .await
        .map_err(|e| format!("Import task failed: {e}"))?;
        for (file, track) in &track_meta_by_file {
            if path_for_file.contains_key(file) || path_for_file.contains_key(&norm_key(file)) {
                continue;
            }
            if let Some(local) = matching_library_track(track, &existing) {
                let path = local.path.clone();
                path_for_file.insert(file.clone(), path.clone());
                path_for_file.insert(norm_key(file), path);
            }
        }
    }

    let mut restored_playlists = 0usize;
    if options.playlists {
        for exported_playlist in &backup.playlists {
            let mut paths: Vec<String> = Vec::new();
            let mut streams: Vec<CatalogueTrack> = Vec::new();
            for old_path in &exported_playlist.paths {
                if let Some(path) = path_for_file
                    .get(old_path)
                    .or_else(|| path_for_file.get(&norm_key(old_path)))
                {
                    if !paths.iter().any(|p| p == path) {
                        paths.push(path.clone());
                    }
                } else if let Some(st) = stream_for_file.get(old_path) {
                    streams.push(st.clone());
                } else if let Some(id) = youtube_id_from_file(old_path) {
                    let meta = track_meta_by_file
                        .get(old_path)
                        .copied()
                        .or_else(|| by_video_id.get(&id).copied());
                    let (title, artist, album, duration, cover) = meta
                        .map(|m| {
                            (
                                m.title.clone(),
                                m.artist.clone(),
                                m.album.clone(),
                                m.duration,
                                m.cover.clone(),
                            )
                        })
                        .unwrap_or_else(|| (id.clone(), String::new(), String::new(), 0.0, None));
                    streams.push(CatalogueTrack {
                        id,
                        title,
                        artist: artist.clone(),
                        artists: vec![CatalogueArtistRef {
                            name: artist,
                            id: None,
                        }],
                        album: Some(CatalogueAlbumRef {
                            name: album,
                            id: None,
                        }),
                        duration: Some(duration),
                        cover,
                        explicit: false,
                    });
                } else if let Some(meta) = track_meta_by_file.get(old_path).copied()
                    && let Some(st) = stream_track(meta)
                {
                    streams.push(st);
                }
            }
            if paths.is_empty() && streams.is_empty() {
                continue;
            }
            let target = match playlists::find_playlist_by_name(&user_data, &exported_playlist.name)
            {
                Some(found) => found,
                None => playlists::create_playlist(&user_data, &exported_playlist.name)?,
            };
            if !paths.is_empty() {
                playlists::add_to_playlist(&user_data, &target.id, &paths)?;
            }
            if !streams.is_empty() {
                playlists::add_streams_to_playlist(&user_data, &target.id, &streams)?;
            }
            restored_playlists += 1;
        }
    }

    Ok(ImportSummary {
        queued: queued_count,
        playlists: restored_playlists,
        settings_restored,
        stats_restored,
        taste_restored,
        now_playing_restored: false,
        stats: if stats_restored {
            backup.stats.clone()
        } else {
            None
        },
        now_playing: None,
    })
}

#[tauri::command]
pub async fn get_backup_status(app: AppHandle) -> Result<BackupStatus, String> {
    let user_data = user_data_dir(&app)?;
    let settings = load_settings(&app)?;
    let dir = export::backup_dir(&settings, &user_data);
    let autos = export::list_auto_backups(&dir)?;
    let last = autos.last();
    let (last_auto_at, last_auto_bytes) = if let Some(path) = last {
        let meta = std::fs::metadata(path).ok();
        let bytes = meta.as_ref().map(|m| m.len());
        let at = meta.and_then(|m| m.modified().ok()).and_then(|t| {
            t.duration_since(std::time::UNIX_EPOCH)
                .ok()
                .map(|d| d.as_millis() as i64)
        });
        (at, bytes)
    } else {
        (None, None)
    };
    Ok(BackupStatus {
        dir: dir.to_string_lossy().to_string(),
        last_auto_path: last.map(|p| p.to_string_lossy().to_string()),
        last_auto_at,
        last_auto_bytes,
        auto_count: autos.len(),
    })
}

#[tauri::command]
pub async fn stats_load(app: AppHandle) -> Result<Option<serde_json::Value>, String> {
    let user_data = user_data_dir(&app)?;
    Ok(crate::services::local::stats::load(&user_data))
}

#[tauri::command]
pub async fn stats_save(stats: serde_json::Value, app: AppHandle) -> Result<(), String> {
    let user_data = user_data_dir(&app)?;
    crate::services::local::stats::save(&user_data, &stats)
}
