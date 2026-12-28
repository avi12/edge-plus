//! The script that runs in a page of claude.ai and the code that drives it, against a made-up
//! service. Needs Node, as the rest of the repository does.

use std::thread;
use std::time::{Duration, Instant, SystemTime};

use serde::Deserialize;

use super::voices::ClaudeVoiceId;
use crate::audio::opus_packets::PacketReader;
use crate::google::words::{TextRange, WordSegmenter};
use crate::service_page::failure::ServiceFailure;
use crate::service_page::messages::RequestId;
use crate::service_page::node_page::NodePage;
use crate::service_page::speech::{SpeechRequest, fetch_speech};
use crate::speech::SpokenWord;
use crate::speech::backend::SpeechSink;
use crate::stop::{StopSource, StopToken};

const TEXT: &str = "Say \"this\"";
/// What the fake service sends.
const PACKET_COUNT: usize = 60;

const FAKE_PAGE: &str = "claude/asking/fake_page.mjs";

/// What reached the service through one connection.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Connection {
    address: String,
    query: Query,
    sent: Vec<Sent>,
    is_closed: bool,
}

#[derive(Debug, PartialEq, Deserialize)]
struct Query {
    output_format: String,
    voice: String,
    tts_speed: String,
    client_platform: String,
    speech_backend: Option<String>,
    organization_uuid: String,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Sent {
    TextChunk { text: String },
    CloseStream,
}

fn connections_of(page: &NodePage) -> Vec<Connection> {
    page.report("reportSockets()")
}

/// Words are what is between spaces.
struct Spaces;

impl WordSegmenter for Spaces {
    fn list_words(&self, text: &[u16]) -> Vec<TextRange> {
        let mut start = 0;
        text.split(|unit| *unit == u16::from(b' '))
            .map(|word| {
                let range = TextRange {
                    start,
                    end: start + word.len(),
                };
                start = range.end + 1;
                range
            })
            .collect()
    }

    fn is_silent(&self, _code_point: u32) -> bool {
        false
    }
}

#[derive(Default)]
struct Arrived {
    packets: Vec<Vec<u8>>,
    pieces: usize,
    words: Vec<TextRange>,
}

impl SpeechSink for Arrived {
    fn add_audio(&mut self, sound: &[u8]) {
        self.pieces += 1;
        let mut reader = PacketReader::default();
        reader.add(sound);
        while let Some(packet) = reader.next_packet() {
            self.packets.push(packet.to_vec());
        }
    }

    fn add_word(&mut self, _word: SpokenWord) {
        panic!("Claude times no words");
    }

