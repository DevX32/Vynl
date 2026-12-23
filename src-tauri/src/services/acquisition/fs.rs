use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::{
    audio_format_ext, emit_track, normalize, render_pattern, same_song, sanitize, song_key,
};
use crate::commands::types::{Collection, Settings, TrackMeta, TrackStatus};
use crate::services::local::history;

pub(super) fn move_file(from: &Path, to: &Path) -> Result<(), String> {
    match std::fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(_) => {
            static MOVE_SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let serial = MOVE_SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let tmp = to.with_extension(format!(
                "{}.{}-{}.tmp",
                to.extension().and_then(|e| e.to_str()).unwrap_or(""),
                std::process::id(),
                serial
            ));
            if let Err(error) = std::fs::copy(from, &tmp) {
                let _ = std::fs::remove_file(&tmp);
                return Err(error.to_string());
            }
            match std::fs::rename(&tmp, to) {
                Ok(()) => {
                    let _ = std::fs::remove_file(from);
                    Ok(())
                }
                Err(e) => {
                    let _ = std::fs::remove_file(&tmp);
                    Err(e.to_string())
                }
            }
        }
    }
}

pub(super) fn cleanup_tmp_dir(tmp: &Path) {
    if !tmp.exists() {
        return;
    }
    if let Ok(entries) = std::fs::read_dir(tmp) {
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
                let _ = std::fs::remove_file(&path);
            } else if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                let _ = std::fs::remove_dir_all(&path);
            }
        }
    }
}

pub fn find_song_on_disk(
    output_dir: &Path,
    user_data_dir: &Path,
    track: &TrackMeta,
    existing: Option<&HashMap<String, Vec<(f64, PathBuf)>>>,
) -> Option<PathBuf> {
    if let Some(index) = existing {
        return find_song_in_paths(index, track);
    }
    let index = existing_song_paths(output_dir, user_data_dir);
    find_song_in_paths(&index, track)
}

pub fn existing_songs(output_dir: &Path, user_data_dir: &Path) -> HashMap<String, Vec<f64>> {
    let mut map: HashMap<String, Vec<f64>> = HashMap::new();
    for track in crate::services::local::library::scan_cached_library(output_dir, user_data_dir).0 {
        if track.title.trim().is_empty() {
            continue;
        }
        map.entry(song_key(&track.title, &track.artist))
            .or_default()
            .push(track.duration);
    }
    map
}

pub fn existing_song_paths(
    output_dir: &Path,
    user_data_dir: &Path,
) -> HashMap<String, Vec<(f64, PathBuf)>> {
    let mut map: HashMap<String, Vec<(f64, PathBuf)>> = HashMap::new();
    for track in crate::services::local::library::scan_cached_library(output_dir, user_data_dir).0 {
        if track.title.trim().is_empty() {
            continue;
        }
        map.entry(song_key(&track.title, &track.artist))
            .or_default()
            .push((track.duration, PathBuf::from(track.path)));
    }
    map
}

pub fn find_song_in_paths(
    existing: &HashMap<String, Vec<(f64, PathBuf)>>,
    track: &TrackMeta,
) -> Option<PathBuf> {
    let key = song_key(&track.title, &track.artist);
    existing
        .get(&key)?
        .iter()
        .find(|(d, _)| duration_matches(*d, track.duration))
        .map(|(_, p)| p.clone())
}

pub fn is_already_on_disk(existing: &HashMap<String, Vec<f64>>, track: &TrackMeta) -> bool {
    let Some(durations) = existing.get(&song_key(&track.title, &track.artist)) else {
        return false;
    };
    durations
        .iter()
        .any(|d| duration_matches(*d, track.duration))
}

fn duration_matches(existing: f64, wanted: Option<f64>) -> bool {
    wanted.is_some_and(|wanted| {
        existing.is_finite()
            && existing > 0.0
            && wanted.is_finite()
            && wanted > 0.0
            && same_song(existing, Some(wanted))
    })
}

