//! The voices the services said they have, for each profile, whichever service it is.

mod lists;
mod voice_file;

use std::path::{Path, PathBuf};

use split_core::chatgpt::voices::ChatgptVoices;
use split_core::google::voice_list::GoogleVoices;
use split_core::online_voices::Service;
use split_core::service_page::page::ServicePages;
use split_core::service_page::script_request::ProfileId;
use split_core::voice_lists::language_code::LanguageCode;
use split_core::voice_lists::{ServiceVoices, standing_table, voice_table};

use lists::VoiceLists;
pub(crate) use voice_file::save_whole;
use voice_file::{VoiceFile, remove_whole};

/// The lists of one service, whatever is in them.
trait ServiceLists {
    fn read(&self, profile: ProfileId);
    fn read_in(&self, profile: ProfileId, language: LanguageCode);
    fn forget(&self, profile: ProfileId);
    fn end(&self);
    fn table_of(&self, profile: ProfileId) -> String;
}

impl<List: ServiceVoices, Pages: ServicePages> ServiceLists for VoiceLists<List, Pages> {
    fn read(&self, profile: ProfileId) {
        self.read(profile);
    }

    fn read_in(&self, profile: ProfileId, language: LanguageCode) {
        self.read_in(profile, language);
    }

    fn forget(&self, profile: ProfileId) {
        self.forget(profile);
    }

    fn end(&self) {
        self.end();
    }

    fn table_of(&self, profile: ProfileId) -> String {
        voice_table(self.list_of(profile).as_deref())
    }
}

/// Every service's lists. Dropping it waits for the threads that read, so not from the listener.
#[derive(Debug)]
pub struct AllVoiceLists<Pages: ServicePages> {
    google: VoiceLists<GoogleVoices, Pages>,
    chatgpt: VoiceLists<ChatgptVoices, Pages>,
}

impl<Pages: ServicePages> AllVoiceLists<Pages> {
    /// Asks each service through what `pages_of` gives for it, keeps the last lists in
    /// `data_folder`, and tells `listener` of each profile whose list of some service was read.
    pub fn new(
        pages_of: impl Fn(Service) -> Pages,
        data_folder: &Path,
        listener: impl Fn(ProfileId) + Clone + Send + Sync + 'static,
    ) -> Self {
        Self {
            google: lists_of(&pages_of, data_folder, listener.clone()),
            chatgpt: lists_of(&pages_of, data_folder, listener),
        }
    }

    /// Has the voices of `profile` read, unless they are known or being read. Returns at once.
    pub fn read(&self, service: Service, profile: ProfileId) {
        if let Some(lists) = self.of(service) {
            lists.read(profile);
        }
    }

    /// Has the voices of `profile` read once more, those for `language` with them, unless `service`
    /// was asked for them before. Returns at once.
    pub fn read_in(&self, service: Service, profile: ProfileId, language: LanguageCode) {
        if let Some(lists) = self.of(service) {
            lists.read_in(profile, language);
        }
    }

    /// Forgets the voices of `profile`, which is going away: another may get its id.
    pub fn forget(&self, profile: ProfileId) {
        for lists in Service::ALL.iter().filter_map(|service| self.of(*service)) {
            lists.forget(profile);
        }
    }

    /// Ends what is being read from `service` and forgets its lists. Not from the listener.
    pub fn end(&self, service: Service) {
        if let Some(lists) = self.of(service) {
            lists.end();
        }
    }

    /// The reader's table of the service's voices for `profile`.
    pub fn table_of(&self, service: Service, profile: ProfileId) -> String {
        self.of(service)
            .map_or_else(|| standing_table(service), |lists| lists.table_of(profile))
    }

    /// None for a service that has no list to ask for.
    fn of(&self, service: Service) -> Option<&dyn ServiceLists> {
        match service {
            Service::Google => Some(&self.google),
            Service::Chatgpt => Some(&self.chatgpt),
            Service::Claude => None,
        }
    }
}

fn lists_of<List: ServiceVoices, Pages: ServicePages>(
    pages_of: &impl Fn(Service) -> Pages,
    data_folder: &Path,
    listener: impl Fn(ProfileId) + Send + Sync + 'static,
) -> VoiceLists<List, Pages> {
    let path = file_in(data_folder, List::SERVICE);
    VoiceLists::new(pages_of(List::SERVICE), VoiceFile::new(path), listener)
}

/// Deletes the last list of `service`'s voices from `data_folder`, when one is kept there.
pub(crate) fn remove_kept(data_folder: &Path, service: Service) {
    let path = file_in(data_folder, service);
    let has_file = !path.as_os_str().is_empty();
    if has_file {
        remove_whole(&path);
    }
}

/// Without a folder it names no file, and nothing is kept.
fn file_in(data_folder: &Path, service: Service) -> PathBuf {
    let has_folder = !data_folder.as_os_str().is_empty();
    let name = service.voices_file_name().filter(|_name| has_folder);
    name.map_or_else(PathBuf::new, |name| data_folder.join(name))
}
