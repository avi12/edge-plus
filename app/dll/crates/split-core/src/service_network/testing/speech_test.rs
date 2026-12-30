//! What the speech tests of every service have in common.

use std::thread;
use std::time::{Duration, Instant};

use super::fake_edge::FakeNetwork;
use crate::google::words::TextRange;
use crate::google::words::space_segmenter::SpaceSegmenter;
use crate::service_network::failure::ServiceFailure;
use crate::service_network::speech::{ServiceVoice, SpeechRequest, fetch_speech};
use crate::speech::SpokenWord;
use crate::speech::backend::SpeechSink;
use crate::stop::{StopSource, StopToken};

pub(crate) const TEXT: &str = "Say \"this\"";
pub(crate) const WORDS: [TextRange; 2] = [
    TextRange { start: 0, end: 3 },
    TextRange { start: 4, end: 10 },
];

/// What was handed to the player.
#[derive(Default)]
pub(crate) struct Arrived {
    /// As it was handed over, piece by piece.
    pub(crate) sound: Vec<Vec<u8>>,
    pub(crate) words: Vec<TextRange>,
}

impl SpeechSink for Arrived {
    fn add_audio(&mut self, sound: &[u8]) {
        self.sound.push(sound.to_vec());
    }

    fn add_word(&mut self, _word: SpokenWord) {
        panic!("no such service times its words");
    }

    fn add_untimed_words(&mut self, words: &[TextRange]) {
        assert!(self.sound.is_empty(), "the words come first");
        self.words.extend_from_slice(words);
    }
}

/// Has [`TEXT`] said by `voice`.
pub(crate) fn fetch(
    network: &FakeNetwork,
    voice: impl ServiceVoice,
    stop: &StopToken,
) -> (Result<(), ServiceFailure>, Arrived) {
    let text: Vec<u16> = TEXT.encode_utf16().collect();
    let request = SpeechRequest { text: &text, voice };
    let mut arrived = Arrived::default();
    let profile = network.profile();
    let result = fetch_speech(&profile, &request, &SpaceSegmenter, &mut arrived, stop);
    (result, arrived)
}

/// `network` has a service that never answers a text. The stop comes once `has_text` says that one
/// reached it.
pub(crate) fn check_a_stop_ends_the_request(
    network: &FakeNetwork,
    voice: impl ServiceVoice,
    has_text: impl Fn(&FakeNetwork) -> bool,
) {
    let source = StopSource::new();
    let token = source.token();
    let begun = Instant::now();
    thread::scope(|scope| {
        let fetching = scope.spawn(|| fetch(network, voice, &token).0);
        network.wait_until(has_text);
        source.stop();
        assert_eq!(fetching.join().unwrap(), Err(ServiceFailure::Stopped));
    });
    assert!(begun.elapsed() < Duration::from_secs(4));
    assert!(network.is_idle());
}
