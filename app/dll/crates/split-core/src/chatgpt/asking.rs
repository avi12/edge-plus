//! The script that runs in a page of chatgpt.com and the code that drives it, against a made-up
//! service. Needs Node, as the rest of the repository does.

use std::collections::HashMap;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use serde::Deserialize;

use super::voices::{ChatgptVoiceId, ChatgptVoices};
use crate::google::words::{TextRange, WordSegmenter};
use crate::service_page::failure::ServiceFailure;
use crate::service_page::messages::RequestId;
use crate::service_page::node_page::NodePage;
use crate::service_page::speech::{SpeechRequest, fetch_speech};
use crate::speech::SpokenWord;
use crate::speech::backend::SpeechSink;
use crate::stop::{StopSource, StopToken};
use crate::voice_lists::fetch_voices;

const TEXT: &str = "Say \"this\"";
/// What the fake service sends for a text.
const SOUND_BYTES: usize = 20 * 3 * 384;
const FAKE_PAGE: &str = "chatgpt/asking/fake_page.mjs";

/// What reached the service.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Received {
    path: String,
    query: HashMap<String, String>,
    method: String,
    /// The number of the token it came with.
    token: Option<u32>,
    model: Option<String>,
    body: Option<Body>,
    is_aborted: bool,
    is_redirect_refused: bool,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    text: String,
}

fn received(page: &NodePage) -> Vec<Received> {
    page.report("reportRequests()")
}

fn received_at(page: &NodePage, path_end: &str) -> Vec<Received> {
    let mut received = received(page);
    received.retain(|request| request.path.ends_with(path_end));
    received
}

/// The whole text is a word.
struct OneWord;

impl WordSegmenter for OneWord {
    fn list_words(&self, text: &[u16]) -> Vec<TextRange> {
        vec![TextRange {
            start: 0,
            end: text.len(),
        }]
    }

    fn is_silent(&self, _code_point: u32) -> bool {
        false
    }
}

#[derive(Default)]
struct Arrived {
    sound: Vec<u8>,
    words: Vec<TextRange>,
}

impl SpeechSink for Arrived {
    fn add_audio(&mut self, sound: &[u8]) {
        self.sound.extend_from_slice(sound);
    }

    fn add_word(&mut self, _word: SpokenWord) {
        panic!("ChatGPT times no words");
    }

    fn add_untimed_words(&mut self, words: &[TextRange]) {
        assert!(self.sound.is_empty(), "the words come first");
        self.words.extend_from_slice(words);
    }
}

fn request(id: u32, text: &[u16]) -> SpeechRequest<'_, ChatgptVoiceId> {
    SpeechRequest {
        id: RequestId(id),
        text,
        voice: ChatgptVoiceId::new("cove").unwrap(),
    }
}

fn fetch(page: &NodePage, id: u32, stop: &StopToken) -> (Result<(), ServiceFailure>, Arrived) {
    let text: Vec<u16> = TEXT.encode_utf16().collect();
    let mut arrived = Arrived::default();
    let result = fetch_speech(page, &request(id, &text), &OneWord, &mut arrived, stop);
    (result, arrived)
}

fn fetch_from(scenario: &str) -> (Result<(), ServiceFailure>, Arrived, NodePage) {
    let page = NodePage::open(FAKE_PAGE, scenario);
    let (result, arrived) = fetch(&page, 1, &StopSource::new().token());
    (result, arrived, page)
}

