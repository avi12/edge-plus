//! A network and a sound device a test steers: speech arrives when the test lets it, and the
//! listener has heard as much as the test says.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use crate::audio::sound_format::{MP3_BYTES_PER_SECOND, SoundFormat};
use crate::google::voices::VoiceId;
use crate::speech::backend::{SpeechBackend, SpeechDecoder, SpeechPlayer, SpeechSink};
use crate::speech::utterance::PlaybackSettings;
use crate::speech::{SpeechSeconds, SpokenWord};
use crate::stop::StopToken;

pub(super) const EVERYTHING: f64 = f64::INFINITY;
pub(super) const PATIENCE: Duration = Duration::from_secs(5);

/// Every word lasts half a second, a pause at its end included.
const WORD_SECONDS: f64 = 0.5;
const VOICE_BYTES: usize = 3400;
const PAUSE_BYTES: usize = 600;

/// The fake recording: a byte is three samples, of a voice or of a silence.
const SAMPLES_PER_BYTE: usize = 3;
/// A tone of 1 kHz, as deep as a voice.
const STEP_SAMPLES: usize = 12;
const VOICED: u8 = 1;
const SILENT: u8 = 0;

const SPACE: u16 = 0x20;

/// What the test steers and reads, shared by the backend and its players.
pub(super) struct World {
    shared: Mutex<Shared>,
    changed: Condvar,
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "independent switches of a test"
)]
pub(super) struct Shared {
    /// No text gets past its first word.
    pub(super) is_network_held: bool,
    pub(super) is_device_there: bool,
    pub(super) is_decoder_there: bool,
    /// Neither the decoder nor the player can make anything of the sound.
    pub(super) is_sound_undecodable: bool,
    /// Of the newest player.
    pub(super) is_paused: bool,
    /// The listener hears up to here, once it is there.
    pub(super) audible: f64,
    /// The silence before the voice of each word but the first.
    pub(super) late_bytes: usize,
    /// This text breaks off after its first word.
    pub(super) broken: Option<&'static str>,
    /// Fetching this one panics.
    pub(super) panicking: Option<&'static str>,
    pub(super) requests: Vec<String>,
    pub(super) players_made: usize,
    pub(super) players_left: usize,
}

impl World {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self {
            shared: Mutex::new(Shared {
                is_network_held: false,
                is_device_there: true,
                is_decoder_there: true,
                is_sound_undecodable: false,
                is_paused: false,
                audible: EVERYTHING,
                late_bytes: 0,
                broken: None,
                panicking: None,
                requests: Vec::new(),
                players_made: 0,
                players_left: 0,
            }),
            changed: Condvar::new(),
        })
    }

    pub(super) fn read(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap()
    }

    pub(super) fn change(&self, edit: impl FnOnce(&mut Shared)) {
        edit(&mut self.read());
        self.changed.notify_all();
    }

    pub(super) fn hear_until(&self, seconds: f64) {
        self.change(|shared| shared.audible = seconds);
    }

    pub(super) fn assert_soon(&self, what: &str, is_true: impl Fn(&Shared) -> bool) {
        let (_shared, waited) = self
            .changed
            .wait_timeout_while(self.read(), PATIENCE, |shared| !is_true(shared))
            .unwrap();
        assert!(!waited.timed_out(), "not {what}");
    }

    pub(super) fn assert_requested(&self, count: usize) {
        self.assert_soon("requested", |shared| shared.requests.len() >= count);
    }

    /// Blocks until `is_true` or a stop. The callback runs under the token's lock, so nobody asks
    /// the token anything while holding the world's.
    fn wait_until(self: &Arc<Self>, stop: &StopToken, is_true: impl Fn(&Shared) -> bool) {
        let is_stopped = Arc::new(AtomicBool::new(false));
        let (world, flag) = (Arc::clone(self), Arc::clone(&is_stopped));
        let _callback = stop.on_stop(move || {
            world.change(|_| flag.store(true, Ordering::Relaxed));
        });
        drop(self.changed.wait_while(self.read(), |shared| {
            !is_true(shared) && !is_stopped.load(Ordering::Relaxed)
        }));
    }
}

struct Appended {
    seconds: f64,
    is_finished: bool,
}

