use std::fs;
use std::path::{Path, PathBuf};

use crate::services::common::util;

use super::store::{read_store, write_store};
use super::{file_mutex, touch, validate_id};

pub fn covers_dir(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join("covers")
}

fn cover_prefix(id: &str) -> String {
    format!("pl-{id}.")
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

pub fn set_playlist_cover(
    user_data_dir: &Path,
    id: &str,
    cover: Option<String>,
) -> Result<crate::commands::types::Playlist, String> {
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
) -> Result<crate::commands::types::Playlist, String> {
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
    let cover = dest.to_string_lossy().into_owned();
    let out = match set_playlist_cover(user_data_dir, id, Some(cover)) {
        Ok(out) => out,
        Err(e) => {
            let _ = fs::remove_file(&dest);
            return Err(e);
        }
    };
    let prefix = format!("pl-{id}.");
    if let Ok(entries) = fs::read_dir(&covers) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with(&prefix) && name != filename {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    Ok(out)
}

pub fn validate_cover_ext(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "jpg" | "jpeg" | "png" | "webp"
    )
}