#[test]
fn several_pieces_become_sound() {
    let page = NodePage::open(FAKE_PAGE, "speaks");
    let token = StopSource::new().token();
    for id in 1..=3 {
        let (result, arrived) = fetch(&page, id, &token);
        assert_eq!(result, Ok(()));
        assert_eq!(arrived.sound.len(), SOUND_BYTES);
        assert_eq!(arrived.words, [TextRange { start: 0, end: 10 }]);
    }
    let received = received(&page);
    let [session, pieces @ ..] = received.as_slice() else {
        panic!("the sign-in is looked up first");
    };
    let session = (session.path.as_str(), session.token);
    assert_eq!(session, ("/api/auth/session", None));
    assert_eq!(pieces.len(), 3, "the token is looked up once");
    let models: Vec<_> = pieces.iter().map(|piece| piece.model.as_deref()).collect();
    assert_eq!(models, [None, Some("latest"), Some("latest")]);
    for piece in pieces {
        assert_eq!(piece.path, "/backend-api/read-aloud/synthesize");
        assert_eq!(piece.method, "POST");
        let query = [("format", "mp3"), ("voice", "cove")];
        let query = query.map(|(name, value)| (name.to_owned(), value.to_owned()));
        assert_eq!(piece.query, HashMap::from(query));
        let text = TEXT.to_owned();
        assert_eq!(piece.body, Some(Body { text }));
        assert_eq!(piece.token, Some(1));
        assert!(piece.is_redirect_refused);
    }
}

#[test]
fn a_token_is_looked_up_again_after_a_minute() {
    let page = NodePage::open(FAKE_PAGE, "speaks");
    let token = StopSource::new().token();
    assert_eq!(fetch(&page, 1, &token).0, Ok(()));
    page.run("waitAMinute()");
    assert_eq!(fetch(&page, 2, &token).0, Ok(()));
    assert_eq!(received_at(&page, "synthesize")[1].token, Some(2));
}

#[test]
fn a_token_that_expires_is_read_anew_once() {
    let page = NodePage::open(FAKE_PAGE, "tokenExpires");
    let token = StopSource::new().token();
    for id in 1..=2 {
        let (result, arrived) = fetch(&page, id, &token);
        assert_eq!((result, arrived.sound.len()), (Ok(()), SOUND_BYTES));
    }
    let tokens: Vec<_> = received_at(&page, "synthesize")
        .iter()
        .map(|piece| piece.token)
        .collect();
    assert_eq!(tokens, [Some(1), Some(1), Some(2)]);

    let (result, _, page) = fetch_from("tokenNeverGood");
    assert_eq!(result, Err(ServiceFailure::NotSignedIn));
    assert_eq!(received_at(&page, "synthesize").len(), 2);
}

#[test]
fn what_goes_wrong() {
    for (scenario, failure, asked_for_speech) in [
        ("signedOut", ServiceFailure::NotSignedIn, 0),
        ("sessionRefused", ServiceFailure::Refused, 0),
        ("sessionChallenged", ServiceFailure::Challenged, 0),
        ("offline", ServiceFailure::Closed, 0),
        ("elsewhere", ServiceFailure::Closed, 0),
        ("abandonedAtAnswer", ServiceFailure::Closed, 1),
        ("forbidden", ServiceFailure::Refused, 1),
        ("limit", ServiceFailure::LimitReached, 1),
        ("broken", ServiceFailure::Refused, 1),
        ("challenged", ServiceFailure::Challenged, 1),
        ("pageInsteadOfSound", ServiceFailure::Refused, 1),
        ("noMp3", ServiceFailure::Refused, 1),
        ("empty", ServiceFailure::Closed, 1),
    ] {
        let (result, arrived, page) = fetch_from(scenario);
        assert_eq!(result, Err(failure), "{scenario}");
        assert!(arrived.sound.is_empty(), "{scenario}");
        let asked = received_at(&page, "synthesize");
        assert_eq!(asked.len(), asked_for_speech, "{scenario}");
    }
}

#[test]
fn elsewhere_nobody_is_asked() {
    let (_, _, page) = fetch_from("elsewhere");
    assert_eq!(received(&page).len(), 0);
}

#[test]
fn what_arrived_of_a_cut_answer_is_kept() {
    let (result, arrived, _page) = fetch_from("cut");
    assert_eq!(result, Err(ServiceFailure::Closed));
    assert_ne!(arrived.sound.len(), 0);
}

