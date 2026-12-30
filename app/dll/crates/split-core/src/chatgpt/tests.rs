//! The asking of chatgpt.com, against a made-up service.

mod made_up_service;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::thread;

use serde_json::json;

use super::account::LONGEST_TOKEN_USE;
use super::voices::{ChatgptVoice, ChatgptVoiceChoice, ChatgptVoices};
use crate::online_voices;
use crate::service_network::boundary::HttpMethod;
use crate::service_network::exchange::request::HttpRequest;
use crate::service_network::failure::ServiceFailure;
use crate::service_network::site::Site;
use crate::service_network::testing::fake_edge::{FakeNetwork, GivenUp, PROFILE, Received};
use crate::service_network::testing::speech_test::{self, Arrived, TEXT, WORDS};
use crate::stop::{StopSource, StopToken};
use crate::voice_lists::{fetch_voices, voice_table};
use made_up_service::{SESSION, SETTING, SLOW_CHANGE, SOUND_BYTES, SPEECH, Scenario, Service};

/// A network with the service behind it, and the service.
struct MadeUpSite {
    network: FakeNetwork,
    service: Arc<Service>,
}

impl MadeUpSite {
    fn with(scenario: Scenario) -> Self {
        let service = Arc::new(Service::new(scenario));
        Self {
            network: FakeNetwork::of(Arc::clone(&service)),
            service,
        }
    }

    fn say(&self, voice: &str, stop: &StopToken) -> (Result<(), ServiceFailure>, Arrived) {
        speech_test::fetch(&self.network, voice_called(voice), stop)
    }
}

fn voice_called(id: &str) -> ChatgptVoiceChoice {
    ChatgptVoiceChoice::new(id).unwrap()
}

fn fetch_from(scenario: Scenario) -> (Result<(), ServiceFailure>, Arrived, MadeUpSite) {
    let site = MadeUpSite::with(scenario);
    let (result, arrived) = site.say("cove", &StopSource::new().token());
    assert!(site.network.is_idle(), "{scenario:?}");
    (result, arrived, site)
}

fn query_of(fields: &[(&str, &str)]) -> BTreeMap<String, String> {
    let owned = |(name, value): &(&str, &str)| ((*name).to_owned(), (*value).to_owned());
    fields.iter().map(owned).collect()
}

#[test]
fn several_pieces_become_sound() {
    let site = MadeUpSite::with(Scenario::Speaks);
    let token = StopSource::new().token();
    for _ in 1..=3 {
        let (result, arrived) = site.say("cove", &token);
        assert_eq!(result, Ok(()));
        assert_eq!(arrived.sound.concat().len(), SOUND_BYTES);
        assert_eq!(arrived.words, WORDS);
    }
    let received = site.network.received();
    let [session, _voice_setting, pieces @ ..] = received.as_slice() else {
        panic!("the sign-in is looked up first, and then the voice is set");
    };
    assert_eq!((session.path.as_str(), session.token()), (SESSION, None));
    assert_eq!(pieces.len(), 3, "the token is looked up once");
    let models = pieces
        .iter()
        .map(|piece| piece.header("OAI-Read-Aloud-Model"));
    assert_eq!(
        models.collect::<Vec<_>>(),
        [None, Some("latest"), Some("latest")]
    );
    for piece in pieces {
        assert_eq!(piece.path, SPEECH);
        assert_eq!(piece.method, HttpMethod::Post);
        assert_eq!(piece.query, query_of(&[("format", "mp3")]));
        assert_eq!(piece.header("Content-Type"), Some("application/json"));
        assert_eq!(piece.body, json!({ "text": TEXT }).to_string());
        assert_eq!(piece.token(), Some(1));
    }
}

#[test]
fn the_voice_is_set_as_the_site_sets_it() {
    let (result, _, site) = fetch_from(Scenario::Speaks);
    assert_eq!(result, Ok(()));
    let received = site.network.received_at(SETTING);
    let [setting] = received.as_slice() else {
        panic!("the voice is set once");
    };
    assert_eq!(setting.method, HttpMethod::Patch);
    let query = query_of(&[("feature", "voice_name"), ("value", "cove")]);
    assert_eq!(setting.query, query);
    assert_eq!(
        setting.header("ChatGPT-Account-ID"),
        Some("made-up-account")
    );
    assert_eq!(setting.token(), Some(1));
    assert_eq!(setting.body, "");
}

