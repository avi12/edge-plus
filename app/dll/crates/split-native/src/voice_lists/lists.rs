//! A service's voices as each profile's account has them: read once, then remembered. The last list
//! that was read is also kept in a file, and stands in until a profile's own is read.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::{fmt, mem};

use split_core::service_page::failure::ServiceFailure;
use split_core::service_page::messages::RequestId;
use split_core::service_page::page::ServicePages;
use split_core::service_page::script_request::ProfileId;
use split_core::stop::{StopSource, StopToken};
use split_core::voice_lists::language_code::LanguageCode;
use split_core::voice_lists::{ServiceVoices, VoicesNews, fetch_voices};

use super::known_list::KnownList;
use super::voice_file::VoiceFile;
use crate::google::voice_sample::speech_of;
use crate::log;
use crate::service_page::speech_service::log_failure;

/// The most languages of pages that are remembered to be asked for. The one that was first goes.
const MOST_LANGUAGES: usize = 8;

/// Told of some profile's voices, on a thread of the lists' own or the caller's.
type Listener = dyn Fn(VoicesNews) + Send + Sync;

struct State<List> {
    lists: HashMap<ProfileId, KnownList<List>>,
    /// Those each profile's list is asked for in, besides the ones the service's page knows of.
    languages: HashMap<ProfileId, Vec<LanguageCode>>,
    /// The latest list that any profile read, or the file's: shown for a profile without its own,
    /// and in a reader that just opened, of which the profile isn't known yet.
    latest: Option<Arc<List>>,
    readings: Vec<JoinHandle<()>>,
    last_request: u32,
}

impl<List: ServiceVoices> State<List> {
    /// At first the languages of the list that was kept, so that no page has to tell them again.
    fn languages_of(&mut self, profile: ProfileId) -> &mut Vec<LanguageCode> {
        let latest = self.latest.as_deref();
        self.languages.entry(profile).or_insert_with(|| {
            let kept = latest.map_or_default(List::languages);
            kept.into_iter().take(MOST_LANGUAGES).collect()
        })
    }

    /// A list that some profile's account has now.
    fn read_by_any(&self) -> Option<Arc<List>> {
        self.lists.values().find_map(KnownList::list).cloned()
    }

    /// The reading `id` for `profile` has ended. None when that leaves all as it was, or the profile was
    /// forgotten or is read by another meanwhile.
    fn end_reading(
        &mut self,
        profile: ProfileId,
        id: RequestId,
        result: Result<Arc<List>, ServiceFailure>,
    ) -> Option<VoicesNews> {
        let known = self.lists.get_mut(&profile);
        let known = known.filter(|known| known.is_waiting_for(id))?;
        let news = known.end_with(result.clone());
        match result {
            Ok(list) => self.latest = Some(list),
            Err(ServiceFailure::NotSignedIn) => self.drop_lost_list(),
            Err(_) => {}
        }
        news
    }

    /// Once somebody is signed out, only a list that another profile has now may stand in for one.
    fn drop_lost_list(&mut self) {
        if !List::IS_SHOWN_SIGNED_OUT {
            self.latest = self.read_by_any();
        }
    }
}

struct Shared<List, Pages> {
    pages: Pages,
    file: VoiceFile<List>,
    listener: Box<Listener>,
    state: Mutex<State<List>>,
}

/// Every profile's voices. Dropping it ends what is being read and waits for its threads, so not
/// from the listener.
pub(super) struct VoiceLists<List: ServiceVoices, Pages: ServicePages> {
    shared: Arc<Shared<List, Pages>>,
    stopping: Mutex<StopSource>,
}

impl<List: ServiceVoices, Pages: ServicePages> VoiceLists<List, Pages> {
    /// Asks through `pages`, which are of the service's site. `listener` is told whenever a profile gets
    /// another list, or loses it. What `file` holds is the list until the first one is read.
    pub(super) fn new(
        pages: Pages,
        file: VoiceFile<List>,
        listener: impl Fn(VoicesNews) + Send + Sync + 'static,
    ) -> Self {
        let state = State {
            lists: HashMap::new(),
            languages: HashMap::new(),
            latest: file.load().map(Arc::new),
            readings: Vec::new(),
            last_request: 0,
        };
        Self {
            shared: Arc::new(Shared {
                pages,
                file,
                listener: Box::new(listener),
                state: Mutex::new(state),
            }),
            stopping: Mutex::new(StopSource::new()),
        }
    }