pub(super) fn deduplicate_tracks(
    tracks: &[TrackMeta],
    app_handle: &tauri::AppHandle,
    existing: &HashMap<String, Vec<f64>>,
) -> (Vec<TrackMeta>, usize) {
    let mut seen_urls: HashSet<String> = HashSet::new();
    let mut seen_without_url: Vec<&TrackMeta> = Vec::new();
    let mut deduped: Vec<TrackMeta> = Vec::new();
    let mut skipped = 0;
    for track in tracks {
        let source_key = normalize(&track.url);
        let duplicate = if source_key.is_empty() {
            let duplicate = seen_without_url
                .iter()
                .any(|seen| same_track_without_url(seen, track));
            if !duplicate {
                seen_without_url.push(track);
            }
            duplicate
        } else {
            !seen_urls.insert(source_key)
        };
        if duplicate {
            emit_track(
                app_handle,
                track,
                TrackStatus::Skipped,
                0.0,
                Some("duplicate"),
            );
            skipped += 1;
            continue;
        }
        if is_already_on_disk(existing, track) {
            emit_track(
                app_handle,
                track,
                TrackStatus::Skipped,
                0.0,
                Some("already in library"),
            );
            skipped += 1;
            continue;
        }
        deduped.push(track.clone());
    }
    (deduped, skipped)
}

fn same_track_without_url(a: &TrackMeta, b: &TrackMeta) -> bool {
    let title = normalize(&a.title);
    let artist = normalize(&a.artist);
    if title.is_empty() || artist.is_empty() {
        return !a.id.is_empty() && a.id == b.id;
    }
    if title != normalize(&b.title) || artist != normalize(&b.artist) {
        return false;
    }

    let album = normalize(&a.album);
    let other_album = normalize(&b.album);
    if !album.is_empty() && !other_album.is_empty() && album != other_album {
        return false;
    }

    let duration = a.duration.filter(|d| d.is_finite() && *d > 0.0);
    let other_duration = b.duration.filter(|d| d.is_finite() && *d > 0.0);
    match (duration, other_duration) {
        (Some(duration), Some(other_duration)) => same_song(duration, Some(other_duration)),
        (None, None) => !album.is_empty() && album == other_album,
        _ => false,
    }
}

pub fn final_output_path(track: &TrackMeta, settings: &Settings) -> PathBuf {
    final_output_path_in(track, settings, Path::new(&settings.output_dir))
}

pub fn final_output_path_in(track: &TrackMeta, settings: &Settings, output_dir: &Path) -> PathBuf {
    let base_name = sanitize(&render_pattern(&settings.filename_pattern, track));
    output_dir.join(format!(
        "{}.{}",
        base_name,
        audio_format_ext(&settings.format)
    ))
}

pub fn get_done_track_ids(
    collection: &Collection,
    user_data_dir: &Path,
    settings: Option<&Settings>,
) -> Vec<String> {
    let key = history::collection_key(&collection.kind, &collection.id);
    let history_ids: Vec<String> = history::collection_done(user_data_dir, &key);
    let history_set: HashSet<&str> = history_ids.iter().map(String::as_str).collect();
    let mut done: HashSet<String> = history_ids.iter().cloned().collect();

    if let Some(s) = settings
        && !s.output_dir.is_empty()
    {
        let output = Path::new(&s.output_dir);
        if output.exists() {
            let lookup = history::HistoryLookup::load(user_data_dir);
            for track in &collection.tracks {
                let path = final_output_path(track, s);
                if path.exists() || lookup.has_downloaded_same_track(track) {
                    done.insert(track.id.clone());
                }
            }
        }
        let tracks_by_id: HashMap<&str, &TrackMeta> = collection
            .tracks
            .iter()
            .map(|t| (t.id.as_str(), t))
            .collect();
        done.retain(|id| {
            if history_set.contains(id.as_str())
                && let Some(track) = tracks_by_id.get(id.as_str())
            {
                let path = final_output_path(track, s);
                return path.exists();
            }
            true
        });
    }

    let mut out: Vec<String> = done.into_iter().collect();
    out.sort();
    out
}