#[test]
fn a_picked_voice_reads_from_the_next_text_on() {
    let site = MadeUpSite::with(Scenario::Speaks);
    let token = StopSource::new().token();
    let picks = ["cove", "cove", "orbit", "cove"];
    for pick in picks {
        assert_eq!(site.say(pick, &token).0, Ok(()));
    }
    assert_eq!(site.service.read_in(), picks);
    let changes = site.network.received_at(SETTING).len();
    assert_eq!(changes, 3, "the voice is set only when it is another one");
}

/// The voice the user picked is gone, so the account's own reads. Nobody picked that one here, and the
/// user may set another one at any time.
#[test]
fn the_voice_set_in_the_account_is_read_in_and_never_set() {
    let site = MadeUpSite::with(Scenario::Speaks);
    let voices =
        fetch_voices::<ChatgptVoices>(&site.network.profile(), &[], &StopSource::new().token());
    let table: Vec<serde_json::Value> =
        serde_json::from_str(&voice_table(Some(&voices.unwrap()))).unwrap();
    let marks = table
        .iter()
        .filter_map(|entry| entry["accountVoiceId"].as_str());
    let [mark] = marks.collect::<Vec<_>>()[..] else {
        panic!("one voice is set in the account: {table:?}")
    };
    let voice = mark.strip_prefix(online_voices::Service::Chatgpt.mark_prefix());
    let (result, arrived) = site.say(voice.unwrap(), &StopSource::new().token());
    assert_eq!(result, Ok(()));
    assert_eq!(arrived.sound.concat().len(), SOUND_BYTES);
    assert_eq!(site.network.received_at(SETTING).len(), 0);
}

/// A change that was given up could still reach the service after the one that follows it.
#[test]
fn the_voice_picked_last_stays_when_an_earlier_change_is_slow() {
    let site = MadeUpSite::with(Scenario::FirstVoiceSlow);
    let source = StopSource::new();
    let given_up = source.token();
    thread::scope(|scope| {
        let speaking = scope.spawn(|| site.say("cove", &given_up).0);
        site.network
            .wait_until(|network| !network.received_at(SETTING).is_empty());
        source.stop();
        assert_eq!(speaking.join().unwrap(), Err(ServiceFailure::Stopped));
    });
    let token = StopSource::new().token();
    for _ in 2..=3 {
        assert_eq!(site.say("orbit", &token).0, Ok(()));
        thread::sleep(SLOW_CHANGE);
    }
    assert_eq!(site.service.read_in(), ["orbit", "orbit"]);
    let changes = site.network.received_at(SETTING);
    assert_eq!(changes.len(), 2);
    let is_none_given_up = changes
        .iter()
        .all(|change| change.given_up != Some(GivenUp::BeforeTheAnswer));
    assert!(is_none_given_up);
}

/// The user may have picked another voice in `ChatGPT` meanwhile, so it is set again, too.
#[test]
fn a_token_is_looked_up_again_after_a_minute() {
    let site = MadeUpSite::with(Scenario::Speaks);
    let token = StopSource::new().token();
    assert_eq!(site.say("cove", &token).0, Ok(()));
    let profile = site.network.profile();
    let (accounts, _) = profile.chatgpt_accounts();
    accounts.of(PROFILE).age(LONGEST_TOKEN_USE);
    assert_eq!(site.say("cove", &token).0, Ok(()));
    assert_eq!(site.network.received_at(SPEECH)[1].token(), Some(2));
    assert_eq!(site.network.received_at(SETTING).len(), 2);
}

#[test]
fn a_token_that_expires_is_read_anew_once() {
    let site = MadeUpSite::with(Scenario::TokenExpires);
    let token = StopSource::new().token();
    for _ in 1..=2 {
        let (result, arrived) = site.say("cove", &token);
        let sound = arrived.sound.concat();
        assert_eq!((result, sound.len()), (Ok(()), SOUND_BYTES));
    }
    let received = site.network.received_at(SPEECH);
    let tokens: Vec<_> = received.iter().map(Received::token).collect();
    assert_eq!(tokens, [Some(1), Some(1), Some(2)]);

    let (result, _, site) = fetch_from(Scenario::TokenNeverGood);
    assert_eq!(result, Err(ServiceFailure::NotSignedIn));
    assert_eq!(site.network.received_at(SPEECH).len(), 2);
}

