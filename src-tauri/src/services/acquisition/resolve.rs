use crate::commands::types::*;
use crate::services::integrations::catalogue;

use super::{SHORT_LINK_RE, UA};

async fn follow_short_link(raw: &str) -> Option<catalogue::CatalogLink> {
    let trimmed = raw.trim();
    if !SHORT_LINK_RE.is_match(trimmed) {
        return None;
    }

    if let Ok(parsed) = reqwest::Url::parse(trimmed) {
        match parsed.scheme() {
            "http" | "https" => {}
            _ => return None,
        }
        if let Some(host) = parsed.host_str() {
            let lower = host.to_lowercase();
            if lower == "localhost"
                || lower == "127.0.0.1"
                || lower == "::1"
                || lower.ends_with(".local")
                || lower.starts_with("10.")
                || lower.starts_with("192.168.")
                || lower.starts_with("172.")
            {
                return None;
            }
        }
    } else {
        return None;
    }

    let client = reqwest::Client::builder()
        .user_agent(UA)
        .timeout(std::time::Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .ok()?;

    let resp = client.get(trimmed).send().await.ok()?;
    let location = resp
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    if location.is_empty() {
        return None;
    }

    catalogue::parse_link(location)
}

async fn try_resolve_yt_video(raw_url: &str) -> Option<Result<Collection, String>> {
    let video_id = crate::services::importer::extract_video_id(raw_url)?;
    if raw_url.to_lowercase().contains("list=") {
        return None;
    }
    Some(resolve_yt_video(&video_id, raw_url).await)
}

async fn resolve_yt_video(video_id: &str, _raw_url: &str) -> Result<Collection, String> {
    let watch = format!("https://www.youtube.com/watch?v={video_id}");
    let oembed = format!(
        "https://www.youtube.com/oembed?url={}&format=json",
        urlencoding::encode(&watch)
    );
    let client = reqwest::Client::builder()
        .user_agent(UA)
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("could not build request client: {e}"))?;

    let (title, artist, cover) = match client.get(&oembed).send().await {
        Ok(resp) if resp.status().is_success() => {
            let json = resp
                .json::<serde_json::Value>()
                .await
                .map_err(|e| format!("could not read track metadata: {e}"))?;
            let title = json
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("YouTube Video")
                .to_string();
            let artist = json
                .get("author_name")
                .and_then(|v| v.as_str())
                .unwrap_or("Unknown Artist")
                .to_string();
            let cover = json
                .get("thumbnail_url")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            (title, artist, cover)
        }
        _ => (
            "YouTube Video".to_string(),
            "Unknown Artist".to_string(),
            Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")),
        ),
    };

    let track = TrackMeta {
        id: video_id.to_string(),
        title: title.clone(),
        artist: artist.clone(),
        album: String::new(),
        year: None,
        duration: None,
        cover: cover.clone(),
        track_number: None,
        url: watch.clone(),
    };

    Ok(Collection {
        kind: CollectionKind::Track,
        id: video_id.to_string(),
        title,
        owner: Some(artist),
        cover,
        tracks: vec![track],
    })
}

pub async fn resolve_link(raw_url: &str) -> Result<Collection, String> {
    if let Some(result) = crate::services::catalogue::try_resolve_yt_playlist(raw_url).await {
        return result;
    }
    if let Some(result) = try_resolve_yt_video(raw_url).await {
        return result;
    }
    let link = catalogue::parse_link(raw_url)
        .or(async { follow_short_link(raw_url).await }.await)
        .ok_or_else(|| "That does not look like a track, album, or playlist link.".to_string())?;
    catalogue::fetch_collection(&link).await
}
