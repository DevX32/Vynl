use super::fetch::http_client;
use super::parse::{is_lrc, translation_lrc_from_paxsenix};
pub(super) async fn search_netease(
    query: &str,
    track_name: Option<&str>,
    artist_name: Option<&str>,
) -> Vec<crate::commands::types::LrcSearchResult> {
    let q = if !query.trim().is_empty() {
        query.trim().to_string()
    } else {
        format!("{} {}", track_name.unwrap_or(""), artist_name.unwrap_or(""))
            .trim()
            .to_string()
    };
    if q.is_empty() {
        return vec![];
    }
    let url = format!(
        "https://music.163.com/api/cloudsearch/pc?s={}&type=1&limit=5&offset=0",
        urlencoding::encode(&q)
    );
    let resp = match http_client()
        .get(&url)
        .header("Referer", "https://music.163.com/")
        .send()
        .await
    {
        Ok(r) if r.status().as_u16() == 200 => r,
        _ => return vec![],
    };
    let data: serde_json::Value = match resp.json().await {
        Ok(v) => v,
        _ => return vec![],
    };
    let Some(songs) = data.pointer("/result/songs").and_then(|v| v.as_array()) else {
        return vec![];
    };
    let mut out = Vec::new();
    for s in songs.iter().take(5) {
        let Some(id) = s.get("id").and_then(|v| v.as_i64()) else {
            continue;
        };
        let lurl = format!("https://music.163.com/api/song/lyric?id={id}&lv=1&kv=1&tv=-1");
        let lresp = match http_client()
            .get(&lurl)
            .header("Referer", "https://music.163.com/")
            .send()
            .await
        {
            Ok(r) if r.status().as_u16() == 200 => r,
            _ => continue,
        };
        let ldata: serde_json::Value = match lresp.json().await {
            Ok(v) => v,
            _ => continue,
        };
        let lrc = ldata
            .pointer("/lrc/lyric")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if lrc.is_empty() {
            continue;
        }
        let tlyric = ldata
            .pointer("/tlyric/lyric")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let synced = is_lrc(&lrc);
        out.push(crate::commands::types::LrcSearchResult {
            id: format!("netease:{id}"),
            track_name: s
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            artist_name: s
                .pointer("/ar/0/name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            album_name: s
                .pointer("/al/name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            duration: s.get("dt").and_then(|v| v.as_f64()).unwrap_or(0.0) / 1000.0,
            instrumental: false,
            plain_lyrics: if synced { None } else { Some(lrc.clone()) },
            synced_lyrics: if synced { Some(lrc) } else { None },
            translation: if tlyric.is_empty() {
                None
            } else {
                Some(tlyric)
            },
            source: Some("NetEase".to_string()),
        });
    }
    out
}

pub(super) async fn search_kugou(
    query: &str,
    track_name: Option<&str>,
    artist_name: Option<&str>,
) -> Vec<crate::commands::types::LrcSearchResult> {
    let q = if !query.trim().is_empty() {
        query.trim().to_string()
    } else {
        format!(
            "{} - {}",
            artist_name.unwrap_or(""),
            track_name.unwrap_or("")
        )
        .trim()
        .trim_matches('-')
        .trim()
        .to_string()
    };
    if q.is_empty() {
        return vec![];
    }
    let url = format!(
        "https://lyrics.kugou.com/search?ver=1&man=yes&client=pc&keyword={}&duration=&hash=",
        urlencoding::encode(&q)
    );
    let resp = match http_client().get(&url).send().await {
        Ok(r) if r.status().as_u16() == 200 => r,
        _ => return vec![],
    };
    let data: serde_json::Value = match resp.json().await {
        Ok(v) => v,
        _ => return vec![],
    };
    let Some(cands) = data.get("candidates").and_then(|v| v.as_array()) else {
        return vec![];
    };
    let mut out = Vec::new();
    for c in cands.iter().take(5) {
        let id = c
            .get("id")
            .and_then(|v| {
                v.as_i64()
                    .map(|n| n.to_string())
                    .or_else(|| v.as_str().map(|s| s.to_string()))
            })
            .unwrap_or_default();
        let accesskey = c.get("accesskey").and_then(|v| v.as_str()).unwrap_or("");
        if id.is_empty() || accesskey.is_empty() {
            continue;
        }
        let dl = format!(
            "https://lyrics.kugou.com/download?ver=1&client=pc&id={}&accesskey={}&fmt=lrc&charset=utf8",
            urlencoding::encode(&id),
            urlencoding::encode(accesskey)
        );
        let dresp = match http_client().get(&dl).send().await {
            Ok(r) if r.status().as_u16() == 200 => r,
            _ => continue,
        };
        let ddata: serde_json::Value = match dresp.json().await {
            Ok(v) => v,
            _ => continue,
        };
        let b64 = ddata.get("content").and_then(|v| v.as_str()).unwrap_or("");
        if b64.is_empty() {
            continue;
        }
        use base64::Engine;
        let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b64) else {
            continue;
        };
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };
        let text = text.trim().to_string();
        if text.is_empty() {
            continue;
        }
        let synced = is_lrc(&text);
        out.push(crate::commands::types::LrcSearchResult {
            id: format!("kugou:{id}"),
            track_name: c
                .get("song")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            artist_name: c
                .get("singer")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            album_name: String::new(),
            duration: c.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0) / 1000.0,
            instrumental: false,
            plain_lyrics: if synced { None } else { Some(text.clone()) },
            synced_lyrics: if synced { Some(text) } else { None },
            translation: None,
            source: Some("Kugou".to_string()),
        });
    }
    out
}

