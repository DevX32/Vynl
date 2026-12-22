use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, RwLock};

use crate::commands::types::LibraryTrack;
use crate::services::mobile_sync::load_library_tracks;

pub struct AppStateInner {
    pub user_data: PathBuf,
    pub output_root: RwLock<PathBuf>,
    pub pin: Mutex<String>,
    pub token: Mutex<String>,
    pub attempts: Mutex<HashMap<String, Attempt>>,
    pub global_pair_failures: Mutex<(u64, u32)>,
    pub tracks: RwLock<Option<Arc<TrackSnapshot>>>,
    pub tracks_load: Mutex<()>,
    pub manifest: RwLock<Option<Arc<ManifestSnapshot>>>,
    pub manifest_load: Mutex<()>,
    pub next_generation: AtomicU64,
}

#[derive(Clone, Copy)]
pub struct Attempt {
    pub failures: u32,
    pub locked_until: Option<u64>,
    pub lockouts: u32,
}

pub(crate) type SharedState = Arc<AppStateInner>;

pub(super) const MAX_PAIR_FAILURES: u32 = 5;
pub(super) const LOCKOUT_SECS: u64 = 30;
pub(super) const LOCKOUT_MAX_SECS: u64 = 900;
pub(super) const MAX_PAIR_FAILURES_GLOBAL: u32 = 60;
pub(super) const MAX_ATTEMPT_ENTRIES: usize = 1000;
const SNAPSHOT_TTL: Duration = Duration::from_secs(10);
pub(super) const CATALOGUE_PATH_PREFIX: &str = "ytm:";

pub struct TrackSnapshot {
    tracks: Arc<Vec<LibraryTrack>>,
    by_id: HashMap<String, usize>,
    generation: u64,
    loaded_at: Instant,
}

impl TrackSnapshot {
    fn build(tracks: Vec<LibraryTrack>, generation: u64) -> Self {
        let by_id = tracks
            .iter()
            .enumerate()
            .map(|(i, t)| (t.id.clone(), i))
            .collect();
        Self {
            tracks: Arc::new(tracks),
            by_id,
            generation,
            loaded_at: Instant::now(),
        }
    }

    fn is_fresh(&self) -> bool {
        self.loaded_at.elapsed() < SNAPSHOT_TTL
    }

    pub(super) fn get(&self, id: &str) -> Option<&LibraryTrack> {
        self.by_id.get(id).and_then(|i| self.tracks.get(*i))
    }

    pub(super) fn tracks(&self) -> &Arc<Vec<LibraryTrack>> {
        &self.tracks
    }
}

pub(super) async fn track_snapshot(state: &SharedState) -> Arc<TrackSnapshot> {
    {
        let cached = state.tracks.read().await;
        if let Some(snap) = cached.as_ref()
            && snap.is_fresh()
        {
            return Arc::clone(snap);
        }
    }

    let _load = state.tracks_load.lock().await;
    {
        let cached = state.tracks.read().await;
        if let Some(snap) = cached.as_ref()
            && snap.is_fresh()
        {
            return Arc::clone(snap);
        }
    }

    let user_data = state.user_data.clone();
    let generation = state.next_generation.fetch_add(1, Ordering::Relaxed) + 1;
    let snap = tokio::task::spawn_blocking(move || {
        TrackSnapshot::build(load_library_tracks(&user_data), generation)
    })
    .await
    .unwrap_or_else(|_| TrackSnapshot::build(Vec::new(), generation));

    let snap = Arc::new(snap);
    *state.tracks.write().await = Some(Arc::clone(&snap));
    snap
}

pub(super) async fn cached_manifest(state: &SharedState) -> Arc<Vec<MobileSyncManifestEntry>> {
    let snap = track_snapshot(state).await;

    {
        let cached = state.manifest.read().await;
        if let Some(entries) = cached.as_ref()
            && entries.generation == snap.generation
        {
            return Arc::clone(&entries.entries);
        }
    }

    let _load = state.manifest_load.lock().await;
    {
        let cached = state.manifest.read().await;
        if let Some(entries) = cached.as_ref()
            && entries.generation == snap.generation
        {
            return Arc::clone(&entries.entries);
        }
    }

    let tracks = Arc::clone(&snap.tracks);
    let generation = snap.generation;
    let entries = tokio::task::spawn_blocking(move || build_manifest(&tracks))
        .await
        .unwrap_or_default();

    let entries = Arc::new(ManifestSnapshot {
        entries: Arc::new(entries),
        generation,
    });
    *state.manifest.write().await = Some(Arc::clone(&entries));
    Arc::clone(&entries.entries)
}

pub struct ManifestSnapshot {
    entries: Arc<Vec<MobileSyncManifestEntry>>,
    generation: u64,
}

