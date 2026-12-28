//! One utterance being said: hands its sound to a player as it arrives and tells the listener what
//! is heard, when it is heard.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::thread::{self, ScopedJoinHandle};

use super::SpeechSeconds;
use super::backend::{SpeechBackend, SpeechDecoder, SpeechPlayer};
use super::listening::Listening;
use super::speaker_state::{SpeakerState, SpeechNews, SpeechToSay};
use super::speech_queue::PlaybackEnd;
use super::timing::{TextEnd, Timing};
use super::utterance::{Listener, SpeechEvent, SpeechReport};
use super::voice::Voice;
use crate::stop::StopSource;

/// Whether the utterance is still being said.
#[derive(Clone, Copy, Eq, PartialEq)]
enum Course {
    GoesOn,
    IsOver,
}

/// What was found in the sound that arrived. Each comes after the one before.
#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum Recording {
    Empty,
    /// There is sound, but no speech in it yet.
    Speechless,
    Speaking,
    /// It isn't what the service said it would be.
    Undecodable,
}

/// The thread that waits for the end of the sound. However the utterance is left, it is stopped
/// and joined: a scope alone waits only until its threads' work is done, and one that still has
/// its last steps to go would take them in a DLL that is no longer there.
struct EndWatch<'scope> {
    stop: StopSource,
    thread: Option<ScopedJoinHandle<'scope, ()>>,
}

impl Drop for EndWatch<'_> {
    fn drop(&mut self) {
        self.stop.stop();
        if let Some(thread) = self.thread.take() {
            // Whether it panicked or not, it has ended.
            drop(thread.join());
        }
    }
}

/// Returns once the utterance is over, stopped or replaced. A panic is an utterance that can't be
/// read on: it has to end, and the next one still has to be said.
pub(super) fn perform<B: SpeechBackend>(
    backend: &B,
    state: &SpeakerState<B::Voice>,
    listener: &Listener,
    speech: &SpeechToSay,
) {
    let teller = Teller {
        state,
        listener,
        speech,
    };
    if catch_unwind(AssertUnwindSafe(|| say(backend, teller))).is_err() {
        teller.tell(SpeechEvent::Error);
    }
}

fn say<B: SpeechBackend>(backend: &B, teller: Teller<'_, B::Voice>) {
    let Teller { state, speech, .. } = teller;
    let Some(player) = backend.create_player(&speech.settings, speech.format) else {
        // Without a decoder another service may still be heard, without a device none.
        let has_decoder = backend.create_decoder(speech.format).is_some();
        teller.tell(if has_decoder {
            SpeechEvent::NoSound
        } else {
            SpeechEvent::Error
        });
        return;
    };
    thread::scope(|scope| {
        // `wait_for_end` is the only place where a player says that it can't go on, and it blocks.
        let mut watch = EndWatch {
            stop: StopSource::new(),
            thread: None,
        };
        let token = watch.stop.token();
        let player = &player;
        let thread = thread::Builder::new()
            .name("speech end".to_owned())
            .spawn_scoped(scope, move || {
                let is_heard = player.wait_for_end(&token);
                let end = if is_heard {
                    PlaybackEnd::Heard
                } else {
                    PlaybackEnd::Lost
                };
                state.report_end(speech.id, end);
            });
        let Ok(thread) = thread else {
            teller.tell(SpeechEvent::NoSound);
            return;
        };
        watch.thread = Some(thread);
        let mut timing = Timing::new(&speech.text, speech.settings.rate);
        let decoder = backend.create_decoder(speech.format);
        if decoder.is_none() {
            timing.end_speech();
        }
        Performance {
            teller,
            player,
            decoder,
            timing,
            listening: Listening::new(speech.settings.rate),
            news_number: None,
            is_paused: false,
            is_all_passed_on: false,
            recording: Recording::Empty,
        }
        .run();
    });
}

#[derive(Clone, Copy)]
struct Teller<'speech, V: Voice> {
    state: &'speech SpeakerState<V>,
    listener: &'speech Listener,
    speech: &'speech SpeechToSay,
}

impl<V: Voice> Teller<'_, V> {
    fn tell(&self, event: SpeechEvent) -> Course {
        self.tell_place(event, 0, 0)
    }

    fn tell_place(&self, event: SpeechEvent, text_index: usize, text_length: usize) -> Course {
        let Some(_telling) = self.state.begin_telling(self.speech.id, event) else {
            return Course::IsOver;
        };
        (self.listener)(&SpeechReport {
            utterance: self.speech.utterance_id,
            event,
            text_index,
            text_length,
        });
        Course::GoesOn
    }
}

