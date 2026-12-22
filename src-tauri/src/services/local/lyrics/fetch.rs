use super::cache::{
    FAIL_CACHE_MAX, NEGATIVE_CACHE_TTL_MS, cache_key, disk_cache_remove, disk_cache_touch,
    disk_cache_update, fail_cache, load_disk_cache, now_millis, remote_cache,
};
use super::parse::{
    META_EXTRA_RE, MIN_LYRICS_SCORE, duration_acceptable, is_synced_kind, lrclib_hit, lrcred_hit,
    parse_lrclib_response, score_hit,
};
use super::providers::{do_fetch_apple, do_fetch_kugou, do_fetch_netease};
use crate::commands::types::{LyricsLookup, LyricsResult};
use std::path::Path;
use std::sync::OnceLock;

static HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

pub(super) fn http_client() -> &'static reqwest::Client {
    HTTP_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent("Vynl/1.0 (https://github.com/DevX32/Vynl)")
            .connect_timeout(std::time::Duration::from_secs(5))
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

pub(super) const LRCLIB_BASE: &str = "https://lrclib.net";
pub(super) const LRCRED_BASE: &str = "https://lrc.red";

pub async fn fetch_lyrics_with_cache(
    lookup: &LyricsLookup,
    user_data_dir: &Path,
    force: bool,
) -> Result<Option<LyricsResult>, String> {
    let key = cache_key(lookup);

    if force {
        remote_cache().write().await.remove(&key);
        fail_cache().write().await.remove(&key);
        disk_cache_remove(user_data_dir, &key);
    } else {
        {
            let mut cache = remote_cache().write().await;
            if let Some(cached) = cache.get(&key) {
                return Ok(cached.clone());
            }
        }

        {
            let mut fails = fail_cache().write().await;
            if let Some(at) = fails.get(&key) {
                if now_millis().saturating_sub(*at) < NEGATIVE_CACHE_TTL_MS {
                    return Ok(None);
                }
                fails.remove(&key);
            }
        }

        let now = now_millis();
        let disk = load_disk_cache(user_data_dir).0;
        if let Some(entry) = disk.get(&key).cloned() {
            if let Some(hit) = entry.result.clone() {
                disk_cache_touch(user_data_dir, &key);
                let mut mem_cache = remote_cache().write().await;
                mem_cache.insert(key, Some(hit.clone()));
                return Ok(Some(hit));
            }
            if now.saturating_sub(entry.accessed_at) < NEGATIVE_CACHE_TTL_MS {
                return Ok(None);
            }
            disk_cache_remove(user_data_dir, &key);
        }
    }

    let result = do_fetch(lookup).await?;

    {
        let mut cache = remote_cache().write().await;
        if let Some(hit) = &result {
            cache.insert(key.clone(), Some(hit.clone()));
        } else {
            let mut fails = fail_cache().write().await;
            if fails.len() >= FAIL_CACHE_MAX {
                fails.clear();
            }
            fails.insert(key.clone(), now_millis());
        }
    }

    disk_cache_update(user_data_dir, &key, result.clone());

    Ok(result)
}

