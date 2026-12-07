use std::sync::OnceLock;
use std::time::Duration;

use serde::{Deserialize, Serialize};

const LRCLIB_BASE: &str = "https://lrclib.net";
const LRCRED_BASE: &str = "https://lrc.red";

const MIN_LYRICS_SCORE: i32 = 5;
const DURATION_EXACT_SECS: f64 = 2.0;
const DURATION_TOLERANCE_SECS: f64 = 5.0;
const DURATION_HARD_REJECT_SECS: f64 = 12.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsLookup {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsResult {
    pub kind: String,
    pub text: String,
}

fn http_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent("Vynl/1.0 (https://github.com/DevX32/Vynl)")
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

pub fn is_lrc(text: &str) -> bool {
    text.lines().any(|line| {
        let line = line.trim_start();
        if !line.starts_with('[') {
            return false;
        }
        let Some(rest) = line[1..].split(']').next() else {
            return false;
        };
        let rest = rest.trim();
        let mut parts = rest.split(':');
        let Some(minutes) = parts.next() else {
            return false;
        };
        let Some(seconds) = parts.next() else {
            return false;
        };
        if !minutes.trim().chars().all(|c| c.is_ascii_digit()) {
            return false;
        }
        let seconds = seconds.split(['.', ',']).next().unwrap_or("");
        !seconds.is_empty() && seconds.chars().all(|c| c.is_ascii_digit())
    })
}

pub fn is_ttml(text: &str) -> bool {
    let bytes = text.as_bytes();
    for index in 0..bytes.len().saturating_sub(3) {
        if bytes[index] != b'<' {
            continue;
        }
        let (b1, b2, b3) = (bytes[index + 1], bytes[index + 2], bytes[index + 3]);
        if !b1.eq_ignore_ascii_case(&b't') || !b2.eq_ignore_ascii_case(&b't') {
            continue;
        }
        if matches!(b3, b' ' | b'\t' | b'\r' | b'\n' | b'>' | b'/') {
            return true;
        }
        if b3.eq_ignore_ascii_case(&b'm') || b3.eq_ignore_ascii_case(&b'l') {
            return true;
        }
    }
    false
}

pub fn kind_of(text: &str) -> String {
    if is_ttml(text) {
        "ttml".to_string()
    } else if is_lrc(text) {
        "lrc".to_string()
    } else {
        "txt".to_string()
    }
}

fn is_synced(kind: &str) -> bool {
    kind == "lrc" || kind == "ttml"
}

struct Hit {
    title: String,
    artist: String,
    duration: Option<f64>,
}

fn lrclib_hit(data: &serde_json::Value) -> Hit {
    Hit {
        title: data["trackName"].as_str().unwrap_or("").to_string(),
        artist: data["artistName"].as_str().unwrap_or("").to_string(),
        duration: item_duration(data),
    }
}

fn lrcred_hit(data: &serde_json::Value) -> Hit {
    Hit {
        title: data["title"].as_str().unwrap_or("").to_string(),
        artist: data["artist"].as_str().unwrap_or("").to_string(),
        duration: item_duration(data),
    }
}

fn item_duration(data: &serde_json::Value) -> Option<f64> {
    data.get("duration")
        .and_then(|value| value.as_f64())
        .filter(|value| value.is_finite() && *value > 0.0)
}

fn duration_acceptable(data: &serde_json::Value, lookup: &LyricsLookup) -> bool {
    if lookup.duration <= 0.0 {
        return true;
    }
    match item_duration(data) {
        Some(candidate) => (candidate - lookup.duration).abs() <= DURATION_HARD_REJECT_SECS,
        None => true,
    }
}

fn normalize_meta(text: &str) -> String {
    let mut cleaned = String::with_capacity(text.len());
    let mut depth = 0usize;
    for ch in text.chars() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => {
                depth = depth.saturating_sub(1);
                cleaned.push(' ');
            }
            _ if depth == 0 => cleaned.push(ch),
            _ => {}
        }
    }
    cleaned
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .filter(|word| {
            !matches!(
                word.to_ascii_lowercase().as_str(),
                "feat"
                    | "ft"
                    | "official"
                    | "video"
                    | "lyrics"
                    | "lyric"
                    | "audio"
                    | "visualizer"
                    | "hd"
                    | "hq"
                    | "remaster"
                    | "remastered"
            )
        })
        .map(|word| word.to_ascii_lowercase())
        .collect::<Vec<_>>()
        .join(" ")
}

