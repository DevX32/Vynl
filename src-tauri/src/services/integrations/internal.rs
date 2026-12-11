use std::sync::Mutex;
use std::time::{Duration, Instant};

use once_cell::sync::Lazy;
use reqwest::Client;
use serde_json::{Value, json};

use crate::commands::types::*;

const FETCH_PLAYLIST_HASH: &str =
    "9d10e82a075b6d371a5a8161fc8b1b802ca55971d52bb79d127a0251a432c57e";
const GET_ALBUM_HASH: &str = "0b6ce3511e1b02e4a40fa95440f992acbe85080eb308af9194322d708fc1914f";
const SEARCH_DESKTOP_HASH: &str =
    "dd4baf2c2759133c5422531bda654eadd8363589991778e0496abb8b9d9a40bc";

const TOKEN_SOURCE_URL: &str = "https://open.spotify.com/embed/playlist/37i9dQZF1DXcBWIGoYBM5M";
const PAGE_SIZE: u32 = 50;
const GQL_PAGE_CONCURRENCY: usize = 3;
pub const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
pub const TIMEOUT_SECS: u64 = 20;

struct CachedSession {
    session: Session,
    created_at: Instant,
}

static CACHED_SESSION: Lazy<Mutex<Option<CachedSession>>> = Lazy::new(|| Mutex::new(None));
const SESSION_MAX_AGE: Duration = Duration::from_secs(300);

pub fn build_client(ua: &str, timeout_secs: u64) -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent(ua)
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))
}

#[derive(Clone)]
pub struct Session {
    pub access_token: String,
}

fn extract_access_token(html: &str) -> Option<String> {
    let marker = "\"accessToken\":\"";
    let start = html.find(marker)? + marker.len();
    let end = html[start..].find('"')?;
    let token = &html[start..start + end];
    (!token.is_empty()).then(|| token.to_string())
}

pub async fn init_session(client: &Client) -> Result<Session, String> {
    {
        let cache = CACHED_SESSION.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ref cached) = *cache
            && cached.created_at.elapsed() < SESSION_MAX_AGE
        {
            return Ok(cached.session.clone());
        }
    }

    let resp = client
        .get(TOKEN_SOURCE_URL)
        .header("User-Agent", UA)
        .send()
        .await
        .map_err(|e| format!("Session init failed: {e}"))?;

    let status = resp.status();
    let body = crate::services::common::util::read_body_limited(
        resp,
        crate::services::common::util::MAX_BODY_BYTES,
    )
    .await?;
    if !status.is_success() {
        return Err(format!("Session init failed: HTTP {status}"));
    }
    let html = String::from_utf8_lossy(&body);

    let session = Session {
        access_token: extract_access_token(&html)
            .ok_or("Session init failed: no access token found")?,
    };

    {
        let mut cache = CACHED_SESSION.lock().unwrap_or_else(|e| e.into_inner());
        *cache = Some(CachedSession {
            session: session.clone(),
            created_at: Instant::now(),
        });
    }

    Ok(session)
}

async fn read_json(resp: reqwest::Response) -> Result<Value, String> {
    let bytes = crate::services::common::util::read_body_limited(
        resp,
        crate::services::common::util::MAX_BODY_BYTES,
    )
    .await?;
    serde_json::from_slice(&bytes).map_err(|e| format!("failed to parse the response: {e}"))
}

async fn error_body(resp: reqwest::Response) -> String {
    const ERROR_BODY_CAP: u64 = 1024 * 1024;
    crate::services::common::util::read_body_limited(resp, ERROR_BODY_CAP)
        .await
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_default()
}

