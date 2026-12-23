use std::collections::{HashMap, HashSet};

use crate::commands::types::{CatalogueTrack, Playlist, PlaylistMark};
use crate::services::common::util;

use super::store::{read_store, write_store};
use super::{CATALOGUE_PREFIX, file_mutex, touch, validate_id};

pub(crate) fn record_marks(pl: &mut Playlist, adds: &[String], removals: &[String]) {
    const MAX_MARKS: usize = 10_000;
    let now = util::now_ms();
    let touch = |marks: &mut Vec<PlaylistMark>, key: &str| {
        if let Some(mark) = marks.iter_mut().find(|m| m.track_id == key) {
            if now > mark.at {
                mark.at = now;
            }
        } else {
            marks.push(PlaylistMark {
                track_id: key.to_string(),
                at: now,
            });
        }
    };
    for key in adds {
        if !key.is_empty() {
            touch(&mut pl.adds, key);
        }
    }
    for key in removals {
        if !key.is_empty() {
            touch(&mut pl.removals, key);
        }
    }
    pl.adds
        .sort_by(|x, y| x.at.cmp(&y.at).then_with(|| x.track_id.cmp(&y.track_id)));
    pl.removals
        .sort_by(|x, y| x.at.cmp(&y.at).then_with(|| x.track_id.cmp(&y.track_id)));
    let overflow = pl.adds.len().saturating_sub(MAX_MARKS);
    if overflow > 0 {
        pl.adds.drain(..overflow);
    }
    let overflow = pl.removals.len().saturating_sub(MAX_MARKS);
    if overflow > 0 {
        pl.removals.drain(..overflow);
    }
}

pub fn remove_paths_from_all(user_data_dir: &std::path::Path, paths: &[String]) {
    if paths.is_empty() {
        return;
    }
    let _lock = file_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let mut store = read_store(user_data_dir);
    let mut changed = false;
    let stale_keys: HashSet<String> = paths.iter().map(|p| util::norm_path_key(p)).collect();
    for pl in &mut store.items {
        let before = pl.paths.len();
        let removed: Vec<String> = pl
            .paths
            .iter()
            .filter(|p| stale_keys.contains(&util::norm_path_key(p)))
            .cloned()
            .collect();
        pl.paths
            .retain(|p| !stale_keys.contains(&util::norm_path_key(p)));
        if pl.paths.len() != before {
            record_marks(pl, &[], &removed);
            touch(pl);
            changed = true;
        }
    }
    if changed {
        let _ = write_store(user_data_dir, &store);
    }
}

pub fn add_to_playlist(
    user_data_dir: &std::path::Path,
    id: &str,
    paths: &[String],
) -> Result<Playlist, String> {
    if !validate_id(id) {
        return Err("invalid playlist id".into());
    }
    let _lock = file_mutex().lock().map_err(|e| e.to_string())?;
    let mut store = read_store(user_data_dir);
    let pl = store
        .items
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or("playlist not found")?;
    let mut existing: HashSet<String> = pl.paths.iter().map(|p| util::norm_path_key(p)).collect();
    let mut added: Vec<String> = Vec::new();
    for p in paths {
        if existing.insert(util::norm_path_key(p)) {
            pl.paths.push(p.clone());
            added.push(p.clone());
        }
    }
    record_marks(pl, &added, &[]);
    touch(pl);
    let out = pl.clone();
    write_store(user_data_dir, &store)?;
    Ok(out)
}

pub fn add_local_replacing_stream(
    user_data_dir: &std::path::Path,
    id: &str,
    path: &str,
    video_id: &str,
) -> Result<Playlist, String> {
    add_local_replacing_streams(
        user_data_dir,
        id,
        &[(path.to_string(), video_id.to_string())],
    )
}

