use crate::commands::types::LibraryTrack;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

const AUDIO_EXTS: &[&str] = &["mp3", "m4a", "opus", "flac", "wav", "ogg", "aac"];

static SCAN_LOCK: once_cell::sync::Lazy<Mutex<()>> = once_cell::sync::Lazy::new(|| Mutex::new(()));

fn track_hash(path: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(crate::services::common::util::norm_path_key(path).as_bytes());
    hex::encode(hasher.finalize())
}

fn legacy_track_hash(path: &str, mtime_ms: u64) -> String {
    let mut hasher = Sha256::new();
    hasher.update(format!("{path}:{mtime_ms}").as_bytes());
    hex::encode(hasher.finalize())
}

fn codec_ext(codec: &str) -> &str {
    match codec {
        "png" => "png",
        "webp" => "webp",
        _ => "jpg",
    }
}

pub(crate) fn list_audio_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let canonical_dir = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let mut stack = vec![dir.to_path_buf()];
    let mut visited: std::collections::HashSet<std::path::PathBuf> =
        std::collections::HashSet::new();
    while let Some(current) = stack.pop() {
        let canonical = match fs::canonicalize(&current) {
            Ok(c) => c,
            Err(_) => continue,
        };

        if !canonical.starts_with(&canonical_dir) {
            continue;
        }

        if !visited.insert(canonical) {
            continue;
        }
        let entries = match fs::read_dir(&current) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if let Some(marker) = name_str.find(".overwrite-backup-") {
                let fresh = entry
                    .metadata()
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| std::time::SystemTime::now().duration_since(t).ok())
                    .is_some_and(|age| age < std::time::Duration::from_secs(300));
                if fresh {
                    continue;
                }
                let backup_suffix = &name_str[marker + ".overwrite-backup-".len()..];
                if backup_suffix.chars().all(|c| c.is_ascii_digit()) {
                    let base_name = &name_str[..marker];
                    let base = entry.path().with_file_name(base_name);
                    if base.exists() {
                        let _ = fs::remove_file(entry.path());
                    } else {
                        let _ = fs::rename(entry.path(), &base);
                    }
                    continue;
                }
            }
            if name_str.starts_with('.') {
                continue;
            }
            let full = entry.path();

            if full.is_symlink() {
                if let Ok(resolved) = fs::canonicalize(&full)
                    && resolved.starts_with(&canonical_dir)
                    && resolved.is_file()
                    && let Some(ext) = resolved.extension().and_then(|e| e.to_str())
                    && AUDIO_EXTS.contains(&ext.to_lowercase().as_str())
                {
                    out.push(full);
                }
                continue;
            }

            if full.is_file() {
                if let Some(ext) = full.extension().and_then(|e| e.to_str())
                    && AUDIO_EXTS.contains(&ext.to_lowercase().as_str())
                {
                    out.push(full);
                }
            } else if full.is_dir() {
                stack.push(full);
            }
        }
    }
    out
}

#[derive(Default, Clone)]
struct ProbeResult {
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    date: Option<String>,
    track: Option<String>,
    duration: Option<String>,
    pic_codec: Option<String>,
    lyrics: Option<String>,
}