    fn add_untimed_words(&mut self, words: &[TextRange]) {
        assert_eq!(self.pieces, 0, "the words come first");
        self.words.extend_from_slice(words);
    }
}

fn fetch(page: &NodePage, id: u32, stop: &StopToken) -> (Result<(), ServiceFailure>, Arrived) {
    let text: Vec<u16> = TEXT.encode_utf16().collect();
    let request = SpeechRequest {
        id: RequestId(id),
        text: &text,
        voice: ClaudeVoiceId::Mellow,
    };
    let mut arrived = Arrived::default();
    let result = fetch_speech(page, &request, &Spaces, &mut arrived, stop);
    (result, arrived)
}

fn fetch_from(scenario: &str) -> (Result<(), ServiceFailure>, Arrived, Vec<Connection>) {
    let page = NodePage::open(FAKE_PAGE, scenario);
    let (result, arrived) = fetch(&page, 1, &StopSource::new().token());
    (result, arrived, connections_of(&page))
}

#[test]
fn a_text_becomes_packets_in_order() {
    let page = NodePage::open(FAKE_PAGE, "speaks");
    let token = StopSource::new().token();
    for id in 1..=2 {
        let (result, arrived) = fetch(&page, id, &token);
        assert_eq!(result, Ok(()));
        assert_eq!(arrived.packets, vec![vec![0x78, 1, 2, 3]; PACKET_COUNT]);
        assert_eq!(
            arrived.words,
            [
                TextRange { start: 0, end: 3 },
                TextRange { start: 4, end: 10 }
            ]
        );
    }
    let connections = connections_of(&page);
    assert_eq!(connections.len(), 2, "one for each text");
    for connection in connections {
        assert_eq!(
            connection.address,
            "wss://claude.ai/api/ws/text_to_speech/text_stream"
        );
        assert_eq!(
            connection.query,
            Query {
                output_format: "opus_48000_32".to_owned(),
                voice: "mellow".to_owned(),
                tts_speed: "1.00".to_owned(),
                client_platform: "web_claude_ai".to_owned(),
                speech_backend: Some("claudeai-speech".to_owned()),
                organization_uuid: "chats".to_owned(),
            }
        );
        let text = TEXT.to_owned();
        assert_eq!(
            connection.sent,
            [Sent::TextChunk { text }, Sent::CloseStream]
        );
        assert!(connection.is_closed);
    }
}

#[test]
fn what_goes_wrong_before_the_text_is_sent() {
    for (scenario, failure, connection_count) in [
        ("signedOut", ServiceFailure::NotSignedIn, 0),
        ("challenged", ServiceFailure::Refused, 0),
        ("noPlan", ServiceFailure::Refused, 0),
        (
            "severalOrganizations",
            ServiceFailure::SeveralOrganizations,
            0,
        ),
        ("abandonedAtLookup", ServiceFailure::Closed, 0),
        ("abandonedAtHandshake", ServiceFailure::Closed, 1),
        ("offline", ServiceFailure::Closed, 0),
        ("elsewhere", ServiceFailure::Closed, 0),
        ("refusesSocket", ServiceFailure::Refused, 1),
    ] {
        let (result, arrived, connections) = fetch_from(scenario);
        assert_eq!(result, Err(failure), "{scenario}");
        assert_eq!(arrived.pieces, 0, "{scenario}");
        assert_eq!(connections.len(), connection_count, "{scenario}");
        let is_text_kept = connections
            .iter()
            .all(|connection| connection.sent.is_empty());
        assert!(is_text_kept, "{scenario}");
    }
}

#[test]
fn what_goes_wrong_behind_it() {
    let (result, _, connections) = fetch_from("limit");
    assert_eq!(result, Err(ServiceFailure::LimitReached));
    assert!(connections[0].is_closed);
    let (result, arrived, _) = fetch_from("breaksOff");
    assert_eq!(result, Err(ServiceFailure::Closed));
    assert_eq!(arrived.packets.len(), 1, "what arrived is kept");
}

#[test]
fn a_page_nobody_drains_ends_the_request() {
    let (result, arrived, connections) = fetch_from("abandoned");
    assert_eq!(result, Err(ServiceFailure::Closed));
    assert_eq!(arrived.packets.len(), 0);
    assert!(connections[0].is_closed);
}

/// Scripts can run long after they were given up, and any of them can be the last to run.
#[test]
fn a_text_leaves_only_while_somebody_waits() {
    let text: Vec<u16> = TEXT.encode_utf16().collect();
    let request = SpeechRequest {
        id: RequestId(1),
        text: &text,
        voice: ClaudeVoiceId::Mellow,
    }
    .page_request();
    let start = request.start_script().unwrap();
    let fresh = || request.drain_script(SystemTime::now());
    let stale = || request.drain_script(SystemTime::now() - Duration::from_secs(3));
    let settle = || thread::sleep(Duration::from_millis(100));

    let page = NodePage::open(FAKE_PAGE, "speaks");
    page.run(&start);
    page.run(&stale());
    settle();
    assert!(connections_of(&page).is_empty(), "nobody is asked");
    page.run(&fresh());
    settle();
    page.run(&stale());
    settle();
    let connections = connections_of(&page);
    assert_eq!(connections.len(), 1);
    assert!(connections[0].sent.is_empty(), "the text is kept");
    page.run(&request.stop_script());
    page.run(&fresh());
    settle();
    let connections = connections_of(&page);
    assert!(connections[0].sent.is_empty(), "also after the end");
    assert!(connections[0].is_closed);
}

#[test]
fn asks_again_without_a_backend_the_service_does_not_know() {
    let (result, arrived, connections) = fetch_from("unknownBackend");
    assert_eq!(result, Ok(()));
    assert_eq!(arrived.packets.len(), PACKET_COUNT);
    assert_eq!(connections.len(), 2);
    assert_eq!(connections[1].query.speech_backend, None);
}

#[test]
fn a_stop_closes_the_connection() {
    let page = NodePage::open(FAKE_PAGE, "silent");
    let source = StopSource::new();
    let token = source.token();
    let begun = Instant::now();
    thread::scope(|scope| {
        let fetching = scope.spawn(|| fetch(&page, 1, &token).0);
        thread::sleep(Duration::from_millis(300));
        source.stop();
        assert_eq!(fetching.join().unwrap(), Err(ServiceFailure::Stopped));
    });
    assert!(begun.elapsed() < Duration::from_secs(4));
    assert!(
        connections_of(&page)
            .iter()
            .all(|connection| connection.is_closed)
    );
}

#[test]
fn a_silent_service_is_given_up() {
    let (result, _, connections) = fetch_from("silent");
    assert_eq!(result, Err(ServiceFailure::Silent));
    assert!(connections[0].is_closed);
}

#[test]
fn an_answer_that_is_complete_without_sound_is_a_silent_one() {
    let (result, arrived, connections) = fetch_from("completesWithoutSound");
    assert_eq!(result, Err(ServiceFailure::Silent));
    assert_eq!(arrived.packets.len(), 0);
    assert!(connections[0].is_closed);
}

#[test]
fn a_page_that_was_loaded_again_is_a_closed_one() {
    let page = NodePage::open(FAKE_PAGE, "silent");
    thread::scope(|scope| {
        let fetching = scope.spawn(|| fetch(&page, 1, &StopSource::new().token()).0);
        thread::sleep(Duration::from_millis(500));
        page.run("delete globalThis.edgePlusPage; ''");
        assert_eq!(fetching.join().unwrap(), Err(ServiceFailure::Closed));
    });
}
