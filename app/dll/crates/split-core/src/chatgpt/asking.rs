//! The script that runs in a page of chatgpt.com and the code that drives it, against a made-up
//! service. Needs Node, as the rest of the repository does.

use std::collections::HashMap;
use std::thread;
use std::time::{Duration, SystemTime};

use serde::Deserialize;

use super::voices::{ChatgptVoice, ChatgptVoiceId, ChatgptVoices};
use crate::service_page::failure::ServiceFailure;
use crate::service_page::messages::RequestId;
use crate::service_page::node_page::NodePage;
use crate::service_page::speech::SpeechRequest;
use crate::service_page::speech_test::{self, Arrived, TEXT, WORDS};
use crate::stop::{StopSource, StopToken};
use crate::voice_lists::fetch_voices;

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
    account: Option<String>,
    model: Option<String>,
    /// The voice that was set in the account by then.
    account_voice: String,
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

fn voice_called(id: &str) -> ChatgptVoiceId {
    ChatgptVoiceId::new(id).unwrap()
}

fn voice() -> ChatgptVoiceId {
    voice_called("cove")
}

fn fetch(page: &NodePage, id: u32, stop: &StopToken) -> (Result<(), ServiceFailure>, Arrived) {
    speech_test::fetch(page, id, voice(), stop)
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
        assert_eq!(arrived.sound.concat().len(), SOUND_BYTES);
        assert_eq!(arrived.words, WORDS);
    }
    let received = received(&page);
    let [session, _voice_setting, pieces @ ..] = received.as_slice() else {
        panic!("the sign-in is looked up first, and then the voice is set");
    };
    let session = (session.path.as_str(), session.token);
    assert_eq!(session, ("/api/auth/session", None));
    assert_eq!(pieces.len(), 3, "the token is looked up once");
    let models: Vec<_> = pieces.iter().map(|piece| piece.model.as_deref()).collect();
    assert_eq!(models, [None, Some("latest"), Some("latest")]);
    for piece in pieces {
        assert_eq!(piece.path, "/backend-api/read-aloud/synthesize");
        assert_eq!(piece.method, "POST");
        let format = ("format".to_owned(), "mp3".to_owned());
        assert_eq!(piece.query, HashMap::from([format]));
        let text = TEXT.to_owned();
        assert_eq!(piece.body, Some(Body { text }));
        assert_eq!(piece.token, Some(1));
        assert!(piece.is_redirect_refused);
    }
}

#[test]
fn the_voice_is_set_as_the_site_sets_it() {
    let (result, _, page) = fetch_from("speaks");
    assert_eq!(result, Ok(()));
    let received = received_at(&page, "account_user_setting");
    let [setting] = received.as_slice() else {
        panic!("the voice is set once");
    };
    assert_eq!(setting.path, "/backend-api/settings/account_user_setting");
    assert_eq!(setting.method, "PATCH");
    let query = [("feature", "voice_name"), ("value", "cove")];
    let query = query.map(|(name, value)| (name.to_owned(), value.to_owned()));
    assert_eq!(setting.query, HashMap::from(query));
    assert_eq!(setting.account.as_deref(), Some("made-up-account"));
    assert_eq!(setting.token, Some(1));
    assert!(setting.is_redirect_refused);
}

#[test]
fn a_picked_voice_reads_from_the_next_text_on() {
    let page = NodePage::open(FAKE_PAGE, "speaks");
    let token = StopSource::new().token();
    let picks = ["cove", "cove", "orbit", "cove"];
    for (id, pick) in (1..).zip(picks) {
        let (result, _) = speech_test::fetch(&page, id, voice_called(pick), &token);
        assert_eq!(result, Ok(()));
    }
    let read_in: Vec<_> = received_at(&page, "synthesize")
        .into_iter()
        .map(|piece| piece.account_voice)
        .collect();
    assert_eq!(read_in, picks);
    let changes = received_at(&page, "account_user_setting").len();
    assert_eq!(changes, 3, "the voice is set only when it is another one");
}

