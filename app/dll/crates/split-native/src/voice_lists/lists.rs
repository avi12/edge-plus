//! A service's voices as each profile's account has them: read once, then remembered. The last list
//! that was read is also kept in a file, and stands in until a profile's own is read.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use std::{fmt, mem};

use split_core::service_page::messages::RequestId;
use split_core::service_page::page::ServicePages;
use split_core::service_page::script_request::ProfileId;
use split_core::stop::{StopSource, StopToken};
use split_core::voice_lists::{ServiceVoices, fetch_voices};

use super::voice_file::VoiceFile;
use crate::log;
use crate::service_page::speech_service::log_failure;

/// A list that couldn't be read is not asked for again sooner, however many readers open: the
/// account may have a limit.
const PAUSE_AFTER_FAILURE: Duration = Duration::from_mins(1);

/// Told on a thread of the lists' own that a profile's voices are known now.
type Listener = dyn Fn(ProfileId) + Send + Sync;

enum KnownList<List> {
    BeingRead(RequestId),
    Read(Arc<List>),
    Failed(Instant),
}

struct State<List> {
    lists: HashMap<ProfileId, KnownList<List>>,
    /// The latest list that any profile read, or the file's: shown for a profile without its own.
    latest: Option<Arc<List>>,
    readings: Vec<JoinHandle<()>>,
    last_request: u32,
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
    /// Asks through `pages`, which are of the service's site. `listener` is told of each profile whose list
    /// was read. What `file` holds is the list until the first one is read.
    pub(super) fn new(
        pages: Pages,
        file: VoiceFile<List>,
        listener: impl Fn(ProfileId) + Send + Sync + 'static,
    ) -> Self {
        let state = State {
            lists: HashMap::new(),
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
        match state.lists.get(&profile) {
            Some(KnownList::Read(list)) => Some(Arc::clone(list)),
            Some(KnownList::BeingRead(_)) | None => state.latest.clone(),
            Some(KnownList::Failed(_)) if List::IS_SHOWN_SIGNED_OUT => state.latest.clone(),
            Some(KnownList::Failed(_)) => None,
        }
    }

    /// Has the voices of `profile` read, unless they are known or being read. Returns at once.
    pub(super) fn read(&self, profile: ProfileId) {
        let mut state = self.shared.state();
        let should_read = match state.lists.get(&profile) {
            None => true,
            Some(KnownList::Failed(since)) => since.elapsed() >= PAUSE_AFTER_FAILURE,
            Some(KnownList::BeingRead(_) | KnownList::Read(_)) => false,
        };
        if !should_read {
            return;
        }
        state.last_request = state.last_request.wrapping_add(1);
        let id = RequestId(state.last_request);
        let shared = Arc::clone(&self.shared);
        let stop = self.stopping().token();
        let reading = thread::Builder::new().spawn(move || shared.read(profile, id, &stop));
        let known = if reading.is_ok() {
            KnownList::BeingRead(id)
        } else {
            KnownList::Failed(Instant::now())
        };
        state.lists.insert(profile, known);
        state.readings.retain(|reading| !reading.is_finished());
        state.readings.extend(reading);
    }

    /// Forgets the voices of `profile`, which is going away: another may get its id.
    pub(super) fn forget(&self, profile: ProfileId) {
        self.shared.state().lists.remove(&profile);
    }

    /// Ends what is being read, waits for it, and forgets every list, the last one too. Nothing is
    /// read again until [`read`](Self::read) is asked. Not from the listener.
    pub(super) fn end(&self) {
        let ended = mem::replace(&mut *self.stopping(), StopSource::new());
        ended.stop();
        let readings = {
            let mut state = self.shared.state();
            state.lists.clear();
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

    fn read(&self, profile: ProfileId, id: RequestId, stop: &StopToken) {
        let page = self.pages.page_of(profile);
        match fetch_voices::<List>(&page, id, stop) {
            Ok(list) => {
                let kept = self.state().latest.clone();
                let list = Arc::new(match kept {
                    Some(kept) => list.with_kept(&kept),
                    None => list,
                });
                if self.keep(profile, id, KnownList::Read(Arc::clone(&list))) {
                    self.remember(&list);
                    (self.listener)(profile);
                }
            }
            Err(failure) => {
                log_failure(List::SERVICE, "voices", failure);
                self.keep(profile, id, KnownList::Failed(Instant::now()));
            }
        }
    }

    fn remember(&self, list: &Arc<List>) {
        self.state().latest = Some(Arc::clone(list));
        if let Err(failure) = self.file.save(list) {
            let name = List::SERVICE.name();
            log::write(format_args!(
                "[voices] {name}'s voices were not kept: {failure}"
            ));
        }
    }

    /// False when the profile was forgotten meanwhile.
    fn keep(&self, profile: ProfileId, id: RequestId, known: KnownList<List>) -> bool {
        let mut state = self.state();
        let Entry::Occupied(mut entry) = state.lists.entry(profile) else {
            return false;
        };
        let is_awaited = matches!(entry.get(), KnownList::BeingRead(awaited) if *awaited == id);
        if is_awaited {
            entry.insert(known);
        }
        is_awaited
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use split_core::chatgpt::voices::ChatgptVoices;
    use split_core::service_page::page::{ScriptFailure, ServicePage};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;

    const PROFILE: ProfileId = ProfileId(4);
    const PATIENCE: Duration = Duration::from_secs(5);
    const NOTHING: &str = r#"{"sound":[],"voices":null,"outcome":null}"#;
    const COVE: &str = r#"{"sound":[],"voices":{"selected":"cove","voices":[{"id":"cove","name":"Cove",
        "description":null,"accent":null,"gender":null}]},"outcome":"complete"}"#;