pub async fn graphql_query(
    client: &Client,
    session: &Session,
    payload: &Value,
) -> Result<Value, String> {
    for attempt in 0..3u32 {
        let resp = client
            .post("https://api-partner.spotify.com/pathfinder/v2/query")
            .header("Authorization", format!("Bearer {}", session.access_token))
            .header("Content-Type", "application/json")
            .header("User-Agent", UA)
            .json(payload)
            .send()
            .await
            .map_err(|e| format!("GraphQL request failed: {e}"))?;

        let status = resp.status();

        if status.as_u16() == 429 {
            let backoff_ms = 1000 * (attempt + 1);
            log::warn!(
                "[Vynl] GraphQL 429, retrying in {backoff_ms}ms (attempt {})",
                attempt + 1
            );
            tokio::time::sleep(Duration::from_millis(backoff_ms as u64)).await;
            continue;
        }

        if status.as_u16() == 401 || status.as_u16() == 403 {
            let mut cache = CACHED_SESSION.lock().unwrap_or_else(|e| e.into_inner());
            *cache = None;
        }

        if !status.is_success() {
            let body = error_body(resp).await;
            let hint = if body.contains("PersistedQueryNotFound") {
                " (stale Spotify query hash)"
            } else {
                ""
            };
            return Err(format!("GraphQL HTTP {status}{hint}"));
        }

        return read_json(resp).await;
    }

    Err("GraphQL: too many 429 retries".to_string())
}

fn page_count(total: u32) -> usize {
    if total == 0 {
        1
    } else {
        (total as usize).div_ceil(PAGE_SIZE as usize)
    }
}

fn playlist_payload(playlist_id: &str, offset: u32) -> Value {
    json!({
        "variables": {
            "uri": format!("spotify:playlist:{}", playlist_id),
            "offset": offset,
            "limit": PAGE_SIZE,
            "enableWatchFeedEntrypoint": false
        },
        "operationName": "fetchPlaylist",
        "extensions": {
            "persistedQuery": {
                "version": 1,
                "sha256Hash": FETCH_PLAYLIST_HASH
            }
        }
    })
}

fn album_payload(album_id: &str, offset: u32) -> Value {
    json!({
        "variables": {
            "uri": format!("spotify:album:{}", album_id),
            "locale": "",
            "offset": offset,
            "limit": PAGE_SIZE
        },
        "operationName": "getAlbum",
        "extensions": {
            "persistedQuery": {
                "version": 1,
                "sha256Hash": GET_ALBUM_HASH
            }
        }
    })
}

async fn fetch_pages(
    http: &Client,
    session: &Session,
    requests: Vec<(u32, Value)>,
) -> Result<Vec<Value>, String> {
    if requests.is_empty() {
        return Ok(Vec::new());
    }

    let semaphore = std::sync::Arc::new(tokio::sync::Semaphore::new(GQL_PAGE_CONCURRENCY));
    let mut handles = Vec::new();

    for (offset, payload) in requests {
        let http = http.clone();
        let session = session.clone();
        let semaphore = std::sync::Arc::clone(&semaphore);
        handles.push((
            offset,
            tokio::spawn(async move {
                let _permit = match semaphore.acquire().await {
                    Ok(p) => p,
                    Err(_) => return Err("page fetch aborted".to_string()),
                };
                graphql_query(&http, &session, &payload).await
            }),
        ));
    }

    let mut ordered: Vec<(u32, Result<Value, String>)> = Vec::new();
    for (offset, handle) in handles {
        let result = handle.await.map_err(|e| e.to_string())?;
        ordered.push((offset, result));
    }
    ordered.sort_by_key(|(offset, _)| *offset);

    let mut pages = Vec::new();
    for (_, result) in ordered {
        pages.push(result?);
    }
    Ok(pages)
}

pub async fn warm_session() -> Result<(), String> {
    let http = build_client(UA, TIMEOUT_SECS)?;
    init_session(&http).await.map(|_| ())
}

