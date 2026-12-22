use std::path::Path;

use tauri::AppHandle;

use super::types::*;
use super::user_data_dir;

#[tauri::command]
pub async fn resolve(url: String, app: AppHandle) -> Result<Collection, String> {
    let generation = crate::services::common::progress::set_emitter(Some(app.clone()));
    let result = crate::services::acquisition::resolve_link(&url).await;
    crate::services::common::progress::clear_emitter(generation);
    result
}

#[tauri::command]
pub async fn search_tracks(
    query: String,
    limit: Option<u32>,
    offset: Option<u32>,
) -> Result<Vec<SearchResult>, String> {
    let l = limit.unwrap_or(20).clamp(1, 50);
    let o = offset.unwrap_or(0).min(10_000);
    crate::services::integrations::internal::search_tracks(&query, l, o).await
}

#[tauri::command]
pub async fn cancel_stream_import() {
    crate::services::acquisition::cancel_find();
}

#[tauri::command]
pub async fn get_tools(app: AppHandle) -> Result<Vec<ToolStatus>, String> {
    let user_data = user_data_dir(&app)?;
    Ok(crate::services::system::tools::check_tools(&user_data, &app).await)
}

#[tauri::command]
pub async fn check_tool_updates(app: AppHandle) -> Result<Vec<ToolStatus>, String> {
    let user_data = user_data_dir(&app)?;
    Ok(crate::services::system::tools::check_for_updates(&user_data, &app).await)
}

#[tauri::command]
pub async fn install_tool(name: String, app: AppHandle) -> Result<(), String> {
    let user_data = user_data_dir(&app)?;
    crate::services::system::tools::install_tool(&user_data, &name, app).await
}

#[tauri::command]
pub async fn catalogue_search(
    query: String,
) -> Result<crate::catalogue::CatalogueSearchResults, String> {
    crate::services::catalogue::catalogue_search(query).await
}

#[tauri::command]
pub async fn catalogue_cover(app: AppHandle, url: String) -> Result<String, String> {
    crate::services::catalogue::catalogue_cover(app, url).await
}

#[tauri::command]
pub async fn catalogue_album(id: String) -> Result<crate::catalogue::CatalogueAlbumDetail, String> {
    crate::services::catalogue::catalogue_album(id).await
}

#[tauri::command]
pub async fn catalogue_artist(id: String) -> Result<crate::catalogue::CatalogueArtist, String> {
    crate::services::catalogue::catalogue_artist(id).await
}

#[tauri::command]
pub async fn catalogue_playlist(
    id: String,
) -> Result<crate::catalogue::CataloguePlaylistDetail, String> {
    crate::services::catalogue::catalogue_playlist(id).await
}

#[tauri::command]
pub async fn catalogue_playlist_page(
    token: String,
) -> Result<crate::catalogue::CataloguePlaylistPage, String> {
    crate::services::catalogue::catalogue_playlist_page(token).await
}

#[tauri::command]
pub async fn catalogue_prebuffer(
    video_id: String,
    duration: Option<f64>,
) -> Result<CatalogueStreamInfo, String> {
    crate::services::catalogue::catalogue_prebuffer(video_id, duration).await
}

#[tauri::command]
pub async fn catalogue_discard_prebuffer(video_id: String) -> Result<(), String> {
    crate::services::catalogue::catalogue_discard_prebuffer(video_id).await
}

#[tauri::command]
pub async fn catalogue_stream(
    video_id: String,
    start: Option<f64>,
    duration: Option<f64>,
    generation: u64,
) -> Result<CatalogueStreamInfo, String> {
    crate::services::catalogue::catalogue_stream(video_id, start, duration, generation).await
}

#[tauri::command]
pub async fn catalogue_crossfade_stream(
    video_id: String,
    _duration: Option<f64>,
    generation: u64,
    fade_secs: f64,
) -> Result<(), String> {
    crate::services::catalogue::catalogue_crossfade_stream(
        video_id, _duration, generation, fade_secs,
    )
    .await
}

#[tauri::command]
pub async fn catalogue_seek_stream(
    video_id: String,
    time: f64,
    duration: Option<f64>,
    generation: u64,
    playing: bool,
    request_id: u64,
) -> Result<(), String> {
    crate::services::catalogue::catalogue_seek_stream(
        video_id, time, duration, generation, playing, request_id,
    )
    .await
}

#[tauri::command]
pub async fn catalogue_taste(
    seeds: Vec<String>,
) -> Result<Vec<crate::catalogue::CatalogueTrack>, String> {
    crate::services::catalogue::catalogue_taste(seeds).await
}

#[tauri::command]
pub async fn catalogue_save_to_playlist(
    track: crate::catalogue::CatalogueTrack,
    playlist_id: Option<String>,
    playlist_name: Option<String>,
    app: AppHandle,
) -> Result<Playlist, String> {
    crate::services::catalogue::catalogue_save_to_playlist(track, playlist_id, playlist_name, app)
        .await
}

#[tauri::command]
pub async fn catalogue_add_to_playlist(
    track: crate::catalogue::CatalogueTrack,
    playlist_id: Option<String>,
    playlist_name: Option<String>,
    app: AppHandle,
) -> Result<CatalogueAddResult, String> {
    crate::services::catalogue::catalogue_add_to_playlist(track, playlist_id, playlist_name, app)
        .await
}

