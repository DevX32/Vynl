use super::fetch::http_client;
use super::parse::{
    DURATION_HARD_REJECT_SECS, Hit, MIN_LYRICS_SCORE, is_lrc, lyrics_kind, score_hit,
    translation_lrc_from_paxsenix,
};
use crate::commands::types::{LyricsLookup, LyricsResult};

pub(super) async fn do_fetch_netease(lookup: &LyricsLookup) -> Option<LyricsResult> {
    let q = format!("{} {}", lookup.title.trim(), lookup.artist.trim())
        .trim()
        .to_string();
    if q.is_empty() {
        return None;
    }
    let url = format!(
        "https://music.163.com/api/cloudsearch/pc?s={}&type=1&limit=5&offset=0",
        urlencoding::encode(&q)
    );
    let resp = http_client()
        .get(&url)
        .header("Referer", "https://music.163.com/")
        .send()
        .await
        .ok()?;
    if resp.status().as_u16() != 200 {
        return None;
    }
    let data: serde_json::Value = resp.json().await.ok()?;
    let songs = data.pointer("/result/songs")?.as_array()?;
    let mut best: Option<(i32, i64)> = None;
    for s in songs {
        let id = s.get("id").and_then(|v| v.as_i64())?;
        let title = s.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let artist = s
            .pointer("/ar/0/name")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let dur = s.get("dt").and_then(|v| v.as_f64()).map(|d| d / 1000.0);
        let hit = Hit {
            title: title.into(),
            artist: artist.into(),
            duration: dur,
        };
        let score = score_hit(&hit, lookup);
        if lookup.duration > 0.0
            && let Some(d) = dur
            && (d - lookup.duration).abs() > DURATION_HARD_REJECT_SECS
        {
            continue;
        }
        if best.as_ref().is_none_or(|(sc, _)| score > *sc) {
            best = Some((score, id));
        }
    }
    let (score, id) = best?;
    if score < MIN_LYRICS_SCORE {
        return None;
    }
    let lurl = format!("https://music.163.com/api/song/lyric?id={id}&lv=1&kv=1&tv=-1");
    let lresp = http_client()
        .get(&lurl)
        .header("Referer", "https://music.163.com/")
        .send()
        .await
        .ok()?;
    if lresp.status().as_u16() != 200 {
        return None;
    }
    let ldata: serde_json::Value = lresp.json().await.ok()?;
    let lrc = ldata
        .pointer("/lrc/lyric")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let tlyric = ldata
        .pointer("/tlyric/lyric")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let translation = if tlyric.is_empty() {
        None
    } else {
        Some(tlyric.to_string())
    };
    if !lrc.is_empty() {
        return Some(LyricsResult {
            kind: crate::commands::types::LyricsKind::Lrc,
            text: lrc.to_string(),
            source: crate::commands::types::LyricsSource::Remote,
            file: None,
            translation,
        });
    }
    None
}

