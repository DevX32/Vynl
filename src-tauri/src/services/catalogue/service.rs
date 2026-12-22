use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::future::{FutureExt, Shared};
use tauri::AppHandle;
use vynlmusic::YtMusic;

use crate::catalogue::CatalogueClient;
use crate::commands::types::*;

use super::stream::{self, PreparedStream, StreamCache, UrlResolver};
use super::{CACHE_TAG, PREPARED_LIMIT, PREPARED_TTL, STREAM_CACHE_DIR};

type RuntimeHolder = Arc<tokio::runtime::Runtime>;

type SharedPrepare =
    Shared<futures_util::future::BoxFuture<'static, Result<PreparedStream, Arc<String>>>>;

pub struct CatalogueService {
    client: CatalogueClient,
    pub(super) resolver: Arc<UrlResolver>,
    pub(super) cache: Arc<StreamCache>,
    runtime: RuntimeHolder,
    prepared: Mutex<HashMap<String, PreparedEntry>>,
    inflight: Mutex<HashMap<String, SharedPrepare>>,
    seeks: Mutex<(u64, u64)>,
}

struct PreparedEntry {
    stream: PreparedStream,
    stored: Instant,
}

impl CatalogueService {
    pub(super) fn new(user_data: &Path) -> Result<Self, String> {
        let runtime = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .worker_threads(2)
                .thread_name("vynl-catalogue")
                .build()
                .map_err(|e| format!("could not start the catalogue runtime: {e}"))?,
        );
        let vynlmusic = Arc::new(YtMusic::anonymous());
        let client = CatalogueClient::with_client(vynlmusic.clone());
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| format!("could not build the catalogue client: {e}"))?;
        let cache_dir = user_data.join(STREAM_CACHE_DIR).join(CACHE_TAG);
        let cache = StreamCache::open(cache_dir.clone());
        let resolver = Arc::new(UrlResolver {
            vynlmusic: vynlmusic.clone(),
            runtime: runtime.clone(),
            http,
            data_dir: user_data.to_path_buf(),
            formats: Mutex::new(HashMap::new()),
        });

        Ok(Self {
            client,
            resolver,
            cache,
            runtime,
            prepared: Mutex::new(HashMap::new()),
            inflight: Mutex::new(HashMap::new()),
            seeks: Mutex::new((0, 0)),
        })
    }

    pub(super) fn note_seek(&self, generation: u64, request_id: u64) {
        let mut latest = self.seeks.lock().unwrap_or_else(|e| e.into_inner());
        if generation > latest.0 || (generation == latest.0 && request_id >= latest.1) {
            *latest = (generation, request_id);
        }
    }

    pub(super) fn seek_is_current(&self, generation: u64, request_id: u64) -> bool {
        let latest = self.seeks.lock().unwrap_or_else(|e| e.into_inner());
        latest.0 == generation && latest.1 == request_id
    }

    pub(super) async fn search(&self, query: &str) -> Result<CatalogueSearchResults, String> {
        self.client.search(query).await
    }

    pub(super) async fn album(&self, browse_id: &str) -> Result<CatalogueAlbumDetail, String> {
        self.client.album(browse_id).await
    }

    pub(super) async fn artist(&self, browse_id: &str) -> Result<CatalogueArtist, String> {
        let mut artist = self.client.artist(browse_id).await?;
        artist.description = super::genius::artist_bio(&artist.name).await;
        Ok(artist)
    }

    pub(super) async fn taste(&self, seeds: &[String]) -> Result<Vec<CatalogueTrack>, String> {
        self.client.taste(seeds).await
    }

    pub(super) async fn playlist(
        &self,
        playlist_id: &str,
    ) -> Result<CataloguePlaylistDetail, String> {
        self.client.playlist(playlist_id).await
    }

    pub(super) async fn playlist_page(&self, token: &str) -> Result<CataloguePlaylistPage, String> {
        self.client.playlist_page(token).await
    }

    pub(super) async fn prepare(
        &self,
        video_id: &str,
        start: f64,
        duration_hint: Option<f64>,
    ) -> Result<PreparedStream, String> {
        stream::prepare(&self.cache, &self.resolver, video_id, start, duration_hint).await
    }

    pub(super) fn inflight_for(&self, video_id: &str) -> Option<SharedPrepare> {
        let inflight = self.inflight.lock().unwrap_or_else(|e| e.into_inner());
        inflight.get(video_id).cloned()
    }

    pub(super) async fn prepare_shared(
        &self,
        video_id: &str,
        duration_hint: Option<f64>,
    ) -> Result<PreparedStream, String> {
        let key = video_id.to_string();
        let shared = {
            let mut inflight = self.inflight.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(existing) = inflight.get(&key) {
                existing.clone()
            } else {
                let cache = self.cache.clone();
                let resolver = self.resolver.clone();
                let vid = key.clone();
                let fut = async move {
                    stream::prepare(&cache, &resolver, &vid, 0.0, duration_hint)
                        .await
                        .map_err(Arc::new)
                }
                .boxed()
                .shared();
                inflight.insert(key.clone(), fut.clone());
                fut
            }
        };
        let result = shared.clone().await.map_err(|e| e.as_ref().clone());
        let mut inflight = self.inflight.lock().unwrap_or_else(|e| e.into_inner());
        if inflight
            .get(&key)
            .is_some_and(|s| Shared::ptr_eq(s, &shared))
        {
            inflight.remove(&key);
        }
        result
    }

    pub(super) fn prepare_blocking(
        &self,
        video_id: &str,
        start: f64,
        duration_hint: Option<f64>,
    ) -> Result<PreparedStream, String> {
        self.runtime
            .block_on(self.prepare(video_id, start, duration_hint))
    }

    pub(super) fn stash(&self, prepared: PreparedStream) {
        let mut map = self.prepared.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        map.retain(|_, entry| now.duration_since(entry.stored) < PREPARED_TTL);
        while map.len() >= PREPARED_LIMIT {
            let oldest = map
                .iter()
                .min_by_key(|(_, entry)| entry.stored)
                .map(|(id, _)| id.clone());
            let Some(id) = oldest else { break };
            map.remove(&id);
        }
        map.insert(
            prepared.video_id.clone(),
            PreparedEntry {
                stream: prepared,
                stored: now,
            },
        );
    }

    pub(super) fn take_prepared(&self, video_id: &str, start: f64) -> Option<PreparedStream> {
        let mut map = self.prepared.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        map.retain(|_, entry| now.duration_since(entry.stored) < PREPARED_TTL);
        let entry = map.get(video_id)?;
        if (entry.stream.start - start).abs() > 0.01
            || entry.stream.session().is_some_and(|s| s.is_finished())
        {
            map.remove(video_id);
            return None;
        }
        map.remove(video_id).map(|entry| entry.stream)
    }

    pub(super) fn discard_prepared(&self, video_id: &str) {
        let mut map = self.prepared.lock().unwrap_or_else(|e| e.into_inner());
        map.remove(video_id);
    }

    pub(super) fn clear_cache(&self) -> u64 {
        self.prepared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        self.cache.clear()
    }

    pub(super) async fn prebuffer(
        &self,
        video_id: &str,
        duration_hint: Option<f64>,
    ) -> Result<CatalogueStreamInfo, String> {
        {
            let mut map = self.prepared.lock().unwrap_or_else(|e| e.into_inner());
            let now = Instant::now();
            if let Some(entry) = map.get_mut(video_id)
                && now.duration_since(entry.stored) < PREPARED_TTL
            {
                entry.stored = now;
                return Ok(CatalogueStreamInfo {
                    video_id: video_id.to_string(),
                    duration: entry.stream.duration.or(duration_hint),
                    cached: entry.stream.cached,
                });
            }
        }

        let prepared = self.prepare_shared(video_id, duration_hint).await?;
        let info = CatalogueStreamInfo {
            video_id: video_id.to_string(),
            duration: prepared.duration.or(duration_hint),
            cached: prepared.cached,
        };
        self.stash(prepared);
        Ok(info)
    }

    pub(super) async fn add_to_playlist(
        &self,
        track: &CatalogueTrack,
        playlist_id: Option<String>,
        playlist_name: Option<String>,
        settings: &Settings,
        user_data: &Path,
        app: &AppHandle,
    ) -> Result<CatalogueAddResult, String> {
        super::local::add_to_playlist(track, playlist_id, playlist_name, settings, user_data, app)
            .await
    }
}
