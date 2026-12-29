//! The script that runs in a page of claude.ai and the code that drives it, against a made-up
//! service. Needs Node, as the rest of the repository does.

use std::thread;
use std::time::{Duration, SystemTime};

use serde::Deserialize;

use super::voice_list::ClaudeVoices;
use super::voices::ClaudeVoiceId;
use crate::audio::opus_packets::PacketReader;
use crate::service_page::failure::ServiceFailure;
use crate::service_page::messages::RequestId;
use crate::service_page::node_page::NodePage;
use crate::service_page::speech::SpeechRequest;
use crate::service_page::speech_test::{self, Arrived, TEXT, WORDS};
use crate::stop::{StopSource, StopToken};
use crate::voice_lists::{fetch_voices, voice_table};

/// What the fake service sends.
const PACKET_COUNT: usize = 60;

const FAKE_PAGE: &str = "claude/asking/fake_page.mjs";

fn mellow() -> ClaudeVoiceId {
    ClaudeVoiceId::new("mellow").unwrap()
}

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

/// A piece holds whole packets, so each is read by itself.
fn packets_of(arrived: &Arrived) -> Vec<Vec<u8>> {
    let mut packets = Vec::new();
    for piece in &arrived.sound {
        let mut reader = PacketReader::default();
        reader.add(piece);
        while let Some(packet) = reader.next_packet() {
            packets.push(packet.to_vec());
        }
    }
    packets
}

fn fetch(page: &NodePage, id: u32, stop: &StopToken) -> (Result<(), ServiceFailure>, Arrived) {
    speech_test::fetch(page, id, mellow(), stop)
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
        let sent = vec![vec![0x78, 1, 2, 3]; PACKET_COUNT];
        assert_eq!(packets_of(&arrived), sent);
        assert_eq!(arrived.words, WORDS);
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
        ("challenged", ServiceFailure::Challenged, 0),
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
        assert!(arrived.sound.is_empty(), "{scenario}");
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
    assert_eq!(packets_of(&arrived).len(), 1, "what arrived is kept");
}

#[test]
fn a_page_nobody_drains_ends_the_request() {
    let (result, arrived, connections) = fetch_from("abandoned");
    assert_eq!(result, Err(ServiceFailure::Closed));
    assert_eq!(arrived.sound.len(), 0);
    assert!(connections[0].is_closed);
}

/// Scripts can run long after they were given up, and any of them can be the last to run.
#[test]
fn a_text_leaves_only_while_somebody_waits() {
    let text: Vec<u16> = TEXT.encode_utf16().collect();
    let request = SpeechRequest {
        id: RequestId(1),
        text: &text,
        voice: mellow(),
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
    assert_eq!(packets_of(&arrived).len(), PACKET_COUNT);
    assert_eq!(connections.len(), 2);
    assert_eq!(connections[1].query.speech_backend, None);
}

#[test]
fn a_stop_closes_the_connection() {
    let page = NodePage::open(FAKE_PAGE, "silent");
    speech_test::check_a_stop_ends_the_request(&page, mellow());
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
    assert_eq!(arrived.sound.len(), 0);
    assert!(connections[0].is_closed);
}

#[test]
fn a_page_that_was_loaded_again_is_a_closed_one() {
    let page = NodePage::open(FAKE_PAGE, "silent");
    speech_test::check_a_reloaded_page_is_a_closed_one(&page, mellow());
}

fn list_from(scenario: &str) -> (Result<ClaudeVoices, ServiceFailure>, Vec<String>) {
    let page = NodePage::open(FAKE_PAGE, scenario);
    let stop = StopSource::new().token();
    let list = fetch_voices(&page, RequestId(1), Vec::new(), &stop);
    assert!(connections_of(&page).is_empty(), "no text is said for it");
    (list, page.report("reportAddresses()"))
}

#[test]
fn the_voices_are_read_from_what_the_apps_start_with() {
    let (list, addresses) = list_from("speaks");
    let start = "/edge-api/bootstrap/chats/app_start?statsig_hashing_algorithm=djb2\
        &growthbook_format=sdk&include_system_prompts=false";
    assert_eq!(addresses, ["/api/organizations", start]);
    let list = list.unwrap();
    let kept = serde_json::to_string(&list).unwrap();
    assert!(!kept.contains("made@up"), "only the voices leave the page");
    assert_eq!(serde_json::from_str::<ClaudeVoices>(&kept).unwrap(), list);
    let table = voice_table(Some(&list));
    let luz = r#"{"service":"Claude","name":"Luz","description":"Female","id":"claude-es-luz","isFemale":true,"english":"en","language":"es","readsAnyLanguage":true,"tag":"\u2062"}"#;
    let plain =
        r#""name":"Plain","description":"","id":"claude-plain","english":"en","language":"en""#;
    assert!(table.contains(luz), "{table}");
    assert!(table.contains(plain), "{table}");
    // The server names voices for English, so none is added to them.
    assert!(!table.contains("Buttery"), "{table}");
}

/// The apps then offer the five their own code names.
#[test]
fn english_is_never_without_a_voice() {
    for (scenario, has_spanish) in [("onlySpanish", true), ("noVoices", false)] {
        let (list, _) = list_from(scenario);
        let table = voice_table(Some(&list.unwrap()));
        assert_eq!(table.contains("claude-es-luz"), has_spanish, "{table}");
        assert!(table.contains("claude-buttery"), "{table}");
    }
}

#[test]
fn a_list_that_can_not_be_had() {
    for (scenario, failure) in [
        ("signedOut", ServiceFailure::NotSignedIn),
        ("challenged", ServiceFailure::Challenged),
        ("severalOrganizations", ServiceFailure::SeveralOrganizations),
        ("startRefused", ServiceFailure::Refused),
        ("offline", ServiceFailure::Closed),
    ] {
        assert_eq!(list_from(scenario).0, Err(failure), "{scenario}");
    }
}
