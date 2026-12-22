mod browse;
mod genius;
mod local;
mod playback;
mod service;
pub mod stream;

use std::path::Path;
use std::sync::{Arc, OnceLock};

pub use service::CatalogueService;

const STREAM_CACHE_DIR: &str = "catalogue";
const CACHE_TAG: &str = "stream-cache";
const PREPARED_LIMIT: usize = 6;
const PREPARED_TTL: std::time::Duration = std::time::Duration::from_secs(180);

pub(super) fn sanitize_error(message: &str) -> String {
    let mut out = String::with_capacity(message.len());
    let mut rest = message;
    while let Some(start) = rest.find("http://").or_else(|| rest.find("https://")) {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        let end = tail
            .find(|c: char| c.is_whitespace() || c == ')' || c == ']')
            .unwrap_or(tail.len());
        rest = &tail[end..];
    }
    out.push_str(rest);
    let cleaned = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.len() > 200 {
        let mut cut = 197;
        while !cleaned.is_char_boundary(cut) {
            cut -= 1;
        }
        format!("{}...", &cleaned[..cut])
    } else {
        cleaned
    }
}

static SERVICE: OnceLock<Arc<CatalogueService>> = OnceLock::new();

pub fn init(user_data: &Path) -> Result<Arc<CatalogueService>, String> {
    if let Some(service) = SERVICE.get() {
        return Ok(service.clone());
    }
    let service = Arc::new(CatalogueService::new(user_data)?);
    let _ = SERVICE.set(service.clone());
    Ok(service)
}

pub fn clear_stream_cache() -> u64 {
    let Some(service) = get() else {
        return 0;
    };
    service.clear_cache()
}

pub fn get() -> Option<Arc<CatalogueService>> {
    SERVICE.get().cloned()
}

fn service() -> Result<Arc<CatalogueService>, String> {
    get().ok_or_else(|| "The catalogue is not ready yet.".to_string())
}

pub(crate) fn valid_video_id(video_id: &str) -> bool {
    !video_id.is_empty()
        && video_id.len() <= 64
        && video_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub(crate) use browse::try_resolve_yt_playlist;
pub use browse::{
    catalogue_add_to_playlist, catalogue_album, catalogue_artist, catalogue_cover,
    catalogue_download_tracks, catalogue_playlist, catalogue_playlist_page,
    catalogue_save_to_playlist, catalogue_search, catalogue_taste,
};
pub use playback::{
    catalogue_crossfade_stream, catalogue_discard_prebuffer, catalogue_prebuffer,
    catalogue_seek_stream, catalogue_stream, discard_prebuffered, fetch_to_cache, prepare_blocking,
    prepare_for_playback, take_prebuffered,
};
