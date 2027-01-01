//! A service's voices as each profile's account has them, and whose account that is: read once, then
//! remembered. The last list
//! that was read is also kept in a file, and stands in until a profile's own is read.

mod identity;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::{fmt, mem};

use split_core::service_network::edge_network::ServiceNetwork;
use split_core::service_network::failure::ServiceFailure;
use split_core::service_network::site::ProfileId;
use split_core::stop::{StopSource, StopToken};
use split_core::voice_lists::language_code::{LanguageCode, LanguageTag};
use split_core::voice_lists::{ServiceVoices, VoicesNews, fetch_voices};

use super::known_list::{KnownList, ReadingId};
use identity::KnownIdentity;

use super::preferred_languages::preferred_languages;
use super::voice_file::VoiceFile;
use crate::google::voice_sample::speech_of;
use crate::log;
use crate::service_network::speech_service::log_failure;

/// The most languages of pages that are remembered to be asked for. The one that was first goes.
const MOST_LANGUAGES: usize = 8;

/// Told of some profile's voices or account, on a thread of the lists' own or the caller's.
type Listener = dyn Fn(VoicesNews) + Send + Sync;

struct State<List> {
    lists: HashMap<ProfileId, KnownList<List>>,
    identities: HashMap<ProfileId, KnownIdentity>,
    /// Those of the pages that each profile read, which its list is asked for in too.
    languages: HashMap<ProfileId, Vec<LanguageCode>>,
    /// The latest list that any profile read, or the file's: shown for a profile without its own,
    /// and in a reader that just opened, of which the profile isn't known yet.
    latest: Option<Arc<List>>,
    readings: Vec<JoinHandle<()>>,
    last_reading: u32,
}

impl<List> State<List> {
    const fn next_reading(&mut self) -> ReadingId {
        self.last_reading = self.last_reading.wrapping_add(1);
        ReadingId(self.last_reading)
    }
}

impl<List: ServiceVoices> State<List> {
    /// The voices of `profile` are about to be read, for these languages of its pages. That takes the
    /// place of what is being read for it, if anything is.
    fn begin_reading(&mut self, profile: ProfileId) -> (ReadingId, Vec<LanguageCode>) {
        let id = self.next_reading();
        self.lists.entry(profile).or_default().wait_for(id);
        (id, self.languages_of(profile).clone())
    }

    /// At first the languages of the list that was kept, so that no page has to tell them again.
    fn languages_of(&mut self, profile: ProfileId) -> &mut Vec<LanguageCode> {
        let latest = self.latest.as_deref();
        self.languages.entry(profile).or_insert_with(|| {
            let kept = latest.map_or_default(List::languages);
            kept.into_iter().take(MOST_LANGUAGES).collect()
        })
    }

    fn is_signed_out(&self, profile: ProfileId) -> bool {
        let known = self.lists.get(&profile);
        known.is_some_and(KnownList::is_signed_out)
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
        id: ReadingId,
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

struct Shared<List> {
    network: ServiceNetwork,
    file: VoiceFile<List>,
    listener: Box<Listener>,
    state: Mutex<State<List>>,
}

/// Every profile's voices. Dropping it ends what is being read and waits for its threads, so not
/// from the listener.
pub(super) struct VoiceLists<List: ServiceVoices> {
    shared: Arc<Shared<List>>,
    stopping: Mutex<StopSource>,
}

impl<List: ServiceVoices> VoiceLists<List> {
    /// Asks through `network`. `listener` is told whenever a profile gets another list, or loses it. What
    /// `file` holds is the list until the first one is read.
    pub(super) fn new(
        network: ServiceNetwork,
        file: VoiceFile<List>,
        listener: impl Fn(VoicesNews) + Send + Sync + 'static,
    ) -> Self {
        let state = State {
            lists: HashMap::new(),
            identities: HashMap::new(),
            languages: HashMap::new(),
            latest: file.load().map(Arc::new),
            readings: Vec::new(),
            last_reading: 0,
        };
        Self {
            shared: Arc::new(Shared {
                network,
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

    /// Whether the service said that nobody is signed in to it in `profile`.
    pub(super) fn is_signed_out(&self, profile: ProfileId) -> bool {
        self.shared.state().is_signed_out(profile)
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
        let is_resting = state.lists.get(&profile).is_some_and(KnownList::is_resting);
        // A visitor's voices are the same for every language.
        let has_more_to_say = !is_resting && !state.is_signed_out(profile);
        if has_more_to_say {
            self.start_reading(state, profile);
        }
    }

    fn start_reading(&self, mut state: MutexGuard<'_, State<List>>, profile: ProfileId) {
        let (id, languages) = state.begin_reading(profile);
        let shared = Arc::clone(&self.shared);
        let stop = self.stopping().token();
        let reading =
            thread::Builder::new().spawn(move || shared.read(profile, id, &languages, &stop));
        if reading.is_err() {
            let known = state.lists.entry(profile).or_default();
            known.end_with(Err(ServiceFailure::NotAsked));
        }
        state.readings.retain(|reading| !reading.is_finished());
        state.readings.extend(reading);
    }

    /// The site no longer took the sign-in of `profile` for a text: its voices are in no list from the
    /// next reader on, until they are read again. Told once until then.
    pub(super) fn sign_in_ended(&self, profile: ProfileId) {
        let news = {
            let mut state = self.shared.state();
            let known = state.lists.entry(profile).or_default();
            let had_list = known.list().is_some();
            let news = known.end_sign_in();
            if had_list {
                state.drop_lost_list();
            }
            news
        };
        if let Some(news) = news {
            (self.shared.listener)(news);
        }
    }

    /// Forgets the voices and the account of `profile`, which is going away: another may get its id.
    pub(super) fn forget(&self, profile: ProfileId) {
        let mut state = self.shared.state();
        state.lists.remove(&profile);
        state.identities.remove(&profile);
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
            state.identities.clear();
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

impl<List: ServiceVoices> Drop for VoiceLists<List> {
    fn drop(&mut self) {
        self.stopping().stop();
        let readings = mem::take(&mut self.shared.state().readings);
        join_all(readings);
    }
}

impl<List: ServiceVoices> fmt::Debug for VoiceLists<List> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("VoiceLists").finish_non_exhaustive()
    }
}

impl<List: ServiceVoices> Shared<List> {
    fn state(&self) -> MutexGuard<'_, State<List>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read(
        &self,
        profile: ProfileId,
        id: ReadingId,
        languages: &[LanguageCode],
        stop: &StopToken,
    ) {
        let of_pages = languages.iter().cloned().map(LanguageTag::from);
        let languages: Vec<LanguageTag> = of_pages.chain(preferred_languages()).collect();
        let network = self.network.of_profile(profile);
        let result = fetch_voices::<List>(&network, &languages, stop).map(|mut list| {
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

    /// Reads the voices of `profile` on this thread, however new the known ones are.
    fn read_anew(&self, profile: ProfileId, stop: &StopToken) {
        let (id, languages) = self.state().begin_reading(profile);
        self.read(profile, id, &languages, stop);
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
mod tests;
