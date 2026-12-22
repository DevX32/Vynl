use std::path::PathBuf;
use std::sync::atomic::Ordering;

use crate::services::player::track::{TrackInput, seek_sink};
use crate::services::player::{
    PAUSED, REPLAY_GAIN, SPEED, VOLUME, clamp_speed, scale_volume, valid_seek_time,
};

use super::CmdOutcome;
use super::ops::{install_source, seek_floor_for};
use super::thread::EngineState;
use super::{PlayerCmd, PlayerResp};

pub(super) fn handle_control(state: &mut EngineState, cmd: PlayerCmd) -> CmdOutcome {
    match cmd {
        PlayerCmd::Pause(generation) => {
            if generation < state.playback_generation || generation != state.active_generation {
                if generation == state.playback_generation && state.active_generation == 0 {
                    state.pending_pause = Some(generation);
                }
                CmdOutcome::Reply(PlayerResp::Ok)
            } else if generation == state.playback_generation
                && state.sink.is_none()
                && state.pending_resume.is_some()
            {
                PAUSED.store(true, Ordering::Relaxed);
                CmdOutcome::Reply(PlayerResp::Ok)
            } else {
                if let Some(t) = &state.sink {
                    t.sink.pause();
                }
                if let Some(out) = &state.fading {
                    out.track.sink.pause();
                }
                if state.sink.as_ref().is_some_and(|track| !track.sink.empty())
                    || state
                        .fading
                        .as_ref()
                        .is_some_and(|out| !out.track.sink.empty())
                {
                    PAUSED.store(true, Ordering::Relaxed);
                }
                CmdOutcome::Reply(PlayerResp::Ok)
            }
        }
        PlayerCmd::Resume(generation) => {
            if generation < state.playback_generation || generation != state.active_generation {
                CmdOutcome::Reply(PlayerResp::Bool(false))
            } else {
                let resumed_tail = if let Some(out) = &state.fading {
                    out.track.sink.play();
                    true
                } else {
                    false
                };
                if let Some(t) = state.sink.as_ref().filter(|t| !t.sink.empty()) {
                    t.sink.play();
                    PAUSED.store(false, Ordering::Relaxed);
                    CmdOutcome::Reply(PlayerResp::Bool(true))
                } else {
                    if resumed_tail {
                        PAUSED.store(false, Ordering::Relaxed);
                    }
                    CmdOutcome::Reply(PlayerResp::Bool(resumed_tail))
                }
            }
        }
        PlayerCmd::Seek(time, generation) => {
            if !valid_seek_time(time) {
                CmdOutcome::Reply(PlayerResp::Err("invalid seek time".into()))
            } else if generation < state.playback_generation {
                CmdOutcome::Reply(PlayerResp::Ok)
            } else {
                state.playback_generation = generation;
                let active = generation == state.active_generation && state.sink.is_some();
                let ended = active && state.sink.as_ref().is_some_and(|track| track.sink.empty());
                if active && !ended {
                    if let Some(track) = state.sink.as_ref() {
                        match seek_sink(&track.sink, time) {
                            Ok(()) => {
                                state.seek_floor = seek_floor_for(time);
                                CmdOutcome::Reply(PlayerResp::Ok)
                            }
                            Err(e) => CmdOutcome::Reply(PlayerResp::Err(e)),
                        }
                    } else {
                        CmdOutcome::Reply(PlayerResp::Err("no active sink".into()))
                    }
                } else if ended {
                    match state.current_path.clone() {
                        Some(path) if !path.starts_with("ytm:") => {
                            match install_source(
                                &state.handle,
                                &mut state.sink,
                                &mut state.fading,
                                TrackInput::File(PathBuf::from(&path)),
                                time,
                                true,
                            ) {
                                Ok(total) => {
                                    state.duration_secs = total;
                                    state.seek_floor = seek_floor_for(time);
                                    CmdOutcome::Reply(PlayerResp::Ok)
                                }
                                Err(e) => CmdOutcome::Reply(PlayerResp::Err(e)),
                            }
                        }
                        Some(path) if path.starts_with("ytm:") => {
                            state.pending_seek = None;
                            CmdOutcome::Reply(PlayerResp::Err(
                                "seek on an ended catalogue track is not supported - play it again"
                                    .into(),
                            ))
                        }
                        _ => {
                            state.pending_seek = Some((time, generation));
                            CmdOutcome::Reply(PlayerResp::Ok)
                        }
                    }
                } else {
                    state.pending_seek = Some((time, generation));
                    CmdOutcome::Reply(PlayerResp::Ok)
                }
            }
        }
        PlayerCmd::Volume(vol) => {
            let clamped = vol.min(100);
            let scaled = scale_volume(clamped);
            VOLUME.store(clamped, Ordering::Relaxed);
            if let Some(t) = &state.sink {
                t.sink.set_volume(scaled);
            }
            if let Some(out) = &state.fading {
                out.track.sink.set_volume(scaled);
            }
            CmdOutcome::Reply(PlayerResp::Ok)
        }
        PlayerCmd::Speed(speed) => {
            let speed = clamp_speed(speed);
            SPEED.store(speed.to_bits(), Ordering::Relaxed);
            if let Some(t) = &state.sink {
                t.sink.set_speed(speed);
            }
            if let Some(out) = &state.fading {
                out.track.sink.set_speed(speed);
            }
            CmdOutcome::Reply(PlayerResp::Ok)
        }
        PlayerCmd::ReplayGain(enabled) => {
            REPLAY_GAIN.store(enabled, Ordering::Relaxed);
            if let Some(t) = &state.sink {
                t.replay_gain.apply(enabled);
            }
            if let Some(out) = &state.fading {
                out.track.replay_gain.apply(enabled);
            }
            CmdOutcome::Reply(PlayerResp::Ok)
        }
        PlayerCmd::GetPosition(generation) => {
            let pos = if generation == state.active_generation {
                crate::services::player::reported_pos(state.sink.as_ref(), state.seek_floor)
            } else {
                0.0
            };
            CmdOutcome::Reply(PlayerResp::F64(pos))
        }
        PlayerCmd::IsPlaying(generation) => CmdOutcome::Reply(PlayerResp::Bool(
            generation == state.active_generation
                && state.sink.as_ref().is_some_and(|t| !t.sink.empty())
                && !PAUSED.load(Ordering::Relaxed),
        )),
        // Playback commands are handled by dispatch::handle_cmd.
        _ => unreachable!("control handler received non-control command"),
    }
}