/// What the timer does when nobody reads any more.
#[test]
fn a_token_is_wiped_once_it_served_its_time() {
    let site = MadeUpSite::with(Scenario::Speaks);
    assert_eq!(site.say("cove", &StopSource::new().token()).0, Ok(()));
    let profile = site.network.profile();
    let account = profile.chatgpt_accounts().0.of(PROFILE);
    let has_token = || {
        let request = HttpRequest::new(Site::Chatgpt, HttpMethod::Get, "/", &[], 0);
        account.authorize(request).is_ok()
    };
    account.forget_old_sign_in();
    assert!(has_token(), "it is a new one");
    account.age(LONGEST_TOKEN_USE);
    account.forget_old_sign_in();
    assert!(!has_token());
}

#[test]
fn an_account_that_is_forgotten_is_looked_up_again() {
    let site = MadeUpSite::with(Scenario::Speaks);
    let token = StopSource::new().token();
    assert_eq!(site.say("cove", &token).0, Ok(()));
    site.network.network().forget(PROFILE);
    assert_eq!(site.say("cove", &token).0, Ok(()));
    site.network
        .network()
        .forget_all(online_voices::Service::Chatgpt);
    assert_eq!(site.say("cove", &token).0, Ok(()));
    let received = site.network.received_at(SPEECH);
    let tokens: Vec<_> = received.iter().map(Received::token).collect();
    assert_eq!(tokens, [Some(1), Some(2), Some(3)]);
}

#[test]
fn what_goes_wrong() {
    for (scenario, failure, asked_for_speech) in [
        (Scenario::SignedOut, ServiceFailure::NotSignedIn, 0),
        (Scenario::NobodySignedIn, ServiceFailure::NotSignedIn, 0),
        (Scenario::SessionRefused, ServiceFailure::Refused, 0),
        (Scenario::SessionChallenged, ServiceFailure::Challenged, 0),
        (Scenario::SessionTooLong, ServiceFailure::Unreadable, 0),
        (Scenario::Offline, ServiceFailure::Closed, 0),
        (Scenario::VoiceNotSet, ServiceFailure::Refused, 0),
        (Scenario::TextRefused(400), ServiceFailure::Refused, 1),
        (Scenario::TextRefused(403), ServiceFailure::Refused, 1),
        (Scenario::TextRefused(429), ServiceFailure::LimitReached, 1),
        (Scenario::TextRefused(500), ServiceFailure::Refused, 1),
        (Scenario::TextChallenged, ServiceFailure::Challenged, 1),
        (Scenario::PageInsteadOfSound, ServiceFailure::Refused, 1),
        (Scenario::NoMp3, ServiceFailure::Refused, 1),
        (Scenario::Empty, ServiceFailure::Closed, 1),
    ] {
        let (result, arrived, site) = fetch_from(scenario);
        assert_eq!(result, Err(failure), "{scenario:?}");
        assert!(arrived.sound.is_empty(), "{scenario:?}");
        let asked = site.network.received_at(SPEECH);
        assert_eq!(asked.len(), asked_for_speech, "{scenario:?}");
    }
}

#[test]
fn what_arrived_of_a_cut_answer_is_kept() {
    let (result, arrived, _site) = fetch_from(Scenario::Cut);
    assert_eq!(result, Err(ServiceFailure::Closed));
    assert_ne!(arrived.sound.len(), 0);
}

#[test]
fn a_service_that_hangs_is_given_up() {
    for (scenario, given_up) in [
        (Scenario::Hangs, GivenUp::BeforeTheAnswer),
        (Scenario::HangsInTheMiddle, GivenUp::InTheMiddle),
    ] {
        let (result, _, site) = fetch_from(scenario);
        assert_eq!(result, Err(ServiceFailure::Silent), "{scenario:?}");
        let text = &site.network.received_at(SPEECH)[0];
        assert_eq!(text.given_up, Some(given_up), "{scenario:?}");
    }
}