fn probe_via_lofty(file: &Path) -> ProbeResult {
    use lofty::prelude::*;
    use lofty::probe::Probe;
    use lofty::tag::ItemKey;
    let tagged_file = match Probe::open(file).and_then(|p| p.read()) {
        Ok(tf) => tf,
        Err(_) => return ProbeResult::default(),
    };
    let tag = tagged_file
        .primary_tag()
        .or_else(|| tagged_file.first_tag());
    let mut result = ProbeResult::default();
    if let Some(t) = tag {
        result.title = t.title().map(|s| s.to_string());
        result.artist = t.artist().map(|s| s.to_string());
        if result.artist.is_none() {
            result.artist = t.get_string(ItemKey::AlbumArtist).map(|s| s.to_string());
        }
        result.album = t.album().map(|s| s.to_string());
        result.date = t
            .get_string(ItemKey::RecordingDate)
            .or_else(|| t.get_string(ItemKey::Year))
            .map(|s| s.to_string());
        result.track = t.track().map(|n| n.to_string());
        if result.track.is_none() {
            result.track = t.get_string(ItemKey::TrackNumber).map(|s| s.to_string());
        }
        let lyrics = t
            .get_string(ItemKey::Lyrics)
            .or_else(|| t.get_string(ItemKey::UnsyncLyrics))
            .map(|s| s.to_string())
            .filter(|s| !s.trim().is_empty());
        result.lyrics = lyrics;
    }
    let pic = tagged_file
        .tags()
        .iter()
        .find_map(|tag| tag.pictures().first());
    if let Some(pic) = pic {
        let mime = pic
            .mime_type()
            .map(|m| m.as_str().to_string())
            .unwrap_or_else(|| "image/jpeg".to_string());
        let codec = if mime.contains("png") {
            "png"
        } else if mime.contains("webp") {
            "webp"
        } else {
            "jpeg"
        };
        result.pic_codec = Some(codec.to_string());
    }
    let dur = tagged_file.properties().duration();
    if dur.as_secs_f64() > 0.0 {
        result.duration = Some(format!("{}", dur.as_secs_f64()));
    }
    result
}

fn extract_cover_to_cache(file: &Path, dest: &Path) -> bool {
    crate::services::media::audio::extract_cover(file, dest)
}

fn covers_search_dirs(user_data_dir: &Path) -> Vec<PathBuf> {
    crate::services::system::tools::user_data_search_roots(user_data_dir)
        .into_iter()
        .map(|dir| dir.join("covers"))
        .collect()
}

fn extract_or_cache_cover(
    file: &Path,
    hash: &str,
    pic_codec: Option<&str>,
    user_data_dir: &Path,
) -> Option<String> {
    let covers_dir = user_data_dir.join("covers");
    let cover_ext = pic_codec.map(codec_ext).unwrap_or("jpg");
    let filename = format!("{}.{}", hash, cover_ext);

    let cached = covers_search_dirs(user_data_dir)
        .into_iter()
        .map(|dir| dir.join(&filename))
        .find(|dest| dest.exists() && dest.metadata().map(|m| m.len() > 0).unwrap_or(false));

    if let Some(path) = cached {
        return Some(path.to_string_lossy().to_string());
    }

    pic_codec?;

    let dest = covers_dir.join(&filename);
    if extract_cover_to_cache(file, &dest) {
        let has_data = dest.metadata().map(|m| m.len() > 0).unwrap_or(false);
        if has_data {
            return Some(dest.to_string_lossy().to_string());
        }
        let _ = fs::remove_file(&dest);
    }

    None
}

fn find_cached_cover_file(user_data_dir: &Path, hash: &str) -> Option<String> {
    for dir in covers_search_dirs(user_data_dir) {
        for ext in ["jpg", "png", "webp"] {
            let dest = dir.join(format!("{hash}.{ext}"));
            if dest.is_file() && dest.metadata().map(|m| m.len() > 0).unwrap_or(false) {
                return Some(dest.to_string_lossy().to_string());
            }
        }
    }
    None
}

