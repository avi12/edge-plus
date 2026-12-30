//! The asking of claude.ai, against a made-up service.

mod made_up_service;

use std::collections::BTreeMap;
use std::thread;
use std::time::Duration;

use serde_json::json;

use super::voice_list::ClaudeVoices;
use super::voices::ClaudeVoiceId;
use crate::audio::opus_packets::PacketReader;
use crate::service_network::failure::ServiceFailure;
use crate::service_network::testing::fake_edge::FakeNetwork;
use crate::service_network::testing::speech_test::{self, Arrived, TEXT, WORDS};
use crate::stop::StopSource;
use crate::voice_lists::{NO_VOICES, fetch_voices, voice_table};
use made_up_service::{PACKET_COUNT, SOUND_PACKET, Scenario};

const LONG_ENOUGH: Duration = Duration::from_millis(100);

fn mellow() -> ClaudeVoiceId {
    ClaudeVoiceId::new("mellow").unwrap()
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

fn fetch(network: &FakeNetwork) -> (Result<(), ServiceFailure>, Arrived) {
    speech_test::fetch(network, mellow(), &StopSource::new().token())
}

fn fetch_from(scenario: Scenario) -> (Result<(), ServiceFailure>, Arrived, FakeNetwork) {
    let network = FakeNetwork::of(scenario);
    let (result, arrived) = fetch(&network);
    assert!(network.is_idle(), "{scenario:?}");
    (result, arrived, network)
}

fn is_everything_closed(network: &FakeNetwork) -> bool {
    let connections = network.connections();
    connections.iter().all(|connection| connection.is_closed)
}

#[test]
fn a_text_becomes_packets_in_order() {
    let network = FakeNetwork::of(Scenario::Speaks);
    for _ in 1..=2 {
        let (result, arrived) = fetch(&network);
        assert_eq!(result, Ok(()));
        let sent = vec![SOUND_PACKET.to_vec(); PACKET_COUNT];
        assert_eq!(packets_of(&arrived), sent);
        assert_eq!(arrived.words, WORDS);
    }
    let connections = network.connections();
    assert_eq!(connections.len(), 2, "one for each text");
    let query = [
        ("output_format", "opus_48000_32"),
        ("voice", "mellow"),
        ("tts_speed", "1.00"),
        ("client_platform", "web_claude_ai"),
        ("speech_backend", "claudeai-speech"),
        ("organization_uuid", "chats"),
    ]
    .map(|(name, value)| (name.to_owned(), value.to_owned()));
    for connection in connections {
        assert_eq!(
            connection.address,
            "wss://claude.ai/api/ws/text_to_speech/text_stream"
        );
        assert_eq!(connection.query, BTreeMap::from(query.clone()));
        assert_eq!(
            connection.sent,
            [
                json!({ "type": "text_chunk", "text": TEXT }),
                json!({ "type": "close_stream" })
            ]
        );
        assert!(connection.is_closed);
    }
}

#[test]
fn what_goes_wrong_before_the_text_is_sent() {
    for (scenario, failure, connection_count) in [
        (Scenario::SignedOut, ServiceFailure::NotSignedIn, 0),
        (Scenario::Challenged, ServiceFailure::Challenged, 0),
        (Scenario::NoPlan, ServiceFailure::Refused, 0),
        (Scenario::Offline, ServiceFailure::Closed, 0),
        (Scenario::RefusesSocket, ServiceFailure::Refused, 1),
        (Scenario::NeverAnswers, ServiceFailure::Silent, 0),
        (Scenario::NeverOpens, ServiceFailure::Silent, 1),
    ] {
        let (result, arrived, network) = fetch_from(scenario);
        assert_eq!(result, Err(failure), "{scenario:?}");
        assert!(arrived.sound.is_empty(), "{scenario:?}");
        let connections = network.connections();
        assert_eq!(connections.len(), connection_count, "{scenario:?}");
        let is_text_kept = connections
            .iter()
            .all(|connection| connection.sent.is_empty());
        assert!(is_text_kept, "{scenario:?}");
    }
}

#[test]
fn of_several_organizations_the_one_used_last_is_asked_under() {
    for (used_last, organization) in [
        ("employer", Some("employer")),
        ("chats", Some("chats")),
        ("", None),
        // It doesn't chat, or isn't one of the account.
        ("api", None),
        ("another", None),
        ("employer/../chats", None),
    ] {
        let scenario = Scenario::SeveralOrganizations { used_last };
        let (result, _, network) = fetch_from(scenario);
        let expected = match organization {
            Some(_) => Ok(()),
            None => Err(ServiceFailure::SeveralOrganizations),
        };
        assert_eq!(result, expected, "{used_last}");
        assert_eq!(network.cookie_reads(), 1, "{used_last}");
        let asked: Vec<String> = network
            .connections()
            .iter()
            .map(|connection| connection.query["organization_uuid"].clone())
            .collect();
        assert_eq!(asked, Vec::from_iter(organization), "{used_last}");
    }
}

#[test]
fn the_cookie_is_read_only_when_several_chat() {
    let (result, _, network) = fetch_from(Scenario::Speaks);
    assert_eq!(result, Ok(()));
    assert_eq!(network.cookie_reads(), 0);
}

#[test]
fn what_goes_wrong_behind_it() {
    let (result, _, network) = fetch_from(Scenario::Limit);
    assert_eq!(result, Err(ServiceFailure::LimitReached));
    assert!(is_everything_closed(&network));
    let (result, arrived, _) = fetch_from(Scenario::BreaksOff);
    assert_eq!(result, Err(ServiceFailure::Closed));
    assert_eq!(packets_of(&arrived).len(), 1, "what arrived is kept");
}

/// The stop comes while the organization is looked up, and while the connection is made.
#[test]
fn a_text_leaves_only_while_somebody_waits() {
    for (scenario, connection_count) in [(Scenario::NeverAnswers, 0), (Scenario::NeverOpens, 1)] {
        let network = FakeNetwork::of(scenario);
        speech_test::check_a_stop_ends_the_request(&network, mellow(), |network| {
            network.received().len() == 1 && network.connections().len() == connection_count
        });
        thread::sleep(LONG_ENOUGH);
        let connections = network.connections();
        assert_eq!(connections.len(), connection_count, "{scenario:?}");
        for connection in connections {
            assert!(connection.sent.is_empty(), "the text is kept");
            assert!(connection.is_closed);
        }
    }
}

#[test]
fn nobody_is_asked_after_a_stop() {
    let network = FakeNetwork::of(Scenario::Speaks);
    let source = StopSource::new();
    source.stop();
    let (result, _) = speech_test::fetch(&network, mellow(), &source.token());
    assert_eq!(result, Err(ServiceFailure::Stopped));
    assert_eq!(network.received().len(), 0);
}

#[test]
fn asks_again_without_a_backend_the_service_does_not_know() {
    let (result, arrived, network) = fetch_from(Scenario::UnknownBackend);
    assert_eq!(result, Ok(()));
    assert_eq!(packets_of(&arrived).len(), PACKET_COUNT);
    let connections = network.connections();
    assert_eq!(connections.len(), 2);
    assert!(!connections[1].query.contains_key("speech_backend"));
}

#[test]
fn a_stop_closes_the_connection() {
    let network = FakeNetwork::of(Scenario::Silent);
    speech_test::check_a_stop_ends_the_request(&network, mellow(), |network| {
        let connections = network.connections();
        connections
            .iter()
            .any(|connection| connection.sent.len() == 2)
    });
    assert!(is_everything_closed(&network));
}

#[test]
fn an_answer_without_a_sound_is_a_silent_one() {
    for scenario in [Scenario::Silent, Scenario::CompletesWithoutSound] {
        let (result, arrived, network) = fetch_from(scenario);
        assert_eq!(result, Err(ServiceFailure::Silent), "{scenario:?}");
        assert_eq!(arrived.sound.len(), 0, "{scenario:?}");
        assert!(is_everything_closed(&network), "{scenario:?}");
    }
}

fn list_from(scenario: Scenario) -> (Result<ClaudeVoices, ServiceFailure>, FakeNetwork) {
    let network = FakeNetwork::of(scenario);
    let list = fetch_voices(&network.profile(), &[], &StopSource::new().token());
    assert_eq!(network.connections().len(), 0, "no text is said for it");
    (list, network)
}

#[test]
fn the_voices_are_read_from_what_the_apps_start_with() {
    let (list, network) = list_from(Scenario::Speaks);
    let received = network.received();
    let [organizations, start] = received.as_slice() else {
        panic!("two requests are all it takes: {received:?}");
    };
    assert_eq!(organizations.path, "/api/organizations");
    assert_eq!(start.path, "/edge-api/bootstrap/chats/app_start");
    let query = [
        ("statsig_hashing_algorithm", "djb2"),
        ("growthbook_format", "sdk"),
        ("include_system_prompts", "false"),
    ];
    let query = query.map(|(name, value)| (name.to_owned(), value.to_owned()));
    assert_eq!(start.query, BTreeMap::from(query));

    let list = list.unwrap();
    let kept = serde_json::to_string(&list).unwrap();
    assert!(!kept.contains("made@up"), "only the voices are kept");
    assert_eq!(serde_json::from_str::<ClaudeVoices>(&kept).unwrap(), list);
    let table = voice_table(Some(&list));
    let luz = r#"{"service":"Anthropic","name":"Luz","description":"Female","id":"claude-es-luz","isFemale":true,"english":"en","language":"es-419","hasLanguageList":true,"readsAnyLanguage":true,"tag":"\u2062"}"#;
    let plain =
        r#""name":"Plain","description":"","id":"claude-plain","english":"en","language":"en""#;
    assert!(table.contains(luz), "{table}");
    assert!(table.contains(plain), "{table}");
}

#[test]
fn none_is_listed_that_the_server_does_not_name() {
    let (list, _) = list_from(Scenario::NoVoices);
    assert_eq!(voice_table(Some(&list.unwrap())), NO_VOICES);
}

#[test]
fn a_list_that_can_not_be_had() {
    let several = Scenario::SeveralOrganizations { used_last: "" };
    for (scenario, failure) in [
        (Scenario::SignedOut, ServiceFailure::NotSignedIn),
        (Scenario::Challenged, ServiceFailure::Challenged),
        (several, ServiceFailure::SeveralOrganizations),
        (Scenario::StartRefused, ServiceFailure::Refused),
        (Scenario::Offline, ServiceFailure::Closed),
    ] {
        assert_eq!(list_from(scenario).0, Err(failure), "{scenario:?}");
    }
}
