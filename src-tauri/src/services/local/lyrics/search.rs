use super::fetch::{LRCLIB_BASE, LRCRED_BASE, http_client};
use super::parse::{is_lrc, item_duration};
use super::search_providers::{search_apple, search_kugou, search_netease};
use std::collections::HashMap;

fn search_result_key(result: &crate::commands::types::LrcSearchResult) -> (String, String) {
    (
        result.track_name.to_lowercase(),
        result.artist_name.to_lowercase(),
    )
}

fn push_search_result(
    results: &mut Vec<crate::commands::types::LrcSearchResult>,
    seen: &mut HashMap<(String, String), bool>,
    result: crate::commands::types::LrcSearchResult,
) {
    let key = search_result_key(&result);
    let synced = result.synced_lyrics.is_some();
    match seen.get(&key) {
        Some(true) => return,
        Some(false) if !synced => return,
        _ => {}
    }
    seen.insert(key, synced);
    results.push(result);
}

pub async fn search_lyrics(
    query: &str,
    track_name: Option<&str>,
    artist_name: Option<&str>,
) -> Vec<crate::commands::types::LrcSearchResult> {
    let mut params: Vec<String> = Vec::new();
    if let Some(t) = track_name {
        params.push(format!("track_name={}", urlencoding::encode(t)));
    }
    if let Some(a) = artist_name {
        params.push(format!("artist_name={}", urlencoding::encode(a)));
    }
    if !query.is_empty() {
        params.push(format!("q={}", urlencoding::encode(query)));
    }
    if params.is_empty() {
        return vec![];
    }

    let url = format!("{LRCLIB_BASE}/api/search?{}", params.join("&"));
    let client = http_client();

    let mut results = match client.get(&url).send().await {
        Ok(resp) if resp.status().as_u16() == 200 => {
            match resp
                .json::<Vec<crate::commands::types::LrcSearchResult>>()
                .await
            {
                Ok(mut results) => {
                    for r in &mut results {
                        if r.source.is_none() {
                            r.source = Some("LRCLIB".to_string());
                        }
                    }
                    results
                }
                Err(err) => {
                    log::warn!("LRCLIB search response could not be parsed: {err}");
                    Vec::new()
                }
            }
        }
        _ => vec![],
    };

    let mut seen: HashMap<(String, String), bool> = HashMap::new();
    for r in results.iter() {
        let entry = seen.entry(search_result_key(r)).or_insert(false);
        *entry |= r.synced_lyrics.is_some();
    }

    for r in search_lrcred(query, track_name, artist_name).await {
        push_search_result(&mut results, &mut seen, r);
    }
    for r in search_netease(query, track_name, artist_name).await {
        push_search_result(&mut results, &mut seen, r);
    }
    for r in search_kugou(query, track_name, artist_name).await {
        push_search_result(&mut results, &mut seen, r);
    }
    for r in search_apple(query, track_name, artist_name).await {
        push_search_result(&mut results, &mut seen, r);
    }
    results
}

const LRCRED_SEARCH_LIMIT: usize = 10;

async fn search_lrcred(
    query: &str,
    track_name: Option<&str>,
    artist_name: Option<&str>,
) -> Vec<crate::commands::types::LrcSearchResult> {
    let mut q = String::new();
    if let Some(t) = track_name.filter(|s| !s.is_empty()) {
        q.push_str(t);
    }
    if let Some(a) = artist_name.filter(|s| !s.is_empty()) {
        if !q.is_empty() {
            q.push(' ');
        }
        q.push_str(a);
    }
    if q.trim().is_empty() {
        if query.is_empty() {
            return vec![];
        }
        q = query.to_string();
    }

    let url = format!(
        "{LRCRED_BASE}/search.json?q={}",
        urlencoding::encode(q.trim())
    );
    let hits: serde_json::Value = match http_client().get(&url).send().await {
        Ok(resp) if resp.status().as_u16() == 200 => match resp.json().await {
            Ok(v) => v,
            Err(_) => return vec![],
        },
        _ => return vec![],
    };

    let Some(items) = hits.get("hits").and_then(|h| h.as_array()) else {
        return vec![];
    };

    let top: Vec<&serde_json::Value> = items.iter().take(LRCRED_SEARCH_LIMIT).collect::<Vec<_>>();

    let mut fetched = futures_util::future::join_all(top.iter().map(|item| async move {
        let isrc = item["isrc"].as_str()?;
        for ext in ["ttml", "lrc"] {
            let url = format!("{LRCRED_BASE}/s/{}.{ext}", urlencoding::encode(isrc));
            let resp = match http_client().get(&url).send().await {
                Ok(resp) if resp.status().as_u16() == 200 => resp,
                _ => continue,
            };
            let text = match resp.text().await {
                Ok(text) if !text.trim().is_empty() => text,
                _ => continue,
            };
            return Some((text, isrc.to_string(), ext == "ttml"));
        }
        None
    }))
    .await;

    let mut out = Vec::new();
    for (item, pair) in top.iter().zip(fetched.drain(..)) {
        let Some((text, isrc, is_ttml)) = pair else {
            continue;
        };
        let synced = is_ttml || is_lrc(&text);
        out.push(crate::commands::types::LrcSearchResult {
            id: isrc,
            track_name: item["title"].as_str().unwrap_or("").to_string(),
            artist_name: item["artist"].as_str().unwrap_or("").to_string(),
            album_name: item["album"].as_str().unwrap_or("").to_string(),
            duration: item_duration(item).unwrap_or(0.0),
            instrumental: false,
            plain_lyrics: if synced { None } else { Some(text.clone()) },
            synced_lyrics: if synced { Some(text) } else { None },
            translation: None,
            source: Some("LRCRED".to_string()),
        });
    }
    out
}
