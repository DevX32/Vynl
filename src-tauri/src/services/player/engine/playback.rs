use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::Duration;

use rodio::DeviceSinkBuilder;

use crate::services::player::track::{
    FadingOut, TrackInput, apply_pending_pause, open_track, seek_sink,
};
use crate::services::player::{PAUSED, VOLUME, scale_volume};

use super::CmdOutcome;
use super::ops::{
    SWITCH_FADE_SECS, begin_crossfade, install_source, seek_floor_for, stop_fading_out,
};
use super::thread::EngineState;
use super::{PlayStreamRequest, PlayerResp};

pub(super) fn play(
    state: &mut EngineState,
    path: String,
    seek_to: Option<f64>,
    generation: u64,
    reply_tx: &mpsc::Sender<PlayerResp>,
) -> CmdOutcome {
    if generation < state.playback_generation {
        return CmdOutcome::Reply(PlayerResp::Ok);
    }
    state.playback_generation = generation;
    state.pending_resume = None;
    if state.handle.is_none()
        && let Ok(o) = DeviceSinkBuilder::open_default_sink()
    {
        state.handle = Some(o.mixer().clone());
        state.output = Some(o);
    }
    if state.handle.is_none() {
        let _ = reply_tx.send(PlayerResp::Err("No audio output device".to_string()));
        return CmdOutcome::RepliedSkipTail;
    }
    if state
        .pending_seek
        .as_ref()
        .is_some_and(|(_, queued_generation)| *queued_generation != generation)
    {
        state.pending_seek = None;
    }
    let queued_seek = state
        .pending_seek
        .take()
        .filter(|(_, queued_generation)| *queued_generation == generation)
        .map(|(time, _)| time);
    let requested_seek = seek_to.or(queued_seek);
    let old_playing = state
        .sink
        .as_ref()
        .is_some_and(|t| !t.sink.empty() && !t.sink.is_paused());
    let opened =
        open_track(state.handle.as_ref(), &path, SWITCH_FADE_SECS).and_then(|(track, total)| {
            track
                .sink
                .set_volume(scale_volume(VOLUME.load(Ordering::Relaxed)));
            let seek_result = requested_seek
                .map(|seek| seek_sink(&track.sink, seek))
                .transpose();
            match seek_result {
                Ok(Some(())) | Ok(None) => Ok((track, total)),
                Err(e) => Err(e),
            }
        });
    match opened {
        Ok((track, total)) => {
            if old_playing {
                let replaced = state.sink.replace(track);
                if let Some(outgoing) = replaced {
                    let volume = scale_volume(VOLUME.load(Ordering::Relaxed));
                    outgoing.sink.set_volume(volume);
                    outgoing.fade.ramp_to(
                        0.0,
                        SWITCH_FADE_SECS,
                        outgoing.sample_rate,
                        outgoing.channels,
                    );
                    let until = outgoing.sink.get_pos() + Duration::from_secs_f64(SWITCH_FADE_SECS);
                    stop_fading_out(&mut state.fading);
                    state.fading = Some(FadingOut {
                        track: outgoing,
                        until,
                    });
                    PAUSED.store(false, Ordering::Relaxed);
                } else {
                    PAUSED.store(false, Ordering::Relaxed);
                }
            } else {
                if let Some(t) = state.sink.take() {
                    t.sink.stop();
                }
                state.sink = Some(track);
                PAUSED.store(false, Ordering::Relaxed);
            }
            state.current_path = Some(path.clone());
            state.duration_secs = total;
            state.active_generation = generation;
            state.seek_floor = requested_seek.and_then(seek_floor_for);
            apply_pending_pause(
                &mut state.sink,
                &mut state.fading,
                &mut state.pending_pause,
                generation,
            );
            CmdOutcome::Reply(PlayerResp::Ok)
        }
        Err(e) => CmdOutcome::Reply(PlayerResp::Err(e)),
    }
}

