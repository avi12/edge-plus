//! What the speech tests of every service that is asked through a page have in common.

use std::thread;
use std::time::{Duration, Instant};

use super::failure::ServiceFailure;
use super::messages::RequestId;
use super::node_page::NodePage;
use super::speech::{PageVoice, SpeechRequest, fetch_speech};
use crate::google::words::TextRange;
use crate::google::words::space_segmenter::SpaceSegmenter;
use crate::speech::SpokenWord;
use crate::speech::backend::SpeechSink;
use crate::stop::{StopSource, StopToken};

pub(crate) const TEXT: &str = "Say \"this\"";
pub(crate) const WORDS: [TextRange; 2] = [
    TextRange { start: 0, end: 3 },
    TextRange { start: 4, end: 10 },
];
/// By then a text has reached the service, which takes several drains.
const UNTIL_ASKED: Duration = Duration::from_millis(500);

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
    page: &NodePage,
    id: u32,
    voice: impl PageVoice,
    stop: &StopToken,
) -> (Result<(), ServiceFailure>, Arrived) {
    let text: Vec<u16> = TEXT.encode_utf16().collect();
    let request = SpeechRequest {
        id: RequestId(id),
        text: &text,
        voice,
    };
    let mut arrived = Arrived::default();
    let result = fetch_speech(page, &request, &SpaceSegmenter, &mut arrived, stop);
    (result, arrived)
}

/// `page` is one whose service never answers a text.
pub(crate) fn check_a_stop_ends_the_request(page: &NodePage, voice: impl PageVoice) {
    let source = StopSource::new();
    let token = source.token();
    let begun = Instant::now();
    thread::scope(|scope| {
        let fetching = scope.spawn(|| fetch(page, 1, voice, &token).0);
        thread::sleep(UNTIL_ASKED);
        source.stop();
        assert_eq!(fetching.join().unwrap(), Err(ServiceFailure::Stopped));
    });
    assert!(begun.elapsed() < Duration::from_secs(4));
}

/// `page` is one whose service never answers a text.
pub(crate) fn check_a_reloaded_page_is_a_closed_one(page: &NodePage, voice: impl PageVoice) {
    thread::scope(|scope| {
        let fetching = scope.spawn(|| fetch(page, 1, voice, &StopSource::new().token()).0);
        thread::sleep(UNTIL_ASKED);
        page.run("delete globalThis.edgePlusPage; ''");
        assert_eq!(fetching.join().unwrap(), Err(ServiceFailure::Closed));
    });
}