pub fn add_local_replacing_streams(
    user_data_dir: &std::path::Path,
    id: &str,
    items: &[(String, String)],
) -> Result<Playlist, String> {
    if !validate_id(id) {
        return Err("invalid playlist id".into());
    }
    let _lock = file_mutex().lock().map_err(|e| e.to_string())?;
    let mut store = read_store(user_data_dir);
    let pl = store
        .items
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or("playlist not found")?;
    if items.is_empty() {
        return Ok(pl.clone());
    }
    let stream_paths: HashSet<String> = items
        .iter()
        .map(|(_, video_id)| format!("{CATALOGUE_PREFIX}{video_id}"))
        .collect();
    let removed: Vec<String> = pl
        .paths
        .iter()
        .filter(|p| stream_paths.contains(*p))
        .cloned()
        .collect();
    pl.paths.retain(|p| !stream_paths.contains(p));
    let video_ids: HashSet<&str> = items.iter().map(|(_, vid)| vid.as_str()).collect();
    pl.streams.retain(|t| !video_ids.contains(t.id.as_str()));
    let mut existing: HashSet<String> = pl.paths.iter().map(|p| util::norm_path_key(p)).collect();
    let mut added: Vec<String> = Vec::new();
    for (path, _) in items {
        if existing.insert(util::norm_path_key(path)) {
            pl.paths.push(path.clone());
            added.push(path.clone());
        }
    }
    record_marks(pl, &added, &removed);
    touch(pl);
    let out = pl.clone();
    write_store(user_data_dir, &store)?;
    Ok(out)
}

pub fn add_stream_to_playlist(
    user_data_dir: &std::path::Path,
    id: &str,
    track: &CatalogueTrack,
    local_path: Option<&str>,
) -> Result<Playlist, String> {
    if !validate_id(id) {
        return Err("invalid playlist id".into());
    }
    let video_id = track.id.trim();
    if video_id.is_empty() {
        return Err("This track has no video id.".into());
    }
    let _lock = file_mutex().lock().map_err(|e| e.to_string())?;
    let mut store = read_store(user_data_dir);
    let pl = store
        .items
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or("playlist not found")?;
    let path = format!("{CATALOGUE_PREFIX}{video_id}");
    if let Some(local) = local_path {
        let local_key = util::norm_path_key(local);
        if pl.paths.iter().any(|p| util::norm_path_key(p) == local_key) {
            record_marks(pl, &[], std::slice::from_ref(&path));
            pl.paths.retain(|p| p != &path);
            pl.streams.retain(|t| t.id != video_id);
            touch(pl);
            let out = pl.clone();
            write_store(user_data_dir, &store)?;
            return Ok(out);
        }
    }
    if !pl.paths.contains(&path) {
        pl.paths.push(path.clone());
        record_marks(pl, &[path], &[]);
    }
    match pl.streams.iter_mut().find(|t| t.id == video_id) {
        Some(existing) => *existing = track.clone(),
        None => pl.streams.push(track.clone()),
    }
    touch(pl);
    let out = pl.clone();
    write_store(user_data_dir, &store)?;
    Ok(out)
}

pub fn add_streams_to_playlist(
    user_data_dir: &std::path::Path,
    id: &str,
    tracks: &[CatalogueTrack],
) -> Result<Playlist, String> {
    if !validate_id(id) {
        return Err("invalid playlist id".into());
    }
    let _lock = file_mutex().lock().map_err(|e| e.to_string())?;
    let mut store = read_store(user_data_dir);
    let pl = store
        .items
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or("playlist not found")?;
    let mut added: Vec<String> = Vec::new();
    let mut paths: HashSet<String> = pl.paths.iter().map(|p| util::norm_path_key(p)).collect();
    let mut stream_index: HashMap<String, usize> = pl
        .streams
        .iter()
        .enumerate()
        .map(|(i, t)| (t.id.clone(), i))
        .collect();
    for track in tracks {
        let video_id = track.id.trim();
        if video_id.is_empty() {
            continue;
        }
        let path = format!("{CATALOGUE_PREFIX}{video_id}");
        if paths.insert(util::norm_path_key(&path)) {
            pl.paths.push(path.clone());
            added.push(path);
        }
        if let Some(&index) = stream_index.get(video_id) {
            pl.streams[index] = track.clone();
        } else {
            stream_index.insert(video_id.to_string(), pl.streams.len());
            pl.streams.push(track.clone());
        }
    }
    record_marks(pl, &added, &[]);
    touch(pl);
    let out = pl.clone();
    write_store(user_data_dir, &store)?;
    Ok(out)
}