fn youtube_cover_url(source_url: &str) -> Option<String> {
    let raw = source_url.trim();
    let lower = raw.to_ascii_lowercase();
    let id = if lower.contains("youtu.be/") {
        raw.split("youtu.be/")
            .nth(1)?
            .split(['?', '#', '/'])
            .next()?
    } else if lower.contains("youtube.com/") {
        if let Some(v) = raw.split("v=").nth(1) {
            v.split(['&', '#', '?', '/']).next()?
        } else {
            let path = raw.split("youtube.com/").nth(1)?;
            let mut parts = path
                .split(['?', '#'])
                .next()?
                .split('/')
                .filter(|s| !s.is_empty());
            let first = parts.next()?;
            if matches!(first, "shorts" | "embed" | "v") {
                parts.next()?
            } else {
                return None;
            }
        }
    } else {
        return None;
    };
    let id = id.trim();
    if !id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        || !(6..=20).contains(&id.len())
    {
        return None;
    }
    Some(format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"))
}

fn fetch_missing_cover(
    track_id: &str,
    user_data_dir: &Path,
    cover_url: Option<&str>,
    source_url: Option<&str>,
) -> Option<String> {
    if let Some(existing) = find_cached_cover_file(user_data_dir, track_id) {
        return Some(existing);
    }
    let url = cover_url
        .filter(|u| u.starts_with("https://"))
        .map(str::to_string)
        .or_else(|| source_url.and_then(youtube_cover_url))?;
    let covers_dir = user_data_dir.join("covers");
    let _ = std::fs::create_dir_all(&covers_dir);
    let out = covers_dir.join(format!("{track_id}.jpg"));
    let bytes = tauri::async_runtime::block_on(async {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .ok()?;
        let resp = client
            .get(&url)
            .header(reqwest::header::USER_AGENT, "Mozilla/5.0")
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let bytes = resp.bytes().await.ok()?;
        (bytes.len() >= 1000).then_some(bytes)
    })?;
    std::fs::write(&out, &bytes).ok()?;
    Some(out.to_string_lossy().to_string())
}

pub fn remove_cached_cover(user_data_dir: &Path, track_id: Option<&str>, scan_path: &str) {
    let mtime_ms = file_meta(Path::new(scan_path)).0;
    let candidates = [
        track_id.map(str::to_string),
        Some(track_hash(scan_path)),
        (mtime_ms > 0).then(|| legacy_track_hash(scan_path, mtime_ms)),
    ];

    let mut ids: Vec<String> = Vec::new();
    for candidate in candidates {
        if let Some(id) = candidate
            && id.len() == 64
            && id.chars().all(|c| c.is_ascii_hexdigit())
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    }
    if ids.is_empty() {
        return;
    }

    for dir in covers_search_dirs(user_data_dir) {
        for id in &ids {
            for ext in ["jpg", "png", "webp"] {
                let path = dir.join(format!("{id}.{ext}"));
                if path.is_file() {
                    let _ = fs::remove_file(path);
                }
            }
        }
    }
}

fn epoch_ms(t: std::time::SystemTime) -> u64 {
    t.duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn file_meta(file: &Path) -> (u64, u64, u64) {
    match fs::metadata(file) {
        Ok(m) => (
            m.modified().map(epoch_ms).unwrap_or(0),
            m.created().map(epoch_ms).unwrap_or(0),
            m.len(),
        ),
        Err(_) => (0, 0, 0),
    }
}

fn resolve_added_at(hint: Option<u64>, created_ms: u64, mtime_ms: u64) -> u64 {
    hint.filter(|v| *v > 0)
        .or_else(|| (created_ms > 0).then_some(created_ms))
        .unwrap_or(mtime_ms)
}

fn fallback_track(
    file: &Path,
    added_at_hint: Option<u64>,
    source_url_hint: Option<String>,
    cover_url_hint: Option<String>,
) -> LibraryTrack {
    let (mtime_ms, created_ms, size) = file_meta(file);
    let added_at_ms = resolve_added_at(added_at_hint, created_ms, mtime_ms);

    let hash = track_hash(&file.to_string_lossy());

    let fallback_title = file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown")
        .to_string();

    let ext = file
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();

    LibraryTrack {
        id: hash,
        path: file.to_string_lossy().to_string(),
        title: fallback_title,
        artist: String::new(),
        album: String::new(),
        year: None,
        duration: 0.0,
        cover: None,
        track_number: None,
        lyrics: None,
        ext,
        mtime: Some(mtime_ms),
        size: Some(size),
        added_at: Some(added_at_ms),
        source_url: source_url_hint,
        cover_url: cover_url_hint,
    }
}

fn probe_file(
    file: &Path,
    user_data_dir: &Path,
    added_at_hint: Option<u64>,
    source_url_hint: Option<String>,
    cover_url_hint: Option<String>,
) -> LibraryTrack {
    let fallback = fallback_track(file, added_at_hint, source_url_hint, cover_url_hint);
    let fallback_title = fallback.title.clone();
    let hash = fallback.id.clone();
    let p = probe_via_lofty(file);

    if p.duration.is_none() && p.title.is_none() && p.artist.is_none() {
        let mut fallback = fallback;
        if fallback.cover.is_none() {
            fallback.cover = fetch_missing_cover(
                &hash,
                user_data_dir,
                fallback.cover_url.as_deref(),
                fallback.source_url.as_deref(),
            );
        }
        return fallback;
    }

    let cover =
        extract_or_cache_cover(file, &hash, p.pic_codec.as_deref(), user_data_dir).or_else(|| {
            fetch_missing_cover(
                &hash,
                user_data_dir,
                fallback.cover_url.as_deref(),
                fallback.source_url.as_deref(),
            )
        });

    let duration = p
        .duration
        .as_deref()
        .and_then(|s| s.parse::<f64>().ok())
        .map(|d| d.round().max(0.0))
        .unwrap_or(0.0);

    let year = p
        .date
        .as_deref()
        .and_then(|d| d.get(..4).and_then(|y| y.parse::<i64>().ok()));

    let track_number = p
        .track
        .as_deref()
        .and_then(|t| t.split('/').next().and_then(|n| n.parse::<i64>().ok()));

    LibraryTrack {
        id: hash,
        path: file.to_string_lossy().to_string(),
        title: p.title.unwrap_or(fallback_title),
        artist: p.artist.unwrap_or_default(),
        album: p.album.unwrap_or_default(),
        year,
        duration,
        cover,
        track_number,
        lyrics: p.lyrics,
        ext: fallback.ext,
        mtime: fallback.mtime,
        size: fallback.size,
        added_at: fallback.added_at,
        source_url: fallback.source_url,
        cover_url: fallback.cover_url,
    }
}

fn cache_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join("library-cache.json")
}

#[allow(clippy::type_complexity)]
static LIB_CACHE: OnceLock<Mutex<Option<(std::time::SystemTime, Vec<LibraryTrack>)>>> =
    OnceLock::new();
fn lib_cache() -> &'static Mutex<Option<(std::time::SystemTime, Vec<LibraryTrack>)>> {
    LIB_CACHE.get_or_init(|| Mutex::new(None))
}

