//! Speaking a text: what the parts that fetch, play and follow speech tell each other.

pub mod accent;
pub mod backend;
mod listening;
mod performance;
mod recording;
pub mod speaker;
pub mod speaker_parts;
mod speaker_state;
mod spectrum;
mod speech_queue;
mod timing;
pub mod utterance;
pub mod voice;

use std::ops::Add;
use std::time::Duration;

/// A place in the speech of a text: how many seconds from its start at normal speed, however fast
/// the listener hears it. The listener's own time is a [`Duration`].
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct SpeechSeconds(pub f64);

impl SpeechSeconds {
    /// How long a listener at `position` takes to get here at `rate` times normal speed. None when
    /// this place is behind the listener, or too far away to say.
    #[must_use]
    pub fn listening_time_from(self, position: Self, rate: f64) -> Option<Duration> {
        Duration::try_from_secs_f64((self.0 - position.0) / rate).ok()
    }

    /// Where a listener here is after `time` at `rate` times normal speed.
    #[must_use]
    pub fn after(self, time: Duration, rate: f64) -> Self {
        Self(self.0 + time.as_secs_f64() * rate)
    }
}

impl Add for SpeechSeconds {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }
}

/// A word being said: its place in the text asked for, in UTF-16 units, and when it starts, from
/// the start of that text.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpokenWord {
    /// The first unit of the word.
    pub start: usize,
    /// How many units it has.
    pub length: usize,
    /// When it is said.
    pub seconds: SpeechSeconds,
}