fn score_hit(hit: &Hit, lookup: &LyricsLookup) -> i32 {
    let title_lower = normalize_meta(&hit.title);
    let artist_lower = normalize_meta(&hit.artist);
    let lookup_title = normalize_meta(&lookup.title);
    let lookup_artist = normalize_meta(&lookup.artist);

    let title_match = if title_lower == lookup_title {
        10
    } else if title_lower.contains(&lookup_title) || lookup_title.contains(&title_lower) {
        5
    } else {
        0
    };

    let artist_match = if artist_lower == lookup_artist {
        10
    } else if artist_lower.contains(&lookup_artist) || lookup_artist.contains(&artist_lower) {
        5
    } else {
        0
    };

    let duration_match = match (hit.duration, lookup.duration > 0.0) {
        (Some(candidate), true) => {
            let difference = (candidate - lookup.duration).abs();
            if difference <= DURATION_EXACT_SECS {
                10
            } else if difference <= DURATION_TOLERANCE_SECS {
                5
            } else {
                -20
            }
        }
        _ => 0,
    };

    let total = title_match + artist_match + duration_match;
    if title_match == 10
        && artist_match == 10
        && !lookup_title.is_empty()
        && !lookup_artist.is_empty()
    {
        total.max(10)
    } else {
        total
    }
}

fn parse_lrclib(data: Option<&serde_json::Value>) -> Option<LyricsResult> {
    let data = data?;
    let synced = data["syncedLyrics"]
        .as_str()
        .map(|text| text.trim())
        .filter(|text| !text.is_empty())
        .map(|text| text.to_string());
    let plain = data["plainLyrics"]
        .as_str()
        .map(|text| text.trim())
        .filter(|text| !text.is_empty())
        .map(|text| text.to_string());

    if let Some(text) = synced {
        return Some(LyricsResult {
            kind: "lrc".to_string(),
            text,
        });
    }
    plain.map(|text| LyricsResult {
        kind: "txt".to_string(),
        text,
    })
}

