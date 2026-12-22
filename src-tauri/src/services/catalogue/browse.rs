use std::collections::HashMap;
use std::path::Path;

use tauri::{AppHandle, Manager};

use crate::commands::types::*;
use crate::services::{acquisition, local::playlists};

use super::local::{local_file_for, playlist_by_name};
use super::service;

pub async fn catalogue_search(query: String) -> Result<CatalogueSearchResults, String> {
    service()?.search(&query).await
}

pub async fn catalogue_cover(app: AppHandle, url: String) -> Result<String, String> {
    let user_data = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("could not resolve the app data directory: {e}"))?;
    crate::services::media::cover_cache::cache_cover(&user_data, &url).await
}

pub async fn catalogue_album(id: String) -> Result<CatalogueAlbumDetail, String> {
    service()?.album(&id).await
}

pub async fn catalogue_artist(id: String) -> Result<CatalogueArtist, String> {
    service()?.artist(&id).await
}

fn extract_yt_playlist_id(url: &str) -> Option<String> {
    if !url.contains("youtube.com") && !url.contains("youtu.be") {
        return None;
    }
    let after_host = url.split_once("://").map_or(url, |(_, rest)| rest);
    let before_fragment = after_host.split_once('#').map_or(after_host, |(p, _)| p);
    let query = before_fragment.split_once('?')?.1;
    for part in query.split('&') {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        if k.trim() == "list" {
            let id = v.trim();
            if id.is_empty() {
                return None;
            }
            return Some(id.to_string());
        }
    }
    None
}

const MAX_IMPORT_PAGES: usize = 100;

fn yt_track_to_meta(track: &CatalogueTrack) -> TrackMeta {
    TrackMeta {
        id: track.id.clone(),
        title: track.title.clone(),
        artist: track.artist.clone(),
        album: track
            .album
            .as_ref()
            .map(|album| album.name.clone())
            .unwrap_or_default(),
        year: None,
        duration: track.duration,
        cover: track.cover.clone(),
        track_number: None,
        url: format!("https://music.youtube.com/watch?v={}", track.id),
    }
}

async fn fetch_yt_playlist_collection(list_id: &str) -> Result<Collection, String> {
    let first = service()?.playlist(list_id).await?;
    let title = first.playlist.title.clone();
    let owner = first.playlist.author.clone();
    let cover = first.playlist.cover.clone();
    let mut tracks = first.tracks;
    crate::services::common::progress::emit("resolve", 0, tracks.len());
    let mut continuation = first.continuation.clone();
    let mut pages = 1usize;
    while let Some(token) = continuation.take() {
        if pages >= MAX_IMPORT_PAGES {
            break;
        }
        let page = service()?.playlist_page(&token).await?;
        tracks.extend(page.tracks);
        crate::services::common::progress::emit("resolve", tracks.len(), tracks.len());
        continuation = page.continuation;
        pages += 1;
    }
    if tracks.is_empty() {
        return Err("That playlist has no tracks.".into());
    }
    Ok(Collection {
        kind: CollectionKind::Playlist,
        id: list_id.to_string(),
        title,
        owner,
        cover,
        tracks: tracks.iter().map(yt_track_to_meta).collect(),
    })
}

pub(crate) async fn try_resolve_yt_playlist(url: &str) -> Option<Result<Collection, String>> {
    let list_id = extract_yt_playlist_id(url)?;
    Some(fetch_yt_playlist_collection(&list_id).await)
}

pub async fn catalogue_playlist(id: String) -> Result<CataloguePlaylistDetail, String> {
    service()?.playlist(&id).await
}

pub async fn catalogue_playlist_page(token: String) -> Result<CataloguePlaylistPage, String> {
    service()?.playlist_page(&token).await
}

pub async fn catalogue_taste(seeds: Vec<String>) -> Result<Vec<CatalogueTrack>, String> {
    service()?.taste(&seeds).await
}

pub async fn catalogue_save_to_playlist(
    track: CatalogueTrack,
    playlist_id: Option<String>,
    playlist_name: Option<String>,
    app: AppHandle,
) -> Result<Playlist, String> {
    let output = crate::commands::output_dir_from_settings(&app)?;
    let user_data = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app data dir: {e}"))?;
    let settings = crate::services::system::settings::get_settings(&user_data);
    let id = match playlist_id {
        Some(id) if !id.trim().is_empty() => id.trim().to_string(),
        _ => {
            let name = playlist_name
                .map(|name| name.trim().to_string())
                .filter(|name| !name.is_empty())
                .ok_or_else(|| "choose a playlist".to_string())?;
            playlist_by_name(&user_data, &name)?.id
        }
    };
    let (local, _) = local_file_for(&track, &settings, &output);
    let local_string = local.to_string_lossy().to_string();
    let playlist = playlists::add_stream_to_playlist(&user_data, &id, &track, Some(&local_string))?;
    Ok(playlist)
}

