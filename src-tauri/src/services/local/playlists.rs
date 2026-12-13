use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::commands::types::{CatalogueTrack, Playlist, PlaylistMark, PlaylistMeta};
use crate::services::common::util;

crate::declare_file_mutex!();

pub const LIKED_PLAYLIST_ID: &str = "liked";

const CATALOGUE_PREFIX: &str = "ytm:";
const STORE_FILE: &str = "playlists.json";
const STORE_VERSION: u32 = 1;

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlaylistsStore {
    version: u32,
    #[serde(default)]
    order: Vec<String>,
    #[serde(default)]
    items: Vec<Playlist>,
}

impl Default for PlaylistsStore {
    fn default() -> Self {
        Self {
            version: STORE_VERSION,
            order: Vec::new(),
            items: Vec::new(),
        }
    }
}

fn playlists_dir(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join("playlists")
}

fn store_path(user_data_dir: &Path) -> PathBuf {
    playlists_dir(user_data_dir).join(STORE_FILE)
}

fn legacy_order_file(dir: &Path) -> PathBuf {
    dir.join("order.json")
}

fn normalize_playlist(mut pl: Playlist) -> Playlist {
    if pl.name.trim().is_empty() {
        pl.name = "Untitled".into();
    }
    let mut seen_paths: HashSet<String> = HashSet::new();
    pl.paths
        .retain(|p| !p.is_empty() && seen_paths.insert(p.clone()));
    pl.streams
        .retain(|track| seen_paths.contains(&format!("{CATALOGUE_PREFIX}{}", track.id)));
    let now = util::now_ms();
    if pl.created_at == 0 {
        pl.created_at = now;
    }
    if pl.updated_at == 0 {
        pl.updated_at = pl.created_at;
    }
    if pl.cover.as_deref().is_some_and(|c| !Path::new(c).is_file()) {
        pl.cover = None;
    }
    pl
}

fn read_store(user_data_dir: &Path) -> PlaylistsStore {
    let mut store =
        util::read_json::<PlaylistsStore>(&store_path(user_data_dir)).unwrap_or_default();
    if store.version == 0 {
        store.version = STORE_VERSION;
    }
    let mut seen = HashSet::new();
    store.items = store
        .items
        .into_iter()
        .filter(|pl| {
            (pl.id == LIKED_PLAYLIST_ID || validate_id(&pl.id)) && seen.insert(pl.id.clone())
        })
        .map(normalize_playlist)
        .collect();
    let known: HashSet<String> = store.items.iter().map(|p| p.id.clone()).collect();
    store.order.retain(|id| known.contains(id));
    for pl in &store.items {
        if pl.id != LIKED_PLAYLIST_ID && !store.order.iter().any(|id| id == &pl.id) {
            store.order.push(pl.id.clone());
        }
    }
    store
}

fn write_store(user_data_dir: &Path, store: &PlaylistsStore) -> Result<(), String> {
    util::write_json(&store_path(user_data_dir), store)
}

fn read_legacy_store(dir: &Path) -> Option<PlaylistsStore> {
    if !dir.is_dir() {
        return None;
    }
    let mut names: Vec<String> = Vec::new();
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        if let Some(name) = entry.file_name().to_str()
            && name.ends_with(".json")
            && name != STORE_FILE
            && name != "order.json"
            && name != "order.json.meta"
        {
            names.push(name.to_string());
        }
    }
    if names.is_empty() && !legacy_order_file(dir).is_file() {
        return None;
    }
    names.sort();
    let mut items = Vec::new();
    for name in names {
        let id = &name[..name.len() - 5];
        if id != LIKED_PLAYLIST_ID && !validate_id(id) {
            continue;
        }
        if let Some(pl) = util::read_json::<Playlist>(&dir.join(&name))
            && pl.id == id
        {
            items.push(normalize_playlist(pl));
        }
    }
    let order = util::read_json::<Vec<String>>(&legacy_order_file(dir)).unwrap_or_default();
    let mut store = PlaylistsStore {
        version: STORE_VERSION,
        order,
        items,
    };
    // normalize order against items
    let known: HashSet<String> = store.items.iter().map(|p| p.id.clone()).collect();
    store
        .order
        .retain(|id| known.contains(id) && id != LIKED_PLAYLIST_ID);
    for pl in &store.items {
        if pl.id != LIKED_PLAYLIST_ID && !store.order.iter().any(|id| id == &pl.id) {
            store.order.push(pl.id.clone());
        }
    }
    Some(store)
}

