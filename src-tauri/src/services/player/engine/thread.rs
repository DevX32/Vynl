use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use rodio::{DeviceSinkBuilder, MixerDeviceSink, mixer::Mixer};

use crate::services::player::track::{FadingOut, TrackSink};
use crate::services::player::{
    DEVICE_POLL_INTERVAL, PAUSED, TICK_INTERVAL, TickKey, emit_playback_tick, emit_stream_error,
    reported_pos,
};

use super::ops::{
    default_output_device_name, finish_device_change, seek_floor_for, stop_fading_out,
    stop_playback_for_device_change,
};
use super::{CmdOutcome, handle_cmd};
use super::{PlayerCmd, PlayerRequest, PlayerResp};

pub(in crate::services::player) struct EngineState {
    pub(super) output: Option<MixerDeviceSink>,
    pub(super) handle: Option<Mixer>,
    pub(super) sink: Option<TrackSink>,
    pub(super) fading: Option<FadingOut>,
    pub(super) current_path: Option<String>,
    pub(super) output_device_name: Option<String>,
    pub(super) playback_generation: u64,
    pub(super) active_generation: u64,
    pub(super) pending_seek: Option<(f64, u64)>,
    pub(super) pending_pause: Option<u64>,
    pub(super) seek_floor: Option<Duration>,
    pub(super) duration_secs: Option<f64>,
    pub(super) last_tick_key: Option<TickKey>,
    pub(super) last_device_poll: Instant,
    pub(super) device_handoff_token: u64,
    pub(super) pending_resume: Option<(String, f64)>,
}

pub(super) fn player_thread(
    rx: mpsc::Receiver<PlayerRequest>,
    cmd_tx: mpsc::Sender<PlayerRequest>,
) {
    let out = match DeviceSinkBuilder::open_default_sink() {
        Ok(v) => v,
        Err(e) => {
            log::warn!("audio output unavailable: {e}");
            while let Ok(req) = rx.recv() {
                let _ = req
                    .reply_tx
                    .send(PlayerResp::Err(format!("No audio output device: {e}")));
            }
            return;
        }
    };

    let h = out.mixer().clone();
    let mut state = EngineState {
        output: Some(out),
        handle: Some(h),
        sink: None,
        fading: None,
        current_path: None,
        output_device_name: default_output_device_name(),
        playback_generation: 0,
        active_generation: 0,
        pending_seek: None,
        pending_pause: None,
        seek_floor: None,
        duration_secs: None,
        last_tick_key: None,
        last_device_poll: Instant::now(),
        device_handoff_token: 0,
        pending_resume: None,
    };

    loop {
        match rx.recv_timeout(TICK_INTERVAL) {
            Ok(PlayerRequest { cmd, reply_tx }) => match handle_cmd(&mut state, cmd, &reply_tx) {
                CmdOutcome::Reply(resp) => {
                    let _ = reply_tx.send(resp);
                }
                CmdOutcome::RepliedSkipTail => continue,
            },
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if state.last_device_poll.elapsed() >= DEVICE_POLL_INTERVAL {
                    state.last_device_poll = Instant::now();
                    let now = default_output_device_name();
                    let changed = state.output_device_name.as_deref() != now.as_deref();
                    if changed {
                        state.output_device_name = now;
                        state.device_handoff_token += 1;
                        let token = state.device_handoff_token;
                        let resume_pos = state
                            .sink
                            .as_ref()
                            .filter(|t| !t.sink.empty())
                            .map(|t| reported_pos(Some(t), state.seek_floor))
                            .or_else(|| state.pending_resume.as_ref().map(|(_, pos)| *pos));
                        let reopened = stop_playback_for_device_change(
                            &mut state.output,
                            &mut state.handle,
                            &mut state.sink,
                            &mut state.fading,
                        );
                        let generation = state.playback_generation;
                        let candidate = resume_pos
                            .and_then(|pos| state.current_path.clone().map(|path| (path, pos)));
                        match candidate {
                            Some((path, pos)) if reopened => {
                                if path.starts_with("ytm:") {
                                    state.pending_resume = Some((path.clone(), pos));
                                    let handoff_tx = cmd_tx.clone();
                                    std::thread::spawn(move || {
                                        let prepared = path.strip_prefix("ytm:").and_then(
                                            |video_id| {
                                                match crate::services::catalogue::prepare_blocking(
                                                    video_id, pos, None,
                                                ) {
                                                    Ok(prepared) => Some(prepared.audio),
                                                    Err(error) => {
                                                        log::error!(
                                                            "device change: could not re-resolve {path}: {error}"
                                                        );
                                                        None
                                                    }
                                                }
                                            },
                                        );
                                        let (reply_tx, _) = mpsc::channel::<PlayerResp>();
                                        let _ = handoff_tx.send(PlayerRequest {
                                            cmd: PlayerCmd::FinishDeviceChange {
                                                token,
                                                generation,
                                                path,
                                                position: pos,
                                                prepared,
                                            },
                                            reply_tx,
                                        });
                                    });
                                } else {
                                    state.pending_resume = None;
                                    match finish_device_change(
                                        &state.handle,
                                        &mut state.sink,
                                        &mut state.fading,
                                        &path,
                                        pos,
                                        None,
                                    ) {
                                        Ok(total) => {
                                            state.duration_secs = total;
                                            state.seek_floor = seek_floor_for(pos);
                                        }
                                        Err(e) => {
                                            log::warn!(
                                                "device change: could not resume {path}: {e}"
                                            );
                                            emit_stream_error(&path, &e, generation);
                                            state.seek_floor = None;
                                            if state.sink.is_none() {
                                                PAUSED.store(false, Ordering::Relaxed);
                                            }
                                        }
                                    }
                                }
                            }
                            Some((path, _)) => {
                                emit_stream_error(
                                    &path,
                                    "the audio output disappeared",
                                    generation,
                                );
                                state.pending_resume = None;
                                state.seek_floor = None;
                                PAUSED.store(false, Ordering::Relaxed);
                            }
                            None => {
                                state.pending_resume = None;
                            }
                        }
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        if state
            .fading
            .as_ref()
            .is_some_and(|out| out.track.sink.empty() || out.track.sink.get_pos() >= out.until)
        {
            stop_fading_out(&mut state.fading);
        }
        emit_playback_tick(
            state.active_generation,
            state.sink.as_ref(),
            state.seek_floor,
            state.duration_secs,
            &mut state.last_tick_key,
        );
    }

    drop(state.output);
    drop(state.handle);
}
