use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use super::session::StreamSession;
use super::store::SessionControl;

const MAX_BUFFER_SECS: f64 = 6.0;
pub(super) const DEFAULT_RATE: u32 = 48_000;
pub(super) const DEFAULT_CHANNELS: u16 = 2;

struct BufferState {
    queue: VecDeque<f32>,
    capacity: usize,
    closed: bool,
    error: Option<String>,
    format: Option<(u32, u16)>,
}

pub(super) struct StreamBuffer {
    state: Mutex<BufferState>,
    cv: Condvar,
}

impl StreamBuffer {
    pub(super) fn new() -> Self {
        Self {
            state: Mutex::new(BufferState {
                queue: VecDeque::new(),
                capacity: (MAX_BUFFER_SECS * DEFAULT_RATE as f64 * DEFAULT_CHANNELS as f64)
                    as usize,
                closed: false,
                error: None,
                format: None,
            }),
            cv: Condvar::new(),
        }
    }

    pub(super) fn set_format(&self, rate: u32, channels: u16) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.format.is_none() {
            state.format = Some((rate.max(1), channels.max(1)));
            state.capacity = (MAX_BUFFER_SECS * rate as f64 * channels as f64).max(4096.0) as usize;
        }
        self.cv.notify_all();
    }

    pub(super) fn push(&self, samples: &[f32], control: &SessionControl) -> bool {
        if samples.is_empty() {
            return true;
        }
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        while state.queue.len() + samples.len() > state.capacity {
            if control.is_cancelled() || state.closed {
                return false;
            }
            let (guard, _) = self
                .cv
                .wait_timeout(state, Duration::from_millis(150))
                .unwrap_or_else(|e| e.into_inner());
            state = guard;
        }
        if control.is_cancelled() || state.closed {
            return false;
        }
        state.queue.extend(samples.iter().copied());
        self.cv.notify_all();
        true
    }

    pub(super) fn close(&self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.closed = true;
        self.cv.notify_all();
    }

    pub(super) fn fail(&self, message: String) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.error.is_none() {
            state.error = Some(message);
        }
        state.closed = true;
        self.cv.notify_all();
    }

    fn pop(&self) -> Pop {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(sample) = state.queue.pop_front() {
            Pop::Sample(sample)
        } else if state.closed {
            Pop::Closed
        } else {
            Pop::Underrun
        }
    }

    fn wait_for_data(&self, timeout: Duration) {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if !state.queue.is_empty() || state.closed || state.error.is_some() {
            return;
        }
        let (_guard, _) = self
            .cv
            .wait_timeout(state, timeout)
            .unwrap_or_else(|e| e.into_inner());
    }

    pub(super) fn buffered_secs(&self) -> f64 {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let (rate, channels) = state.format.unwrap_or((DEFAULT_RATE, DEFAULT_CHANNELS));
        state.queue.len() as f64 / (rate as f64 * channels as f64)
    }

    pub(super) fn format(&self) -> Option<(u32, u16)> {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).format
    }

    pub(super) fn error(&self) -> Option<String> {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .error
            .clone()
    }

    pub(super) fn is_closed(&self) -> bool {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).closed
    }
}

enum Pop {
    Sample(f32),
    Underrun,
    Closed,
}

pub struct StreamSource {
    buffer: Arc<StreamBuffer>,
    channels: u16,
    sample_rate: u32,
    duration: Option<Duration>,
    underrun_ms: Arc<std::sync::atomic::AtomicU64>,
    stall_since: Option<std::time::Instant>,
}

impl StreamSource {
    pub(crate) fn new(session: &StreamSession) -> Self {
        let (rate, channels) = session
            .buffer
            .format()
            .unwrap_or((DEFAULT_RATE, DEFAULT_CHANNELS));
        Self {
            buffer: session.buffer.clone(),
            channels,
            sample_rate: rate,
            duration: session
                .duration
                .filter(|d| d.is_finite() && *d > 0.0)
                .and_then(|d| Duration::try_from_secs_f64(d).ok()),
            underrun_ms: session.underrun_ms.clone(),
            stall_since: None,
        }
    }
}

impl Iterator for StreamSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        loop {
            match self.buffer.pop() {
                Pop::Sample(sample) => {
                    self.stall_since = None;
                    return Some(sample);
                }
                Pop::Closed => return None,
                Pop::Underrun => {
                    let now = std::time::Instant::now();
                    let since = self.stall_since.get_or_insert(now);
                    if now.duration_since(*since) > Duration::from_secs(15) {
                        return None;
                    }
                    self.underrun_ms.store(
                        crate::services::common::util::now_ms().max(0) as u64,
                        std::sync::atomic::Ordering::Relaxed,
                    );
                    self.buffer.wait_for_data(Duration::from_millis(20));
                }
            }
        }
    }
}

impl rodio::Source for StreamSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> rodio::ChannelCount {
        rodio::ChannelCount::new(self.channels.max(1)).unwrap()
    }

    fn sample_rate(&self) -> rodio::SampleRate {
        rodio::SampleRate::new(self.sample_rate.max(1)).unwrap()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.duration
    }

    fn try_seek(&mut self, _pos: Duration) -> Result<(), rodio::source::SeekError> {
        Err(rodio::source::SeekError::NotSupported {
            underlying_source: "Vynl stream",
        })
    }
}
