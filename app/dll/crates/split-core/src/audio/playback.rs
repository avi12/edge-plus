//! What a player's thread decides each time it wakes: keeps the device fed from the recording as
//! it arrives, tells what the listener has heard, and goes on from there when Windows plays to
//! another device. The thread, its waiting and the devices are the caller's.

use std::time::{Duration, Instant};

use super::playback_clock::HeardSound;
use super::sample_math::{distance, end_of, to_real, to_whole};
use super::stretched_speech::StretchedSpeech;
use crate::speech::backend::SpeechDecoder;

/// The sound to have ready before starting: 40 ms.
const FIRST_SAMPLES: f64 = 960.0;
/// The same before going on after the network fell behind, so that it doesn't stutter: 150 ms.
const REFILL_SAMPLES: f64 = 3_600.0;
/// How long a computer may take to find another device after losing one.
const DEVICE_PATIENCE: Duration = Duration::from_secs(2);
const DEVICE_RETRY: Duration = Duration::from_millis(100);
/// A device clock may end a hair short of the sound it was given: 1 ms.
const END_TOLERANCE_SAMPLES: f64 = 24.0;
/// On a bad driver the clock may stand still: then an empty stream this many periods long ends.
const MOST_EMPTY_PERIODS: u32 = 100;

/// How far a player got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerOutcome {
    /// It is looking for a device and a decoder.
    Preparing,
    /// It plays, is paused, or waits for more.
    Playing,
    /// All of the recording was heard.
    Heard,
    /// It can't go on.
    Failed,
}

/// What a player's callers want of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayerOrders {
    /// Silence, for good.
    pub is_stopping: bool,
    /// Silence, for now.
    pub is_paused: bool,
    /// Nothing more of the recording comes.
    pub is_recording_complete: bool,
}

/// Samples of a stream that reached the listener, and when that was true.
#[derive(Clone, Copy, Debug)]
pub struct StreamPosition {
    /// Counted from the start of the stream. It stands still while the stream is empty.
    pub samples: f64,
    /// When the device counted them.
    pub time: Instant,
}

/// A stream of sound to one device. Any call failing means the device is gone, and with it the
/// stream. Dropping it silences it.
pub trait SoundOutput {
    /// How many samples the stream holds when full.
    fn capacity(&self) -> u32;
    /// How many samples the stream can take now.
    fn room(&self) -> Option<u32>;
    /// Hands over `samples`, which fit in the room there is.
    fn write(&mut self, samples: &[f32]) -> bool;
    /// Lets it be heard. Nothing happens when it is already.
    fn start(&mut self) -> bool;
    /// Silent at once; what was written waits for the next start.
    fn stop(&mut self);
    /// Whether it was started and not stopped since.
    fn is_playing(&self) -> bool;
    /// What reached the listener.
    fn position(&self) -> Option<StreamPosition>;
}

/// The computer's playback devices.
pub trait SoundDevices {
    /// A stream to one of them.
    type Output: SoundOutput;

    /// Opens a stopped stream to the default device. None when there is no device to open.
    fn open_default(&self) -> Option<Self::Output>;
    /// Whether `output` plays to the device that is now the default one.
    fn is_default(&self, output: &Self::Output) -> bool;
}

/// The playing of one recording.
#[derive(Debug)]
pub struct Playback<S: SoundDevices, D> {
    devices: S,
    speech: StretchedSpeech<D>,
    output: Option<S::Output>,
    /// Where the open device began, in samples of the stretched sound, as are the next two.
    device_start: i64,
    /// How much devices were given.
    given: i64,
    /// How much reached the listener.
    heard: f64,
    heard_sound: HeardSound,
    samples_to_start: f64,
    empty_periods: u32,
    lost_at: Option<Instant>,
}

impl<S: SoundDevices, D: SpeechDecoder> Playback<S, D> {
    /// Opens the default device. None when there is none.
    pub fn open(devices: S, speech: StretchedSpeech<D>, now: Instant) -> Option<Self> {
        let output = devices.open_default()?;
        Some(Self {
            devices,
            speech,
            output: Some(output),
            device_start: 0,
            given: 0,
            heard: 0.0,
            heard_sound: HeardSound {
                heard_samples: 0.0,
                given_samples: 0.0,
                time: now,
                is_moving: false,
            },
            samples_to_start: FIRST_SAMPLES,
            empty_periods: 0,
            lost_at: None,
        })
    }

    /// Where the bytes that arrive go: at its end.
    pub const fn recording_mut(&mut self) -> &mut Vec<u8> {
        self.speech.recording_mut()
    }

    /// What the listener has heard, as of the last call here.
    pub const fn heard_sound(&self) -> HeardSound {
        self.heard_sound
    }

