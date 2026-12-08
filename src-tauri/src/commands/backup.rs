use std::collections::HashMap;
use std::path::PathBuf;

use serde::Serialize;
use tauri::AppHandle;

use super::{load_settings, sync_playlist, user_data_dir};
use crate::commands::types::*;
use crate::services::{
    acquisition,
    common::util,
    local::{export, history, playlists},
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub queued: usize,
}

fn backup_track_meta(index: usize, track: &export::ExportedTrack) -> TrackMeta {
    TrackMeta {
        id: format!("backup-{index}"),
        title: track.title.clone(),
        artist: track.artist.clone(),
        album: track.album.clone(),
        year: track.year,
        duration: Some(track.duration),
        cover: None,
        track_number: track.track_number,
        url: track.source_url.clone().unwrap_or_default(),
    }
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
pub async fn import_backup(app: AppHandle) -> Result<Option<ImportSummary>, String> {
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

    let backup = tokio::task::spawn_blocking(move || export::read_backup(&path))
        .await
        .map_err(|e| format!("Import task failed: {e}"))??;

    let user_data = user_data_dir(&app)?;
    let settings = load_settings(&app)?;
    let output = PathBuf::from(&settings.output_dir);

    let scan_output = output.clone();
    let scan_data = user_data.clone();
    let existing = tokio::task::spawn_blocking(move || {
        acquisition::existing_song_paths(&scan_output, &scan_data)
    })
    .await
    .map_err(|e| format!("Import task failed: {e}"))?;

    let mut path_for_file: HashMap<String, String> = HashMap::with_capacity(backup.tracks.len());
    let mut queued: Vec<TrackMeta> = Vec::new();
    for (index, exported) in backup.tracks.iter().enumerate() {
        let meta = backup_track_meta(index, exported);
        match acquisition::find_song_in_paths(&existing, &meta) {
            Some(found) => {
                path_for_file.insert(exported.file.clone(), found.to_string_lossy().to_string());
            }
            None => {
                let target = acquisition::final_output_path_in(&meta, &settings, &output);
                path_for_file.insert(exported.file.clone(), target.to_string_lossy().to_string());
                queued.push(meta);
            }
        }
    }

    for exported_playlist in &backup.playlists {
        let mut paths: Vec<String> = Vec::new();
        for old_path in &exported_playlist.paths {
            if let Some(path) = path_for_file.get(old_path)
                && !paths.iter().any(|p| p == path)
            {
                paths.push(path.clone());
            }
        }
        if paths.is_empty() {
            continue;
        }
        let target = match playlists::find_playlist_by_name(&output, &exported_playlist.name) {
            Some(found) => found,
            None => playlists::create_playlist(&output, &exported_playlist.name)?,
        };
        let updated = playlists::add_to_playlist(&output, &target.id, &paths)?;
        sync_playlist(&app, &updated);
    }

    let queued_count = queued.len();
    if !queued.is_empty() {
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

        let mut download_settings = settings.clone();
        let lookup = history::HistoryLookup::load(&user_data);
        if queued
            .iter()
            .any(|t| lookup.has_downloaded_same_song(&t.title, &t.artist))
        {
            download_settings.overwrite = true;
        }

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
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(e) = acquisition::download_collection_queued(
                collection,
                download_settings,
                &user_data,
                handle,
                opts,
            )
            .await
            {
                log::warn!("[Vynl] backup import download failed: {e}");
            }
        });
    }

    Ok(Some(ImportSummary {
        queued: queued_count,
    }))
}
