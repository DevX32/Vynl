use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::commands::types::*;
use crate::services::media::audio;

use super::super::finalize::verify_track_duration;
use super::super::paths::{audio_format_ext, keep_native, tmp_dir};
use super::super::request::{is_safe_candidate_url, sanitize_key_component};
use super::super::{CANCELLED_DOWNLOAD, ProcessResult, TEMP_KEY_GEN};
use super::stream::{download_via_vynlmusic, find_stream_output};

pub(crate) async fn download_track(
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

    let attempts: Vec<&SearchCandidate> = match picked {
        Some(index) => candidates.get(index).into_iter().collect(),
        None => candidates.iter().collect(),
    };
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
            if let Some(ytdlp) = super::super::process::resolve_tool("yt-dlp", user_data_dir) {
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
