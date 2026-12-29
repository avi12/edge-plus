use super::*;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(5);
const OLDER: &str = r#"[{"Name":"1","FriendlyName":"Aria","Gender":"Female",
    "VoiceTag":{"VoicePersonalities":["Positive"]}}]"#;
const NEWER: &str = r#"[{"Name":"2","LocalName":"Jo","LocaleName":"English","Gender":"Male"}]"#;
const REFUSED: ListFailure = ListFailure::Refused { http_status: 429 };

type Answer = Result<&'static str, ListFailure>;

/// Details of servers that give these answers, what asks for them told on `asked`, and the news.
struct Fixture {
    details: EdgeVoiceDetails,
    asked: Receiver<VoiceServer>,
    told: Receiver<()>,
}

fn answering(older: Answer, newer: Answer) -> Fixture {
    let (asking, asked) = mpsc::channel();
    let (telling, told) = mpsc::channel();
    let fetch = move |server, _: &StopToken| {
        asking.send(server).unwrap();
        let answer = match server {
            VoiceServer::Older => older,
            VoiceServer::Newer => newer,
        };
        answer.map(|text| text.as_bytes().to_vec())
    };
    let details = EdgeVoiceDetails::fetched_by(fetch, move || telling.send(()).unwrap());
    Fixture {
        details,
        asked,
        told,
    }
}

fn wait_for_reading(details: &EdgeVoiceDetails) {
    let reading = details.shared.state().reading.take();
    reading.unwrap().join().unwrap();
}

#[test]
fn both_lists_are_read_once() {
    let fixture = answering(Ok(OLDER), Ok(NEWER));
    assert_eq!(fixture.details.literal(), NO_DETAILS);
    assert!(fixture.asked.try_recv().is_err(), "nobody asked for it yet");
    for _ in 0..3 {
        fixture.details.read();
    }
    assert_eq!(fixture.told.recv_timeout(PATIENCE), Ok(()));
    wait_for_reading(&fixture.details);
    fixture.details.read();
    let asked: Vec<VoiceServer> = fixture.asked.try_iter().collect();
    assert_eq!(asked, VoiceServer::ALL);
    assert_eq!(
        fixture.details.literal(),
        r#"{"Aria":"Female \u00b7 Positive","Microsoft Jo Online (Natural) - English":"Male"}"#
    );
}

#[test]
fn a_list_that_failed_leaves_the_other_and_is_asked_for_again_later() {
    let fixture = answering(Ok(OLDER), Err(REFUSED));
    fixture.details.read();
    assert_eq!(fixture.told.recv_timeout(PATIENCE), Ok(()));
    wait_for_reading(&fixture.details);
    assert!(fixture.details.literal().contains("Aria"));
    assert_eq!(fixture.asked.try_iter().count(), 2);

    fixture.details.read();
    assert!(fixture.details.shared.state().reading.is_none(), "too soon");
    fixture.details.shared.state().failed_at = Instant::now().checked_sub(PAUSE_AFTER_FAILURE);
    fixture.details.read();
    wait_for_reading(&fixture.details);
    let asked: Vec<VoiceServer> = fixture.asked.try_iter().collect();
    assert_eq!(asked, [VoiceServer::Newer]);
    assert!(fixture.details.literal().contains("Aria"));
    assert!(fixture.told.try_recv().is_err(), "there is nothing new");
}

#[test]
fn without_any_list_nothing_is_told() {
    let fixture = answering(Err(ListFailure::TimedOut), Ok("<html>"));
    fixture.details.read();
    wait_for_reading(&fixture.details);
    assert_eq!(fixture.details.literal(), NO_DETAILS);
    assert!(fixture.told.try_recv().is_err());
}

#[test]
fn the_end_stops_what_is_read_and_tells_nothing() {
    let (telling, told) = mpsc::channel();
    let (starting, started) = mpsc::channel();
    let details = EdgeVoiceDetails::fetched_by(
        move |_, stop| {
            starting.send(()).unwrap();
            assert!(stop.wait(PATIENCE));
            Err(ListFailure::Stopped)
        },
        move || telling.send(()).unwrap(),
    );
    details.read();
    assert_eq!(started.recv_timeout(PATIENCE), Ok(()));
    let begin = Instant::now();
    drop(details);
    assert!(begin.elapsed() < PATIENCE);
    assert!(told.recv().is_err(), "the thread and its listener are gone");
}

#[test]
#[ignore = "asks Microsoft"]
fn microsofts_servers_describe_their_voices() {
    let (telling, told) = mpsc::channel();
    let details = EdgeVoiceDetails::new("159.0.4402.78".to_owned(), move || {
        telling.send(()).unwrap();
    });
    details.read();
    assert_eq!(told.recv_timeout(4 * PATIENCE), Ok(()));
    let literal = details.literal();
    assert!(literal.is_ascii());
    let aria = r#""Microsoft Aria Online (Natural) - English (United States)":"Female \u00b7 "#;
    assert!(literal.contains(aria));
    // The newer server turns a request down now and then; Hila's name is in Hebrew only there.
    let missing: Vec<VoiceServer> = details.shared.state().voices.missing().collect();
    let has_hebrew_name = literal.contains(r"Microsoft \u05d4\u05d9\u05dc\u05d4 Online");
    assert_eq!(has_hebrew_name, missing.is_empty(), "missing: {missing:?}");
}
