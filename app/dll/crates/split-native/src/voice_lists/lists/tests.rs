use std::sync::mpsc;
use std::time::{Duration, Instant};

use split_core::chatgpt::voices::ChatgptVoices;
use split_core::google::voice_list::GoogleVoices;

use super::*;
use crate::service_network::fixed_service::{FixedAnswer, FixedService};
use crate::voice_lists::known_list::{LONGEST_TRUST, PAUSE_AFTER_FAILURE};

pub(super) const PROFILE: ProfileId = ProfileId(4);
/// What a reader has that just opened.
const UNKNOWN: ProfileId = ProfileId(0);
const PATIENCE: Duration = Duration::from_secs(5);
pub(super) const SIGNED_OUT: FixedAnswer = FixedAnswer::Status(401);
pub(super) const COVE: FixedAnswer = FixedAnswer::Bodies(&[
    (SESSION, r#"{"accessToken":"made-up"}"#),
    (VOICES, r#"{"voices":[{"voice":"cove","name":"Cove"}]}"#),
]);
pub(super) const SESSION: &str = "/api/auth/session";
pub(super) const VOICES: &str = "/settings/voices";

const COVE_LIST: &str = r#"{"voices":[{"id":"cove","name":"Cove",
    "description":null,"accent":null,"gender":null}]}"#;

pub(super) fn temporary_file(name: &str) -> VoiceFile<ChatgptVoices> {
    let folder = std::env::temp_dir().join(format!("edgeplus-voice-lists-{name}"));
    std::fs::create_dir_all(&folder).unwrap();
    let file = VoiceFile::new(folder.join("chatgpt-voices.json"));
    let _absent = std::fs::remove_file(folder.join("chatgpt-voices.json"));
    file
}

pub(super) fn wait_until(is_so: impl Fn() -> bool) {
    let begun = Instant::now();
    while !is_so() {
        assert!(begun.elapsed() < PATIENCE);
        thread::sleep(Duration::from_millis(5));
    }
}

impl<List: ServiceVoices> VoiceLists<List> {
    /// Has a reading go to its end, and makes it one of `earlier`.
    fn read_and_age(&self, earlier: Duration) {
        self.read(PROFILE);
        wait_until(|| !self.is_reading());
        self.age(earlier);
    }

    fn age(&self, earlier: Duration) {
        let mut state = self.shared.state();
        state.lists.get_mut(&PROFILE).unwrap().age(earlier);
    }

    pub(super) fn is_reading(&self) -> bool {
        let mut state = self.shared.state();
        state.readings.retain(|reading| !reading.is_finished());
        !state.readings.is_empty()
    }
}

#[test]
fn a_list_is_read_once_until_its_profile_goes() {
    let service = FixedService::new(COVE);
    let (sender, told) = mpsc::channel();
    let file = temporary_file("read-once");
    let lists = VoiceLists::new(service.network(), file.clone(), move |news| {
        sender.send(news).unwrap();
    });
    assert_eq!(lists.list_of(PROFILE), None);
    lists.read(PROFILE);
    lists.read(PROFILE);
    assert_eq!(told.recv_timeout(PATIENCE), Ok(VoicesNews::Read));
    assert_eq!(file.load().unwrap().offered()[0].name, "Cove");
    lists.read(PROFILE);
    assert_eq!(lists.list_of(PROFILE).unwrap().offered()[0].name, "Cove");
    assert_eq!(service.count_of(VOICES), 1);
    lists.forget(PROFILE);
    // The last list stands in for a profile without its own.
    assert_eq!(lists.list_of(PROFILE).unwrap().offered()[0].name, "Cove");
    lists.end();
    assert_eq!(lists.list_of(PROFILE), None);
}

#[test]
fn a_language_of_a_page_has_the_list_read_once_more() {
    let service = FixedService::new(COVE);
    let (sender, told) = mpsc::channel();
    let file = temporary_file("languages");
    let lists = VoiceLists::new(service.network(), file, move |news| {
        sender.send(news).unwrap();
    });
    let read_in = |tag| lists.read_in(PROFILE, LanguageCode::of_tag(tag).unwrap());
    lists.read(PROFILE);
    assert_eq!(told.recv_timeout(PATIENCE), Ok(VoicesNews::Read));
    read_in("he");
    wait_until(|| !lists.is_reading());
    read_in("he");
    read_in("fr");
    wait_until(|| !lists.is_reading());
    assert_eq!(told.try_iter().count(), 0, "it is the same list");
    assert_eq!(service.count_of(VOICES), 3);
}

