mod controls;
mod ops;
mod playback;
mod thread;

use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::Duration;

use crate::services::catalogue::stream::PreparedAudio;

use self::ops::{finish_device_change, seek_floor_for, stop_fading_out};
use self::thread::EngineState;
use super::PAUSED;
use super::track::TrackInput;

pub(crate) struct PlayStreamRequest {
    pub(crate) path: String,
    pub(crate) input: TrackInput,
    pub(crate) start: f64,
    pub(crate) generation: u64,
    pub(crate) preserve_pause: bool,
}

pub(crate) enum PlayerCmd {
    Play(String, Option<f64>, u64),
    PlayStream(PlayStreamRequest),
    FinishDeviceChange {
        token: u64,
        generation: u64,
        path: String,
        position: f64,
        prepared: Option<PreparedAudio>,
    },
    Crossfade(String, u64, f64),
    CrossfadeStream {
        path: String,
        input: TrackInput,
        start: f64,
        generation: u64,
        fade_secs: f64,
    },
    Stop(u64),
    Pause(u64),
    Resume(u64),
    Seek(f64, u64),
    Volume(u32),
    Speed(f32),
    ReplayGain(bool),
    FadeOut(u64, f64),
    GetPosition(u64),
    IsPlaying(u64),
}

#[derive(Clone)]
pub(crate) enum PlayerResp {
    Ok,
    F64(f64),
    Bool(bool),
    Err(String),
}

pub(super) struct PlayerRequest {
    pub(super) cmd: PlayerCmd,
    pub(super) reply_tx: mpsc::Sender<PlayerResp>,
}

struct PlayerChannel {
    cmd_tx: mpsc::Sender<PlayerRequest>,
}

static CHANNEL: once_cell::sync::Lazy<PlayerChannel> = once_cell::sync::Lazy::new(|| {
    let (cmd_tx, cmd_rx) = mpsc::channel::<PlayerRequest>();
    let thread_tx = cmd_tx.clone();

    std::thread::spawn(move || thread::player_thread(cmd_rx, thread_tx));

    PlayerChannel { cmd_tx }
});

pub(super) const REPLY_TIMEOUT: Duration = Duration::from_secs(5);

pub(crate) fn to_result(resp: Result<PlayerResp, String>) -> Result<(), String> {
    match resp {
        Ok(PlayerResp::Ok) => Ok(()),
        Ok(PlayerResp::Err(e)) => Err(e),
        Err(e) => Err(e),
        _ => Err("unexpected".into()),
    }
}

pub(crate) fn send(cmd: PlayerCmd) -> Result<PlayerResp, String> {
    let (reply_tx, reply_rx) = mpsc::channel::<PlayerResp>();
    CHANNEL
        .cmd_tx
        .send(PlayerRequest { cmd, reply_tx })
        .map_err(|e| format!("send: {e}"))?;
    match reply_rx.recv_timeout(REPLY_TIMEOUT) {
        Ok(resp) => Ok(resp),
        Err(mpsc::RecvTimeoutError::Timeout) => {
            Err("player unresponsive: command timed out".to_string())
        }
        Err(e) => Err(format!("recv: {e}")),
    }
}

pub(super) enum CmdOutcome {
    Reply(PlayerResp),
    RepliedSkipTail,
}

pub(super) fn handle_cmd(
    state: &mut EngineState,
    cmd: PlayerCmd,
    reply_tx: &mpsc::Sender<PlayerResp>,
) -> CmdOutcome {
    match cmd {
        PlayerCmd::Play(path, seek_to, generation) => {
            playback::play(state, path, seek_to, generation, reply_tx)
        }
        PlayerCmd::PlayStream(request) => playback::play_stream(state, request, reply_tx),
        PlayerCmd::Crossfade(path, generation, fade_secs) => {
            playback::crossfade(state, path, generation, fade_secs, reply_tx)
        }
        PlayerCmd::CrossfadeStream {
            path,
            input,
            start,
            generation,
            fade_secs,
        } => playback::crossfade_stream(state, path, input, start, generation, fade_secs, reply_tx),
        PlayerCmd::FinishDeviceChange {
            token,
            generation,
            path,
            position,
            prepared,
        } => finish_device_change_cmd(state, token, generation, path, position, prepared),
        PlayerCmd::Stop(generation) => stop_cmd(state, generation),
        PlayerCmd::FadeOut(generation, secs) => fade_out_cmd(state, generation, secs),
        cmd => controls::handle_control(state, cmd),
    }
}

fn fade_out_cmd(state: &mut EngineState, generation: u64, secs: f64) -> CmdOutcome {
    if generation < state.playback_generation || generation != state.active_generation {
        return CmdOutcome::Reply(PlayerResp::Ok);
    }
    let Some(outgoing) = state.sink.take() else {
        return CmdOutcome::Reply(PlayerResp::Ok);
    };
    let secs = if secs.is_finite() && secs > 0.0 {
        secs.min(1.0)
    } else {
        0.12
    };
    outgoing
        .fade
        .ramp_to(0.0, secs, outgoing.sample_rate, outgoing.channels);
    let until = outgoing.sink.get_pos() + Duration::from_secs_f64(secs);
    stop_fading_out(&mut state.fading);
    state.fading = Some(super::track::FadingOut {
        track: outgoing,
        until,
    });
    state.active_generation = 0;
    CmdOutcome::Reply(PlayerResp::Ok)
}

fn finish_device_change_cmd(
    state: &mut EngineState,
    token: u64,
    generation: u64,
    path: String,
    position: f64,
    prepared: Option<crate::services::catalogue::stream::PreparedAudio>,
) -> CmdOutcome {
    if token != state.device_handoff_token
        || generation != state.playback_generation
        || state.pending_resume.is_none()
    {
        return CmdOutcome::Reply(PlayerResp::Ok);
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
    let position = queued_seek.unwrap_or(position);
    let result = finish_device_change(
        &state.handle,
        &mut state.sink,
        &mut state.fading,
        &path,
        position,
        prepared,
    );
    state.pending_resume = None;
    match result {
        Ok(total) => {
            state.duration_secs = total;
            state.seek_floor = seek_floor_for(position);
            CmdOutcome::Reply(PlayerResp::Ok)
        }
        Err(e) => {
            log::warn!("device change: could not resume {path}: {e}");
            crate::services::player::emit_stream_error(&path, &e, generation);
            state.seek_floor = None;
            if state.sink.is_none() {
                PAUSED.store(false, Ordering::Relaxed);
            }
            CmdOutcome::Reply(PlayerResp::Ok)
        }
    }
}

fn stop_cmd(state: &mut EngineState, generation: u64) -> CmdOutcome {
    if generation < state.playback_generation {
        return CmdOutcome::Reply(PlayerResp::Ok);
    }
    state.playback_generation = generation.saturating_add(1);
    state.active_generation = 0;
    state.pending_seek = None;
    state.pending_resume = None;
    state.seek_floor = None;
    state.duration_secs = None;
    state.current_path = None;
    stop_fading_out(&mut state.fading);
    if let Some(t) = state.sink.take() {
        t.sink.stop();
    }
    PAUSED.store(false, Ordering::Relaxed);
    CmdOutcome::Reply(PlayerResp::Ok)
}