fn lyric_lookup_variants(lookup: &LyricsLookup) -> Vec<LyricsLookup> {
    let clean_title = META_EXTRA_RE
        .replace_all(&lookup.title, " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let mut variants: Vec<LyricsLookup> = Vec::new();
    let mut push = |artist: &str| {
        let artist = artist.trim();
        if artist.is_empty()
            || variants
                .iter()
                .any(|v| v.title == clean_title && v.artist == artist)
            || (clean_title == lookup.title.trim() && artist == lookup.artist.trim())
        {
            return;
        }
        variants.push(LyricsLookup {
            title: clean_title.clone(),
            artist: artist.to_string(),
            album: lookup.album.clone(),
            duration: lookup.duration,
        });
    };
    for artist in lookup.artist.split([',', ';']) {
        push(artist);
    }
    if clean_title != lookup.title.trim() {
        push(&lookup.artist);
    }
    variants.truncate(3);
    variants
}

async fn fetch_all_providers(lookup: &LyricsLookup) -> Option<LyricsResult> {
    let mut set = tokio::task::JoinSet::new();
    macro_rules! spawn_provider {
        ($idx:expr, $f:ident) => {{
            let owned = lookup.clone();
            set.spawn(async move { ($idx, $f(&owned).await) });
        }};
    }
    spawn_provider!(0, do_fetch_lrclib);
    spawn_provider!(1, do_fetch_lrcred);
    spawn_provider!(2, do_fetch_netease);
    spawn_provider!(3, do_fetch_kugou);
    spawn_provider!(4, do_fetch_apple);
    let mut results: Vec<Option<LyricsResult>> = (0..5).map(|_| None).collect();
    while let Some(joined) = set.join_next().await {
        if let Ok((idx, hit)) = joined {
            results[idx] = hit;
        }
    }
    for idx in [0, 4, 1, 2, 3] {
        if results[idx]
            .as_ref()
            .is_some_and(|h| is_synced_kind(&h.kind))
        {
            return results[idx].take();
        }
    }
    for idx in [0, 4, 1, 2, 3] {
        if let Some(hit) = results[idx].take() {
            return Some(hit);
        }
    }
    None
}

async fn do_fetch(lookup: &LyricsLookup) -> Result<Option<LyricsResult>, String> {
    if let Some(hit) = fetch_all_providers(lookup).await {
        return Ok(Some(hit));
    }
    for variant in lyric_lookup_variants(lookup) {
        if let Some(hit) = fetch_all_providers(&variant).await {
            return Ok(Some(hit));
        }
    }
    Ok(None)
}

async fn do_fetch_lrclib(lookup: &LyricsLookup) -> Option<LyricsResult> {
    let mut params = vec![
        ("track_name", lookup.title.clone()),
        ("artist_name", lookup.artist.clone()),
        ("album_name", lookup.album.clone()),
    ];
    if lookup.duration > 0.0 {
        params.push(("duration", format!("{}", lookup.duration.round() as i64)));
    }

    let query: String = params
        .iter()
        .map(|(k, v)| format!("{}={}", k, urlencoding::encode(v)))
        .collect::<Vec<_>>()
        .join("&");

    let url = format!("https://lrclib.net/api/get?{}", query);
    let client = http_client();

    let mut fallback: Option<LyricsResult> = None;
    match client.get(&url).send().await {
        Ok(resp) if resp.status().as_u16() == 200 => {
            if let Ok(data) = resp.json::<serde_json::Value>().await
                && duration_acceptable(&data, lookup)
                && let Some(r) = parse_lrclib_response(Some(&data))
            {
                if is_synced_kind(&r.kind) {
                    return Some(r);
                }
                fallback = Some(r);
            }
        }
        _ => {}
    }

    let mut search_params: Vec<String> = Vec::new();
    if !lookup.title.is_empty() {
        search_params.push(format!("track_name={}", urlencoding::encode(&lookup.title)));
    }
    if !lookup.artist.is_empty() {
        search_params.push(format!(
            "artist_name={}",
            urlencoding::encode(&lookup.artist)
        ));
    }
    if search_params.is_empty() {
        return None;
    }

    let search_url = format!("https://lrclib.net/api/search?{}", search_params.join("&"));
    match client.get(&search_url).send().await {
        Ok(resp) if resp.status().as_u16() == 200 => {
            let items: Vec<serde_json::Value> = resp.json().await.unwrap_or_default();
            let mut best_synced: Option<(i32, LyricsResult)> = None;
            let mut best_plain: Option<(i32, LyricsResult)> = None;
            for item in &items {
                if !duration_acceptable(item, lookup) {
                    continue;
                }
                let Some(result) = parse_lrclib_response(Some(item)) else {
                    continue;
                };
                let score = score_hit(&lrclib_hit(item), lookup);
                let slot = if is_synced_kind(&result.kind) {
                    &mut best_synced
                } else {
                    &mut best_plain
                };
                if slot.as_ref().is_none_or(|(best, _)| score > *best) {
                    *slot = Some((score, result));
                }
            }
            if let Some((score, hit)) = best_synced
                && score >= MIN_LYRICS_SCORE
            {
                return Some(hit);
            }
            if let Some((score, hit)) = best_plain
                && score >= MIN_LYRICS_SCORE
            {
                fallback.get_or_insert(hit);
            }
            fallback
        }
        _ => fallback,
    }
}

async fn do_fetch_lrcred(lookup: &LyricsLookup) -> Option<LyricsResult> {
    let query = format!("{} {}", lookup.artist, lookup.title);
    let search_url = format!(
        "{LRCRED_BASE}/search.json?q={}",
        urlencoding::encode(&query)
    );

    let hits: serde_json::Value = match http_client().get(&search_url).send().await {
        Ok(resp) if resp.status().as_u16() == 200 => resp.json().await.ok()?,
        _ => return None,
    };

    let items = hits.get("hits")?.as_array()?;
    let mut best: Option<(i32, String)> = None;
    for item in items {
        if !duration_acceptable(item, lookup) {
            continue;
        }
        let Some(isrc) = item["isrc"].as_str() else {
            continue;
        };
        let score = score_hit(&lrcred_hit(item), lookup);
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, isrc.to_string()));
        }
    }

    let (score, isrc) = best?;
    if score < MIN_LYRICS_SCORE {
        return None;
    }
    fetch_lrcred_isrc(&isrc).await
}

async fn fetch_lrcred_isrc(isrc: &str) -> Option<LyricsResult> {
    for ext in ["ttml", "lrc"] {
        let url = format!("{LRCRED_BASE}/s/{}.{ext}", urlencoding::encode(isrc));
        let resp = match http_client().get(url).send().await {
            Ok(resp) if resp.status().as_u16() == 200 => resp,
            _ => continue,
        };
        let Ok(text) = resp.text().await else {
            continue;
        };
        if text.trim().is_empty() {
            continue;
        }
        let kind = if ext == "ttml" {
            crate::commands::types::LyricsKind::Ttml
        } else {
            crate::commands::types::LyricsKind::Lrc
        };
        return Some(LyricsResult {
            kind,
            text: text.trim().to_string(),
            source: crate::commands::types::LyricsSource::Remote,
            file: None,
            translation: None,
        });
    }
    None
}