pub fn migrate_legacy_playlists(user_data_dir: &Path, output_dir: &Path) {
    let new_dir = playlists_dir(user_data_dir);
    let new_store = store_path(user_data_dir);
    if new_store.exists() {
        return;
    }
    // If old per-file data exists in the new dir (pre-consolidation), consolidate in place.
    if new_dir.is_dir()
        && let Some(store) = read_legacy_store(&new_dir)
        && (!store.items.is_empty() || !store.order.is_empty())
    {
        if write_store(user_data_dir, &store).is_ok() {
            let _ = fs::remove_file(new_dir.join("order.json"));
            let _ = fs::remove_file(new_dir.join("order.json.meta"));
            for pl in &store.items {
                let _ = fs::remove_file(new_dir.join(format!("{}.json", pl.id)));
            }
        }
        return;
    }

    let old_dir = output_dir.join("playlists");
    if let Some(store) = read_legacy_store(&old_dir) {
        let _ = fs::create_dir_all(&new_dir);
        if write_store(user_data_dir, &store).is_ok() {
            // keep legacy folder untouched (non-destructive)
        }
    }
}

pub fn covers_dir(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join("covers")
}

fn cover_prefix(id: &str) -> String {
    format!("pl-{id}.")
}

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

pub fn remove_playlist_covers(user_data_dir: &Path, id: &str) {
    if !validate_id(id) {
        return;
    }
    let prefix = cover_prefix(id);
    let Ok(entries) = fs::read_dir(covers_dir(user_data_dir)) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn cover_path_allowed(cover: &str, user_data_dir: &Path, id: &str) -> bool {
    let canon = match PathBuf::from(cover).canonicalize() {
        Ok(p) => p,
        Err(_) => return false,
    };
    let covers = covers_dir(user_data_dir);
    let Ok(covers) = covers.canonicalize() else {
        return false;
    };
    if !canon.starts_with(&covers) {
        return false;
    }
    let name = canon
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    name.starts_with(&format!("pl-{id}."))
}

pub fn validate_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id != "order"
        && id != LIKED_PLAYLIST_ID
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn touch(pl: &mut Playlist) {
    pl.updated_at = util::now_ms();
}

pub fn list_playlists(user_data_dir: &Path) -> Vec<PlaylistMeta> {
    let _lock = file_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let store = read_store(user_data_dir);
    let mut out: Vec<PlaylistMeta> = store
        .items
        .iter()
        .filter(|pl| pl.id != LIKED_PLAYLIST_ID)
        .map(|pl| PlaylistMeta {
            id: pl.id.clone(),
            name: pl.name.clone(),
            track_count: pl.paths.len() as i64,
            created_at: pl.created_at,
            updated_at: pl.updated_at,
        })
        .collect();
    let rank: HashMap<&str, usize> = store
        .order
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i))
        .collect();
    out.sort_by(|a, b| {
        let ra = rank.get(a.id.as_str()).copied().unwrap_or(usize::MAX);
        let rb = rank.get(b.id.as_str()).copied().unwrap_or(usize::MAX);
        ra.cmp(&rb).then_with(|| a.name.cmp(&b.name))
    });
    out
}

pub fn reorder_playlists(user_data_dir: &Path, ids: &[String]) -> Result<(), String> {
    let _lock = file_mutex().lock().map_err(|e| e.to_string())?;
    let mut seen = HashSet::new();
    let mut clean: Vec<String> = Vec::with_capacity(ids.len());
    for id in ids {
        if !validate_id(id) {
            return Err("invalid playlist id".into());
        }
        if seen.insert(id.clone()) {
            clean.push(id.clone());
        }
    }
    let mut store = read_store(user_data_dir);
    store.order = clean;
    // keep any known ids not mentioned at the end (stable)
    let known: Vec<String> = store.items.iter().map(|p| p.id.clone()).collect();
    for id in known {
        if !store.order.iter().any(|x| x == &id) {
            store.order.push(id);
        }
    }
    write_store(user_data_dir, &store)
}

