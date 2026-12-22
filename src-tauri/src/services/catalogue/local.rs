use std::collections::HashMap;
use std::path::{Path, PathBuf};

use tauri::AppHandle;

use crate::commands::types::*;
use crate::services::{acquisition, local::playlists};

pub(super) fn local_file_for(
    track: &CatalogueTrack,
    settings: &Settings,
    output_dir: &Path,
) -> (PathBuf, TrackMeta) {
    let video_id = track.id.trim();
    let album = track
        .album
        .as_ref()
        .map(|a| a.name.clone())
        .unwrap_or_default();
    let meta = TrackMeta {
        id: video_id.to_string(),
        title: track.title.clone(),
        artist: track.artist.clone(),
        album,
        year: None,
        duration: track.duration,
        cover: track.cover.clone(),
        track_number: None,
        url: format!("https://music.youtube.com/watch?v={video_id}"),
    };
    let path = acquisition::final_output_path_in(&meta, settings, output_dir);
    (path, meta)
}

pub(super) fn playlist_by_name(user_data_dir: &Path, name: &str) -> Result<Playlist, String> {
    if let Some(existing) = playlists::find_playlist_by_name(user_data_dir, name) {
        return Ok(existing);
    }
    playlists::create_playlist(user_data_dir, name)
}

pub(super) async fn add_to_playlist(
    track: &CatalogueTrack,
    playlist_id: Option<String>,
    playlist_name: Option<String>,
    settings: &Settings,
    user_data: &Path,
    app: &AppHandle,
) -> Result<CatalogueAddResult, String> {
    let video_id = track.id.trim();
    if video_id.is_empty() {
        return Err("This track has no video id.".into());
    }

    let output = Path::new(&settings.output_dir);
    let (mut path, meta) = local_file_for(track, settings, output);
    let existed = path.is_file();
    let mut downloaded = false;

    if !existed {
        let collection = Collection {
            kind: CollectionKind::Track,
            id: video_id.to_string(),
            title: track.title.clone(),
            owner: None,
            cover: track.cover.clone(),
            tracks: vec![meta.clone()],
        };
        let mut matches = HashMap::new();
        matches.insert(
            video_id.to_string(),
            vec![SearchCandidate {
                url: meta.url.clone(),
                title: track.title.clone(),
                duration: track.duration,
                channel: Some(track.artist.clone()),
                source: MatchSource::YouTubeMusic,
                view_count: None,
                channel_verified: Some(true),
            }],
        );
        let mut picks = HashMap::new();
        picks.insert(video_id.to_string(), 0i64);
        let mut first = settings.clone();
        first.overwrite = true;
        acquisition::download_collection_queued(
            collection.clone(),
            first,
            user_data,
            app.clone(),
            DownloadOpts {
                matches: Some(matches.clone()),
                picks: Some(picks.clone()),
                skip_ids: None,
                quiet: true,
            },
        )
        .await?;
        downloaded = path.is_file();

        if !path.is_file()
            && !path.with_extension("mp3").is_file()
            && crate::services::local::history::HistoryLookup::load(user_data)
                .has_downloaded_same_song(&meta.title, &meta.artist)
        {
            let mut force = settings.clone();
            force.overwrite = true;
            acquisition::download_collection_queued(
                collection,
                force,
                user_data,
                app.clone(),
                DownloadOpts {
                    matches: Some(matches),
                    picks: Some(picks),
                    skip_ids: None,
                    quiet: true,
                },
            )
            .await?;
            downloaded = path.is_file();
        }
    }

    if !path.is_file() {
        let mp3 = path.with_extension("mp3");
        if mp3.is_file() {
            path = mp3;
        }
    }

    if !path.is_file() {
        return Err("The track downloaded but its file could not be found.".into());
    }
    let path_string = path.to_string_lossy().to_string();

    let playlist = match playlist_id {
        Some(id) if !id.trim().is_empty() => Some(playlists::add_local_replacing_stream(
            user_data,
            &id,
            &path_string,
            video_id,
        )?),
        _ => {
            let name = playlist_name
                .map(|name| name.trim().to_string())
                .filter(|name| !name.is_empty())
                .ok_or_else(|| "choose a playlist".to_string())?;
            let playlist = playlist_by_name(user_data, &name)?;
            Some(playlists::add_local_replacing_stream(
                user_data,
                &playlist.id,
                &path_string,
                video_id,
            )?)
        }
    };

    Ok(CatalogueAddResult {
        path: path_string,
        downloaded,
        playlist,
    })
}