fn source_map_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join("library_sources.json")
}

pub fn load_source_map(user_data_dir: &Path) -> HashMap<String, String> {
    let path = source_map_path(user_data_dir);
    let Ok(data) = fs::read_to_string(path) else {
        return HashMap::new();
    };
    serde_json::from_str(&data).unwrap_or_default()
}

fn cover_url_map_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join("library_cover_urls.json")
}

pub fn load_cover_url_map(user_data_dir: &Path) -> HashMap<String, String> {
    let path = cover_url_map_path(user_data_dir);
    let Ok(data) = fs::read_to_string(path) else {
        return HashMap::new();
    };
    serde_json::from_str(&data).unwrap_or_default()
}

static SOURCE_MAP_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

pub fn record_source_url(user_data_dir: &Path, track_path: &Path, source_url: &str) {
    if source_url.trim().is_empty() {
        return;
    }
    let lock = SOURCE_MAP_LOCK.get_or_init(|| Mutex::new(()));
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    let mut map = load_source_map(user_data_dir);
    map.insert(
        track_path.to_string_lossy().to_string(),
        source_url.to_string(),
    );
    let path = source_map_path(user_data_dir);
    let _ = crate::services::common::util::write_json_compact(&path, &map);
}

pub fn record_cover_url(user_data_dir: &Path, track_path: &Path, cover_url: &str) {
    if cover_url.trim().is_empty() {
        return;
    }
    let lock = SOURCE_MAP_LOCK.get_or_init(|| Mutex::new(()));
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    let mut map = load_cover_url_map(user_data_dir);
    map.insert(
        track_path.to_string_lossy().to_string(),
        cover_url.to_string(),
    );
    let path = cover_url_map_path(user_data_dir);
    let _ = crate::services::common::util::write_json_compact(&path, &map);
}

pub fn load_cache(user_data_dir: &Path) -> Option<Vec<LibraryTrack>> {
    let path = cache_path(user_data_dir);
    let mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
    if let Ok(g) = lib_cache().lock()
        && let Some((mt, tracks)) = g.as_ref()
        && mtime.is_some()
        && Some(*mt) == mtime
    {
        return Some(tracks.clone());
    }
    let data = fs::read_to_string(&path).ok()?;
    let tracks: Vec<LibraryTrack> = serde_json::from_str(&data).ok()?;
    if let (Some(mt), Ok(mut g)) = (mtime, lib_cache().lock()) {
        *g = Some((mt, tracks.clone()));
    }
    Some(tracks)
}