pub async fn catalogue_add_to_playlist(
    track: CatalogueTrack,
    playlist_id: Option<String>,
    playlist_name: Option<String>,
    app: AppHandle,
) -> Result<CatalogueAddResult, String> {
    let service = service()?;
    let user_data = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app data dir: {e}"))?;
    let settings = crate::services::system::settings::get_settings(&user_data);
    let result = service
        .add_to_playlist(
            &track,
            playlist_id,
            playlist_name,
            &settings,
            &user_data,
            &app,
        )
        .await?;

    Ok(result)
}

pub async fn catalogue_download_tracks(
    tracks: Vec<CatalogueTrack>,
    playlist_id: Option<String>,
    playlist_name: Option<String>,
    app: AppHandle,
) -> Result<CatalogueBatchResult, String> {
    let output_dir = crate::commands::output_dir_from_settings(&app)?;
    let user_data = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app data dir: {e}"))?;
    let settings = crate::services::system::settings::get_settings(&user_data);
    let output = Path::new(&output_dir);

    let resolved = match playlist_id {
        Some(id) if !id.trim().is_empty() => playlists::get_playlist(&user_data, id.trim())
            .ok_or_else(|| "Playlist not found.".to_string())?,
        _ => {
            let name = playlist_name
                .map(|name| name.trim().to_string())
                .filter(|name| !name.is_empty())
                .ok_or_else(|| "choose a playlist".to_string())?;
            playlist_by_name(&user_data, &name)?
        }
    };

    struct Item {
        video_id: String,
        meta: TrackMeta,
        path: std::path::PathBuf,
    }
    let mut items: Vec<Item> = Vec::new();
    let mut failed: u64 = 0;
    for track in &tracks {
        let video_id = track.id.trim();
        if video_id.is_empty() {
            failed += 1;
            continue;
        }
        let (path, meta) = local_file_for(track, &settings, output);
        items.push(Item {
            video_id: video_id.to_string(),
            meta,
            path,
        });
    }

    let exists = |p: &Path| p.is_file() || p.with_extension("mp3").is_file();
    let existing_paths = acquisition::existing_song_paths(output, &user_data);
    let needed: Vec<&Item> = items
        .iter()
        .filter(|it| {
            !exists(&it.path)
                && acquisition::find_song_in_paths(&existing_paths, &it.meta).is_none()
        })
        .collect();
    if !needed.is_empty() {
        let dl_settings = settings.clone();
        let mut matches: HashMap<String, Vec<SearchCandidate>> = HashMap::new();
        let mut picks: HashMap<String, i64> = HashMap::new();
        for it in &needed {
            matches.insert(
                it.video_id.clone(),
                vec![SearchCandidate {
                    url: it.meta.url.clone(),
                    title: it.meta.title.clone(),
                    duration: it.meta.duration,
                    channel: Some(it.meta.artist.clone()),
                    source: MatchSource::YouTubeMusic,
                    view_count: None,
                    channel_verified: Some(true),
                }],
            );
            picks.insert(it.video_id.clone(), 0);
        }
        let collection = Collection {
            kind: CollectionKind::Playlist,
            id: resolved.id.clone(),
            title: resolved.name.clone(),
            owner: None,
            cover: None,
            tracks: needed.iter().map(|it| it.meta.clone()).collect(),
        };
        if let Err(e) = acquisition::download_collection_queued(
            collection,
            dl_settings,
            &user_data,
            app.clone(),
            DownloadOpts {
                matches: Some(matches),
                picks: Some(picks),
                skip_ids: None,
                quiet: true,
            },
        )
        .await
        {
            log::warn!("[catalogue] batch download error: {e}");
        }
    }

    let mut done: u64 = 0;
    let mut playlist: Option<Playlist> = None;
    let mut resolved_items: Vec<(String, String)> = Vec::new();
    for item in &items {
        let mut path = item.path.clone();
        if !path.is_file() {
            let mp3 = path.with_extension("mp3");
            if mp3.is_file() {
                path = mp3;
            }
        }
        if !path.is_file()
            && let Some(found) = acquisition::find_song_in_paths(&existing_paths, &item.meta)
        {
            path = found;
        }
        if !path.is_file() {
            failed += 1;
            continue;
        }
        resolved_items.push((path.to_string_lossy().to_string(), item.video_id.clone()));
    }
    if !resolved_items.is_empty() {
        match playlists::add_local_replacing_streams(&user_data, &resolved.id, &resolved_items) {
            Ok(updated) => {
                done = resolved_items.len() as u64;
                playlist = Some(updated);
            }
            Err(e) => {
                log::warn!("[catalogue] batch add failed: {e}");
                failed += resolved_items.len() as u64;
            }
        }
    }

    Ok(CatalogueBatchResult {
        done,
        failed,
        playlist,
    })
}
