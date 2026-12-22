use crate::commands::types::{LyricsKind, LyricsLookup, LyricsResult};
use once_cell::sync::Lazy;
use regex::Regex;

pub(super) static LRC_TIMESTAMP_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^[ \t]*\[[ \t]*\d{1,3}:\d{1,2}(?::\d{1,4})?(?:[.,]\d{1,4})?[ \t]*\]").unwrap()
});
pub(super) static META_EXTRA_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\([^)]*\)|\[[^]]*\]").unwrap());

pub(super) const MIN_LYRICS_SCORE: i32 = 5;
pub(super) const DURATION_EXACT_SECS: f64 = 2.0;
pub(super) const DURATION_TOLERANCE_SECS: f64 = 5.0;
pub(super) const DURATION_HARD_REJECT_SECS: f64 = 12.0;

pub fn is_ttml(text: &str) -> bool {
    let bytes = text.as_bytes();
    for i in 0..bytes.len().saturating_sub(3) {
        if bytes[i] != b'<' {
            continue;
        }
        let (b1, b2, b3) = (bytes[i + 1], bytes[i + 2], bytes[i + 3]);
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

pub fn is_lrc(text: &str) -> bool {
    text.lines()
        .any(|line| LRC_TIMESTAMP_RE.is_match(line.trim_start()))
}

pub fn lyrics_kind(text: &str) -> LyricsKind {
    if is_ttml(text) {
        LyricsKind::Ttml
    } else if is_lrc(text) {
        LyricsKind::Lrc
    } else {
        LyricsKind::Txt
    }
}

pub(super) struct Hit {
    pub title: String,
    pub artist: String,
    pub duration: Option<f64>,
}

pub(super) fn lrclib_hit(data: &serde_json::Value) -> Hit {
    Hit {
        title: data["trackName"].as_str().unwrap_or("").to_string(),
        artist: data["artistName"].as_str().unwrap_or("").to_string(),
        duration: item_duration(data),
    }
}

pub(super) fn lrcred_hit(data: &serde_json::Value) -> Hit {
    Hit {
        title: data["title"].as_str().unwrap_or("").to_string(),
        artist: data["artist"].as_str().unwrap_or("").to_string(),
        duration: item_duration(data),
    }
}

pub(super) fn item_duration(data: &serde_json::Value) -> Option<f64> {
    data.get("duration")
        .and_then(|v| v.as_f64())
        .filter(|d| d.is_finite() && *d > 0.0)
}

pub(super) fn duration_acceptable(data: &serde_json::Value, lookup: &LyricsLookup) -> bool {
    if lookup.duration <= 0.0 {
        return true;
    }
    match item_duration(data) {
        Some(candidate) => (candidate - lookup.duration).abs() <= DURATION_HARD_REJECT_SECS,
        None => true,
    }
}

pub(super) fn normalize_meta(text: &str) -> String {
    let cleaned = META_EXTRA_RE.replace_all(text, " ");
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

pub(super) fn score_hit(hit: &Hit, lookup: &LyricsLookup) -> i32 {
    let title_lower = normalize_meta(&hit.title);
    let artist_lower = normalize_meta(&hit.artist);
    let lookup_title = normalize_meta(&lookup.title);
    let lookup_artist = normalize_meta(&lookup.artist);

    let title_match = if !lookup_title.is_empty() && !title_lower.is_empty() {
        if title_lower == lookup_title {
            10
        } else if title_lower.contains(&lookup_title) || lookup_title.contains(&title_lower) {
            5
        } else {
            0
        }
    } else {
        0
    };

    let artist_match = if !lookup_artist.is_empty() && !artist_lower.is_empty() {
        if artist_lower == lookup_artist {
            10
        } else if artist_lower.contains(&lookup_artist) || lookup_artist.contains(&artist_lower) {
            5
        } else {
            0
        }
    } else {
        0
    };

    let duration_match = match (hit.duration, lookup.duration > 0.0) {
        (Some(candidate), true) => {
            let diff = (candidate - lookup.duration).abs();
            if diff <= DURATION_EXACT_SECS {
                10
            } else if diff <= DURATION_TOLERANCE_SECS {
                5
            } else {
                -20
            }
        }
        _ => 0,
    };

    if !lookup_title.is_empty() && title_match == 0 {
        return -100;
    }
    if !lookup_artist.is_empty() && artist_match == 0 {
        return -100;
    }

    title_match + artist_match + duration_match
}

pub(super) fn is_synced_kind(kind: &crate::commands::types::LyricsKind) -> bool {
    matches!(
        kind,
        crate::commands::types::LyricsKind::Lrc | crate::commands::types::LyricsKind::Ttml
    )
}

pub(super) fn parse_lrclib_response(data: Option<&serde_json::Value>) -> Option<LyricsResult> {
    let data = data?;
    let synced = data["syncedLyrics"]
        .as_str()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let plain = data["plainLyrics"]
        .as_str()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());

    if let Some(t) = synced {
        return Some(LyricsResult {
            kind: crate::commands::types::LyricsKind::Lrc,
            text: t,
            source: crate::commands::types::LyricsSource::Remote,
            file: None,
            translation: None,
        });
    }
    plain.map(|t| LyricsResult {
        kind: crate::commands::types::LyricsKind::Txt,
        text: t,
        source: crate::commands::types::LyricsSource::Remote,
        file: None,
        translation: None,
    })
}

pub(super) fn ms_lrc_ts(ms: f64) -> String {
    if !ms.is_finite() || ms < 0.0 {
        return "[00:00.00]".into();
    }
    let total_cs = (ms / 10.0).round() as u64;
    let cs = total_cs % 100;
    let s = (total_cs / 100) % 60;
    let m = total_cs / 6000;
    format!("[{m:02}:{s:02}.{cs:02}]")
}

pub(super) fn translation_lrc_from_paxsenix(meta: &serde_json::Value) -> Option<String> {
    let lines = meta.pointer("/translations/0/lines")?.as_array()?;
    let mut out = Vec::new();
    for l in lines {
        let text = l.get("text").and_then(|v| v.as_str()).unwrap_or("").trim();
        if text.is_empty() {
            continue;
        }
        let ts = l
            .get("timestamp")
            .and_then(|v| v.as_f64())
            .or_else(|| l.get("starttime").and_then(|v| v.as_f64()))
            .unwrap_or(0.0);
        out.push(format!("{}{}", ms_lrc_ts(ts), text));
    }
    if out.is_empty() {
        None
    } else {
        Some(out.join("\n"))
    }
}

pub(super) fn is_instrumental_line(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() {
        return true;
    }
    let stripped = t
        .trim_matches(|c: char| {
            matches!(
                c,
                '[' | ']'
                    | '('
                    | ')'
                    | '{'
                    | '}'
                    | '<'
                    | '>'
                    | '*'
                    | ' '
                    | '\t'
                    | ':'
                    | ';'
                    | ','
                    | '.'
                    | '\''
                    | '"'
                    | '`'
                    | '~'
                    | '-'
                    | '_'
                    | '!'
                    | '?'
                    | '/'
                    | '\\'
                    | '|'
                    | '#'
                    | '%'
                    | '\u{3010}'
                    | '\u{3011}'
                    | '\u{ff08}'
                    | '\u{ff09}'
                    | '\u{00b7}'
                    | '\u{2026}'
                    | '\u{ff5e}'
                    | '\u{2013}'
                    | '\u{2014}'
                    | '\u{266a}'
                    | '\u{266b}'
                    | '\u{2669}'
                    | '\u{266c}'
            )
        })
        .trim();
    if stripped.is_empty() {
        return true;
    }
    let lower = stripped.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "instrumental"
            | "inst"
            | "intro"
            | "outro"
            | "interlude"
            | "solo"
            | "break"
            | "bridge"
            | "silence"
            | "music"
            | "no lyrics"
            | "end of song"
    ) || lower.starts_with("instrumental ")
        || lower.starts_with("music ")
        || lower.ends_with(" solo")
        || lower.ends_with(" break")
        || lower.ends_with(" interlude")
}

pub async fn translate_lines(
    lines: &[String],
    target_lang: &str,
) -> Result<Vec<Option<String>>, String> {
    if lines.is_empty() {
        return Ok(vec![]);
    }
    let target = target_lang.trim();
    if target.is_empty() {
        return Err("missing target language".into());
    }
    let client = super::fetch::http_client();
    let mut out: Vec<Option<String>> = vec![None; lines.len()];
    let mut idx: Vec<usize> = Vec::new();
    let mut qs: Vec<String> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        if t.is_empty() || is_instrumental_line(t) {
            continue;
        }
        idx.push(i);
        qs.push(t.to_string());
    }
    for (batch_pos, batch_idx) in idx.chunks(40).enumerate() {
        let batch_qs = &qs[batch_pos * 40..batch_pos * 40 + batch_idx.len()];
        let mut params: Vec<(String, String)> = vec![
            ("client".into(), "dict-chrome-ex".into()),
            ("sl".into(), "auto".into()),
            ("tl".into(), target.into()),
        ];
        for q in batch_qs {
            params.push(("q".into(), q.clone()));
        }
        let resp = client
            .get("https://clients5.google.com/translate_a/t")
            .query(&params)
            .send()
            .await
            .map_err(|e| format!("translation request failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!(
                "translation request failed: HTTP {}",
                resp.status().as_u16()
            ));
        }
        let body = resp
            .json::<serde_json::Value>()
            .await
            .map_err(|e| format!("translation response could not be parsed: {e}"))?;
        let Some(arr) = body.as_array() else {
            continue;
        };
        for (j, item) in arr.iter().enumerate() {
            let Some(line_i) = batch_idx.get(j).copied() else {
                continue;
            };
            let translated = item
                .get(0)
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let detected = item.get(1).and_then(|v| v.as_str()).unwrap_or("");
            if detected.eq_ignore_ascii_case(target) {
                continue;
            }
            if let Some(t) = translated
                && t != lines[line_i].trim()
            {
                out[line_i] = Some(t);
            }
        }
    }
    Ok(out)
}