pub async fn fetch_all_playlist_tracks(playlist_id: &str) -> Result<Collection, String> {
    let http = build_client(UA, TIMEOUT_SECS)?;
    let session = init_session(&http).await?;

    let first = graphql_query(&http, &session, &playlist_payload(playlist_id, 0)).await?;

    let title: String;
    let owner: Option<String>;
    let cover: Option<String>;
    let total_count: u32;
    let mut all_items: Vec<Value>;

    {
        let pd = first
            .pointer("/data/playlistV2")
            .cloned()
            .unwrap_or_default();

        title = pd
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("Playlist")
            .to_string();

        owner = pd
            .pointer("/ownerV2/data/name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        cover = extract_cover_from_gql(&pd);

        total_count = pd
            .pointer("/content/totalCount")
            .and_then(|v| v.as_u64())
            .map(|v| v as u32)
            .unwrap_or(0);

        all_items = pd
            .pointer("/content/items")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        crate::services::common::progress::emit("resolve", all_items.len(), total_count as usize);
    }

    let pages = page_count(total_count);
    if pages > 1 {
        let requests: Vec<(u32, Value)> = (1..pages as u32)
            .map(|i| {
                let offset = i * PAGE_SIZE;
                (offset, playlist_payload(playlist_id, offset))
            })
            .collect();

        let responses = fetch_pages(&http, &session, requests).await?;
        for response in responses {
            let items = response
                .pointer("/data/playlistV2/content/items")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            all_items.extend(items);
            crate::services::common::progress::emit(
                "resolve",
                all_items.len(),
                total_count as usize,
            );
        }
    }

    let mut seen_ids = std::collections::HashSet::new();
    let mut tracks: Vec<TrackMeta> = Vec::new();
    for (i, item) in all_items.iter().enumerate() {
        let track_data = item.pointer("/itemV2/data").cloned().unwrap_or_default();
        if track_data.is_null() {
            continue;
        }
        let track = parse_gql_track(&track_data, i);
        if track.id.is_empty() || !seen_ids.insert(track.id.clone()) {
            continue;
        }
        tracks.push(track);
    }

    Ok(Collection {
        kind: crate::commands::types::CollectionKind::Playlist,
        id: playlist_id.to_string(),
        title,
        owner,
        cover,
        tracks,
    })
}

pub async fn fetch_all_album_tracks(album_id: &str) -> Result<Collection, String> {
    let http = build_client(UA, TIMEOUT_SECS)?;
    let session = init_session(&http).await?;

    let first = graphql_query(&http, &session, &album_payload(album_id, 0)).await?;

    let album_name: String;
    let cover: Option<String>;
    let total_count: u32;
    let mut all_items: Vec<Value>;

    {
        let ad = first
            .pointer("/data/albumUnion")
            .cloned()
            .unwrap_or_default();

        album_name = ad
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("Album")
            .to_string();

        cover = extract_cover_from_gql(&ad);

        let tracks_data = ad.get("tracksV2").cloned().unwrap_or_default();
        total_count = tracks_data
            .get("totalCount")
            .and_then(|v| v.as_u64())
            .map(|v| v as u32)
            .unwrap_or(0);
        all_items = tracks_data
            .get("items")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        crate::services::common::progress::emit("resolve", all_items.len(), total_count as usize);
    }

    let pages = page_count(total_count);
    if pages > 1 {
        let requests: Vec<(u32, Value)> = (1..pages as u32)
            .map(|i| {
                let offset = i * PAGE_SIZE;
                (offset, album_payload(album_id, offset))
            })
            .collect();

        let responses = fetch_pages(&http, &session, requests).await?;
        for response in responses {
            let items = response
                .pointer("/data/albumUnion/tracksV2/items")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            all_items.extend(items);
            crate::services::common::progress::emit(
                "resolve",
                all_items.len(),
                total_count as usize,
            );
        }
    }

    let mut seen_ids = std::collections::HashSet::new();
    let mut tracks: Vec<TrackMeta> = Vec::new();
    for (i, item) in all_items.iter().enumerate() {
        let track = item.get("track").cloned().unwrap_or_default();
        let mut t = parse_gql_track(&track, i);
        t.album = album_name.clone();
        if t.id.is_empty() || !seen_ids.insert(t.id.clone()) {
            continue;
        }
        tracks.push(t);
    }

    Ok(Collection {
        kind: crate::commands::types::CollectionKind::Album,
        id: album_id.to_string(),
        title: album_name,
        owner: None,
        cover,
        tracks,
    })
}

fn parse_gql_track(track_data: &Value, index: usize) -> TrackMeta {
    let id = track_data
        .get("id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            track_data
                .get("uri")
                .and_then(|v| v.as_str())
                .and_then(|uri| uri.rsplit(':').next())
                .filter(|s| !s.is_empty())
        })
        .unwrap_or("")
        .to_string();

    let title = track_data
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or(&format!("Unknown Track {}", index + 1))
        .to_string();

    let artist = extract_artists_from_gql(track_data);
    let artist = if artist.is_empty() {
        "Unknown Artist".to_string()
    } else {
        artist
    };

    let album_data = track_data.get("albumOfTrack").cloned().unwrap_or_default();
    let album = album_data
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let duration_ms = track_data
        .pointer("/duration/totalMilliseconds")
        .or_else(|| track_data.pointer("/trackDuration/totalMilliseconds"))
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let duration = if duration_ms > 0.0 {
        Some((duration_ms / 1000.0).round())
    } else {
        None
    };

    let cover = extract_cover_from_gql(track_data).or_else(|| extract_cover_from_gql(&album_data));

    let track_number = Some((index + 1) as i64);

    let url = if !id.is_empty() {
        format!("https://open.spotify.com/track/{id}")
    } else {
        String::new()
    };

    TrackMeta {
        id,
        title,
        artist,
        album,
        year: None,
        duration,
        cover,
        track_number,
        url,
    }
}

