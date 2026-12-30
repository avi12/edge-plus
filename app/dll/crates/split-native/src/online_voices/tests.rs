//! From a service's answers to sound that was heard, in silence.

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use split_core::audio::opus_packets::PacketReader;
use split_core::claude::voices::ClaudeVoiceId;
use split_core::service_network::site::ProfileId;
use split_core::service_network::speech::ProfileVoice;
use split_core::speech::speaker::Speaker;
use split_core::speech::utterance::{SpeechEvent, Utterance, UtteranceId};
use split_core::voice_lists::VoicesNews;

use super::*;
use crate::service_network::fixed_service::{FixedAnswer, FixedService};

const TONE: &[u8] = include_bytes!("../audio/decoding/testdata/tone.opus_packets");
const PATIENCE: Duration = Duration::from_secs(10);
const PROFILE: ProfileId = ProfileId(1);
const ORGANIZATIONS: (&str, &str) = (
    "/api/organizations",
    r#"[{"uuid":"made-up","capabilities":["chat"]}]"#,
);
/// Of an account whose apps start with one voice.
const SIGNED_IN: FixedAnswer = FixedAnswer::Bodies(&[
    ORGANIZATIONS,
    (
        "/app_start",
        r#"{"org_growthbook":{"features":{"3144359428":{"defaultValue":{"speech_input":
            {"supported_languages":[{"code":"en","voices":[
            {"id":"buttery","display_name":"Buttery","gender":"male"}]}]}}}}}}"#,
    ),
]);
const SIGNED_OUT: FixedAnswer = FixedAnswer::Status(403);

fn tone_packets() -> Vec<Vec<u8>> {
    let mut reader = PacketReader::default();
    reader.add(TONE);
    let mut packets = Vec::new();
    while let Some(packet) = reader.next_packet() {
        packets.push(packet.to_vec());
    }
    packets
}

/// Lists of a service that gives `answer`, and what they tell.
fn lists_with(answer: FixedAnswer) -> (Arc<AllVoiceLists>, mpsc::Receiver<(VoicesNews, Service)>) {
    let (sender, receiver) = mpsc::channel();
    let tell = move |news, service| sender.send((news, service)).unwrap();
    let folder = std::env::temp_dir().join("edgeplus-online-voices");
    std::fs::create_dir_all(&folder).unwrap();
    let network = FixedService::new(answer).network();
    let lists = AllVoiceLists::new(&network, &folder, tell);
    (Arc::new(lists), receiver)
}

/// The events of one text, up to the last; none on a computer without a playback device.
fn events_with(answer: FixedAnswer) -> Option<Vec<SpeechEvent>> {
    events_beside(&lists_with(FixedAnswer::Never).0, answer)
}

fn events_beside(
    voice_lists: &Arc<AllVoiceLists>,
    answer: FixedAnswer,
) -> Option<Vec<SpeechEvent>> {
    let (sender, receiver) = mpsc::channel();
    let tell = move |report: &split_core::speech::utterance::SpeechReport| {
        sender.send(report.event).unwrap();
    };
    let network = FixedService::speaking(answer, tone_packets()).network();
    let outputs = Arc::new(AudioOutputs::kept_in(Path::new("")));
    let backend = OnlineBackend::new(&network, outputs, voice_lists);
    let speaker = Speaker::new(tell, backend).unwrap();
    speaker.speak(Utterance {
        id: UtteranceId(1),
        text: "one".encode_utf16().collect(),
        voice: OnlineVoice::Claude(ProfileVoice {
            voice: ClaudeVoiceId::new("buttery").unwrap(),
            profile: PROFILE,
        }),
        settings: PlaybackSettings {
            rate: 2.0,
            volume: 0.0,
        },
    });
    let mut events = Vec::new();
    loop {
        let event = receiver.recv_timeout(PATIENCE).unwrap();
        events.push(event);
        match event {
            SpeechEvent::Start | SpeechEvent::Word => {}
            SpeechEvent::NoSound => return None,
            SpeechEvent::End | SpeechEvent::Error => return Some(events),
        }
    }
}

#[test]
fn a_text_is_heard_to_its_end() {
    if let Some(events) = events_with(SIGNED_IN) {
        let expected = [SpeechEvent::Start, SpeechEvent::Word, SpeechEvent::End];
        assert_eq!(events, expected);
    }
}

#[test]
fn a_service_that_can_not_be_asked_is_an_error() {
    if let Some(events) = events_with(FixedAnswer::NotAsked) {
        assert_eq!(events, [SpeechEvent::Error]);
    }
}

#[test]
fn only_a_text_refused_for_the_sign_in_takes_the_voices_out_of_the_list() {
    let (lists, told) = lists_with(SIGNED_IN);
    let table = || lists.table_of(Service::Claude, PROFILE);
    lists.read(Service::Claude, PROFILE);
    let news = told.recv_timeout(PATIENCE);
    assert_eq!(news, Ok((VoicesNews::Read, Service::Claude)));
    assert!(table().contains("Buttery"));
    let _events = events_beside(&lists, FixedAnswer::NotAsked);
    assert!(table().contains("Buttery"));
    assert_eq!(told.try_iter().count(), 0);
    if events_beside(&lists, SIGNED_OUT).is_some() {
        assert!(!table().contains("Buttery"));
        let news = told.try_recv();
        assert_eq!(news, Ok((VoicesNews::SignInEnded, Service::Claude)));
    }
}
