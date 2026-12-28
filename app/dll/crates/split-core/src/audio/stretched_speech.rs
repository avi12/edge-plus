//! The sound to play: decodes the recording and stretches it only as far as the device asks, and
//! keeps what the listener hasn't heard yet, so another device can go on from there.

use super::sample_math::{distance, end_of};
use super::sound_format::SoundFormat;
use super::time_stretch::TimeStretch;
use crate::speech::backend::SpeechDecoder;

/// Sound is dropped in lumps this long, so that dropping it stays cheap.
const FORGET_LENGTH: usize = 24_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    /// Nothing of the recording was decoded.
    Untouched,
    /// Some was, and gave no speech.
    Speechless,
    /// Some was, and gave speech.
    Speaking,
}

/// Makes the sound of one recording, from its start to its end.
#[derive(Debug)]
pub struct StretchedSpeech<D> {
    decoder: D,
    format: SoundFormat,
    stretch: TimeStretch,
    recording: Vec<u8>,
    decoded_bytes: usize,
    speech: Vec<f32>,
    sound: Vec<f32>,
    /// The place in the sound where `sound` starts.
    forgotten: i64,
    stage: Stage,
    is_all_decoded: bool,
    is_complete: bool,
}

impl<D: SpeechDecoder> StretchedSpeech<D> {
    /// The sound of a recording that is still to come, said `rate` times as fast as normal.
    pub fn new(decoder: D, format: SoundFormat, rate: f64) -> Self {
        Self {
            decoder,
            format,
            stretch: TimeStretch::new(rate),
            recording: Vec::new(),
            decoded_bytes: 0,
            speech: Vec::new(),
            sound: Vec::new(),
            forgotten: 0,
            stage: Stage::Untouched,
            is_all_decoded: false,
            is_complete: false,
        }
    }

    /// The recording still to decode. The caller puts the bytes that arrive at its end.
    pub const fn recording_mut(&mut self) -> &mut Vec<u8> {
        &mut self.recording
    }

    /// Makes sound until it reaches `sample`, or the recording runs out. False when the recording
    /// can't be decoded.
    pub fn make_until(&mut self, sample: i64, is_recording_complete: bool) -> bool {
        while self.end() < sample {
            if self.stretch.make_block(&mut self.sound) {
                continue;
            }
            if self.is_all_decoded {
                self.is_complete = true;
                return true;
            }
            let has_recording = self.decoded_bytes < self.recording.len();
            let is_waiting_for_more = !has_recording && !is_recording_complete;
            if is_waiting_for_more {
                return true;
            }
            let is_decoded = if has_recording {
                self.decode_next()
            } else {
                self.finish()
            };
            if !is_decoded {
                return false;
            }
        }
        true
    }

    /// True once every sound of the whole recording has been made.
    pub const fn is_complete(&self) -> bool {
        self.is_complete
    }

    /// The end of the sound made so far, in samples from its start.
    pub fn end(&self) -> i64 {
        end_of(self.forgotten, self.sound.len())
    }

    /// The sound made so far, from `sample` on.
    pub fn sound_from(&self, sample: i64) -> &[f32] {
        self.sound
            .get(distance(self.forgotten, sample)..)
            .unwrap_or_default()
    }

    /// The sound before `sample` won't be asked for again.
    pub fn forget_before(&mut self, sample: i64) {
        let count = distance(self.forgotten, sample).min(self.sound.len());
        if count >= FORGET_LENGTH {
            self.sound.drain(..count);
            self.forgotten = end_of(self.forgotten, count);
        }
    }

    fn decode_next(&mut self) -> bool {
        let rest = self.recording.get(self.decoded_bytes..).unwrap_or_default();
        let next = rest.get(..self.format.piece_bytes()).unwrap_or(rest);
        self.speech.clear();
        let is_decoded = self.decoder.decode(next, &mut self.speech);
        self.decoded_bytes += next.len();
        self.stage = self.stage.max(Stage::Speechless);
        self.take_speech();
        if self.decoded_bytes == self.recording.len() {
            self.recording.clear();
            self.decoded_bytes = 0;
        }
        is_decoded
    }

    /// A recording that gave no speech at all was not of its format.
    fn finish(&mut self) -> bool {
        self.speech.clear();
        let is_decoded = self.decoder.finish(&mut self.speech);
        self.take_speech();
        self.stretch.finish();
        self.is_all_decoded = true;
        is_decoded && self.stage != Stage::Speechless
    }

    fn take_speech(&mut self) {
        if !self.speech.is_empty() {
            self.stage = Stage::Speaking;
        }
        self.stretch.push(&self.speech);
    }
}