    /// The voices of `profile`: its own when they were read; the last that anybody's were (or the
    /// file's) only until its own are known; once reading them failed, the kept ones for a service
    /// whose list is everybody's, and none otherwise, so another account's voices are never shown
    /// to a profile that is signed out.
    pub(super) fn list_of(&self, profile: ProfileId) -> Option<Arc<List>> {
        let state = self.shared.state();
        let known = state.lists.get(&profile);
        let own = known.and_then(KnownList::list);
        let has_none = known.is_some_and(KnownList::is_known_to_have_none);
        let can_stand_in = List::IS_SHOWN_SIGNED_OUT || !has_none;
        own.or_else(|| state.latest.as_ref().filter(|_| can_stand_in))
            .cloned()
    }

    /// Whether `profile` has no voices because nobody is signed in to the service there.
    pub(super) fn is_signed_out(&self, profile: ProfileId) -> bool {
        // The lock is let go before `list_of` takes it.
        let is_nobody_signed_in = {
            let state = self.shared.state();
            let known = state.lists.get(&profile);
            known.is_some_and(KnownList::is_signed_out)
        };
        is_nobody_signed_in && self.list_of(profile).is_none()
    }

    /// Has the voices of `profile` read, unless they are known or being read. Those of an account are
    /// read anew now and then, for the user may be somebody else at the site by now. Returns at once.
    pub(super) fn read(&self, profile: ProfileId) {
        let state = self.shared.state();
        if state.lists.get(&profile).is_none_or(KnownList::is_due) {
            self.start_reading(state, profile);
        }
    }

    /// Has the voices of `profile` read once more, those for `language` with them, unless it was
    /// asked for in that language already. Returns at once.
    pub(super) fn read_in(&self, profile: ProfileId, language: LanguageCode) {
        let mut state = self.shared.state();
        let languages = state.languages_of(profile);
        if languages.contains(&language) {
            return;
        }
        if languages.len() >= MOST_LANGUAGES {
            languages.remove(0);
        }
        languages.push(language);
        if !state.lists.get(&profile).is_some_and(KnownList::is_resting) {
            self.start_reading(state, profile);
        }
    }

    /// Takes the place of what is being read for `profile`, if anything is.
    fn start_reading(&self, mut state: MutexGuard<'_, State<List>>, profile: ProfileId) {
        state.last_request = state.last_request.wrapping_add(1);
        let id = RequestId(state.last_request);
        let languages = state.languages_of(profile).clone();
        let shared = Arc::clone(&self.shared);
        let stop = self.stopping().token();
        let reading =
            thread::Builder::new().spawn(move || shared.read(profile, id, languages, &stop));
        let known = state.lists.entry(profile).or_default();
        known.wait_for(id);
        if reading.is_err() {
            known.end_with(Err(ServiceFailure::NoPage));
        }
        state.readings.retain(|reading| !reading.is_finished());
        state.readings.extend(reading);
    }

    /// The site no longer takes the sign-in of `profile`: its voices are in no list from the next
    /// reader on, until they are read again.
    pub(super) fn sign_in_ended(&self, profile: ProfileId) {
        let mut state = self.shared.state();
        let has_lost_list = state.lists.get_mut(&profile).is_some_and(KnownList::lose);
        if !has_lost_list {
            return;
        }
        state.drop_lost_list();
        drop(state);
        (self.shared.listener)(VoicesNews::SignedOut);
    }

    /// Forgets the voices of `profile`, which is going away: another may get its id.
    pub(super) fn forget(&self, profile: ProfileId) {
        let mut state = self.shared.state();
        state.lists.remove(&profile);
        state.languages.remove(&profile);
    }