#[tauri::command]
pub async fn cancel_download() -> Result<(), String> {
    crate::services::acquisition::cancel_download().await;
    Ok(())
}

#[tauri::command]
pub async fn catalogue_download_tracks(
    tracks: Vec<crate::catalogue::CatalogueTrack>,
    playlist_id: Option<String>,
    playlist_name: Option<String>,
    app: AppHandle,
) -> Result<CatalogueBatchResult, String> {
    crate::services::catalogue::catalogue_download_tracks(tracks, playlist_id, playlist_name, app)
        .await
}

#[tauri::command]
pub async fn import_stream_playlist(
    collection: Collection,
    playlist_id: Option<String>,
    playlist_name: Option<String>,
    app: AppHandle,
) -> Result<crate::services::importer::StreamImportResult, String> {
    crate::services::importer::import_stream_playlist(collection, playlist_id, playlist_name, app)
        .await
}

fn parse_m3u(text: &str, fallback_title: &str, base_dir: Option<&Path>) -> Collection {
    fn resolve_entry(line: &str, base: Option<&Path>) -> String {
        if line.contains("://") || Path::new(line).is_absolute() {
            return line.to_string();
        }
        match base {
            Some(b) => b.join(line).to_string_lossy().into_owned(),
            None => line.to_string(),
        }
    }
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    fn attr_value(attrs: &str, key: &str) -> Option<String> {
        let needle = format!("{key}=\"");
        let start = attrs.find(&needle)? + needle.len();
        let rest = &attrs[start..];
        let end = rest.find('"')?;
        Some(rest[..end].to_string())
    }
    fn split_artist_title(s: &str) -> (String, String) {
        match s.split_once(" - ") {
            Some((artist, title)) if !artist.trim().is_empty() && !title.trim().is_empty() => {
                (artist.trim().to_string(), title.trim().to_string())
            }
            _ => (String::new(), s.trim().to_string()),
        }
    }
    let mut tracks: Vec<TrackMeta> = Vec::new();
    let mut pending: Option<(Option<f64>, String, String)> = None;
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(extinf) = line.strip_prefix("#EXTINF:") {
            let (dur_token, rest) = match extinf.find([' ', ',']) {
                Some(i) => (&extinf[..i], extinf[i..].trim_start()),
                None => (extinf, ""),
            };
            let duration = dur_token.parse::<f64>().ok().filter(|d| *d > 0.0);
            let comma_idx = {
                let mut in_quotes = false;
                let mut found = None;
                for (i, c) in rest.char_indices() {
                    if c == '"' {
                        in_quotes = !in_quotes;
                    } else if c == ',' && !in_quotes {
                        found = Some(i);
                        break;
                    }
                }
                found
            };
            let (attrs, title_part) = match comma_idx {
                Some(i) => (&rest[..i], &rest[i + 1..]),
                None => ("", rest),
            };
            let artist_attr = attr_value(attrs, "artist").unwrap_or_default();
            pending = Some((duration, artist_attr, title_part.trim().to_string()));
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        let (artist, title, duration) = match pending.take() {
            Some((dur, attr_artist, part)) => {
                let (a, t) = split_artist_title(&part);
                (if a.is_empty() { attr_artist } else { a }, t, dur)
            }
            None => {
                let name = if line.contains("://") {
                    line.rsplit('/').next().unwrap_or(line)
                } else {
                    line.rsplit(['/', '\\']).next().unwrap_or(line)
                };
                let clean = name.split(['?', '#']).next().unwrap_or(name);
                let stem = clean
                    .rsplit_once('.')
                    .map(|(s, _)| s)
                    .unwrap_or(clean)
                    .trim()
                    .to_string();
                (String::new(), stem, None)
            }
        };
        if title.is_empty() {
            continue;
        }
        tracks.push(TrackMeta {
            id: format!("m3u:{}", tracks.len()),
            title,
            artist,
            album: String::new(),
            year: None,
            duration,
            cover: None,
            track_number: None,
            url: resolve_entry(line, base_dir),
        });
    }
    Collection {
        kind: CollectionKind::Playlist,
        id: format!("m3u:{fallback_title}"),
        title: fallback_title.to_string(),
        owner: None,
        cover: None,
        tracks,
    }
}

#[tauri::command]
pub async fn pick_m3u_collection(app: AppHandle) -> Result<Option<Collection>, String> {
    use tauri_plugin_dialog::DialogExt;

    let dialog_app = app.clone();
    let picked = tokio::task::spawn_blocking(move || {
        dialog_app
            .dialog()
            .file()
            .set_title("Open M3U playlist")
            .add_filter("M3U playlist", &["m3u", "m3u8"])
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
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Playlist".to_string());
    let base_dir = path.parent().map(|p| p.to_path_buf());
    let text = tokio::task::spawn_blocking(move || {
        let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
        if meta.len() > 10 * 1024 * 1024 {
            return Err("That file is too large.".to_string());
        }
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    })
    .await
    .map_err(|e| format!("Import task failed: {e}"))??;

    let collection = parse_m3u(&text, &stem, base_dir.as_deref());
    if collection.tracks.is_empty() {
        return Err("That file has no tracks.".into());
    }
    crate::commands::ensure_collection_size_named(
        &collection,
        "this collection is too large to import",
    )?;
    Ok(Some(collection))
}