fn extract_artists_from_gql(data: &Value) -> String {
    let artists_data = data.get("artists").cloned().unwrap_or_default();
    let items = artists_data
        .get("items")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let names: Vec<String> = items
        .iter()
        .filter_map(|item| {
            item.get("profile")
                .and_then(|p| p.get("name"))
                .and_then(|n| n.as_str())
                .map(|s| s.to_string())
        })
        .collect();

    names.join(", ")
}

fn extract_cover_from_gql(data: &Value) -> Option<String> {
    if let Some(url) = extract_from_sources(data.pointer("/coverArt/sources")) {
        return Some(url);
    }

    if let Some(url) =
        extract_from_sources(data.pointer("/coverArt/squareCoverImage/image/data/sources"))
    {
        return Some(url);
    }

    if let Some(url) = extract_from_sources(data.pointer("/visualIdentity/image")) {
        return Some(url);
    }

    if let Some(items) = data.pointer("/images/items").and_then(|v| v.as_array()) {
        for item in items {
            if let Some(url) = extract_from_sources(item.pointer("/sources")) {
                return Some(url);
            }
        }
    }

    if let Some(items) = data.pointer("/imagesV2/items").and_then(|v| v.as_array()) {
        for item in items {
            if let Some(url) = extract_from_sources(item.pointer("/sources")) {
                return Some(url);
            }
        }
    }

    if let Some(url) = extract_from_sources(data.pointer("/images/sources")) {
        return Some(url);
    }

    None
}