fn save_cache(user_data_dir: &Path, tracks: &[LibraryTrack]) {
    let path = cache_path(user_data_dir);
    let _ = crate::services::common::util::write_json_compact(&path, &tracks);
    if let (Ok(mt), Ok(mut g)) = (
        fs::metadata(&path).and_then(|m| m.modified()),
        lib_cache().lock(),
    ) {
        *g = Some((mt, tracks.to_vec()));
    }
}

pub fn scan_library(output_dir: &Path, user_data_dir: &Path) -> Vec<LibraryTrack> {
    scan_library_incremental(output_dir, user_data_dir, None).0
}

pub fn scan_cached_library(output_dir: &Path, user_data_dir: &Path) -> (Vec<LibraryTrack>, bool) {
    let _scan_guard = SCAN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let existing = load_cache(user_data_dir);
    scan_library_incremental_unlocked(output_dir, user_data_dir, existing.as_deref())
}

fn scan_library_incremental(
    output_dir: &Path,
    user_data_dir: &Path,
    existing: Option<&[LibraryTrack]>,
) -> (Vec<LibraryTrack>, bool) {
    let _scan_guard = SCAN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    scan_library_incremental_unlocked(output_dir, user_data_dir, existing)
}

fn scan_library_incremental_unlocked(
    output_dir: &Path,
    user_data_dir: &Path,
    existing: Option<&[LibraryTrack]>,
) -> (Vec<LibraryTrack>, bool) {
    let covers_dir = user_data_dir.join("covers");
    fs::create_dir_all(&covers_dir).ok();

    if !output_dir.exists() {
        return (vec![], existing.is_none_or(|e| !e.is_empty()));
    }

    let files = list_audio_files(output_dir);
    let source_map = load_source_map(user_data_dir);
    let cover_url_map = load_cover_url_map(user_data_dir);

    let existing_map: HashMap<&str, &LibraryTrack> = existing
        .unwrap_or_default()
        .iter()
        .map(|t| (t.path.as_str(), t))
        .collect();

    type ProbeEntry = (PathBuf, Option<u64>, Option<String>, Option<String>);
    let mut cached_tracks: Vec<LibraryTrack> = Vec::new();
    let mut files_to_probe: Vec<ProbeEntry> = Vec::new();

    for file in &files {
        let path_str = file.to_string_lossy().to_string();
        let cached = existing_map.get(path_str.as_str());

        if let Some(cached) = cached {
            let (current_mtime, current_created, current_size) = file_meta(file);

            let mtime_ok = cached.mtime == Some(current_mtime) && current_mtime > 0;
            let size_ok = cached.size.is_none() || cached.size == Some(current_size);
            if mtime_ok && size_ok {
                let mut track = (*cached).clone();
                if track.added_at.unwrap_or(0) == 0 {
                    track.added_at = Some(resolve_added_at(None, current_created, current_mtime));
                }
                if track.size.is_none() {
                    track.size = Some(current_size);
                }
                if track.source_url.is_none() {
                    track.source_url = source_map.get(&path_str).cloned();
                }
                if track.cover_url.is_none() {
                    track.cover_url = cover_url_map.get(&path_str).cloned();
                }
                match track.cover.as_deref() {
                    Some(cover) if !Path::new(cover).is_file() => {
                        track.cover = find_cached_cover_file(user_data_dir, &track.id);
                    }
                    None => {
                        track.cover = find_cached_cover_file(user_data_dir, &track.id);
                    }
                    _ => {}
                }
                if track.cover.is_none() {
                    track.cover = fetch_missing_cover(
                        &track.id,
                        user_data_dir,
                        track.cover_url.as_deref(),
                        track.source_url.as_deref(),
                    );
                }
                cached_tracks.push(track);
                continue;
            }
        }

        let added_at_hint = cached.and_then(|c| c.added_at);
        let source_url_hint = cached
            .and_then(|c| c.source_url.clone())
            .or_else(|| source_map.get(&path_str).cloned());
        let cover_url_hint = cached
            .and_then(|c| c.cover_url.clone())
            .or_else(|| cover_url_map.get(&path_str).cloned());
        files_to_probe.push((file.clone(), added_at_hint, source_url_hint, cover_url_hint));
    }

    let mut probed: Vec<LibraryTrack> = Vec::with_capacity(files_to_probe.len());
    let max_threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let batch_size = max_threads.max(1);

    for chunk in files_to_probe.chunks(batch_size) {
        std::thread::scope(|s| {
            let mut handles = Vec::with_capacity(chunk.len());
            for (file, added_at_hint, source_url_hint, cover_url_hint) in chunk {
                let ud = user_data_dir.to_path_buf();
                let f = file.clone();
                let hint = *added_at_hint;
                let source_url = source_url_hint.clone();
                let cover_url = cover_url_hint.clone();
                handles.push(s.spawn(move || probe_file(&f, &ud, hint, source_url, cover_url)));
            }
            for ((file, added_at_hint, source_url_hint, cover_url_hint), handle) in
                chunk.iter().zip(handles)
            {
                match handle.join() {
                    Ok(track) => probed.push(track),
                    Err(_) => {
                        log::error!(
                            "[Vynl library] metadata probe panicked for {}",
                            file.display()
                        );
                        probed.push(fallback_track(
                            file,
                            *added_at_hint,
                            source_url_hint.clone(),
                            cover_url_hint.clone(),
                        ));
                    }
                }
            }
        });
    }

    let mut out = cached_tracks;
    out.extend(probed);

    let output_dir_str = output_dir.to_string_lossy().to_string();
    for track in &mut out {
        if track.album.is_empty() {
            let parent = Path::new(&track.path)
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            if parent != output_dir_str {
                track.album = Path::new(&track.path)
                    .parent()
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string();
            }
        }
    }

    out.sort_by_cached_key(|t| format!("{}{}", t.artist, t.title));

    let changed = existing.is_none_or(|e| e != out.as_slice());
    if changed {
        save_cache(user_data_dir, &out);
    }

    (out, changed)
}