    /// How long to wait for the device, the recording or a caller; None is for as long as it takes.
    pub fn patience(&self) -> Option<Duration> {
        self.lost_at.map(|_| DEVICE_RETRY)
    }

    /// Leaves the device if it is no longer the default one. The next [`Self::go_on`] opens that.
    pub fn leave_former_default_device(&mut self) {
        let Some(output) = &mut self.output else {
            return;
        };
        if self.devices.is_default(output) {
            return;
        }
        output.stop();
        // A device that is gone leaves the last position it reported.
        self.report_heard();
        self.output = None;
    }

    /// Does what there is to do now.
    pub fn go_on(&mut self, orders: PlayerOrders, now: Instant) -> PlayerOutcome {
        if orders.is_paused {
            self.hold_still(now);
            return PlayerOutcome::Playing;
        }
        if self.output.is_none() {
            self.open_device();
        }
        let Some(output) = &self.output else {
            return self.lose_device(now);
        };
        let wanted_end = self.given + i64::from(output.capacity());
        let is_made = self
            .speech
            .make_until(wanted_end, orders.is_recording_complete);
        if !is_made {
            return PlayerOutcome::Failed;
        }
        let is_playing = self.feed() && self.report_heard();
        if !is_playing {
            return self.lose_device(now);
        }
        let is_all_heard = self.speech.is_complete()
            && self.given == self.speech.end()
            && self.is_all_given_heard();
        if is_all_heard {
            return PlayerOutcome::Heard;
        }
        self.stop_when_starved();
        PlayerOutcome::Playing
    }

    fn hold_still(&mut self, now: Instant) {
        self.lost_at = None;
        let Some(output) = &mut self.output else {
            return;
        };
        output.stop();
        if !self.report_heard() {
            self.close_device(now);
        }
    }

    fn stop_when_starved(&mut self) {
        let is_all_given_heard = self.is_all_given_heard();
        if let Some(output) = &mut self.output
            && output.is_playing()
            && is_all_given_heard
        {
            output.stop();
            self.samples_to_start = REFILL_SAMPLES;
        }
    }

    /// Gives the device what fits, and starts it once there is enough. False when the device is
    /// gone.
    fn feed(&mut self) -> bool {
        let Some(output) = &mut self.output else {
            return false;
        };
        let Some(room) = output.room() else {
            return false;
        };
        let ready = self.speech.sound_from(self.given);
        let next = ready.get(..distance(0, room.into())).unwrap_or(ready);
        if !next.is_empty() {
            if !output.write(next) {
                return false;
            }
            self.given = end_of(self.given, next.len());
        }
        let is_empty = next.is_empty() && room == output.capacity();
        self.empty_periods = if is_empty { self.empty_periods + 1 } else { 0 };
        let waiting = to_real(self.given) - self.heard;
        let is_enough_to_start =
            waiting > 0.0 && (waiting >= self.samples_to_start || self.speech.is_complete());
        !is_enough_to_start || output.start()
    }

    /// False when the device is gone.
    fn report_heard(&mut self) -> bool {
        let Some(output) = &self.output else {
            return false;
        };
        let Some(position) = output.position() else {
            return false;
        };
        // A driver's clock may run ahead of the sound it was given.
        let heard = (to_real(self.device_start) + position.samples).min(to_real(self.given));
        let is_moving = output.is_playing() && heard > self.heard;
        if is_moving {
            self.lost_at = None;
        }
        self.heard = heard;
        self.heard_sound = HeardSound {
            heard_samples: heard,
            given_samples: to_real(self.given),
            time: position.time,
            is_moving,
        };
        self.speech.forget_before(to_whole(heard));
        true
    }

    fn is_all_given_heard(&self) -> bool {
        let is_clock_at_end = self.heard >= to_real(self.given) - END_TOLERANCE_SAMPLES;
        self.empty_periods > 0 && (is_clock_at_end || self.empty_periods >= MOST_EMPTY_PERIODS)
    }

    /// What the device before was given but nobody heard is given to this one.
    fn open_device(&mut self) {
        self.output = self.devices.open_default();
        self.device_start = to_whole(self.heard);
        self.given = self.device_start;
        self.empty_periods = 0;
    }

    fn lose_device(&mut self, now: Instant) -> PlayerOutcome {
        self.close_device(now);
        let lost_at = *self.lost_at.get_or_insert(now);
        let has_given_up = now.saturating_duration_since(lost_at) > DEVICE_PATIENCE;
        if has_given_up {
            return PlayerOutcome::Failed;
        }
        PlayerOutcome::Playing
    }

    fn close_device(&mut self, now: Instant) {
        self.output = None;
        self.lost_at.get_or_insert(now);
        self.heard_sound = HeardSound {
            heard_samples: self.heard,
            given_samples: self.heard,
            time: now,
            is_moving: false,
        };
    }
}

#[cfg(test)]
mod tests;