pub(super) fn play_stream(
    state: &mut EngineState,
    request: PlayStreamRequest,
    reply_tx: &mpsc::Sender<PlayerResp>,
) -> CmdOutcome {
    if request.generation < state.playback_generation {
        return CmdOutcome::Reply(PlayerResp::Ok);
    }
    state.pending_resume = None;
    if state.handle.is_none()
        && let Ok(o) = DeviceSinkBuilder::open_default_sink()
    {
        state.handle = Some(o.mixer().clone());
        state.output = Some(o);
    }
    if state.handle.is_none() {
        let _ = reply_tx.send(PlayerResp::Err("No audio output device".to_string()));
        return CmdOutcome::RepliedSkipTail;
    }
    let queued_seek = state
        .pending_seek
        .take()
        .filter(|(_, queued_generation)| *queued_generation == request.generation)
        .map(|(time, _)| time);
    let start = queued_seek.unwrap_or(request.start);
    match install_source(
        &state.handle,
        &mut state.sink,
        &mut state.fading,
        request.input,
        start,
        request.preserve_pause,
    ) {
        Ok(total) => {
            state.playback_generation = request.generation;
            state.active_generation = request.generation;
            state.seek_floor = seek_floor_for(start);
            state.current_path = Some(request.path);
            state.duration_secs = total;
            apply_pending_pause(
                &mut state.sink,
                &mut state.fading,
                &mut state.pending_pause,
                request.generation,
            );
            CmdOutcome::Reply(PlayerResp::Ok)
        }
        Err(e) => CmdOutcome::Reply(PlayerResp::Err(e)),
    }
}

pub(super) fn crossfade(
    state: &mut EngineState,
    path: String,
    generation: u64,
    fade_secs: f64,
    reply_tx: &mpsc::Sender<PlayerResp>,
) -> CmdOutcome {
    if generation <= state.playback_generation {
        let _ = reply_tx.send(PlayerResp::Err("stale generation".to_string()));
        return CmdOutcome::RepliedSkipTail;
    }
    match begin_crossfade(
        &state.handle,
        &mut state.sink,
        &mut state.fading,
        TrackInput::File(PathBuf::from(&path)),
        0.0,
        generation,
        fade_secs,
    ) {
        Ok(total) => {
            state.playback_generation = generation;
            state.active_generation = generation;
            state.pending_seek = None;
            state.pending_resume = None;
            state.seek_floor = None;
            state.current_path = Some(path);
            state.duration_secs = total;
            PAUSED.store(false, Ordering::Relaxed);
            apply_pending_pause(
                &mut state.sink,
                &mut state.fading,
                &mut state.pending_pause,
                generation,
            );
            CmdOutcome::Reply(PlayerResp::Ok)
        }
        Err(e) => CmdOutcome::Reply(PlayerResp::Err(e)),
    }
}

pub(super) fn crossfade_stream(
    state: &mut EngineState,
    path: String,
    input: TrackInput,
    start: f64,
    generation: u64,
    fade_secs: f64,
    reply_tx: &mpsc::Sender<PlayerResp>,
) -> CmdOutcome {
    if generation <= state.playback_generation {
        let _ = reply_tx.send(PlayerResp::Err("stale generation".to_string()));
        return CmdOutcome::RepliedSkipTail;
    }
    match begin_crossfade(
        &state.handle,
        &mut state.sink,
        &mut state.fading,
        input,
        start,
        generation,
        fade_secs,
    ) {
        Ok(total) => {
            state.playback_generation = generation;
            state.active_generation = generation;
            state.pending_seek = None;
            state.pending_resume = None;
            state.seek_floor = seek_floor_for(start);
            state.current_path = Some(path);
            state.duration_secs = total;
            PAUSED.store(false, Ordering::Relaxed);
            apply_pending_pause(
                &mut state.sink,
                &mut state.fading,
                &mut state.pending_pause,
                generation,
            );
            CmdOutcome::Reply(PlayerResp::Ok)
        }
        Err(e) => CmdOutcome::Reply(PlayerResp::Err(e)),
    }
}