static WATCHER: OnceLock<Mutex<Option<notify::RecommendedWatcher>>> = OnceLock::new();
fn watcher_slot() -> &'static Mutex<Option<notify::RecommendedWatcher>> {
    WATCHER.get_or_init(|| Mutex::new(None))
}
pub fn watcher_running() -> bool {
    watcher_slot()
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|_| true))
        .unwrap_or(false)
}

pub fn start_library_watcher(app: tauri::AppHandle, output_dir: PathBuf, user_data_dir: PathBuf) {
    let mut slot = match watcher_slot().lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    };
    if slot.is_some() {
        return;
    }

    let (tx, rx) = std::sync::mpsc::channel::<notify::Result<notify::Event>>();
    let mut watcher = match notify::recommended_watcher(move |res| {
        let _ = tx.send(res);
    }) {
        Ok(w) => w,
        Err(e) => {
            log::warn!("[Vynl library] watcher failed: {e}");
            return;
        }
    };
    if let Err(e) =
        notify::Watcher::watch(&mut watcher, &output_dir, notify::RecursiveMode::Recursive)
    {
        log::warn!("[Vynl library] watch path failed: {e}");
        return;
    }
    *slot = Some(watcher);

    std::thread::spawn(move || {
        use tauri::Emitter;
        let mut last = std::time::Instant::now() - Duration::from_secs(10);
        while let Ok(ev) = rx.recv() {
            let Ok(ev) = ev else {
                continue;
            };
            if !ev.paths.iter().any(|p| {
                p.extension()
                    .and_then(|s| s.to_str())
                    .map(|e| AUDIO_EXTS.contains(&e.to_ascii_lowercase().as_str()))
                    .unwrap_or(true)
            }) {
                continue;
            }
            let throttle = Duration::from_secs(2);
            let since = last.elapsed();
            if since < throttle {
                std::thread::sleep(throttle - since);
            }
            std::thread::sleep(Duration::from_millis(800));
            while rx.try_recv().is_ok() {}
            last = std::time::Instant::now();
            let (result, changed) = scan_cached_library(&output_dir, &user_data_dir);
            if changed {
                let _ = app.emit("library-updated", &result);
            }
        }
    });
}