/// Takes its time to go, as the last steps of a thread can, and holds the world until then.
struct SlowGoodbye(#[expect(dead_code, reason = "held, not read")] Arc<World>);

impl Drop for SlowGoodbye {
    fn drop(&mut self) {
        thread::sleep(Duration::from_millis(100));
    }
}

thread_local! {
    /// Dropped after the thread's work is done, by what a thread does on its way out.
    static GOODBYE: RefCell<Option<SlowGoodbye>> = const { RefCell::new(None) };
}

pub(super) struct FakePlayer {
    world: Arc<World>,
    /// Taken only while the world is held.
    appended: Mutex<Appended>,
}

impl FakePlayer {
    fn is_all_heard(&self, shared: &Shared) -> bool {
        let appended = self.appended.lock().unwrap();
        appended.is_finished && shared.audible >= appended.seconds
    }

    fn is_failing(&self, shared: &Shared) -> bool {
        let has_sound = self.appended.lock().unwrap().seconds > 0.0;
        !shared.is_device_there || (shared.is_sound_undecodable && has_sound)
    }
}

impl SpeechPlayer for FakePlayer {
    fn append(&self, mp3: &[u8]) {
        let byte_count = u32::try_from(mp3.len()).unwrap();
        let seconds = f64::from(byte_count) / f64::from(MP3_BYTES_PER_SECOND);
        self.world
            .change(|_| self.appended.lock().unwrap().seconds += seconds);
    }

    fn finish_appending(&self) {
        self.world
            .change(|_| self.appended.lock().unwrap().is_finished = true);
    }

    fn pause(&self) {
        self.world.change(|shared| shared.is_paused = true);
    }

    fn resume(&self) {
        self.world.change(|shared| shared.is_paused = false);
    }

    fn position(&self) -> SpeechSeconds {
        let shared = self.world.read();
        SpeechSeconds(self.appended.lock().unwrap().seconds.min(shared.audible))
    }

    fn wait_for_end(&self, stop: &StopToken) -> bool {
        let goodbye = SlowGoodbye(Arc::clone(&self.world));
        GOODBYE.set(Some(goodbye));
        self.world.wait_until(stop, |shared| {
            self.is_all_heard(shared) || self.is_failing(shared)
        });
        let shared = self.world.read();
        self.is_all_heard(&shared) && !self.is_failing(&shared)
    }
}

impl Drop for FakePlayer {
    fn drop(&mut self) {
        self.world.change(|shared| shared.players_left -= 1);
    }
}

pub(super) struct FakeDecoder {
    sample_count: usize,
    is_failing: bool,
}

impl SpeechDecoder for FakeDecoder {
    fn decode(&mut self, mp3: &[u8], speech: &mut Vec<f32>) -> bool {
        for byte in mp3 {
            let loudness = if *byte == VOICED { 0.2 } else { 0.0 };
            for _ in 0..SAMPLES_PER_BYTE {
                let is_step_up = (self.sample_count / STEP_SAMPLES).is_multiple_of(2);
                self.sample_count += 1;
                speech.push(if is_step_up { loudness } else { -loudness });
            }
        }
        !self.is_failing
    }

    fn finish(&mut self, _speech: &mut Vec<f32>) -> bool {
        true
    }
}

pub(super) struct FakeBackend(pub(super) Arc<World>);

impl SpeechBackend for FakeBackend {
    type Voice = VoiceId;
    type Player = FakePlayer;
    type Decoder = FakeDecoder;

    fn fetch(
        &self,
        text: &[u16],
        _voice: VoiceId,
        sink: &mut dyn SpeechSink,
        stop: &StopToken,
    ) -> bool {
        let asked_for = String::from_utf16(text).unwrap();
        self.0
            .change(|shared| shared.requests.push(asked_for.clone()));
        let (is_broken, is_panicking, late_bytes) = {
            let shared = self.0.read();
            let is_it = |marked: Option<&str>| marked == Some(asked_for.as_str());
            (
                is_it(shared.broken),
                is_it(shared.panicking),
                shared.late_bytes,
            )
        };
        assert!(!is_panicking, "a bug of the backend");

        let (mut seconds, mut start) = (0.0, 0);
        for word in text.split(|unit| *unit == SPACE) {
            if stop.is_stopped() {
                return false;
            }
            if word.is_empty() {
                start += 1;
                continue;
            }
            let silence = if start == 0 { 0 } else { late_bytes };
            let mut mp3 = vec![SILENT; silence];
            mp3.resize(VOICE_BYTES, VOICED);
            mp3.resize(VOICE_BYTES + PAUSE_BYTES, SILENT);
            sink.add_audio(&mp3);
            sink.add_word(SpokenWord {
                start,
                length: word.len(),
                seconds: SpeechSeconds(seconds),
            });
            if is_broken {
                return false;
            }
            seconds += WORD_SECONDS;
            start += word.len() + 1;
            self.0.wait_until(stop, |shared| !shared.is_network_held);
        }
        !stop.is_stopped()
    }

    fn create_player(
        &self,
        _settings: &PlaybackSettings,
        _format: SoundFormat,
    ) -> Option<FakePlayer> {
        if !self.0.read().is_device_there {
            return None;
        }
        self.0.change(|shared| {
            shared.players_made += 1;
            shared.players_left += 1;
            shared.is_paused = false;
        });
        Some(FakePlayer {
            world: Arc::clone(&self.0),
            appended: Mutex::new(Appended {
                seconds: 0.0,
                is_finished: false,
            }),
        })
    }

    fn create_decoder(&self, _format: SoundFormat) -> Option<FakeDecoder> {
        let shared = self.0.read();
        shared.is_decoder_there.then(|| FakeDecoder {
            sample_count: 0,
            is_failing: shared.is_sound_undecodable,
        })
    }
}