struct Performance<'speech, V: Voice, P, D> {
    teller: Teller<'speech, V>,
    player: &'speech P,
    /// None when there is none, or once it failed or is done.
    decoder: Option<D>,
    timing: Timing,
    listening: Listening,
    news_number: Option<u64>,
    is_paused: bool,
    is_all_passed_on: bool,
    recording: Recording,
}

impl<V: Voice, P: SpeechPlayer, D: SpeechDecoder> Performance<'_, V, P, D> {
    fn run(mut self) {
        while self.go_on() == Course::GoesOn {}
    }

    /// One look at where things stand, and a sleep until the next.
    fn go_on(&mut self) -> Course {
        let (state, id) = (self.teller.state, self.teller.speech.id);
        let Some(news) = state.take_news(id) else {
            return Course::IsOver;
        };
        if self.news_number != Some(news.number) {
            self.news_number = Some(news.number);
            self.listening.expect_movement();
            self.pass_on(&news);
        }

        let position = self.player.position();
        if self.tell_heard(position) == Course::IsOver {
            return Course::IsOver;
        }
        if news.end != PlaybackEnd::NotYet {
            self.tell_end(&news);
            return Course::IsOver;
        }

        state.report_heard(id, position);
        let sleep = if news.is_paused {
            None
        } else {
            let until_word = self.timing.until_next(position);
            self.listening.until_next(position, &news, until_word)
        };
        state.wait_for_news(news.number, sleep);
        Course::GoesOn
    }

    fn pass_on(&mut self, news: &SpeechNews) {
        if news.is_paused != self.is_paused {
            self.is_paused = news.is_paused;
            if self.is_paused {
                self.player.pause();
            } else {
                self.player.resume();
            }
        }
        // The player first: placing the words may not hold up the sound.
        let is_last_of_it = news.is_over && !self.is_all_passed_on;
        if !news.arrived.sound.is_empty() {
            self.player.append(&news.arrived.sound);
        }
        if is_last_of_it {
            self.player.finish_appending();
        }

        self.timing.add_words(&news.arrived.words);
        self.timing.add_untimed_words(&news.arrived.untimed_words);
        self.decode(&news.arrived.sound, is_last_of_it);
        if is_last_of_it {
            self.is_all_passed_on = true;
            self.timing.set_over(if news.has_failed {
                TextEnd::BrokenOff
            } else {
                TextEnd::Whole
            });
        }
    }

    /// Gives the sound to the timing long before it is heard, so that a word can be placed with
    /// the sound that follows it.
    fn decode(&mut self, sound: &[u8], is_last_of_it: bool) {
        let Some(decoder) = &mut self.decoder else {
            return;
        };
        if !sound.is_empty() {
            self.recording = self.recording.max(Recording::Speechless);
        }
        let mut speech = Vec::new();
        let is_decoded = (sound.is_empty() || decoder.decode(sound, &mut speech))
            && (!is_last_of_it || decoder.finish(&mut speech));
        if !speech.is_empty() {
            self.recording = Recording::Speaking;
            self.timing.add_speech(&speech);
        }
        let is_speechless = is_last_of_it && self.recording == Recording::Speechless;
        if !is_decoded || is_speechless {
            self.recording = Recording::Undecodable;
        }
        if !is_decoded || is_last_of_it {
            self.timing.end_speech();
            self.decoder = None;
        }
    }

    fn tell_heard(&mut self, position: SpeechSeconds) -> Course {
        let is_starting = self.listening.take_start(position);
        if is_starting && self.teller.tell(SpeechEvent::Start) == Course::IsOver {
            return Course::IsOver;
        }
        if !self.listening.is_started() {
            return Course::GoesOn;
        }
        while let Some(word) = self.timing.take_due_word(position) {
            let course = self
                .teller
                .tell_place(SpeechEvent::Word, word.start, word.length);
            if course == Course::IsOver {
                return Course::IsOver;
            }
        }
        Course::GoesOn
    }

    /// A text that broke off is an error, told once what there was of it is heard. The start of a
    /// sound can be too little to play, so that comes first.
    fn tell_end(&self, news: &SpeechNews) {
        if news.has_failed {
            self.teller.tell(SpeechEvent::Error);
            return;
        }
        if news.end == PlaybackEnd::Lost {
            // Sound that can't be decoded is the service's fault, not this computer's.
            let is_undecodable = self.recording == Recording::Undecodable;
            self.teller.tell(if is_undecodable {
                SpeechEvent::Error
            } else {
                SpeechEvent::NoSound
            });
            return;
        }
        let text_length = self.teller.speech.text.len();
        self.teller.tell_place(SpeechEvent::End, text_length, 0);
    }
}