pub fn replace_playlist_contents(
    user_data_dir: &std::path::Path,
    id: &str,
    paths: &[String],
    streams: &[CatalogueTrack],
) -> Result<Playlist, String> {
    if !validate_id(id) {
        return Err("invalid playlist id".into());
    }
    let _lock = file_mutex().lock().map_err(|e| e.to_string())?;
    let mut store = read_store(user_data_dir);
    let pl = store
        .items
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or("playlist not found")?;
    let key = |p: &str| -> String {
        if p.starts_with(CATALOGUE_PREFIX) {
            p.to_string()
        } else {
            util::norm_path_key(p)
        }
    };
    let old_paths = pl.paths.clone();
    let old_keys: HashSet<String> = old_paths.iter().map(|p| key(p)).collect();
    let mut next_paths: Vec<String> = Vec::with_capacity(paths.len() + streams.len());
    let mut seen_paths = HashSet::new();
    for path in paths
        .iter()
        .cloned()
        .chain(streams.iter().filter_map(|track| {
            let id = track.id.trim();
            (!id.is_empty()).then(|| format!("{CATALOGUE_PREFIX}{id}"))
        }))
    {
        if !path.is_empty() && seen_paths.insert(key(&path)) {
            next_paths.push(path);
        }
    }
    let new_keys: HashSet<String> = next_paths.iter().map(|p| key(p)).collect();
    let added: Vec<String> = next_paths
        .iter()
        .filter(|p| !old_keys.contains(&key(p)))
        .cloned()
        .collect();
    let removed: Vec<String> = old_paths
        .iter()
        .filter(|p| !new_keys.contains(&key(p)))
        .cloned()
        .collect();
    let mut seen_streams = HashSet::new();
    pl.paths = next_paths;
    pl.streams = streams
        .iter()
        .filter(|track| {
            let id = track.id.trim();
            !id.is_empty() && seen_streams.insert(id.to_string())
        })
        .cloned()
        .collect();
    record_marks(pl, &added, &removed);
    touch(pl);
    let out = pl.clone();
    write_store(user_data_dir, &store)?;
    Ok(out)
}

pub fn remove_from_playlist(
    user_data_dir: &std::path::Path,
    id: &str,
    track_path: &str,
) -> Result<Playlist, String> {
    if !validate_id(id) {
        return Err("invalid playlist id".into());
    }
    let _lock = file_mutex().lock().map_err(|e| e.to_string())?;
    let mut store = read_store(user_data_dir);
    let pl = store
        .items
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or("playlist not found")?;
    let key = util::norm_path_key(track_path);
    pl.paths.retain(|p| util::norm_path_key(p) != key);
    if let Some(video_id) = track_path.strip_prefix(CATALOGUE_PREFIX) {
        pl.streams.retain(|t| t.id != video_id);
    }
    record_marks(pl, &[], &[track_path.to_string()]);
    touch(pl);
    let out = pl.clone();
    write_store(user_data_dir, &store)?;
    Ok(out)
}

pub fn move_in_playlist(
    user_data_dir: &std::path::Path,
    id: &str,
    from: usize,
    to: usize,
) -> Result<Playlist, String> {
    if !validate_id(id) {
        return Err("invalid playlist id".into());
    }
    let _lock = file_mutex().lock().map_err(|e| e.to_string())?;
    let mut store = read_store(user_data_dir);
    let pl = store
        .items
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or("playlist not found")?;
    if from >= pl.paths.len() {
        return Err("index out of bounds".into());
    }
    let item = pl.paths.remove(from);
    let clamped = to.min(pl.paths.len());
    pl.paths.insert(clamped, item);
    touch(pl);
    let out = pl.clone();
    write_store(user_data_dir, &store)?;
    Ok(out)
}