#[test]
fn a_service_that_hangs_is_given_up() {
    for scenario in ["hangs", "hangsInTheMiddle"] {
        let (result, _, page) = fetch_from(scenario);
        assert_eq!(result, Err(ServiceFailure::Silent), "{scenario}");
        assert!(received_at(&page, "synthesize")[0].is_aborted, "{scenario}");
    }
}

#[test]
fn a_stop_ends_the_request() {
    let page = NodePage::open(FAKE_PAGE, "hangs");
    let source = StopSource::new();
    let token = source.token();
    let begun = Instant::now();
    thread::scope(|scope| {
        let fetching = scope.spawn(|| fetch(&page, 1, &token).0);
        thread::sleep(Duration::from_millis(500));
        source.stop();
        assert_eq!(fetching.join().unwrap(), Err(ServiceFailure::Stopped));
    });
    assert!(begun.elapsed() < Duration::from_secs(4));
    assert!(received_at(&page, "synthesize")[0].is_aborted);
}

/// Scripts can run long after they were given up, and any of them can be the last to run.
#[test]
fn a_text_leaves_only_while_somebody_waits() {
    let text: Vec<u16> = TEXT.encode_utf16().collect();
    let request = request(1, &text).page_request();
    let fresh = || request.drain_script(SystemTime::now());
    let stale = || request.drain_script(SystemTime::now() - Duration::from_secs(3));
    let settle = || thread::sleep(Duration::from_millis(100));

    let page = NodePage::open(FAKE_PAGE, "speaks");
    page.run(&request.start_script().unwrap());
    page.run(&stale());
    settle();
    assert!(received(&page).is_empty(), "nobody is asked");
    page.run(&fresh());
    settle();
    page.run(&stale());
    settle();
    assert_eq!(received(&page).len(), 1, "the text is kept");
    page.run(&request.stop_script());
    page.run(&fresh());
    settle();
    assert_eq!(received(&page).len(), 1, "also after the end");
}

#[test]
fn a_page_that_was_loaded_again_is_a_closed_one() {
    let page = NodePage::open(FAKE_PAGE, "hangs");
    thread::scope(|scope| {
        let fetching = scope.spawn(|| fetch(&page, 1, &StopSource::new().token()).0);
        thread::sleep(Duration::from_millis(500));
        page.run("delete globalThis.edgePlusPage; ''");
        assert_eq!(fetching.join().unwrap(), Err(ServiceFailure::Closed));
    });
}

#[test]
fn lists_the_voices_while_a_text_is_read() {
    let page = NodePage::open(FAKE_PAGE, "speaks");
    let token = StopSource::new().token();
    let voices = thread::scope(|scope| {
        let speaking = scope.spawn(|| fetch(&page, 1, &token).0);
        let voices = fetch_voices::<ChatgptVoices>(&page, RequestId(1), &token).unwrap();
        assert_eq!(speaking.join().unwrap(), Ok(()));
        voices
    });
    let shown: Vec<_> = voices
        .offered()
        .iter()
        .map(|voice| {
            (
                voice.id.as_str(),
                voice.name.as_str(),
                voice.full_description(),
            )
        })
        .collect();
    let arbor = "Easygoing and versatile \u{B7} American".to_owned();
    let sol = "Savvy and relaxed".to_owned();
    assert_eq!(shown, [("fathom", "Arbor", arbor), ("glimmer", "Sol", sol)]);
    let asked = &received_at(&page, "voices")[0];
    assert_eq!((asked.method.as_str(), asked.body.is_none()), ("GET", true));
}

#[test]
fn a_list_that_can_not_be_had() {
    for (scenario, failure) in [
        ("signedOut", ServiceFailure::NotSignedIn),
        ("voicesRefused", ServiceFailure::Refused),
        ("voicesChanged", ServiceFailure::Closed),
    ] {
        let page = NodePage::open(FAKE_PAGE, scenario);
        let result = fetch_voices::<ChatgptVoices>(&page, RequestId(1), &StopSource::new().token());
        assert_eq!(result.err(), Some(failure), "{scenario}");
    }
}