pub fn get_playlist(user_data_dir: &Path, id: &str) -> Option<Playlist> {
    if !validate_id(id) {
        return None;
    }
    let _lock = file_mutex().lock().unwrap_or_else(|e| e.into_inner());
    read_store(user_data_dir)
        .items
        .into_iter()
        .find(|p| p.id == id)
}

pub fn upsert_playlist(user_data_dir: &Path, playlist: &Playlist) -> Result<(), String> {
    if !validate_id(&playlist.id) {
        return Err("invalid playlist id".into());
    }
    let _lock = file_mutex().lock().map_err(|e| e.to_string())?;
    let mut store = read_store(user_data_dir);
    if let Some(existing) = store.items.iter_mut().find(|p| p.id == playlist.id) {
        *existing = normalize_playlist(playlist.clone());
    } else {
        store.items.push(normalize_playlist(playlist.clone()));
        store.order.push(playlist.id.clone());
    }
    write_store(user_data_dir, &store)
}

pub fn get_reserved_playlist(user_data_dir: &Path, id: &str) -> Option<Playlist> {
    if id != LIKED_PLAYLIST_ID {
        return None;
    }
    let _lock = file_mutex().lock().unwrap_or_else(|e| e.into_inner());
    read_store(user_data_dir)
        .items
        .into_iter()
        .find(|p| p.id == id)
}

pub fn upsert_reserved_playlist(user_data_dir: &Path, playlist: &Playlist) -> Result<(), String> {
    if playlist.id != LIKED_PLAYLIST_ID {
        return Err("invalid reserved playlist id".into());
    }
    let _lock = file_mutex().lock().map_err(|e| e.to_string())?;
    let mut store = read_store(user_data_dir);
    if let Some(existing) = store.items.iter_mut().find(|p| p.id == playlist.id) {
        *existing = normalize_playlist(playlist.clone());
    } else {
        store.items.push(normalize_playlist(playlist.clone()));
    }
    write_store(user_data_dir, &store)
}

fn to_base36(mut num: u64) -> String {
    const CHARS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if num == 0 {
        return "0".into();
    }
    let mut result = Vec::new();
    while num > 0 {
        result.push(CHARS[(num % 36) as usize] as char);
        num /= 36;
    }
    result.iter().rev().collect()
}

fn random_hex_8() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let nanos = now.as_nanos() as u64;
    let secs = now.as_secs();
    let pid = std::process::id();
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u64(nanos);
    hasher.write_u64(secs);
    hasher.write_u32(pid);
    let mixed = hasher.finish();
    format!("{:08x}", (mixed >> 16) as u32)
}

pub fn create_playlist(user_data_dir: &Path, name: &str) -> Result<Playlist, String> {
    let _lock = file_mutex().lock().map_err(|e| e.to_string())?;
    let mut store = read_store(user_data_dir);
    let name = if name.trim().is_empty() {
        "Untitled".to_string()
    } else {
        name.trim().to_string()
    };
    if store
        .items
        .iter()
        .any(|p| p.id != LIKED_PLAYLIST_ID && p.name.trim().eq_ignore_ascii_case(&name))
    {
        return Err("playlist name already exists".into());
    }
    let now = util::now_ms();
    let mut id = String::new();
    for _ in 0..16 {
        let candidate = format!("pl-{}-{}", to_base36((now / 1000) as u64), random_hex_8());
        if !store.items.iter().any(|p| p.id == candidate) {
            id = candidate;
            break;
        }
    }
    if id.is_empty() {
        return Err("could not generate a unique playlist id".into());
    }
    let pl = Playlist {
        id: id.clone(),
        name,
        paths: Vec::new(),
        streams: Vec::new(),
        cover: None,
        created_at: now,
        updated_at: now,
        adds: Vec::new(),
        removals: Vec::new(),
    };
    store.items.push(pl.clone());
    store.order.push(id);
    write_store(user_data_dir, &store)?;
    Ok(pl)
}

pub fn rename_playlist(user_data_dir: &Path, id: &str, name: &str) -> Result<Playlist, String> {
    if !validate_id(id) {
        return Err("invalid playlist id".into());
    }
    let _lock = file_mutex().lock().map_err(|e| e.to_string())?;
    let mut store = read_store(user_data_dir);
    let new_name = if name.trim().is_empty() {
        return Err("playlist name is empty".into());
    } else {
        name.trim().to_string()
    };
    if store.items.iter().any(|p| {
        p.id != id && p.id != LIKED_PLAYLIST_ID && p.name.trim().eq_ignore_ascii_case(&new_name)
    }) {
        return Err("playlist name already exists".into());
    }
    let pl = store
        .items
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or("playlist not found")?;
    pl.name = new_name;
    touch(pl);
    let out = pl.clone();
    write_store(user_data_dir, &store)?;
    Ok(out)
}