    /// Ends what is being read, waits for it, and forgets every list, the last one too. Nothing is
    /// read again until [`read`](Self::read) is asked. Not from the listener.
    pub(super) fn end(&self) {
        let ended = mem::replace(&mut *self.stopping(), StopSource::new());
        ended.stop();
        let readings = {
            let mut state = self.shared.state();
            state.lists.clear();
            state.languages.clear();
            state.latest = None;
            mem::take(&mut state.readings)
        };
        join_all(readings);
    }

    fn stopping(&self) -> MutexGuard<'_, StopSource> {
        self.stopping.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn join_all(readings: Vec<JoinHandle<()>>) {
    for reading in readings {
        // One that panicked has nothing more to say.
        let _ended = reading.join();
    }
}

impl<List: ServiceVoices, Pages: ServicePages> Drop for VoiceLists<List, Pages> {
    fn drop(&mut self) {
        self.stopping().stop();
        let readings = mem::take(&mut self.shared.state().readings);
        join_all(readings);
    }
}

impl<List: ServiceVoices, Pages: ServicePages> fmt::Debug for VoiceLists<List, Pages> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("VoiceLists").finish_non_exhaustive()
    }
}

impl<List: ServiceVoices, Pages: ServicePages> Shared<List, Pages> {
    fn state(&self) -> MutexGuard<'_, State<List>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read(
        &self,
        profile: ProfileId,
        id: RequestId,
        languages: Vec<LanguageCode>,
        stop: &StopToken,
    ) {
        let page = self.pages.page_of(profile);
        let result = fetch_voices::<List>(&page, id, languages, stop).map(|mut list| {
            let kept = self.state().latest.clone();
            list.hear(kept.as_deref(), &|voice, text| speech_of(voice, text, stop));
            Arc::new(list)
        });
        if let Err(failure) = result {
            log_failure(List::SERVICE, "voices", failure);
        }
        let news = self.state().end_reading(profile, id, result.clone());
        let Some(news) = news else {
            return;
        };
        if let Ok(list) = &result {
            self.save(list);
        }
        (self.listener)(news);
    }

    fn save(&self, list: &List) {
        if let Err(failure) = self.file.save(list) {
            let name = List::SERVICE.name();
            log::write(format_args!(
                "[voices] {name}'s voices were not kept: {failure}"
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use split_core::chatgpt::voices::ChatgptVoices;
    use split_core::service_page::page::{ScriptFailure, ServicePage};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use super::super::known_list::LONGEST_TRUST;

    const PROFILE: ProfileId = ProfileId(4);
    /// What a reader has that just opened.
    const UNKNOWN: ProfileId = ProfileId(0);
    const PATIENCE: Duration = Duration::from_secs(5);
    const SIGNED_OUT: &str = r#"{"sound":[],"voices":null,"outcome":"notSignedIn"}"#;
    const NOTHING: &str = r#"{"sound":[],"voices":null,"outcome":null}"#;
    const COVE: &str = r#"{"sound":[],"voices":{"voices":[{"id":"cove","name":"Cove",
        "description":null,"accent":null,"gender":null}]},"outcome":"complete"}"#;

    const COVE_LIST: &str = r#"{"voices":[{"id":"cove","name":"Cove",
        "description":null,"accent":null,"gender":null}]}"#;

    fn temporary_file(name: &str) -> VoiceFile<ChatgptVoices> {
        let folder = std::env::temp_dir().join(format!("edgeplus-voice-lists-{name}"));
        std::fs::create_dir_all(&folder).unwrap();
        let file = VoiceFile::new(folder.join("chatgpt-voices.json"));
        let _absent = std::fs::remove_file(folder.join("chatgpt-voices.json"));
        file
    }

    fn wait_until(is_so: impl Fn() -> bool) {
        let begun = Instant::now();
        while !is_so() {
            assert!(begun.elapsed() < PATIENCE);
            thread::sleep(Duration::from_millis(5));
        }
    }

    impl<Pages: ServicePages> VoiceLists<ChatgptVoices, Pages> {
        /// Has a reading go to its end, and makes it one of `earlier`.
        fn read_and_age(&self, earlier: Duration) {
            self.read(PROFILE);
            wait_until(|| !self.is_reading());
            let mut state = self.shared.state();
            state.lists.get_mut(&PROFILE).unwrap().age(earlier);
        }

        fn is_reading(&self) -> bool {
            let mut state = self.shared.state();
            state.readings.retain(|reading| !reading.is_finished());
            !state.readings.is_empty()
        }
    }

    /// Answers every script alike and counts what it was asked for.
    #[derive(Clone)]
    struct FixedPage {
        answer: Arc<Mutex<Result<&'static str, ScriptFailure>>>,
        start_count: Arc<AtomicUsize>,
        last_start: Arc<Mutex<String>>,
    }

    impl FixedPage {
        fn new(answer: Result<&'static str, ScriptFailure>) -> Self {
            Self {
                answer: Arc::new(Mutex::new(answer)),
                start_count: Arc::default(),
                last_start: Arc::default(),
            }
        }
    }

    impl ServicePage for FixedPage {
        fn run_script(&self, script: &str, _stop: &StopToken) -> Result<String, ScriptFailure> {
            if script.starts_with('(') {
                self.start_count.fetch_add(1, Ordering::Relaxed);
                script.clone_into(&mut self.last_start.lock().unwrap());
            }
            self.answer.lock().unwrap().map(str::to_owned)
        }

        fn post_script(&self, _script: &str) {}
    }

    impl ServicePages for FixedPage {
        type Page = Self;

        fn page_of(&self, _profile: ProfileId) -> Self {
            self.clone()
        }
    }

    #[test]
    fn a_list_is_read_once_until_its_profile_goes() {
        let page = FixedPage::new(Ok(COVE));
        let (sender, told) = mpsc::channel();
        let file = temporary_file("read-once");
        let lists = VoiceLists::new(page.clone(), file.clone(), move |news| {
            sender.send(news).unwrap();
        });
        assert_eq!(lists.list_of(PROFILE), None);
        lists.read(PROFILE);
        lists.read(PROFILE);
        assert_eq!(told.recv_timeout(PATIENCE), Ok(VoicesNews::Read));
        assert_eq!(file.load().unwrap().offered()[0].name, "Cove");
        lists.read(PROFILE);
        assert_eq!(lists.list_of(PROFILE).unwrap().offered()[0].name, "Cove");
        assert_eq!(page.start_count.load(Ordering::Relaxed), 1);
        lists.forget(PROFILE);
        // The last list stands in for a profile without its own.
        assert_eq!(lists.list_of(PROFILE).unwrap().offered()[0].name, "Cove");
        lists.end();
        assert_eq!(lists.list_of(PROFILE), None);
    }

    #[test]
    fn a_language_of_a_page_has_the_list_read_once_more() {
        let page = FixedPage::new(Ok(COVE));
        let (sender, told) = mpsc::channel();
        let file = temporary_file("languages");
        let lists = VoiceLists::new(page.clone(), file, move |news| {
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
        assert_eq!(page.start_count.load(Ordering::Relaxed), 3);
        let asked = page.last_start.lock().unwrap().clone();
        assert!(asked.contains(r#""languages":["he","fr"]"#), "{asked}");
    }

    #[test]
    fn the_kept_list_is_there_before_anything_is_read() {
        let file = temporary_file("kept");
        let list = ChatgptVoices::from_text(COVE_LIST).unwrap();
        file.save(&list).unwrap();
        let lists = VoiceLists::new(FixedPage::new(Ok(NOTHING)), file, |_| {});
        assert_eq!(lists.list_of(PROFILE).unwrap().offered()[0].name, "Cove");
    }

    #[test]
    fn ending_stops_what_is_read_and_a_read_after_it_goes_on() {
        let page = FixedPage::new(Ok(NOTHING));
        let lists = VoiceLists::new(page.clone(), temporary_file("ending"), |_| {});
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
        let lists = VoiceLists::new(FixedPage::new(Err(ScriptFailure::NoPage)), file, |_| {});
        assert!(lists.list_of(PROFILE).is_some());
        lists.read(PROFILE);
        wait_until(|| lists.list_of(PROFILE).is_none());
        assert!(!lists.is_signed_out(PROFILE));
    }

    #[test]
    fn a_sign_in_that_ended_takes_the_voices_with_it() {
        let page = FixedPage::new(Ok(COVE));
        let (sender, told) = mpsc::channel();
        let lists = VoiceLists::new(page, temporary_file("sign-in-ended"), move |news| {
            sender.send(news).unwrap();
        });
        lists.sign_in_ended(PROFILE);
        lists.read(PROFILE);
        assert_eq!(told.recv_timeout(PATIENCE), Ok(VoicesNews::Read));
        lists.sign_in_ended(PROFILE);
        assert_eq!(told.try_recv(), Ok(VoicesNews::SignedOut));
        assert!(lists.is_signed_out(PROFILE));
        assert_eq!(lists.list_of(PROFILE), None);
        assert_eq!(lists.list_of(UNKNOWN), None);
        lists.sign_in_ended(PROFILE);
        assert_eq!(told.try_iter().count(), 0);
    }

    #[test]
    fn a_reader_that_just_opened_has_the_voices_of_a_profile_still_signed_in() {
        const OTHER: ProfileId = ProfileId(5);
        let page = FixedPage::new(Ok(COVE));
        let (sender, told) = mpsc::channel();
        let lists = VoiceLists::new(page, temporary_file("still-signed-in"), move |news| {
            sender.send(news).unwrap();
        });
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
        let page = FixedPage::new(Ok(SIGNED_OUT));
        let lists = VoiceLists::new(page, file, |_| {});
        assert!(lists.list_of(UNKNOWN).is_some());
        lists.read(PROFILE);
        wait_until(|| lists.list_of(UNKNOWN).is_none());
    }

    #[test]
    fn a_sign_in_is_noticed_and_so_is_its_end() {
        const SOON: Duration = Duration::from_secs(5);
        let page = FixedPage::new(Ok(SIGNED_OUT));
        let (sender, told) = mpsc::channel();
        let lists = VoiceLists::new(page.clone(), temporary_file("noticed"), move |news| {
            sender.send(news).unwrap();
        });
        let answer = |answer| *page.answer.lock().unwrap() = Ok(answer);
        assert!(!lists.is_signed_out(PROFILE), "nobody was asked yet");
        lists.read_and_age(SOON);
        lists.read_and_age(SOON);
        assert_eq!(told.try_iter().collect::<Vec<_>>(), [VoicesNews::SignedOut]);
        assert!(lists.is_signed_out(PROFILE));
        answer(COVE);
        lists.read_and_age(LONGEST_TRUST);
        assert_eq!(told.try_iter().collect::<Vec<_>>(), [VoicesNews::Read]);
        assert!(!lists.is_signed_out(PROFILE) && lists.list_of(PROFILE).is_some());
        answer(SIGNED_OUT);
        lists.read_and_age(SOON);
        assert_eq!(told.try_iter().collect::<Vec<_>>(), [VoicesNews::SignedOut]);
        assert_eq!(lists.list_of(PROFILE), None);
    }

    #[test]
    fn the_voices_of_an_account_outlast_a_connection_that_fails() {
        let page = FixedPage::new(Ok(COVE));
        let lists = VoiceLists::new(page.clone(), temporary_file("outlasts"), |_| {});
        lists.read_and_age(LONGEST_TRUST);
        *page.answer.lock().unwrap() = Err(ScriptFailure::NoPage);
        lists.read(PROFILE);
        assert!(lists.list_of(PROFILE).is_some(), "while it is read anew");
        wait_until(|| !lists.is_reading());
        assert!(lists.list_of(PROFILE).is_some());
        lists.read(PROFILE);
        assert_eq!(page.start_count.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn a_failure_is_not_followed_by_another_at_once() {
        let page = FixedPage::new(Err(ScriptFailure::NoPage));
        let lists = VoiceLists::new(page.clone(), temporary_file("failure"), |_| {
            panic!("there is no list");
        });
        lists.read(PROFILE);
        wait_until(|| !lists.is_reading());
        lists.read(PROFILE);
        assert_eq!(page.start_count.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn the_end_does_not_wait_for_a_page() {
        let lists = VoiceLists::new(FixedPage::new(Ok(NOTHING)), temporary_file("drop"), |_| {});
        lists.read(PROFILE);
        let begun = Instant::now();
        drop(lists);
        assert!(begun.elapsed() < Duration::from_secs(1));
    }
}
