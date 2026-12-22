use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use crate::commands::types::*;
use crate::services::local::history;

use super::super::CANCELLED_DOWNLOAD;
use super::super::finalize::{move_tagged_to_output, process_lyrics_lookup};
use super::super::fs::final_output_path;
use super::super::media::{CoverMap, emit_track, fetch_cover_now};
use super::super::paths::audio_format_ext;
use super::super::search::search_and_rank_candidates;
use super::super::tagging::tag;
use super::download::download_track;

pub(crate) enum TrackOutcome {
    Done,
    Skipped,
    Cancelled,
    Failed {
        message: String,
        used_url: Option<String>,
    },
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn process_track(
    idx: usize,
    collection: &Collection,
    settings: &Settings,
    user_data_dir: &Path,
    tmp: &Path,
    opts_matches: Option<&HashMap<String, Vec<SearchCandidate>>>,
    opts_picks: Option<&HashMap<String, i64>>,
    skip_ids: &HashSet<String>,
    ytdlp: &str,
    app: &tauri::AppHandle,
    prefetched_covers: &CoverMap,
    history_lookup: &history::HistoryLookup,
    generation: u64,
) -> TrackOutcome {
    let track = &collection.tracks[idx];

    if !skip_ids.is_empty() && skip_ids.contains(&track.id) {
        emit_track(
            app,
            track,
            TrackStatus::Skipped,
            0.0,
            Some("already synced"),
        );
        return TrackOutcome::Skipped;
    }

    let final_path = final_output_path(track, settings);

    if final_path.exists() && !settings.overwrite {
        emit_track(app, track, TrackStatus::Skipped, 0.0, None);
        return TrackOutcome::Skipped;
    }

    if !settings.overwrite && history_lookup.has_downloaded_same_song(&track.title, &track.artist) {
        emit_track(
            app,
            track,
            TrackStatus::Skipped,
            0.0,
            Some("already downloaded"),
        );
        return TrackOutcome::Skipped;
    }

    let has_cached_match = opts_matches
        .map(|m| m.contains_key(&track.id))
        .unwrap_or(false);

    if !has_cached_match {
        emit_track(
            app,
            track,
            TrackStatus::Searching,
            0.0,
            Some("finding matchesΓÇª"),
        );
    }

    let picked = opts_picks
        .and_then(|p| p.get(&track.id))
        .map(|&i| i as usize);

    let candidates =
        search_and_rank_candidates(ytdlp, track, opts_matches, picked, user_data_dir).await;

    let lyrics_task = {
        let track = track.clone();
        let user_data_dir = user_data_dir.to_path_buf();
        tokio::spawn(async move {
            tokio::time::timeout(
                std::time::Duration::from_secs(5),
                process_lyrics_lookup(&track, &user_data_dir),
            )
            .await
            .unwrap_or_default()
        })
    };
    let cover_task = {
        let prefetched = prefetched_covers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&track.id)
            .cloned();
        let track = track.clone();
        let collection = collection.clone();
        let tmp = tmp.to_path_buf();
        tokio::spawn(async move {
            match prefetched {
                Some(Some(cover)) => Some(cover),
                _ => fetch_cover_now(&track, &collection, &tmp).await,
            }
        })
    };

    let app_for_dl = app.clone();
    let result = download_track(
        track,
        &candidates,
        picked,
        settings,
        user_data_dir,
        generation,
        move |t, s, p, m| emit_track(&app_for_dl, t, s, p, m),
    )
    .await;

    if CANCELLED_DOWNLOAD.load(Ordering::Relaxed) {
        emit_track(app, track, TrackStatus::Cancelled, 0.0, None);
        return TrackOutcome::Cancelled;
    }

    if !result.ok {
        return TrackOutcome::Failed {
            message: result.message,
            used_url: result.used_url,
        };
    }

    emit_track(app, track, TrackStatus::Processing, 100.0, None);

    let raw_path = match result.raw_path {
        Some(path) => PathBuf::from(path),
        None => {
            return TrackOutcome::Failed {
                message: "download finished but no file was produced".into(),
                used_url: result.used_url,
            };
        }
    };
    let used_url = result.used_url.clone();

    let cover_path = cover_task.await.unwrap_or(None);

    let (lyrics_text, lyrics_sidecar) = lyrics_task.await.unwrap_or_default();

    let mut tagged_file = raw_path.clone();
    let raw_ext = raw_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_else(|| audio_format_ext(&settings.format));
    tagged_file.set_extension(format!("tagged.{raw_ext}"));

    {
        let cover_str = cover_path.as_ref().map(|p| p.to_string_lossy().to_string());
        let cover_arg = cover_str.as_deref();
        match tag(
            &raw_path.to_string_lossy(),
            &tagged_file.to_string_lossy(),
            track,
            cover_arg,
            lyrics_text.as_deref(),
        )
        .await
        {
            Ok(()) => {}
            Err(_) if CANCELLED_DOWNLOAD.load(Ordering::Relaxed) => {
                if let Some(cp) = &cover_path {
                    let _ = std::fs::remove_file(cp);
                }
                emit_track(app, track, TrackStatus::Cancelled, 0.0, None);
                return TrackOutcome::Cancelled;
            }
            Err(_) => {
                emit_track(
                    app,
                    track,
                    TrackStatus::Processing,
                    100.0,
                    Some("tagging failed, saving untaggedΓÇª"),
                );
                tagged_file = raw_path.clone();
            }
        }
    }

    if let Some(cp) = &cover_path {
        let _ = std::fs::remove_file(cp);
    }

    if CANCELLED_DOWNLOAD.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(&tagged_file);
        let _ = std::fs::remove_file(&raw_path);
        emit_track(app, track, TrackStatus::Cancelled, 0.0, None);
        return TrackOutcome::Cancelled;
    }

    let mut final_path = final_path;
    if let Some(ext) = tagged_file.extension() {
        final_path.set_extension(ext);
    }

    match move_tagged_to_output(
        &tagged_file,
        &final_path,
        track,
        lyrics_sidecar
            .as_ref()
            .map(|(ext, text)| (*ext, text.as_str())),
        user_data_dir,
        collection,
        used_url.as_deref(),
        settings.overwrite,
    )
    .await
    {
        Ok(()) => {
            emit_track(app, track, TrackStatus::Done, 100.0, None);
            TrackOutcome::Done
        }
        Err(e) => TrackOutcome::Failed {
            message: e,
            used_url,
        },
    }
}
