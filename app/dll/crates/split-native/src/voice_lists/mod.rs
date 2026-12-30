//! The voices the services said they have, for each profile, whichever service it is.

mod known_list;
mod lists;
mod voice_file;

use std::path::{Path, PathBuf};

use split_core::chatgpt::voices::ChatgptVoices;
use split_core::claude::voice_list::ClaudeVoices;
use split_core::google::voice_list::GoogleVoices;
use split_core::online_voices::Service;
use split_core::service_page::page::ServicePages;
use split_core::service_page::script_request::ProfileId;
use split_core::voice_lists::language_code::LanguageCode;
use split_core::voice_lists::{ServiceVoices, VoicesNews, voice_table};

pub(crate) use known_list::PAUSE_AFTER_FAILURE;
use lists::VoiceLists;
pub(crate) use voice_file::save_whole;
use voice_file::{VoiceFile, remove_whole};

/// The lists of one service, whatever is in them.
trait ServiceLists {
    fn read(&self, profile: ProfileId);
    fn read_in(&self, profile: ProfileId, language: LanguageCode);
    fn sign_in_ended(&self, profile: ProfileId);
    fn is_signed_out(&self, profile: ProfileId) -> bool;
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

    fn sign_in_ended(&self, profile: ProfileId) {
        self.sign_in_ended(profile);
    }

    fn is_signed_out(&self, profile: ProfileId) -> bool {
        self.is_signed_out(profile)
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
    claude: VoiceLists<ClaudeVoices, Pages>,
    chatgpt: VoiceLists<ChatgptVoices, Pages>,
}

impl<Pages: ServicePages> AllVoiceLists<Pages> {
    /// Asks each service through what `pages_of` gives for it, keeps the last lists in
    /// `data_folder`, and tells `listener` whenever some profile gets another list, or loses it.
    pub fn new(
        pages_of: impl Fn(Service) -> Pages,
        data_folder: &Path,
        listener: impl Fn(VoicesNews) + Clone + Send + Sync + 'static,
    ) -> Self {
        Self {
            google: lists_of(&pages_of, data_folder, listener.clone()),
            claude: lists_of(&pages_of, data_folder, listener.clone()),
            chatgpt: lists_of(&pages_of, data_folder, listener),
        }
    }

    /// Has the voices of `profile` read, unless they are known or being read. Those of an account are
    /// read anew now and then, for the user may be somebody else at the site by now. Returns at once.
    pub fn read(&self, service: Service, profile: ProfileId) {
        self.of(service).read(profile);
    }

    /// Has the voices of `profile` read once more, those for `language` with them, unless `service`
    /// was asked for them before. Returns at once.
    pub fn read_in(&self, service: Service, profile: ProfileId, language: LanguageCode) {
        self.of(service).read_in(profile, language);
    }

    /// `service` turned down a text for the sign-in of `profile`: its voices are in no list
    /// from the next reader on, until they are read again.
    pub fn sign_in_ended(&self, service: Service, profile: ProfileId) {
        self.of(service).sign_in_ended(profile);
    }

    /// Whether `profile` has none of `service`'s voices because nobody is signed in to it there.
    pub fn is_signed_out(&self, service: Service, profile: ProfileId) -> bool {
        self.of(service).is_signed_out(profile)
    }

    /// Forgets the voices of `profile`, which is going away: another may get its id.
    pub fn forget(&self, profile: ProfileId) {
        for service in Service::ALL {
            self.of(service).forget(profile);
        }
    }

    /// Ends what is being read from `service` and forgets its lists. Not from the listener.
    pub fn end(&self, service: Service) {
        self.of(service).end();
    }

    /// The reader's table of the service's voices for `profile`.
    pub fn table_of(&self, service: Service, profile: ProfileId) -> String {
        self.of(service).table_of(profile)
    }

    fn of(&self, service: Service) -> &dyn ServiceLists {
        match service {
            Service::Google => &self.google,
            Service::Claude => &self.claude,
            Service::Chatgpt => &self.chatgpt,
        }
    }
}

fn lists_of<List: ServiceVoices, Pages: ServicePages>(
    pages_of: &impl Fn(Service) -> Pages,
    data_folder: &Path,
    listener: impl Fn(VoicesNews) + Send + Sync + 'static,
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
    if data_folder.as_os_str().is_empty() {
        return PathBuf::new();
    }
    data_folder.join(service.voices_file_name())
}