/// A change that was given up could still reach the service after the one that follows it.
#[test]
fn the_voice_picked_last_stays_when_an_earlier_change_is_slow() {
    let text: Vec<u16> = TEXT.encode_utf16().collect();
    let given_up = SpeechRequest {
        id: RequestId(1),
        text: &text,
        voice: voice_called("cove"),
    }
    .page_request();
    let page = NodePage::open(FAKE_PAGE, "firstVoiceSlow");
    page.run(&given_up.start_script().unwrap());
    while received_at(&page, "account_user_setting").is_empty() {
        page.run(&given_up.drain_script(SystemTime::now()));
        thread::sleep(Duration::from_millis(5));
    }
    page.run(&given_up.stop_script());

    let token = StopSource::new().token();
    for id in 2..=3 {
        let (result, _) = speech_test::fetch(&page, id, voice_called("orbit"), &token);
        assert_eq!(result, Ok(()));
        thread::sleep(Duration::from_millis(250));
    }
    let read_in: Vec<_> = received_at(&page, "synthesize")
        .into_iter()
        .map(|piece| piece.account_voice)
        .collect();
    assert_eq!(read_in, ["orbit", "orbit"]);
    let changes = received_at(&page, "account_user_setting");
    assert_eq!(changes.len(), 2);
    assert!(changes.iter().all(|change| !change.is_aborted));
}

/// The user may have picked another voice in `ChatGPT` meanwhile, so it is set again, too.
#[test]
fn a_token_is_looked_up_again_after_a_minute() {
    let page = NodePage::open(FAKE_PAGE, "speaks");
    let token = StopSource::new().token();
    assert_eq!(fetch(&page, 1, &token).0, Ok(()));
    page.run("waitAMinute()");
    assert_eq!(fetch(&page, 2, &token).0, Ok(()));
    assert_eq!(received_at(&page, "synthesize")[1].token, Some(2));
    assert_eq!(received_at(&page, "account_user_setting").len(), 2);
}

#[test]
fn a_token_that_expires_is_read_anew_once() {
    let page = NodePage::open(FAKE_PAGE, "tokenExpires");
    let token = StopSource::new().token();
    for id in 1..=2 {
        let (result, arrived) = fetch(&page, id, &token);
        let sound = arrived.sound.concat();
        assert_eq!((result, sound.len()), (Ok(()), SOUND_BYTES));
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
        ("badText", ServiceFailure::Refused, 1),
        ("voiceNotSet", ServiceFailure::Refused, 0),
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
    speech_test::check_a_stop_ends_the_request(&page, voice());
    assert!(received_at(&page, "synthesize")[0].is_aborted);
}

/// Scripts can run long after they were given up, and any of them can be the last to run.
#[test]
fn a_text_leaves_only_while_somebody_waits() {
    let text: Vec<u16> = TEXT.encode_utf16().collect();
    let request = SpeechRequest {
        id: RequestId(1),
        text: &text,
        voice: voice(),
    }
    .page_request();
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
    speech_test::check_a_reloaded_page_is_a_closed_one(&page, voice());
}

#[test]
fn lists_the_voices_while_a_text_is_read() {
    let page = NodePage::open(FAKE_PAGE, "speaks");
    let token = StopSource::new().token();
    let voices = thread::scope(|scope| {
        let speaking = scope.spawn(|| fetch(&page, 1, &token).0);
        let voices =
            fetch_voices::<ChatgptVoices>(&page, RequestId(1), Vec::new(), &token).unwrap();
        assert_eq!(speaking.join().unwrap(), Ok(()));
        voices
    });
    let words = |voice: &ChatgptVoice| [voice.description.clone(), voice.accent.clone()];
    let [arbor, sol] = voices.offered() else {
        panic!("the page has two voices")
    };
    assert_eq!((arbor.id.as_str(), sol.id.as_str()), ("fathom", "glimmer"));
    let some = |text: &str| Some(text.to_owned());
    assert_eq!(
        words(arbor),
        [some("Easygoing and versatile"), some("American")]
    );
    assert_eq!(words(sol), [some("Savvy and relaxed"), None]);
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
        let result = fetch_voices::<ChatgptVoices>(
            &page,
            RequestId(1),
            Vec::new(),
            &StopSource::new().token(),
        );
        assert_eq!(result.err(), Some(failure), "{scenario}");
    }
}