pub(super) async fn do_fetch_kugou(lookup: &LyricsLookup) -> Option<LyricsResult> {
    let kw = format!("{} - {}", lookup.artist.trim(), lookup.title.trim());
    if kw.trim() == "-" {
        return None;
    }
    let dur_ms = if lookup.duration > 0.0 {
        (lookup.duration * 1000.0).round() as i64
    } else {
        0
    };
    let url = format!(
        "https://lyrics.kugou.com/search?ver=1&man=yes&client=pc&keyword={}&duration={dur_ms}&hash=",
        urlencoding::encode(&kw)
    );
    let resp = http_client().get(&url).send().await.ok()?;
    if resp.status().as_u16() != 200 {
        return None;
    }
    let data: serde_json::Value = resp.json().await.ok()?;
    let cands = data.get("candidates")?.as_array()?;
    let mut best: Option<(i32, String, String)> = None;
    for c in cands {
        let id = c.get("id").and_then(|v| {
            v.as_i64()
                .map(|n| n.to_string())
                .or_else(|| v.as_str().map(|s| s.to_string()))
        })?;
        let accesskey = c
            .get("accesskey")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if accesskey.is_empty() {
            continue;
        }
        let title = c.get("song").and_then(|v| v.as_str()).unwrap_or("");
        let artist = c.get("singer").and_then(|v| v.as_str()).unwrap_or("");
        let dur = c
            .get("duration")
            .and_then(|v| v.as_f64())
            .map(|d| d / 1000.0);
        let hit = Hit {
            title: title.into(),
            artist: artist.into(),
            duration: dur,
        };
        let score = score_hit(&hit, lookup);
        if lookup.duration > 0.0
            && let Some(d) = dur
            && (d - lookup.duration).abs() > DURATION_HARD_REJECT_SECS
        {
            continue;
        }
        if best.as_ref().is_none_or(|(sc, _, _)| score > *sc) {
            best = Some((score, id, accesskey));
        }
    }
    let (score, id, accesskey) = best?;
    if score < MIN_LYRICS_SCORE {
        return None;
    }
    let dl = format!(
        "https://lyrics.kugou.com/download?ver=1&client=pc&id={}&accesskey={}&fmt=lrc&charset=utf8",
        urlencoding::encode(&id),
        urlencoding::encode(&accesskey)
    );
    let dresp = http_client().get(&dl).send().await.ok()?;
    if dresp.status().as_u16() != 200 {
        return None;
    }
    let ddata: serde_json::Value = dresp.json().await.ok()?;
    let b64 = ddata.get("content").and_then(|v| v.as_str()).unwrap_or("");
    if b64.is_empty() {
        return None;
    }
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    let text = String::from_utf8(bytes).ok()?;
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    Some(LyricsResult {
        kind: if is_lrc(text) {
            crate::commands::types::LyricsKind::Lrc
        } else {
            lyrics_kind(text)
        },
        text: text.to_string(),
        source: crate::commands::types::LyricsSource::Remote,
        file: None,
        translation: None,
    })
}

pub(super) async fn do_fetch_apple(lookup: &LyricsLookup) -> Option<LyricsResult> {
    let term = format!("{} {}", lookup.title.trim(), lookup.artist.trim())
        .trim()
        .to_string();
    if term.is_empty() {
        return None;
    }
    let url = format!(
        "https://itunes.apple.com/search?term={}&entity=song&limit=5",
        urlencoding::encode(&term)
    );
    let resp = http_client().get(&url).send().await.ok()?;
    if resp.status().as_u16() != 200 {
        return None;
    }
    let data: serde_json::Value = resp.json().await.ok()?;
    let results = data.get("results")?.as_array()?;
    let mut best: Option<(i32, i64)> = None;
    for r in results {
        let id = r.get("trackId").and_then(|v| v.as_i64())?;
        let title = r.get("trackName").and_then(|v| v.as_str()).unwrap_or("");
        let artist = r.get("artistName").and_then(|v| v.as_str()).unwrap_or("");
        let dur = r
            .get("trackTimeMillis")
            .and_then(|v| v.as_f64())
            .map(|d| d / 1000.0);
        let hit = Hit {
            title: title.into(),
            artist: artist.into(),
            duration: dur,
        };
        let score = score_hit(&hit, lookup);
        if lookup.duration > 0.0
            && let Some(d) = dur
            && (d - lookup.duration).abs() > DURATION_HARD_REJECT_SECS
        {
            continue;
        }
        if best.as_ref().is_none_or(|(sc, _)| score > *sc) {
            best = Some((score, id));
        }
    }
    let (score, id) = best?;
    if score < MIN_LYRICS_SCORE {
        return None;
    }
    let purl = format!("https://lyrics.paxsenix.org/apple-music/lyrics?id={id}");
    let presp = http_client().get(&purl).send().await.ok()?;
    if presp.status().as_u16() != 200 {
        return None;
    }
    let pdata: serde_json::Value = presp.json().await.ok()?;
    let ttml = pdata
        .get("ttmlContent")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let translation = translation_lrc_from_paxsenix(
        &pdata
            .get("metadata")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    );
    if !ttml.is_empty() {
        return Some(LyricsResult {
            kind: crate::commands::types::LyricsKind::Ttml,
            text: ttml.to_string(),
            source: crate::commands::types::LyricsSource::Remote,
            file: None,
            translation,
        });
    }
    let plain = pdata
        .get("plain")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    if !plain.is_empty() {
        return Some(LyricsResult {
            kind: crate::commands::types::LyricsKind::Txt,
            text: plain.to_string(),
            source: crate::commands::types::LyricsSource::Remote,
            file: None,
            translation,
        });
    }
    None
}