    const COVE_LIST: &str = r#"{"selected":"cove","voices":[{"id":"cove","name":"Cove",
        "description":null,"accent":null,"gender":null}]}"#;

    fn temporary_file(name: &str) -> VoiceFile<ChatgptVoices> {
        let folder = std::env::temp_dir().join(format!("edgeplus-voice-lists-{name}"));
        std::fs::create_dir_all(&folder).unwrap();
        let file = VoiceFile::new(folder.join("chatgpt-voices.json"));
        let _absent = std::fs::remove_file(folder.join("chatgpt-voices.json"));
        file
    }

    /// Answers every script alike and counts what it was asked for.
    #[derive(Clone)]
    struct FixedPage {
        answer: Result<&'static str, ScriptFailure>,
        start_count: Arc<AtomicUsize>,
    }

    impl FixedPage {
        fn new(answer: Result<&'static str, ScriptFailure>) -> Self {
            Self {
                answer,
                start_count: Arc::default(),
            }
        }
    }

    impl ServicePage for FixedPage {
        fn run_script(&self, script: &str, _stop: &StopToken) -> Result<String, ScriptFailure> {
            if script.starts_with('(') {
                self.start_count.fetch_add(1, Ordering::Relaxed);
            }
            self.answer.map(str::to_owned)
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
        let lists = VoiceLists::new(page.clone(), file.clone(), move |profile| {
            sender.send(profile).unwrap();
        });
        assert_eq!(lists.list_of(PROFILE), None);
        lists.read(PROFILE);
        lists.read(PROFILE);
        assert_eq!(told.recv_timeout(PATIENCE), Ok(PROFILE));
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
        let begun = Instant::now();
        while lists.list_of(PROFILE).is_some() && begun.elapsed() < PATIENCE {
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(lists.list_of(PROFILE), None);
    }

    #[test]
    fn a_failure_is_not_followed_by_another_at_once() {
        let page = FixedPage::new(Err(ScriptFailure::NoPage));
        let lists = VoiceLists::new(page.clone(), temporary_file("failure"), |_| {
            panic!("there is no list");
        });
        lists.read(PROFILE);
        let begun = Instant::now();
        while matches!(
            lists.shared.state().lists[&PROFILE],
            KnownList::BeingRead(_)
        ) {
            assert!(begun.elapsed() < PATIENCE);
            thread::sleep(Duration::from_millis(5));
        }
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
