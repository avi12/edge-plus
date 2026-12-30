//! From a page's answers to sound that was heard, in silence.

use std::path::Path;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use split_core::audio::opus_packets::PacketReader;
use split_core::claude::voices::ClaudeVoiceId;
use split_core::service_page::page::{ScriptFailure, ServicePage};
use split_core::service_page::script_request::ProfileId;
use split_core::service_page::speech::ProfileVoice;
use split_core::speech::speaker::Speaker;
use split_core::speech::utterance::{SpeechEvent, Utterance, UtteranceId};
use split_core::voice_lists::VoicesNews;

use super::*;

const TONE: &[u8] = include_bytes!("../audio/decoding/testdata/tone.opus_packets");
const PATIENCE: Duration = Duration::from_secs(10);
const PROFILE: ProfileId = ProfileId(1);
const CLAUDE_LIST: &str = r#"{"sound":[],"voices":[{"code":"en","voices":[
    {"id":"buttery","name":"Buttery","gender":"male"}]}],"outcome":"complete"}"#;
const SIGNED_OUT: &str = r#"{"sound":[],"outcome":"notSignedIn"}"#;

/// Gives each answer once, then none.
#[derive(Clone)]
struct AnsweringPage(Arc<Mutex<Vec<Result<String, ScriptFailure>>>>);

impl ServicePage for AnsweringPage {
    fn run_script(&self, _script: &str, _stop: &StopToken) -> Result<String, ScriptFailure> {
        let mut answers = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        answers.pop().unwrap_or(Err(ScriptFailure::NoAnswer))
    }

    fn post_script(&self, _script: &str) {}
}

impl ServicePages for AnsweringPage {
    type Page = Self;

    fn page_of(&self, _profile: ProfileId) -> Self {
        self.clone()
    }
}

fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    bytes
        .chunks(3)
        .map(|group| {
            let bits = (0..3).fold(0, |bits, i| {
                bits << 8 | usize::from(group.get(i).copied().unwrap_or(0))
            });
            (0..4)
                .map(|i| {
                    let is_padding = i > group.len();
                    let digit = DIGITS[bits >> (18 - 6 * i) & 63];
                    char::from(if is_padding { b'=' } else { digit })
                })
                .collect::<String>()
        })
        .collect()
}

/// What the page says of the tone.
fn tone_news() -> String {
    let mut reader = PacketReader::default();
    reader.add(TONE);
    let mut packets = Vec::new();
    while let Some(packet) = reader.next_packet() {
        packets.push(format!("\"{}\"", base64(packet)));
    }
    format!(
        r#"{{"sound":[{}],"outcome":"complete"}}"#,
        packets.join(",")
    )
}

/// Lists that ask a page which has `answers`, and what they tell.
fn lists_with(
    mut answers: Vec<Result<String, ScriptFailure>>,
) -> (
    Arc<AllVoiceLists<AnsweringPage>>,
    mpsc::Receiver<VoicesNews>,
) {
    answers.reverse();
    let page = AnsweringPage(Arc::new(Mutex::new(answers)));
    let (sender, receiver) = mpsc::channel();
    let tell = move |news| sender.send(news).unwrap();
    let folder = std::env::temp_dir().join("edgeplus-online-voices");
    std::fs::create_dir_all(&folder).unwrap();
    let lists = AllVoiceLists::new(|_service| page.clone(), &folder, tell);
    (Arc::new(lists), receiver)
}

/// The events of one text, up to the last; none on a computer without a playback device.
fn events_with(answers: Vec<Result<String, ScriptFailure>>) -> Option<Vec<SpeechEvent>> {
    events_beside(&lists_with(Vec::new()).0, answers)
}

fn events_beside(
    voice_lists: &Arc<AllVoiceLists<AnsweringPage>>,
    mut answers: Vec<Result<String, ScriptFailure>>,
) -> Option<Vec<SpeechEvent>> {
    answers.reverse();
    let (sender, receiver) = mpsc::channel();
    let tell = move |report: &split_core::speech::utterance::SpeechReport| {
        sender.send(report.event).unwrap();
    };
    let page = AnsweringPage(Arc::new(Mutex::new(answers)));
    let outputs = Arc::new(AudioOutputs::kept_in(Path::new("")));
    let backend = OnlineBackend::new(|_service| page.clone(), outputs, voice_lists);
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
    let answers = vec![Ok(String::new()), Ok(tone_news())];
    if let Some(events) = events_with(answers) {
        let expected = [SpeechEvent::Start, SpeechEvent::Word, SpeechEvent::End];
        assert_eq!(events, expected);
    }
}

#[test]
fn a_page_that_can_not_be_had_is_an_error() {
    if let Some(events) = events_with(vec![Err(ScriptFailure::NoPage)]) {
        assert_eq!(events, [SpeechEvent::Error]);
    }
}

#[test]
fn only_a_text_refused_for_the_sign_in_takes_the_voices_out_of_the_list() {
    let answers = vec![Ok(String::new()), Ok(CLAUDE_LIST.to_owned())];
    let (lists, told) = lists_with(answers);
    let table = || lists.table_of(Service::Claude, PROFILE);
    lists.read(Service::Claude, PROFILE);
    assert_eq!(told.recv_timeout(PATIENCE), Ok(VoicesNews::Read));
    assert!(table().contains("Buttery"));
    let _events = events_beside(&lists, vec![Err(ScriptFailure::NoPage)]);
    assert!(table().contains("Buttery"));
    let refused = vec![Ok(String::new()), Ok(SIGNED_OUT.to_owned())];
    if events_beside(&lists, refused).is_some() {
        assert!(!table().contains("Buttery"));
    }
}