#[test]
fn a_stop_ends_the_request() {
    let site = MadeUpSite::with(Scenario::Hangs);
    speech_test::check_a_stop_ends_the_request(&site.network, voice_called("cove"), |network| {
        !network.received_at(SPEECH).is_empty()
    });
    let text = &site.network.received_at(SPEECH)[0];
    assert_eq!(text.given_up, Some(GivenUp::BeforeTheAnswer));
}

/// The change goes on by itself, and no text follows it.
#[test]
fn a_text_leaves_only_while_somebody_waits() {
    let site = MadeUpSite::with(Scenario::FirstVoiceSlow);
    let source = StopSource::new();
    let token = source.token();
    thread::scope(|scope| {
        let speaking = scope.spawn(|| site.say("cove", &token).0);
        site.network
            .wait_until(|network| !network.received_at(SETTING).is_empty());
        source.stop();
        assert_eq!(speaking.join().unwrap(), Err(ServiceFailure::Stopped));
    });
    thread::sleep(2 * SLOW_CHANGE);
    assert_eq!(site.network.received_at(SPEECH).len(), 0);
    let (result, _) = site.say("cove", &token);
    assert_eq!(result, Err(ServiceFailure::Stopped));
    assert_eq!(site.network.received().len(), 2, "also after the end");
}

#[test]
fn lists_the_voices_while_a_text_is_read() {
    let site = MadeUpSite::with(Scenario::Speaks);
    let token = StopSource::new().token();
    let voices = thread::scope(|scope| {
        let speaking = scope.spawn(|| site.say("cove", &token).0);
        let voices = fetch_voices::<ChatgptVoices>(&site.network.profile(), &[], &token).unwrap();
        assert_eq!(speaking.join().unwrap(), Ok(()));
        voices
    });
    let words = |voice: &ChatgptVoice| [voice.description.clone(), voice.accent.clone()];
    let [arbor, sol] = voices.offered() else {
        panic!("the service has two voices")
    };
    assert_eq!((arbor.id.as_str(), sol.id.as_str()), ("fathom", "glimmer"));
    let some = |text: &str| Some(text.to_owned());
    assert_eq!(
        words(arbor),
        [some("Easygoing and versatile"), some("American")]
    );
    assert_eq!(words(sol), [some("Savvy and relaxed"), None]);
    let asked = &site.network.received_at("voices")[0];
    assert_eq!((asked.method, asked.body.as_str()), (HttpMethod::Get, ""));
}

/// The list as a file keeps it doesn't have it: the user may set another one meanwhile.
#[test]
fn the_table_says_which_voice_is_set_in_the_account() {
    let site = MadeUpSite::with(Scenario::Speaks);
    let token = StopSource::new().token();
    let voices = fetch_voices::<ChatgptVoices>(&site.network.profile(), &[], &token).unwrap();
    let table = voice_table(Some(&voices));
    let flagged = |table: &str| {
        let entries: Vec<serde_json::Value> = serde_json::from_str(table).unwrap();
        let flagged = entries
            .into_iter()
            .filter(|entry| entry["accountVoiceId"] == json!("chatgpt-*"));
        flagged
            .map(|entry| entry["name"].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(flagged(&table), ["Sol"]);
    assert_eq!(table.matches("accountVoiceId").count(), 1, "{table}");
    let kept = serde_json::to_string(&voices).unwrap();
    let kept: ChatgptVoices = serde_json::from_str(&kept).unwrap();
    assert_eq!(kept.offered(), voices.offered());
    assert!(!voice_table(Some(&kept)).contains("accountVoiceId"));
}

#[test]
fn a_list_that_can_not_be_had() {
    for (scenario, failure) in [
        (Scenario::SignedOut, ServiceFailure::NotSignedIn),
        (Scenario::VoicesRefused, ServiceFailure::Refused),
        (Scenario::VoicesChanged, ServiceFailure::Unreadable),
    ] {
        let site = MadeUpSite::with(scenario);
        let token = StopSource::new().token();
        let result = fetch_voices::<ChatgptVoices>(&site.network.profile(), &[], &token);
        assert_eq!(result.err(), Some(failure), "{scenario:?}");
    }
}
