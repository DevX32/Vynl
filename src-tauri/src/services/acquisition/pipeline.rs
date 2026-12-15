use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use tauri::Emitter;
use tokio::io::AsyncWriteExt;
use tokio::sync::{Mutex, Semaphore};

use crate::commands::types::*;
use crate::services::{local::history, media::audio};

use super::finalize::{
    move_tagged_to_output, process_lyrics_lookup, record_failure, verify_track_duration,
};
use super::fs::final_output_path;
use super::media::{CoverMap, emit_track, fetch_cover_now};
use super::paths::{audio_format_ext, keep_native, tmp_dir};
use super::request::{is_safe_candidate_url, sanitize_key_component};
use super::search::search_and_rank_candidates;
use super::tagging::tag;
use super::{CANCELLED_DOWNLOAD, DOWNLOAD_WORKERS, ProcessResult, TEMP_KEY_GEN};

fn vynlmusic() -> &'static vynlmusic::YtMusic {
    static CLIENT: std::sync::OnceLock<vynlmusic::YtMusic> = std::sync::OnceLock::new();
    CLIENT.get_or_init(vynlmusic::YtMusic::anonymous)
}

fn video_id_from_url(url: &str) -> Option<String> {
    let parsed = reqwest::Url::parse(url).ok()?;
    let host = parsed.host_str()?;
    if host == "youtu.be" {
        let id = parsed.path().trim_start_matches('/').to_string();
        return (!id.is_empty()).then_some(id);
    }
    if host.contains("youtube.com") {
        if let Some(id) = parsed
            .query_pairs()
            .find(|(k, _)| k == "v")
            .map(|(_, v)| v.to_string())
            && !id.is_empty()
        {
            return Some(id);
        }
        let p = parsed.path();
        for prefix in ["/shorts/", "/embed/"] {
            if let Some(rest) = p.strip_prefix(prefix) {
                let id = rest.trim_matches('/').to_string();
                if !id.is_empty() {
                    return Some(id);
                }
            }
        }
    }
    None
}

fn find_stream_output(dir: &Path, download_key: &str) -> Option<PathBuf> {
    let prefix = format!("{download_key}.stream.");
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with(&prefix) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() || meta.len() == 0 {
            continue;
        }
        let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
        if best.as_ref().is_none_or(|(t, _)| modified >= *t) {
            best = Some((modified, entry.path()));
        }
    }
    best.map(|(_, p)| p)
}

fn download_http_client() -> &'static reqwest::Client {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