async fn fetch_lrclib(lookup: &LyricsLookup) -> Option<LyricsResult> {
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
        .map(|(key, value)| format!("{}={}", key, urlencoding::encode(value)))
        .collect::<Vec<_>>()
        .join("&");

    let client = http_client();
    let mut fallback: Option<LyricsResult> = None;

    if let Ok(response) = client
        .get(format!("{LRCLIB_BASE}/api/get?{query}"))
        .send()
        .await
        && response.status().as_u16() == 200
        && let Ok(data) = response.json::<serde_json::Value>().await
        && duration_acceptable(&data, lookup)
        && let Some(result) = parse_lrclib(Some(&data))
    {
        if is_synced(&result.kind) {
            return Some(result);
        }
        fallback = Some(result);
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

    let search_url = format!("{LRCLIB_BASE}/api/search?{}", search_params.join("&"));
    let response = match client.get(search_url).send().await {
        Ok(response) if response.status().as_u16() == 200 => response,
        _ => return fallback,
    };
    let items: Vec<serde_json::Value> = response.json().await.unwrap_or_default();
    let mut best_synced: Option<(i32, LyricsResult)> = None;
    let mut best_plain: Option<(i32, LyricsResult)> = None;
    for item in &items {
        if !duration_acceptable(item, lookup) {
            continue;
        }
        let Some(result) = parse_lrclib(Some(item)) else {
            continue;
        };
        let score = score_hit(&lrclib_hit(item), lookup);
        let slot = if is_synced(&result.kind) {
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

async fn fetch_lrcred(lookup: &LyricsLookup) -> Option<LyricsResult> {
    let query = format!("{} {}", lookup.artist, lookup.title);
    let search_url = format!(
        "{LRCRED_BASE}/search.json?q={}",
        urlencoding::encode(&query)
    );

    let hits: serde_json::Value = match http_client().get(search_url).send().await {
        Ok(response) if response.status().as_u16() == 200 => response.json().await.ok()?,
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
        if best
            .as_ref()
            .is_none_or(|(best_score, _)| score > *best_score)
        {
            best = Some((score, isrc.to_string()));
        }
    }

    let (score, isrc) = best?;
    if score < MIN_LYRICS_SCORE {
        return None;
    }
    for extension in ["ttml", "lrc"] {
        let url = format!("{LRCRED_BASE}/s/{}.{extension}", urlencoding::encode(&isrc));
        let response = match http_client().get(url).send().await {
            Ok(response) if response.status().as_u16() == 200 => response,
            _ => continue,
        };
        let Ok(text) = response.text().await else {
            continue;
        };
        if text.trim().is_empty() {
            continue;
        }
        return Some(LyricsResult {
            kind: extension.to_string(),
            text: text.trim().to_string(),
        });
    }
    None
}

fn clean_title(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0usize;
    for ch in s.chars() {
        match ch {
            '(' | '[' => {
                depth += 1;
                out.push(' ');
            }
            ')' | ']' => {
                depth = depth.saturating_sub(1);
                out.push(' ');
            }
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn lyric_lookup_variants(lookup: &LyricsLookup) -> Vec<LyricsLookup> {
    let clean = clean_title(&lookup.title);
    let mut variants: Vec<LyricsLookup> = Vec::new();
    let mut push = |artist: &str| {
        let artist = artist.trim();
        if artist.is_empty()
            || variants
                .iter()
                .any(|v| v.title == clean && v.artist == artist)
            || (clean == lookup.title.trim() && artist == lookup.artist.trim())
        {
            return;
        }
        variants.push(LyricsLookup {
            title: clean.clone(),
            artist: artist.to_string(),
            album: lookup.album.clone(),
            duration: lookup.duration,
        });
    };
    for artist in lookup.artist.split([',', ';']) {
        push(artist);
    }
    if clean != lookup.title.trim() {
        push(&lookup.artist);
    }
    variants.truncate(3);
    variants
}

async fn fetch_all(lookup: &LyricsLookup) -> Option<LyricsResult> {
    let mut set = tokio::task::JoinSet::new();
    macro_rules! spawn_provider {
        ($idx:expr, $f:ident) => {{
            let owned = lookup.clone();
            set.spawn(async move { ($idx, $f(&owned).await) });
        }};
    }
    spawn_provider!(0, fetch_lrclib);
    spawn_provider!(1, fetch_lrcred);
    let mut results: Vec<Option<LyricsResult>> = (0..2).map(|_| None).collect();
    while let Some(joined) = set.join_next().await {
        if let Ok((idx, hit)) = joined {
            if hit.as_ref().is_some_and(|h| is_synced(&h.kind)) {
                set.abort_all();
                return hit;
            }
            results[idx] = hit;
        }
    }
    for idx in [0, 1] {
        if let Some(hit) = results[idx].take() {
            return Some(hit);
        }
    }
    None
}

pub async fn fetch(lookup: &LyricsLookup) -> Option<LyricsResult> {
    if let Some(hit) = fetch_all(lookup).await {
        return Some(hit);
    }
    for variant in lyric_lookup_variants(lookup) {
        if let Some(hit) = fetch_all(&variant).await {
            return Some(hit);
        }
    }
    None
}