fn extract_from_sources(val: Option<&Value>) -> Option<String> {
    let sources = match val? {
        Value::Array(arr) => arr,
        Value::Object(_) => return extract_url_from_object(val?),
        _ => return None,
    };

    let mut best_url = None;
    let mut best_width: u64 = 0;
    let mut fallback: Option<String> = None;

    for source in sources {
        let Some(url) = source.get("url").and_then(|v| v.as_str()) else {
            continue;
        };
        if fallback.is_none() {
            fallback = Some(url.to_string());
        }
        let width = source
            .get("width")
            .or_else(|| source.get("maxWidth"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let height = source
            .get("height")
            .or_else(|| source.get("maxHeight"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0);

        if width > best_width && (width > 64 || height > 64) {
            best_width = width;
            best_url = Some(url.to_string());
        }
    }

    best_url.or(fallback)
}

fn extract_url_from_object(val: &Value) -> Option<String> {
    val.get("url")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
}

pub async fn search_tracks(
    query: &str,
    limit: u32,
    offset: u32,
) -> Result<Vec<crate::commands::types::SearchResult>, String> {
    let http = build_client(UA, TIMEOUT_SECS)?;
    let session = init_session(&http).await?;

    let payload = json!({
        "operationName": "searchDesktop",
        "variables": {
            "searchTerm": query,
            "offset": offset,
            "limit": limit,
            "numberOfTopResults": 5,
            "includeAudiobooks": false,
            "includePodcasts": false,
            "includeAuthors": false,
            "includePreReleases": false,
            "includeArtistHasConcertsField": false
        },
        "extensions": {
            "persistedQuery": {
                "version": 1,
                "sha256Hash": SEARCH_DESKTOP_HASH
            }
        }
    });

    let resp = http
        .post("https://api-partner.spotify.com/pathfinder/v2/query")
        .header("Authorization", format!("Bearer {}", session.access_token))
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .header("User-Agent", UA)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("Search request failed: {e}"))?;

    let status = resp.status();
    if !status.is_success() {
        let _body = error_body(resp).await;
        return Err(format!("Search HTTP {status}"));
    }

    let data: Value = read_json(resp).await?;

    let mut results = Vec::new();

    if let Some(items) = data
        .pointer("/data/searchV2/tracksV2/items")
        .and_then(|v| v.as_array())
    {
        for item in items {
            let track_data = item.pointer("/item/data").cloned().unwrap_or_default();

            let id = track_data
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            let title = track_data
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            let artist = track_data
                .pointer("/artists/items")
                .and_then(|v| v.as_array())
                .and_then(|arr| {
                    let names: Vec<&str> = arr
                        .iter()
                        .filter_map(|a| {
                            a.get("profile")
                                .and_then(|p| p.get("name"))
                                .and_then(|n| n.as_str())
                        })
                        .collect();
                    if names.is_empty() {
                        None
                    } else {
                        Some(names.join(", "))
                    }
                })
                .unwrap_or_default();

            let album = track_data
                .pointer("/albumOfTrack/name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            let duration_ms = track_data
                .pointer("/duration/totalMilliseconds")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let duration = if duration_ms > 0.0 {
                Some((duration_ms / 1000.0).round())
            } else {
                None
            };

            let cover = track_data
                .pointer("/albumOfTrack/coverArt/sources")
                .and_then(|v| v.as_array())
                .and_then(|sources| {
                    sources
                        .iter()
                        .filter_map(|s| s.get("url").and_then(|u| u.as_str()))
                        .max_by_key(|u| {
                            sources
                                .iter()
                                .find(|ss| ss.get("url").and_then(|uu| uu.as_str()) == Some(*u))
                                .and_then(|ss| ss.get("width").and_then(|ww| ww.as_u64()))
                                .unwrap_or(0)
                        })
                        .map(|s| s.to_string())
                });

            let url = if !id.is_empty() {
                format!("https://open.spotify.com/track/{id}")
            } else {
                String::new()
            };

            if !title.is_empty() && !artist.is_empty() {
                results.push(crate::commands::types::SearchResult {
                    id,
                    title,
                    artist,
                    album,
                    duration,
                    cover,
                    url,
                });
            }
        }
    }

    results.truncate(limit as usize);
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::extract_access_token;

    #[test]
    fn extracts_access_token_from_embed_html() {
        let html = r#"{"settings":{"session":{"accessToken":"BQ123","isAnonymous":true}}}"#;
        assert_eq!(extract_access_token(html).as_deref(), Some("BQ123"));
        assert_eq!(extract_access_token("no token here"), None);
    }
}