/// The list is never there, so no voice is listened to.
#[test]
fn the_languages_of_the_pages_are_asked_for_before_those_of_windows() {
    let service = FixedService::new(FixedAnswer::Bodies(&[
        ("/app", r#"{"SNlM0e":"made-up"}"#),
        ("/batchexecute", ""),
    ]));
    let file = VoiceFile::new(std::path::PathBuf::new());
    let lists = VoiceLists::<GoogleVoices>::new(service.network(), file, |_| {});
    for tag in ["he", "fr"] {
        lists.read_in(PROFILE, LanguageCode::of_tag(tag).unwrap());
        wait_until(|| !lists.is_reading());
        lists.age(PAUSE_AFTER_FAILURE);
    }
    let asked = service.last_sent();
    // As a form writes a quote that JSON escaped.
    let place_of = |language: &str| asked.find(&format!("%5C%22{language}"));
    let (hebrew, french) = (place_of("he").unwrap(), place_of("fr").unwrap());
    assert!(hebrew < french, "{asked}");
    for tag in preferred_languages() {
        let language = tag.as_str().split('-').next().unwrap();
        assert!(place_of(language).is_some(), "{language} in {asked}");
    }
}

#[test]
fn the_kept_list_is_there_before_anything_is_read() {
    let file = temporary_file("kept");
    let list = ChatgptVoices::from_text(COVE_LIST).unwrap();
    file.save(&list).unwrap();
    let lists = VoiceLists::new(
        FixedService::new(FixedAnswer::Never).network(),
        file,
        |_| {},
    );
    assert_eq!(lists.list_of(PROFILE).unwrap().offered()[0].name, "Cove");
}

#[test]
fn ending_stops_what_is_read_and_a_read_after_it_goes_on() {
    let service = FixedService::new(FixedAnswer::Never);
    let lists = VoiceLists::new(service.network(), temporary_file("ending"), |_| {});
    lists.read(PROFILE);
    let begun = Instant::now();
    lists.end();
    assert!(begun.elapsed() < Duration::from_secs(1));
    assert!(lists.shared.state().lists.is_empty());
    lists.read(PROFILE);
    assert!(lists.shared.state().lists.contains_key(&PROFILE));
}

#[test]
fn a_profile_whose_reading_failed_gets_no_list_of_another() {
    let file = temporary_file("failed-profile");
    file.save(&ChatgptVoices::from_text(COVE_LIST).unwrap())
        .unwrap();
    let lists = VoiceLists::new(
        FixedService::new(FixedAnswer::NotAsked).network(),
        file,
        |_| {},
    );
    assert!(lists.list_of(PROFILE).is_some());
    lists.read(PROFILE);
    wait_until(|| lists.list_of(PROFILE).is_none());
    assert!(!lists.is_signed_out(PROFILE));
}

#[test]
fn a_sign_in_that_ended_takes_the_voices_with_it() {
    let service = FixedService::new(COVE);
    let (sender, told) = mpsc::channel();
    let lists = VoiceLists::new(
        service.network(),
        temporary_file("sign-in-ended"),
        move |news| {
            sender.send(news).unwrap();
        },
    );
    // Of a voice that was picked earlier, before any list was read.
    lists.sign_in_ended(PROFILE);
    assert_eq!(told.try_recv(), Ok(VoicesNews::SignInEnded));
    lists.read(PROFILE);
    assert_eq!(told.recv_timeout(PATIENCE), Ok(VoicesNews::Read));
    lists.sign_in_ended(PROFILE);
    assert_eq!(told.try_recv(), Ok(VoicesNews::SignInEnded));
    assert!(lists.is_signed_out(PROFILE));
    assert_eq!(lists.list_of(PROFILE), None);
    assert_eq!(lists.list_of(UNKNOWN), None);
    lists.sign_in_ended(PROFILE);
    assert_eq!(told.try_iter().count(), 0, "it is told once");
}

/// The reading that found nobody signed in may end before the text that was turned down.
#[test]
fn the_end_of_a_sign_in_is_told_also_when_the_list_was_gone_before() {
    let service = FixedService::new(COVE);
    let (sender, told) = mpsc::channel();
    let lists = VoiceLists::new(
        service.network(),
        temporary_file("gone-before"),
        move |news| {
            sender.send(news).unwrap();
        },
    );
    lists.read_and_age(LONGEST_TRUST);
    service.answer_with(SIGNED_OUT);
    lists.read_and_age(Duration::ZERO);
    lists.sign_in_ended(PROFILE);
    lists.sign_in_ended(PROFILE);
    let news: Vec<VoicesNews> = told.try_iter().collect();
    let expected = [
        VoicesNews::Read,
        VoicesNews::SignedOut,
        VoicesNews::SignInEnded,
    ];
    assert_eq!(news, expected);
    assert!(lists.is_signed_out(PROFILE));
}

#[test]
fn a_reader_that_just_opened_has_the_voices_of_a_profile_still_signed_in() {
    const OTHER: ProfileId = ProfileId(5);
    let service = FixedService::new(COVE);
    let (sender, told) = mpsc::channel();
    let lists = VoiceLists::new(
        service.network(),
        temporary_file("still-signed-in"),
        move |news| {
            sender.send(news).unwrap();
        },
    );
    for profile in [PROFILE, OTHER] {
        lists.read(profile);
        assert_eq!(told.recv_timeout(PATIENCE), Ok(VoicesNews::Read));
    }
    lists.sign_in_ended(PROFILE);
    assert_eq!(lists.list_of(PROFILE), None);
    assert!(lists.list_of(UNKNOWN).is_some());
}

#[test]
fn the_kept_voices_are_gone_once_nobody_is_signed_in() {
    let file = temporary_file("signed-out-at-start");
    file.save(&ChatgptVoices::from_text(COVE_LIST).unwrap())
        .unwrap();
    let service = FixedService::new(SIGNED_OUT);
    let lists = VoiceLists::new(service.network(), file, |_| {});
    assert!(lists.list_of(UNKNOWN).is_some());
    lists.read(PROFILE);
    wait_until(|| lists.list_of(UNKNOWN).is_none());
}

#[test]
fn a_sign_in_is_noticed_and_so_is_its_end() {
    const SOON: Duration = Duration::from_secs(5);
    let service = FixedService::new(SIGNED_OUT);
    let (sender, told) = mpsc::channel();
    let lists = VoiceLists::new(service.network(), temporary_file("noticed"), move |news| {
        sender.send(news).unwrap();
    });
    assert!(!lists.is_signed_out(PROFILE), "nobody was asked yet");
    lists.read_and_age(SOON);
    lists.read_and_age(SOON);
    assert_eq!(told.try_iter().collect::<Vec<_>>(), [VoicesNews::SignedOut]);
    assert!(lists.is_signed_out(PROFILE));
    service.answer_with(COVE);
    lists.read_and_age(LONGEST_TRUST);
    assert_eq!(told.try_iter().collect::<Vec<_>>(), [VoicesNews::Read]);
    assert!(!lists.is_signed_out(PROFILE) && lists.list_of(PROFILE).is_some());
    service.answer_with(SIGNED_OUT);
    lists.read_and_age(SOON);
    assert_eq!(told.try_iter().collect::<Vec<_>>(), [VoicesNews::SignedOut]);
    assert_eq!(lists.list_of(PROFILE), None);
}

#[test]
fn the_voices_of_an_account_outlast_a_connection_that_fails() {
    let service = FixedService::new(COVE);
    let lists = VoiceLists::new(service.network(), temporary_file("outlasts"), |_| {});
    lists.read_and_age(LONGEST_TRUST);
    service.answer_with(FixedAnswer::Status(500));
    lists.read(PROFILE);
    assert!(lists.list_of(PROFILE).is_some(), "while it is read anew");
    wait_until(|| !lists.is_reading());
    assert!(lists.list_of(PROFILE).is_some());
    lists.read(PROFILE);
    assert_eq!(service.count_of(VOICES), 2);
}

#[test]
fn a_failure_is_not_followed_by_another_at_once() {
    let service = FixedService::new(FixedAnswer::NotAsked);
    let lists = VoiceLists::new(service.network(), temporary_file("failure"), |_| {
        panic!("there is no list");
    });
    lists.read(PROFILE);
    wait_until(|| !lists.is_reading());
    lists.read(PROFILE);
    assert_eq!(service.count_of(SESSION), 1);
}

#[test]
fn the_end_does_not_wait_for_an_answer() {
    let lists = VoiceLists::new(
        FixedService::new(FixedAnswer::Never).network(),
        temporary_file("drop"),
        |_| {},
    );
    lists.read(PROFILE);
    let begun = Instant::now();
    drop(lists);
    assert!(begun.elapsed() < Duration::from_secs(1));
}