fn build_manifest(tracks: &[LibraryTrack]) -> Vec<MobileSyncManifestEntry> {
    let mut out = Vec::with_capacity(tracks.len());
    for t in tracks {
        let size = std::fs::metadata(&t.path).map(|m| m.len()).unwrap_or(0);
        out.push(MobileSyncManifestEntry {
            id: t.id.clone(),
            mtime: t.mtime,
            size,
            has_cover: t.cover.as_ref().is_some_and(|c| Path::new(c).is_file()),
            ext: t.ext.clone(),
        });
    }
    out
}

pub(super) fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(super) fn secret_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileCatalogTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub year: Option<i64>,
    pub duration: f64,
    pub track_number: Option<i64>,
    pub lyrics: Option<String>,
    pub ext: String,
    pub mtime: Option<u64>,
    pub has_cover: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileStreamedTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration: Option<f64>,
    pub cover: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobilePlaylistDto {
    pub id: String,
    pub name: String,
    pub track_ids: Vec<String>,
    pub streamed: Vec<MobileStreamedTrack>,
    pub has_cover: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileLyrics {
    pub kind: String,
    pub text: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileSyncManifestEntry {
    pub id: String,
    pub mtime: Option<u64>,
    pub size: u64,
    pub has_cover: bool,
    pub ext: String,
}

#[derive(Deserialize)]
pub(super) struct PairBody {
    pub pin: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PairResponse {
    pub token: String,
    pub port: u16,
}

pub(super) fn to_catalog(track: &LibraryTrack) -> MobileCatalogTrack {
    MobileCatalogTrack {
        id: track.id.clone(),
        title: track.title.clone(),
        artist: track.artist.clone(),
        album: track.album.clone(),
        year: track.year,
        duration: track.duration,
        track_number: track.track_number,
        lyrics: track.lyrics.clone(),
        ext: track.ext.clone(),
        mtime: track.mtime,
        has_cover: track.cover.as_ref().is_some_and(|c| Path::new(c).is_file()),
    }
}

pub(super) fn lan_path_key(path: &str) -> String {
    let stripped = path.trim_start_matches(r"\\?\");
    if cfg!(windows) {
        stripped.replace('/', "\\").to_lowercase()
    } else {
        stripped.replace('\\', "/")
    }
}

pub(super) fn path_to_id_map(tracks: &[LibraryTrack]) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for t in tracks {
        map.insert(lan_path_key(&t.path), t.id.clone());
    }
    map
}

pub(super) fn streamed_entries(
    playlist: &crate::commands::types::Playlist,
) -> Vec<MobileStreamedTrack> {
    let mut out = Vec::new();
    for path in &playlist.paths {
        let Some(video_id) = path.strip_prefix(CATALOGUE_PATH_PREFIX) else {
            continue;
        };
        let Some(track) = playlist.streams.iter().find(|t| t.id == video_id) else {
            continue;
        };
        out.push(MobileStreamedTrack {
            id: track.id.clone(),
            title: track.title.clone(),
            artist: track.artist.clone(),
            album: track.album.as_ref().map(|a| a.name.clone()),
            duration: track.duration,
            cover: track.cover.clone(),
        });
    }
    out
}

pub(super) async fn path_in_output(state: &SharedState, path: &Path) -> bool {
    let output = state.output_root.read().await.clone();
    if output.as_os_str().is_empty() {
        return false;
    }
    match path.canonicalize() {
        Ok(canon) => canon.starts_with(&output),
        Err(_) => false,
    }
}

pub(super) fn cover_in_covers_dirs(user_data: &Path, path: &Path) -> bool {
    let canon = match path.canonicalize() {
        Ok(p) => p,
        Err(_) => return false,
    };
    let roots = [
        user_data.join("covers"),
        user_data.join("catalogue").join("covers"),
    ];
    roots.iter().any(|root| match root.canonicalize() {
        Ok(r) => canon.starts_with(&r),
        Err(_) => canon.starts_with(root),
    })
}

pub(super) fn embedded_lyrics_kind(text: &str) -> Option<&'static str> {
    use crate::commands::types::LyricsKind;
    match crate::services::local::lyrics::lyrics_kind(text) {
        LyricsKind::Ttml => Some("ttml"),
        LyricsKind::Lrc => Some("lrc"),
        LyricsKind::Txt => None,
    }
}

pub(super) fn result_lyrics_kind(
    kind: &crate::commands::types::LyricsKind,
) -> Option<&'static str> {
    use crate::commands::types::LyricsKind;
    match kind {
        LyricsKind::Ttml => Some("ttml"),
        LyricsKind::Lrc => Some("lrc"),
        LyricsKind::Txt => None,
    }
}