pub(super) async fn search_apple(
    query: &str,
    track_name: Option<&str>,
    artist_name: Option<&str>,
) -> Vec<crate::commands::types::LrcSearchResult> {
    let q = if !query.trim().is_empty() {
        query.trim().to_string()
    } else {
        format!("{} {}", track_name.unwrap_or(""), artist_name.unwrap_or(""))
            .trim()
            .to_string()
    };
    if q.is_empty() {
        return vec![];
    }
    let url = format!(
        "https://itunes.apple.com/search?term={}&entity=song&limit=5",
        urlencoding::encode(&q)
    );
    let resp = match http_client().get(&url).send().await {
        Ok(r) if r.status().as_u16() == 200 => r,
        _ => return vec![],
    };
    let data: serde_json::Value = match resp.json().await {
        Ok(v) => v,
        _ => return vec![],
    };
    let Some(results) = data.get("results").and_then(|v| v.as_array()) else {
        return vec![];
    };
    let mut out = Vec::new();
    for r in results.iter().take(5) {
        let Some(id) = r.get("trackId").and_then(|v| v.as_i64()) else {
            continue;
        };
        let purl = format!("https://lyrics.paxsenix.org/apple-music/lyrics?id={id}");
        let presp = match http_client().get(&purl).send().await {
            Ok(r) if r.status().as_u16() == 200 => r,
            _ => continue,
        };
        let pdata: serde_json::Value = match presp.json().await {
            Ok(v) => v,
            _ => continue,
        };
        let ttml = pdata
            .get("ttmlContent")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let plain = pdata
            .get("plain")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let translation = translation_lrc_from_paxsenix(
            &pdata
                .get("metadata")
                .cloned()
                .unwrap_or(serde_json::Value::Null),
        );
        let (synced_lyrics, plain_lyrics) = if !ttml.is_empty() {
            (Some(ttml), None)
        } else if !plain.is_empty() {
            (None, Some(plain))
        } else {
            continue;
        };
        out.push(crate::commands::types::LrcSearchResult {
            id: format!("apple:{id}"),
            track_name: r
                .get("trackName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            artist_name: r
                .get("artistName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            album_name: r
                .get("collectionName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            duration: r
                .get("trackTimeMillis")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0)
                / 1000.0,
            instrumental: false,
            plain_lyrics,
            synced_lyrics,
            translation,
            source: Some("Apple Music".to_string()),
        });
    }
    out
}
