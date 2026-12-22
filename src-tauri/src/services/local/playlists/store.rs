use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::commands::types::Playlist;
use crate::services::common::util;

use super::{CATALOGUE_PREFIX, LIKED_PLAYLIST_ID, validate_id};

const STORE_FILE: &str = "playlists.json";
const STORE_VERSION: u32 = 1;

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PlaylistsStore {
    version: u32,
    #[serde(default)]
    pub(super) order: Vec<String>,
    #[serde(default)]
    pub(super) items: Vec<Playlist>,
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

pub(super) fn playlists_dir(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join("playlists")
}

fn store_path(user_data_dir: &Path) -> PathBuf {
    playlists_dir(user_data_dir).join(STORE_FILE)
}

fn legacy_order_file(dir: &Path) -> PathBuf {
    dir.join("order.json")
}

pub(super) fn normalize_playlist(mut pl: Playlist) -> Playlist {
    if pl.name.trim().is_empty() {
        pl.name = "Untitled".into();
    }
    let mut seen_paths: HashSet<String> = HashSet::new();
    pl.paths.retain(|p| {
        let key = if p.starts_with(CATALOGUE_PREFIX) {
            p.clone()
        } else {
            util::norm_path_key(p)
        };
        !p.is_empty() && seen_paths.insert(key)
    });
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

pub(super) fn read_store(user_data_dir: &Path) -> PlaylistsStore {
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

pub(super) fn write_store(user_data_dir: &Path, store: &PlaylistsStore) -> Result<(), String> {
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
