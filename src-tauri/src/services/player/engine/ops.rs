use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::Duration;

use rodio::{DeviceSinkBuilder, MixerDeviceSink, mixer::Mixer};

use crate::services::catalogue::stream::PreparedAudio;
use crate::services::player::track::{FadingOut, TrackInput, TrackSink, open_input, seek_sink};
use crate::services::player::{
    MAX_CROSSFADE_SECS, PAUSED, STREAM_OFFSET_CAP_SECS, VOLUME, scale_volume, valid_seek_time,
};

pub(super) const SWITCH_FADE_SECS: f64 = 0.12;

pub(super) fn default_output_device_name() -> Option<String> {
    use rodio::cpal::traits::{DeviceTrait, HostTrait};
    let host = rodio::cpal::default_host();
    let device = host.default_output_device()?;
    let name = device.description().ok()?.name().to_string();
    let config = device.default_output_config().ok();
    match config {
        Some(config) => Some(format!(
            "{name}:{}/{}",
            config.sample_format(),
            config.channels()
        )),
        None => Some(name),
    }
}

pub(super) fn stop_fading_out(fading: &mut Option<FadingOut>) {
    if let Some(out) = fading.take() {
        out.track.sink.stop();
    }
}

pub(super) fn seek_floor_for(time: f64) -> Option<Duration> {
    valid_seek_time(time).then(|| Duration::from_secs_f64(time))
}

pub(super) fn begin_crossfade(
    handle: &Option<Mixer>,
    sink: &mut Option<TrackSink>,
    fading: &mut Option<FadingOut>,
    input: TrackInput,
    start: f64,
    generation: u64,
    fade_secs: f64,
) -> Result<Option<f64>, String> {
    let handle = handle
        .as_ref()
        .ok_or_else(|| "No audio output device".to_string())?;
    if generation == 0 {
        return Err("no active generation".into());
    }
    if !fade_secs.is_finite() || fade_secs <= 0.0 {
        return Err("invalid fade length".into());
    }
    if PAUSED.load(Ordering::Relaxed) {
        return Err("player is paused".into());
    }
    let fade_start = match sink.as_ref().map(|t| &t.sink) {
        Some(s) if !s.empty() => s.get_pos(),
        _ => return Err("nothing playing".into()),
    };

    let fade_secs = fade_secs.min(MAX_CROSSFADE_SECS);
    let stream = input.is_stream();
    let seek_file = !stream && start > 0.0;
    let offset = if stream {
        Duration::from_secs_f64(start.clamp(0.0, STREAM_OFFSET_CAP_SECS))
    } else {
        Duration::ZERO
    };
    let (incoming, total) = open_input(Some(handle), input, fade_secs, offset)?;
    if seek_file && let Err(e) = seek_sink(&incoming.sink, start) {
        incoming.sink.stop();
        return Err(e);
    }
    let volume = scale_volume(VOLUME.load(Ordering::Relaxed));
    incoming.sink.set_volume(volume);
    let outgoing = sink.replace(incoming).ok_or("nothing playing")?;
    outgoing.sink.set_volume(volume);
    outgoing
        .fade
        .ramp_to(0.0, fade_secs, outgoing.sample_rate, outgoing.channels);
    stop_fading_out(fading);
    *fading = Some(FadingOut {
        track: outgoing,
        until: fade_start + Duration::from_secs_f64(fade_secs),
    });

    Ok(total)
}

pub(super) fn install_source(
    handle: &Option<Mixer>,
    sink: &mut Option<TrackSink>,
    fading: &mut Option<FadingOut>,
    input: TrackInput,
    start: f64,
    preserve_pause: bool,
) -> Result<Option<f64>, String> {
    let handle = handle
        .as_ref()
        .ok_or_else(|| "No audio output device".to_string())?;
    let paused_before = PAUSED.load(Ordering::Relaxed);
    let stream = input.is_stream();
    let seek_file = !stream && start > 0.0;
    let offset = if stream {
        Duration::from_secs_f64(start.clamp(0.0, STREAM_OFFSET_CAP_SECS))
    } else {
        Duration::ZERO
    };
    let old_playing = sink
        .as_ref()
        .is_some_and(|t| !t.sink.empty() && !t.sink.is_paused());
    let fade_in = if preserve_pause {
        0.0
    } else {
        SWITCH_FADE_SECS
    };
    let (track, total) = TrackSink::open(handle, input, fade_in, offset)?;
    track
        .sink
        .set_volume(scale_volume(VOLUME.load(Ordering::Relaxed)));
    if seek_file && let Err(e) = seek_sink(&track.sink, start) {
        track.sink.stop();
        return Err(e);
    }
    if old_playing && !preserve_pause {
        let replaced = sink.replace(track);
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
            stop_fading_out(fading);
            *fading = Some(FadingOut {
                track: outgoing,
                until,
            });
            PAUSED.store(false, Ordering::Relaxed);
        } else {
            PAUSED.store(false, Ordering::Relaxed);
        }
    } else {
        if let Some(old) = sink.take() {
            old.sink.stop();
        }
        if preserve_pause && paused_before {
            track.sink.pause();
            PAUSED.store(true, Ordering::Relaxed);
        } else {
            PAUSED.store(false, Ordering::Relaxed);
        }
        *sink = Some(track);
    }
    Ok(total)
}

pub(super) fn stop_playback_for_device_change(
    output: &mut Option<MixerDeviceSink>,
    handle: &mut Option<Mixer>,
    sink: &mut Option<TrackSink>,
    fading: &mut Option<FadingOut>,
) -> bool {
    if let Some(t) = sink.take() {
        t.sink.stop();
    }
    stop_fading_out(fading);
    drop(handle.take());
    drop(output.take());
    match DeviceSinkBuilder::open_default_sink() {
        Ok(new_output) => {
            *handle = Some(new_output.mixer().clone());
            *output = Some(new_output);
            true
        }
        Err(e) => {
            log::warn!("device change: reopen output failed: {e}");
            false
        }
    }
}

pub(super) fn finish_device_change(
    handle: &Option<Mixer>,
    sink: &mut Option<TrackSink>,
    fading: &mut Option<FadingOut>,
    path: &str,
    position: f64,
    prepared: Option<PreparedAudio>,
) -> Result<Option<f64>, String> {
    let input = match prepared {
        Some(PreparedAudio::Stream(session)) => TrackInput::Stream(session),
        Some(PreparedAudio::File(file)) => TrackInput::CatalogueFile(file),
        None => {
            if path.starts_with("ytm:") {
                return Err("stream could not be re-resolved".into());
            }
            TrackInput::File(PathBuf::from(path))
        }
    };
    install_source(handle, sink, fading, input, position, true)
}
