use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::commands::types::{Playlist, PlaylistMeta};
use crate::services::common::util;

use super::covers::remove_playlist_covers;
use super::store::{read_store, write_store};
use super::{LIKED_PLAYLIST_ID, file_mutex, touch, validate_id};

pub fn list_playlists(user_data_dir: &std::path::Path) -> Vec<PlaylistMeta> {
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

pub fn reorder_playlists(user_data_dir: &std::path::Path, ids: &[String]) -> Result<(), String> {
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

pub fn get_playlist(user_data_dir: &std::path::Path, id: &str) -> Option<Playlist> {
    if !validate_id(id) {
        return None;
    }
    let _lock = file_mutex().lock().unwrap_or_else(|e| e.into_inner());
    read_store(user_data_dir)
        .items
        .into_iter()
        .find(|p| p.id == id)
}

pub fn upsert_playlist(user_data_dir: &std::path::Path, playlist: &Playlist) -> Result<(), String> {
    if !validate_id(&playlist.id) {
        return Err("invalid playlist id".into());
    }
    let _lock = file_mutex().lock().map_err(|e| e.to_string())?;
    let mut store = read_store(user_data_dir);
    if let Some(existing) = store.items.iter_mut().find(|p| p.id == playlist.id) {
        *existing = super::store::normalize_playlist(playlist.clone());
    } else {
        let normalized = super::store::normalize_playlist(playlist.clone());
        store.order.push(normalized.id.clone());
        store.items.push(normalized);
    }
    write_store(user_data_dir, &store)
}

pub fn get_reserved_playlist(user_data_dir: &std::path::Path, id: &str) -> Option<Playlist> {
    if id != LIKED_PLAYLIST_ID {
        return None;
    }
    let _lock = file_mutex().lock().unwrap_or_else(|e| e.into_inner());
    read_store(user_data_dir)
        .items
        .into_iter()
        .find(|p| p.id == id)
}

pub fn upsert_reserved_playlist(
    user_data_dir: &std::path::Path,
    playlist: &Playlist,
) -> Result<(), String> {
    if playlist.id != LIKED_PLAYLIST_ID {
        return Err("invalid reserved playlist id".into());
    }
    let _lock = file_mutex().lock().map_err(|e| e.to_string())?;
    let mut store = read_store(user_data_dir);
    if let Some(existing) = store.items.iter_mut().find(|p| p.id == playlist.id) {
        *existing = super::store::normalize_playlist(playlist.clone());
    } else {
        store
            .items
            .push(super::store::normalize_playlist(playlist.clone()));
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

pub fn create_playlist(user_data_dir: &std::path::Path, name: &str) -> Result<Playlist, String> {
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

pub fn rename_playlist(
    user_data_dir: &std::path::Path,
    id: &str,
    name: &str,
) -> Result<Playlist, String> {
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

pub(crate) fn delete_playlist_locked(
    user_data_dir: &std::path::Path,
    id: &str,
) -> Result<(), String> {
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

pub fn delete_playlist(user_data_dir: &std::path::Path, id: &str) -> Result<(), String> {
    if !validate_id(id) {
        return Err("invalid playlist id".into());
    }
    let _lock = file_mutex().lock().map_err(|e| e.to_string())?;
    delete_playlist_locked(user_data_dir, id)
}

pub fn find_playlist_by_name(user_data_dir: &std::path::Path, name: &str) -> Option<Playlist> {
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
