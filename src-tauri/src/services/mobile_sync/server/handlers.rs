use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::Json;
use axum::extract::{Path as AxumPath, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};

use crate::services::mobile_sync::load_playlists;

use super::helpers::{
    MobileCatalogTrack, MobileLyrics, MobilePlaylistDto, MobileSyncManifestEntry, SharedState,
    cached_manifest, cover_in_covers_dirs, embedded_lyrics_kind, lan_path_key, path_in_output,
    path_to_id_map, result_lyrics_kind, streamed_entries, to_catalog, track_snapshot,
};
use super::range::{content_type_for_ext, image_content_type, serve_file_with_range};

pub(super) async fn catalog(State(state): State<SharedState>) -> Json<Vec<MobileCatalogTrack>> {
    let snap = track_snapshot(&state).await;
    let tracks = Arc::clone(snap.tracks());
    tokio::task::spawn_blocking(move || Json(tracks.iter().map(to_catalog).collect()))
        .await
        .unwrap_or_else(|_| Json(Vec::new()))
}

pub(super) async fn playlists_handler(
    State(state): State<SharedState>,
) -> Json<Vec<MobilePlaylistDto>> {
    let snap = track_snapshot(&state).await;
    let tracks = Arc::clone(snap.tracks());
    let user_data = state.user_data.clone();

    tokio::task::spawn_blocking(move || {
        let playlists = load_playlists(&user_data);
        let map = path_to_id_map(&tracks);
        let out = playlists
            .into_iter()
            .map(|pl| {
                let track_ids = pl
                    .paths
                    .iter()
                    .filter_map(|p| map.get(&lan_path_key(p)).cloned())
                    .collect();
                let streamed = streamed_entries(&pl);
                let has_cover = pl.cover.is_some();
                MobilePlaylistDto {
                    id: pl.id,
                    name: pl.name,
                    track_ids,
                    streamed,
                    has_cover,
                    created_at: pl.created_at,
                    updated_at: pl.updated_at,
                }
            })
            .collect();
        Json(out)
    })
    .await
    .unwrap_or_else(|_| Json(Vec::new()))
}

pub(super) async fn sync_manifest(
    State(state): State<SharedState>,
) -> Json<Arc<Vec<MobileSyncManifestEntry>>> {
    Json(cached_manifest(&state).await)
}

pub(super) async fn track_audio(
    State(state): State<SharedState>,
    AxumPath(id): AxumPath<String>,
    headers: HeaderMap,
) -> Response {
    let snap = track_snapshot(&state).await;

    let Some(track) = snap.get(&id) else {
        return (StatusCode::NOT_FOUND, "track not found").into_response();
    };
    let path = PathBuf::from(&track.path);
    if !path_in_output(&state, &path).await {
        return (StatusCode::NOT_FOUND, "track not found").into_response();
    }
    let ext = track.ext.clone();

    serve_file_with_range(path, headers, content_type_for_ext(&ext)).await
}

pub(super) async fn track_cover(
    State(state): State<SharedState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let snap = track_snapshot(&state).await;

    let Some(track) = snap.get(&id) else {
        return (StatusCode::NOT_FOUND, "track not found").into_response();
    };
    let Some(cover) = track.cover.as_ref() else {
        return (StatusCode::NOT_FOUND, "no cover").into_response();
    };
    let ct = image_content_type(Path::new(cover));
    let path = PathBuf::from(cover);
    if !cover_in_covers_dirs(&state.user_data, &path) {
        return (StatusCode::NOT_FOUND, "no cover").into_response();
    }
    serve_file_with_range(path, HeaderMap::new(), ct).await
}

pub(super) async fn playlist_cover(
    State(state): State<SharedState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let user_data = state.user_data.clone();

    let cover = tokio::task::spawn_blocking(move || {
        load_playlists(&user_data)
            .into_iter()
            .find(|p| p.id == id)
            .and_then(|p| p.cover)
            .map(PathBuf::from)
    })
    .await
    .unwrap_or_default();

    let Some(path) = cover else {
        return (StatusCode::NOT_FOUND, "cover not found").into_response();
    };
    if !cover_in_covers_dirs(&state.user_data, &path) {
        return (StatusCode::NOT_FOUND, "cover not found").into_response();
    }

    let ct = image_content_type(&path);
    serve_file_with_range(path, HeaderMap::new(), ct).await
}

pub(super) async fn track_synced_lyrics(
    State(state): State<SharedState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let snap = track_snapshot(&state).await;

    let Some(track) = snap.get(&id) else {
        return (StatusCode::NOT_FOUND, "track not found").into_response();
    };

    if let Some(res) = crate::services::local::lyrics::local_lyrics(&track.path)
        && let Some(kind) = result_lyrics_kind(&res.kind)
    {
        return Json(MobileLyrics {
            kind: kind.into(),
            text: res.text,
            source: "local".into(),
        })
        .into_response();
    }

    let embedded = track
        .lyrics
        .as_deref()
        .unwrap_or_default()
        .trim()
        .to_string();
    let embedded_kind = if !embedded.is_empty() {
        embedded_lyrics_kind(&embedded)
    } else {
        None
    };

    if let Some(kind) = embedded_kind {
        return Json(MobileLyrics {
            kind: kind.into(),
            text: embedded,
            source: "embedded".into(),
        })
        .into_response();
    }

    let lookup = crate::commands::types::LyricsLookup {
        title: track.title.clone(),
        artist: track.artist.clone(),
        album: track.album.clone(),
        duration: track.duration,
    };
    let ud = state.user_data.clone();

    let fetched = tokio::task::spawn_blocking(move || {
        tauri::async_runtime::handle().block_on(
            crate::services::local::lyrics::fetch_lyrics_with_cache(&lookup, &ud, false),
        )
    })
    .await
    .unwrap_or(Ok(None));

    match fetched
        .ok()
        .flatten()
        .and_then(|res| result_lyrics_kind(&res.kind).map(|kind| (kind, res)))
    {
        Some((kind, res)) => Json(MobileLyrics {
            kind: kind.into(),
            text: res.text,
            source: format!("{:?}", res.source).to_lowercase(),
        })
        .into_response(),
        None => (StatusCode::NOT_FOUND, "no synced lyrics").into_response(),
    }
}
