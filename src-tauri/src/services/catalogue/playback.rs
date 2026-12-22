use std::path::PathBuf;

use crate::commands::types::*;

use super::service;
use super::stream::{self, PreparedAudio, PreparedStream};

pub async fn fetch_to_cache(video_id: &str) -> Result<PathBuf, String> {
    let service = service()?;
    let video_id = video_id.trim();
    if video_id.is_empty() {
        return Err("This track has no video id.".into());
    }
    stream::fetch_complete_file(&service.cache, &service.resolver, video_id).await
}

pub async fn prepare_for_playback(
    video_id: &str,
    start: f64,
    duration_hint: Option<f64>,
) -> Result<PreparedStream, String> {
    let service = service()?;
    if start <= 0.01 {
        if let Some(prepared) = service.take_prepared(video_id, start) {
            return Ok(prepared);
        }
        let inflight = service.inflight_for(video_id);
        if let Some(shared) = inflight {
            let _ = shared.await;
            if let Some(prepared) = service.take_prepared(video_id, start) {
                return Ok(prepared);
            }
        }
    }
    service.prepare(video_id, start, duration_hint).await
}

pub fn prepare_blocking(
    video_id: &str,
    start: f64,
    duration_hint: Option<f64>,
) -> Result<PreparedStream, String> {
    let service = service()?;
    service.prepare_blocking(video_id, start, duration_hint)
}

pub fn take_prebuffered(video_id: &str) -> Option<PreparedStream> {
    super::get().and_then(|service| service.take_prepared(video_id, 0.0))
}

pub fn discard_prebuffered(video_id: &str) {
    if let Some(service) = super::get() {
        service.discard_prepared(video_id);
    }
}

pub async fn catalogue_prebuffer(
    video_id: String,
    duration: Option<f64>,
) -> Result<CatalogueStreamInfo, String> {
    if !super::valid_video_id(&video_id) {
        return Err("invalid video id".into());
    }
    service()?.prebuffer(&video_id, duration).await
}

pub async fn catalogue_discard_prebuffer(video_id: String) -> Result<(), String> {
    if !super::valid_video_id(&video_id) {
        return Err("invalid video id".into());
    }
    discard_prebuffered(&video_id);
    Ok(())
}

pub async fn catalogue_stream(
    video_id: String,
    start: Option<f64>,
    duration: Option<f64>,
    generation: u64,
) -> Result<CatalogueStreamInfo, String> {
    if !super::valid_video_id(&video_id) {
        return Err("invalid video id".into());
    }
    let start = start
        .filter(|time| time.is_finite() && *time > 0.0)
        .unwrap_or(0.0);
    let prepared = prepare_for_playback(&video_id, start, duration).await?;
    let path = format!("ytm:{video_id}");
    let prepared_duration = prepared.duration.or(duration);

    match prepared.audio.clone() {
        PreparedAudio::Stream(session) => {
            crate::services::player::play_stream(path, session, prepared.start, generation)?;
        }
        PreparedAudio::File(file) => {
            let file = file.to_string_lossy().to_string();
            crate::services::player::play_cached_stream(
                path,
                file,
                (prepared.start > 0.0).then_some(prepared.start),
                generation,
            )?;
        }
    }

    Ok(CatalogueStreamInfo {
        video_id,
        duration: prepared_duration,
        cached: prepared.cached,
    })
}

pub async fn catalogue_crossfade_stream(
    video_id: String,
    _duration: Option<f64>,
    generation: u64,
    fade_secs: f64,
) -> Result<(), String> {
    if !super::valid_video_id(&video_id) {
        return Err("invalid video id".into());
    }
    let prepared =
        take_prebuffered(&video_id).ok_or_else(|| "the stream is not prebuffered".to_string())?;
    let path = format!("ytm:{video_id}");
    match prepared.audio.clone() {
        PreparedAudio::Stream(session) => crate::services::player::crossfade_stream(
            path,
            session,
            prepared.start,
            generation,
            fade_secs,
        ),
        PreparedAudio::File(file) => {
            let file = file.to_string_lossy().to_string();
            crate::services::player::crossfade_cached_stream(
                path,
                file,
                prepared.start,
                generation,
                fade_secs,
            )
        }
    }
}

pub async fn catalogue_seek_stream(
    video_id: String,
    time: f64,
    duration: Option<f64>,
    generation: u64,
    playing: bool,
    request_id: u64,
) -> Result<(), String> {
    if !super::valid_video_id(&video_id) {
        return Err("invalid video id".into());
    }
    if !time.is_finite() || time < 0.0 {
        return Err("invalid seek time".into());
    }
    let service = service()?;
    service.note_seek(generation, request_id);
    let prepared = service.prepare(&video_id, time, duration).await?;
    if !service.seek_is_current(generation, request_id) {
        return Ok(());
    }
    let path = format!("ytm:{video_id}");
    match prepared.audio.clone() {
        PreparedAudio::Stream(session) => crate::services::player::seek_stream_source(
            path,
            session,
            prepared.start,
            generation,
            playing,
        ),
        PreparedAudio::File(file) => {
            let file = file.to_string_lossy().to_string();
            crate::services::player::seek_cached_stream_source(
                path,
                file,
                prepared.start,
                generation,
                playing,
            )
        }
    }
}