pub(crate) fn delete_playlist_locked(user_data_dir: &Path, id: &str) -> Result<(), String> {
    let mut store = read_store(user_data_dir);
    let before = store.items.len();
    store.items.retain(|p| p.id != id);
    store.order.retain(|x| x != id);
    if store.items.len() != before || before == 0 {
        let _ = write_store(user_data_dir, &store);
    }
    remove_playlist_covers(user_data_dir, id);
    Ok(())
}

pub fn delete_playlist(user_data_dir: &Path, id: &str) -> Result<(), String> {
    if !validate_id(id) {
        return Err("invalid playlist id".into());
    }
    let _lock = file_mutex().lock().map_err(|e| e.to_string())?;
    delete_playlist_locked(user_data_dir, id)
}

pub fn remove_paths_from_all(user_data_dir: &Path, paths: &[String]) {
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

pub fn find_playlist_by_name(user_data_dir: &Path, name: &str) -> Option<Playlist> {
    let wanted = name.trim();
    if wanted.is_empty() {
        return None;
    }
    let _lock = file_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let store = read_store(user_data_dir);
    let mut items = store.items;
    items.sort_by(|a, b| a.id.cmp(&b.id));
    items
        .into_iter()
        .find(|pl| pl.id != LIKED_PLAYLIST_ID && pl.name.trim().eq_ignore_ascii_case(wanted))
}

pub fn add_to_playlist(
    user_data_dir: &Path,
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
    user_data_dir: &Path,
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
    user_data_dir: &Path,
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
    user_data_dir: &Path,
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
    user_data_dir: &Path,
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

pub fn remove_from_playlist(
    user_data_dir: &Path,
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
    user_data_dir: &Path,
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

pub fn set_playlist_cover(
    user_data_dir: &Path,
    id: &str,
    cover: Option<String>,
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
    if let Some(cover) = cover.as_ref()
        && !cover_path_allowed(cover, user_data_dir, id)
    {
        return Err("cover is not a file from the covers directory".into());
    }
    pl.cover = cover;
    touch(pl);
    let out = pl.clone();
    let clear = out.cover.is_none();
    write_store(user_data_dir, &store)?;
    if clear {
        remove_playlist_covers(user_data_dir, id);
    }
    Ok(out)
}

pub fn save_imported_cover(
    user_data_dir: &Path,
    id: &str,
    source: &Path,
) -> Result<Playlist, String> {
    if !validate_id(id) {
        return Err("invalid playlist id".into());
    }
    let ext = source
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if !validate_cover_ext(&ext) {
        return Err("cover is not a supported image".into());
    }
    let data = fs::read(source).map_err(|e| format!("could not read the cover: {e}"))?;
    if data.len() > 10 * 1024 * 1024 {
        return Err("cover image too large (max 10MB)".into());
    }
    if data.len() < 8 {
        return Err("cover image data too small".into());
    }
    let valid = match ext.as_str() {
        "png" => data[..8] == [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a],
        "jpg" | "jpeg" => data[..2] == [0xff, 0xd8],
        "webp" => data.len() >= 12 && data[..4] == *b"RIFF" && data[8..12] == *b"WEBP",
        _ => false,
    };
    if !valid {
        return Err("cover data does not match its extension".into());
    }
    let covers = covers_dir(user_data_dir);
    fs::create_dir_all(&covers).map_err(|e| e.to_string())?;
    let stamp = util::now_ms();
    let filename = format!("pl-{id}.{stamp}.{ext}");
    let dest = covers.join(&filename);
    fs::write(&dest, &data).map_err(|e| e.to_string())?;
    let prefix = format!("pl-{id}.");
    if let Ok(entries) = fs::read_dir(&covers) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with(&prefix) && name != filename {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    set_playlist_cover(user_data_dir, id, Some(dest.to_string_lossy().into_owned()))
}

pub fn validate_cover_ext(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "jpg" | "jpeg" | "png" | "webp"
    )
}