async fn download_range_part(
    url: &str,
    ua: &str,
    dest: &Path,
    start: u64,
    end: u64,
    written: &Arc<std::sync::atomic::AtomicU64>,
) -> Result<(), String> {
    let resp = download_http_client()
        .get(url)
        .header("User-Agent", ua)
        .header("Accept", "*/*")
        .header("Range", format!("bytes={start}-{end}"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status() != reqwest::StatusCode::PARTIAL_CONTENT {
        return Err(format!("range unsupported: {}", resp.status()));
    }
    let mut file = tokio::fs::File::create(dest)
        .await
        .map_err(|e| e.to_string())?;
    let mut got: u64 = 0;
    let expected = end - start + 1;
    let mut resp = resp;
    let started = std::time::Instant::now();
    loop {
        if started.elapsed() > std::time::Duration::from_secs(900) {
            return Err("download timed out".into());
        }
        let chunk =
            match tokio::time::timeout(std::time::Duration::from_secs(30), resp.chunk()).await {
                Ok(Ok(chunk)) => chunk,
                Ok(Err(e)) => return Err(e.to_string()),
                Err(_) => return Err("stream stalled".into()),
            };
        let Some(chunk) = chunk else { break };
        if CANCELLED_DOWNLOAD.load(Ordering::Relaxed) {
            let _ = tokio::fs::remove_file(dest).await;
            return Err("cancelled".into());
        }
        got += chunk.len() as u64;
        written.fetch_add(chunk.len() as u64, Ordering::Relaxed);
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
    }
    file.flush().await.map_err(|e| e.to_string())?;
    if got != expected {
        return Err(format!("range truncated: {got}/{expected} bytes"));
    }
    Ok(())
}

async fn download_via_vynlmusic(
    url: &str,
    dest: &Path,
    progress: &(dyn Fn(f64) + Send + Sync),
) -> Result<(), String> {
    let id = video_id_from_url(url).ok_or_else(|| "not a supported track link".to_string())?;
    let format = vynlmusic()
        .best_audio(&id)
        .await
        .map_err(|e| e.to_string())?;
    let total = format.content_length.unwrap_or(0);

    if total >= 256 * 1024 {
        const PARTS: u64 = 4;
        let part_size = total / PARTS;
        let written = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let mut handles = Vec::new();
        let mut parts: Vec<PathBuf> = Vec::new();
        for i in 0..PARTS {
            let start = i * part_size;
            let end = if i == PARTS - 1 {
                total - 1
            } else {
                (i + 1) * part_size - 1
            };
            let part_path = dest.with_extension(format!("part{i}"));
            let url = format.url.clone();
            let ua = format.user_agent;
            let written = Arc::clone(&written);
            let p = part_path.clone();
            parts.push(part_path);
            handles.push(tokio::spawn(async move {
                download_range_part(&url, ua, &p, start, end, &written).await
            }));
        }
        let mut last_pct = -1.0f64;
        loop {
            let done = handles.iter().all(|h| h.is_finished());
            let bytes = written.load(Ordering::Relaxed);
            let pct = (bytes as f64 * 100.0 / total as f64).min(100.0);
            if pct - last_pct >= 1.0 {
                last_pct = pct;
                progress(pct);
            }
            if done {
                break;
            }
            if CANCELLED_DOWNLOAD.load(Ordering::Relaxed) {
                for h in &handles {
                    h.abort();
                }
                for p in &parts {
                    let _ = tokio::fs::remove_file(p).await;
                }
                let _ = tokio::fs::remove_file(dest).await;
                return Err("cancelled".into());
            }
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
        let mut ok = true;
        let mut err = String::new();
        for h in handles {
            match h.await {
                Ok(Ok(())) => {}
                Ok(Err(e)) => {
                    ok = false;
                    err = e;
                }
                Err(e) => {
                    ok = false;
                    err = e.to_string();
                }
            }
        }
        if ok {
            let mut out = tokio::fs::File::create(dest)
                .await
                .map_err(|e| e.to_string())?;
            for p in &parts {
                let mut f = tokio::fs::File::open(p).await.map_err(|e| e.to_string())?;
                tokio::io::copy(&mut f, &mut out)
                    .await
                    .map_err(|e| e.to_string())?;
                let _ = tokio::fs::remove_file(p).await;
            }
            out.flush().await.map_err(|e| e.to_string())?;
            return Ok(());
        }
        for p in &parts {
            let _ = tokio::fs::remove_file(p).await;
        }
        let _ = tokio::fs::remove_file(dest).await;
        if err.contains("cancelled") || CANCELLED_DOWNLOAD.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
    }

    let mut resp = download_http_client()
        .get(&format.url)
        .header("User-Agent", format.user_agent)
        .header("Accept", "*/*")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("stream request failed: {}", resp.status()));
    }
    let mut file = tokio::fs::File::create(dest)
        .await
        .map_err(|e| e.to_string())?;
    let mut written: u64 = 0;
    let mut last_pct = -1.0f64;
    let started = std::time::Instant::now();
    loop {
        if started.elapsed() > std::time::Duration::from_secs(900) {
            return Err("download timed out".into());
        }
        let chunk =
            match tokio::time::timeout(std::time::Duration::from_secs(30), resp.chunk()).await {
                Ok(Ok(chunk)) => chunk,
                Ok(Err(e)) => return Err(e.to_string()),
                Err(_) => return Err("stream stalled".into()),
            };
        let Some(chunk) = chunk else { break };
        if CANCELLED_DOWNLOAD.load(Ordering::Relaxed) {
            let _ = tokio::fs::remove_file(dest).await;
            return Err("cancelled".into());
        }
        written += chunk.len() as u64;
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        if total > 0 {
            let pct = (written as f64 * 100.0 / total as f64).min(100.0);
            if pct - last_pct >= 1.0 {
                last_pct = pct;
                progress(pct);
            }
        }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    if written == 0 {
        return Err("empty stream".into());
    }
    if total > 0 && written != total {
        return Err(format!("stream truncated: {written}/{total} bytes"));
    }
    Ok(())
}

pub(super) async fn download_track(
    track: &TrackMeta,
    candidates: &[SearchCandidate],
    picked: Option<usize>,
    settings: &Settings,
    user_data_dir: &Path,
    _generation: u64,
    track_event: impl Fn(&TrackMeta, TrackStatus, f64, Option<&str>) + Send + Sync + 'static,
) -> ProcessResult {
    let tmp = tmp_dir(user_data_dir);
    let ext = audio_format_ext(&settings.format);
    let download_key = format!(
        "{}-{}",
        sanitize_key_component(&track.id),
        TEMP_KEY_GEN.fetch_add(1, Ordering::Relaxed)
    );
    let mut raw_path = tmp.join(format!("{}.{}", download_key, ext));
    let mut stream_path = tmp.join(format!("{}.stream", download_key));

    for f in [&raw_path, &stream_path] {
        let _ = std::fs::remove_file(f);
    }

    let start = picked.unwrap_or(0);
    let attempts: Vec<&SearchCandidate> = candidates.iter().skip(start).collect();
    if attempts.is_empty() {
        return ProcessResult {
            ok: false,
            message: "No matching result found to download.".into(),
            raw_path: None,
            used_url: None,
        };
    }

    let mut failures: Vec<String> = Vec::new();
    let track_event = Arc::new(track_event);

    for cand in &attempts {
        if CANCELLED_DOWNLOAD.load(Ordering::Relaxed) {
            break;
        }
        if !is_safe_candidate_url(&cand.url) {
            failures.push(format!("rejected unsafe source URL: {}", cand.url));
            continue;
        }

        let source_label = match cand.source {
            MatchSource::YouTubeMusic => "youtube music",
            MatchSource::YouTube => "youtube",
        };
        let msg = match &cand.channel {
            Some(ch) => format!("{} — {}", source_label, ch),
            None => source_label.to_string(),
        };
        track_event(track, TrackStatus::Searching, 0.0, Some(&msg));
        track_event(
            track,
            TrackStatus::Downloading,
            0.0,
            Some("downloading stream…"),
        );

        let _ = std::fs::remove_file(&stream_path);
        let _ = std::fs::remove_file(&raw_path);

        let dl = download_via_vynlmusic(&cand.url, &stream_path, &|pct| {
            track_event(track, TrackStatus::Downloading, pct, None);
        })
        .await;
        if let Err(e) = dl {
            let _ = std::fs::remove_file(&stream_path);
            if e == "cancelled" || CANCELLED_DOWNLOAD.load(Ordering::Relaxed) {
                break;
            }
            let mut ytdlp_ok = false;
            if let Some(ytdlp) = super::process::resolve_tool("yt-dlp", user_data_dir) {
                let mut cmd = crate::services::common::process::hidden_tokio(
                    tokio::process::Command::new(&ytdlp),
                );
                let template = format!("{}.%(ext)s", stream_path.to_string_lossy());
                cmd.args(["--no-playlist", "-f", "bestaudio/best", "-o"])
                    .arg(&template)
                    .arg("--")
                    .arg(&cand.url)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::piped());
                cmd.kill_on_drop(true);
                let ytdlp_out =
                    tokio::time::timeout(std::time::Duration::from_secs(300), cmd.output()).await;
                if let Ok(Ok(out)) = ytdlp_out {
                    if out.status.success() && stream_path.exists() {
                        ytdlp_ok = true;
                    } else if out.status.success()
                        && let Some(found) = find_stream_output(&tmp, &download_key)
                    {
                        stream_path = found;
                        ytdlp_ok = true;
                    } else {
                        let stderr = String::from_utf8_lossy(&out.stderr);
                        let line = stderr
                            .lines()
                            .rev()
                            .find(|l| !l.trim().is_empty())
                            .unwrap_or("yt-dlp failed")
                            .trim()
                            .to_string();
                        failures.push(format!("{e}; yt-dlp: {line}"));
                    }
                } else if ytdlp_out.is_err() {
                    failures.push(format!("{e}; yt-dlp: timed out"));
                } else {
                    failures.push(e.clone());
                }
            } else {
                failures.push(e);
            }
            if !ytdlp_ok {
                let _ = std::fs::remove_file(&stream_path);
                continue;
            }
        }

        track_event(
            track,
            TrackStatus::Processing,
            100.0,
            Some(if keep_native(&settings.format) {
                "packaging original audio…"
            } else {
                "encoding audio…"
            }),
        );

        let bitrate = settings.bitrate.filter(|b| *b > 0).map(|b| b as u32);
        let keep = keep_native(&settings.format);
        let encoded = if keep {
            let remux_src = stream_path.clone();
            let remux_dest = raw_path.clone();
            let remux = tokio::task::spawn_blocking(move || {
                crate::services::media::opusmux::remux(&remux_src, &remux_dest).map(|_| ())
            })
            .await
            .map_err(|e| format!("Remux task failed: {e}"))
            .and_then(|r| r);
            match remux {
                Ok(()) => Ok(()),
                Err(remux_error) => {
                    log::error!(
                        "opusmux refused the source ({remux_error}); transcoding to mp3 instead"
                    );
                    let fallback_src = stream_path.clone();
                    let mp3_dest = raw_path.with_extension("mp3");
                    let transcode_dest = mp3_dest.clone();
                    let encoded_mp3 = tokio::task::spawn_blocking(move || {
                        audio::transcode_to_mp3(
                            &fallback_src,
                            &transcode_dest,
                            bitrate,
                            Some(&CANCELLED_DOWNLOAD),
                        )
                    })
                    .await
                    .map_err(|e| format!("Encoding task failed: {e}"))
                    .and_then(|r| r);
                    if encoded_mp3.is_ok() {
                        raw_path = mp3_dest;
                    }
                    encoded_mp3
                }
            }
        } else {
            let transcode_src = stream_path.clone();
            let transcode_dest = raw_path.clone();
            tokio::task::spawn_blocking(move || {
                audio::transcode_to_mp3(
                    &transcode_src,
                    &transcode_dest,
                    bitrate,
                    Some(&CANCELLED_DOWNLOAD),
                )
            })
            .await
            .map_err(|e| format!("Encoding task failed: {e}"))
            .and_then(|r| r)
        };

        let _ = std::fs::remove_file(&stream_path);
        match encoded {
            Ok(()) => {
                track_event(
                    track,
                    TrackStatus::Processing,
                    100.0,
                    Some("verifying length…"),
                );
                if let Some(err_msg) = verify_track_duration(&raw_path, track).await {
                    let _ = std::fs::remove_file(&raw_path);
                    failures.push(err_msg);
                    continue;
                }
                return ProcessResult {
                    ok: true,
                    message: String::new(),
                    raw_path: Some(raw_path.to_string_lossy().to_string()),
                    used_url: Some(cand.url.clone()),
                };
            }
            Err(e) => {
                let _ = std::fs::remove_file(&raw_path);
                if CANCELLED_DOWNLOAD.load(Ordering::Relaxed) {
                    break;
                }
                failures.push(e);
                continue;
            }
        }
    }

    let _ = std::fs::remove_file(&stream_path);
    let _ = std::fs::remove_file(&raw_path);
    ProcessResult {
        ok: false,
        message: failures
            .last()
            .cloned()
            .unwrap_or_else(|| "Unknown error".into()),
        raw_path: None,
        used_url: None,
    }
}

pub(super) enum TrackOutcome {
    Done,
    Skipped,
    Cancelled,
    Failed {
        message: String,
        used_url: Option<String>,
    },
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn process_track(
    idx: usize,
    collection: &Collection,
    settings: &Settings,
    user_data_dir: &Path,
    tmp: &Path,
    opts_matches: Option<&HashMap<String, Vec<SearchCandidate>>>,
    opts_picks: Option<&HashMap<String, i64>>,
    skip_ids: &HashSet<String>,
    ytdlp: &str,
    app: &tauri::AppHandle,
    prefetched_covers: &CoverMap,
    history_lookup: &history::HistoryLookup,
    generation: u64,
) -> TrackOutcome {
    let track = &collection.tracks[idx];

    if !skip_ids.is_empty() && skip_ids.contains(&track.id) {
        emit_track(
            app,
            track,
            TrackStatus::Skipped,
            0.0,
            Some("already synced"),
        );
        return TrackOutcome::Skipped;
    }

    let final_path = final_output_path(track, settings);

    if final_path.exists() && !settings.overwrite {
        emit_track(app, track, TrackStatus::Skipped, 0.0, None);
        return TrackOutcome::Skipped;
    }

    if !settings.overwrite && history_lookup.has_downloaded_same_song(&track.title, &track.artist) {
        emit_track(
            app,
            track,
            TrackStatus::Skipped,
            0.0,
            Some("already downloaded"),
        );
        return TrackOutcome::Skipped;
    }

    let has_cached_match = opts_matches
        .map(|m| m.contains_key(&track.id))
        .unwrap_or(false);

    if !has_cached_match {
        emit_track(
            app,
            track,
            TrackStatus::Searching,
            0.0,
            Some("finding matchesΓÇª"),
        );
    }

    let picked = opts_picks
        .and_then(|p| p.get(&track.id))
        .map(|&i| i as usize);

    let candidates =
        search_and_rank_candidates(ytdlp, track, opts_matches, picked, user_data_dir).await;

    let lyrics_task = {
        let track = track.clone();
        let user_data_dir = user_data_dir.to_path_buf();
        tokio::spawn(async move {
            tokio::time::timeout(
                std::time::Duration::from_secs(5),
                process_lyrics_lookup(&track, &user_data_dir),
            )
            .await
            .unwrap_or_default()
        })
    };
    let cover_task = {
        let prefetched = prefetched_covers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&track.id)
            .cloned();
        let track = track.clone();
        let collection = collection.clone();
        let tmp = tmp.to_path_buf();
        tokio::spawn(async move {
            match prefetched {
                Some(Some(cover)) => Some(cover),
                _ => fetch_cover_now(&track, &collection, &tmp).await,
            }
        })
    };

    let app_for_dl = app.clone();
    let result = download_track(
        track,
        &candidates,
        picked,
        settings,
        user_data_dir,
        generation,
        move |t, s, p, m| emit_track(&app_for_dl, t, s, p, m),
    )
    .await;

    if CANCELLED_DOWNLOAD.load(Ordering::Relaxed) {
        emit_track(app, track, TrackStatus::Cancelled, 0.0, None);
        return TrackOutcome::Cancelled;
    }

    if !result.ok {
        return TrackOutcome::Failed {
            message: result.message,
            used_url: result.used_url,
        };
    }

    emit_track(app, track, TrackStatus::Processing, 100.0, None);

    let raw_path = match result.raw_path {
        Some(path) => PathBuf::from(path),
        None => {
            return TrackOutcome::Failed {
                message: "download finished but no file was produced".into(),
                used_url: result.used_url,
            };
        }
    };
    let used_url = result.used_url.clone();

    let cover_path = cover_task.await.unwrap_or(None);

    let (lyrics_text, lyrics_sidecar) = lyrics_task.await.unwrap_or_default();

    let mut tagged_file = raw_path.clone();
    let raw_ext = raw_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_else(|| audio_format_ext(&settings.format));
    tagged_file.set_extension(format!("tagged.{raw_ext}"));

    {
        let cover_str = cover_path.as_ref().map(|p| p.to_string_lossy().to_string());
        let cover_arg = cover_str.as_deref();
        match tag(
            &raw_path.to_string_lossy(),
            &tagged_file.to_string_lossy(),
            track,
            cover_arg,
            lyrics_text.as_deref(),
        )
        .await
        {
            Ok(()) => {}
            Err(_) if CANCELLED_DOWNLOAD.load(Ordering::Relaxed) => {
                if let Some(cp) = &cover_path {
                    let _ = std::fs::remove_file(cp);
                }
                emit_track(app, track, TrackStatus::Cancelled, 0.0, None);
                return TrackOutcome::Cancelled;
            }
            Err(_) => {
                emit_track(
                    app,
                    track,
                    TrackStatus::Processing,
                    100.0,
                    Some("tagging failed, saving untaggedΓÇª"),
                );
                tagged_file = raw_path.clone();
            }
        }
    }

    if let Some(cp) = &cover_path {
        let _ = std::fs::remove_file(cp);
    }

    if CANCELLED_DOWNLOAD.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(&tagged_file);
        let _ = std::fs::remove_file(&raw_path);
        emit_track(app, track, TrackStatus::Cancelled, 0.0, None);
        return TrackOutcome::Cancelled;
    }

    let mut final_path = final_path;
    if let Some(ext) = tagged_file.extension() {
        final_path.set_extension(ext);
    }

    match move_tagged_to_output(
        &tagged_file,
        &final_path,
        track,
        lyrics_sidecar
            .as_ref()
            .map(|(ext, text)| (*ext, text.as_str())),
        user_data_dir,
        collection,
        used_url.as_deref(),
        settings.overwrite,
    )
    .await
    {
        Ok(()) => {
            emit_track(app, track, TrackStatus::Done, 100.0, None);
            TrackOutcome::Done
        }
        Err(e) => TrackOutcome::Failed {
            message: e,
            used_url,
        },
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn run_pass(
    queue: Arc<Mutex<VecDeque<usize>>>,
    collection: &Collection,
    settings: &Settings,
    user_data_dir: &Path,
    tmp: &Path,
    opts_matches: Option<&HashMap<String, Vec<SearchCandidate>>>,
    opts_picks: Option<&HashMap<String, i64>>,
    skip_ids: &HashSet<String>,
    ytdlp: &str,
    app_handle: &tauri::AppHandle,
    prefetched_covers: &CoverMap,
    summary: &Arc<Mutex<DownloadSummary>>,
    generation: u64,
    is_final_attempt: bool,
    retry_out: &Arc<Mutex<Vec<usize>>>,
) {
    let semaphore = Arc::new(Semaphore::new(DOWNLOAD_WORKERS));
    let history_lookup = Arc::new(history::HistoryLookup::load(user_data_dir));
    let mut handles = Vec::new();

    for _ in 0..DOWNLOAD_WORKERS {
        let queue = Arc::clone(&queue);
        let semaphore = Arc::clone(&semaphore);
        let summary = Arc::clone(summary);
        let retry_out = Arc::clone(retry_out);
        let collection = collection.clone();
        let settings = settings.clone();
        let user_data_dir = user_data_dir.to_path_buf();
        let tmp = tmp.to_path_buf();
        let opts_matches = opts_matches.cloned();
        let opts_picks = opts_picks.cloned();
        let skip_ids = skip_ids.clone();
        let ytdlp = ytdlp.to_string();
        let app = app_handle.clone();
        let prefetched_covers = Arc::clone(prefetched_covers);
        let history_lookup = Arc::clone(&history_lookup);

        handles.push(tokio::spawn(async move {
            let _permit = match semaphore.acquire().await {
                Ok(p) => p,
                Err(_) => return,
            };
            loop {
                if CANCELLED_DOWNLOAD.load(Ordering::Relaxed) {
                    break;
                }
                let idx = {
                    let mut q = queue.lock().await;
                    q.pop_front()
                };
                let idx = match idx {
                    Some(i) => i,
                    None => break,
                };

                let outcome = process_track(
                    idx,
                    &collection,
                    &settings,
                    &user_data_dir,
                    &tmp,
                    opts_matches.as_ref(),
                    opts_picks.as_ref(),
                    &skip_ids,
                    &ytdlp,
                    &app,
                    &prefetched_covers,
                    &history_lookup,
                    generation,
                )
                .await;

                let track = &collection.tracks[idx];
                match outcome {
                    TrackOutcome::Done => {
                        summary.lock().await.done += 1;
                    }
                    TrackOutcome::Skipped => {
                        summary.lock().await.skipped += 1;
                    }
                    TrackOutcome::Cancelled => {
                        summary.lock().await.cancelled = true;
                    }
                    TrackOutcome::Failed { message, used_url } => {
                        if is_final_attempt {
                            summary.lock().await.failed += 1;
                            emit_track(&app, track, TrackStatus::Error, 0.0, Some(&message));
                            let final_path = final_output_path(track, &settings);
                            record_failure(
                                &user_data_dir,
                                track,
                                &final_path,
                                used_url.as_deref(),
                                &message,
                            );
                        } else {
                            emit_track(&app, track, TrackStatus::Queued, 0.0, Some("retryingΓÇª"));
                            retry_out.lock().await.push(idx);
                        }
                    }
                }
                {
                    let s = summary.lock().await;
                    let _ = app.emit("vynl:dl", DownloadEvent::Summary { payload: s.clone() });
                }
            }
        }));
    }

    for h in handles {
        let _ = h.await;
    }
}
