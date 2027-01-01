//! Who is signed in to the service in each profile, asked for as a voice box is shown.

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use split_core::account_identity::{
    AccountIdentity, AccountRow, ProfilePicture, ShownAccount, fetch_identity, fetch_picture,
};
use split_core::online_voices::Service;
use split_core::service_network::failure::ServiceFailure;
use split_core::service_network::site::ProfileId;
use split_core::stop::StopToken;
use split_core::voice_lists::{ServiceVoices, VoicesNews};

use super::{ReadingId, Shared, State, VoiceLists};
use crate::log;
use crate::service_network::speech_service::log_failure;

/// A box that is shown again sooner has the user it had: nobody signs in as somebody else that fast.
const PAUSE: Duration = Duration::from_secs(5);

/// Who is signed in to the service in one profile.
#[derive(Default)]
pub(super) struct KnownIdentity {
    /// None too when the service named nobody, or didn't say.
    identity: Option<AccountIdentity>,
    picture: Option<ProfilePicture>,
    /// When the service was heard of it last.
    answered_at: Option<Instant>,
    /// The reading that is under way.
    awaited: Option<ReadingId>,
}

impl KnownIdentity {
    fn is_due(&self) -> bool {
        let is_known = self.answered_at.is_some_and(|when| when.elapsed() < PAUSE);
        self.awaited.is_none() && !is_known
    }

    fn shown(&self) -> Option<ShownAccount> {
        if let Some(identity) = &self.identity {
            let row = AccountRow::new(identity, self.picture.as_ref());
            return Some(ShownAccount::Known(row));
        }
        let is_first_awaited = self.awaited.is_some() && self.answered_at.is_none();
        is_first_awaited.then_some(ShownAccount::Awaited)
    }

    /// The service has answered. The picture of somebody else goes.
    fn take(&mut self, identity: Option<AccountIdentity>) -> IdentityChange {
        let is_first = self.answered_at.replace(Instant::now()).is_none();
        if self.identity == identity {
            return if is_first {
                IdentityChange::First
            } else {
                IdentityChange::None
            };
        }
        self.picture = None;
        let known_before = std::mem::replace(&mut self.identity, identity);
        if known_before.is_some() {
            IdentityChange::SomebodyElse
        } else {
            IdentityChange::First
        }
    }
}

/// What an answer changes of what was known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IdentityChange {
    None,
    /// Nobody was known, and maybe still nobody is.
    First,
    /// Or nobody is known any more.
    SomebodyElse,
}

impl<List> State<List> {
    /// The one that `id` reads. None once the profile was forgotten or is read by another.
    fn identity_read_by(
        &mut self,
        profile: ProfileId,
        id: ReadingId,
    ) -> Option<&mut KnownIdentity> {
        let known = self.identities.get_mut(&profile);
        known.filter(|known| known.awaited == Some(id))
    }
}

impl<List: ServiceVoices> VoiceLists<List> {
    /// Has the service asked who is signed in to it in `profile`, unless it said so a
    /// moment ago. Returns at once.
    pub(in crate::voice_lists) fn read_identity(&self, profile: ProfileId) {
        let mut state = self.shared.state();
        let known = state.identities.entry(profile).or_default();
        if !known.is_due() {
            return;
        }
        let id = state.next_reading();
        let shared = Arc::clone(&self.shared);
        let stop = self.stopping().token();
        let reading =
            thread::Builder::new().spawn(move || shared.read_identity(profile, id, &stop));
        if reading.is_ok() {
            state.identities.entry(profile).or_default().awaited = Some(id);
        }
        state.readings.retain(|reading| !reading.is_finished());
        state.readings.extend(reading);
    }

    /// Who is signed in to the service in `profile`, for its voice boxes. None when nobody is known.
    pub(in crate::voice_lists) fn account_of(&self, profile: ProfileId) -> Option<ShownAccount> {
        if self.is_signed_out(profile) {
            return None;
        }
        self.shared.state().identities.get(&profile)?.shown()
    }
}

impl<List: ServiceVoices> Shared<List> {
    fn read_identity(&self, profile: ProfileId, id: ReadingId, stop: &StopToken) {
        let network = self.network.of_profile(profile);
        let answer = fetch_identity(List::SERVICE, &network, stop);
        if let Err(failure) = answer {
            log_failure(List::SERVICE, "account", failure);
        }
        let is_signed_out = match answer {
            Ok(_) => Some(false),
            Err(ServiceFailure::NotSignedIn) => Some(true),
            Err(_) => None,
        };
        // Without an answer it may be somebody else by now.
        let identity = answer.unwrap_or_default();
        let has_picture_to_fetch;
        let change = {
            let mut state = self.state();
            let Some(known) = state.identity_read_by(profile, id) else {
                return;
            };
            let change = known.take(identity.clone());
            has_picture_to_fetch = known.picture.is_none();
            change
        };
        if change != IdentityChange::None {
            if let Some(identity) = &identity {
                log_account(List::SERVICE, identity);
            }
            (self.listener)(VoicesNews::Account);
        }
        if let Some(identity) = identity.filter(|_| has_picture_to_fetch) {
            self.read_picture(&identity, profile, id, stop);
        }
        if let Some(known) = self.state().identity_read_by(profile, id) {
            known.awaited = None;
        }
        // Theirs are other voices, or none.
        let was_signed_out = self.state().is_signed_out(profile);
        let has_signed_in_or_out = is_signed_out.is_some_and(|is_out| is_out != was_signed_out);
        if change == IdentityChange::SomebodyElse || has_signed_in_or_out {
            self.read_anew(profile, stop);
        }
    }

    fn read_picture(
        &self,
        identity: &AccountIdentity,
        profile: ProfileId,
        id: ReadingId,
        stop: &StopToken,
    ) {
        let network = self.network.of_profile(profile);
        let picture = fetch_picture(List::SERVICE, identity, &network, stop);
        let picture = picture.unwrap_or_else(|failure| {
            log_failure(List::SERVICE, "profile picture", failure);
            None
        });
        if picture.is_none() {
            return;
        }
        let mut state = self.state();
        let Some(known) = state.identity_read_by(profile, id) else {
            return;
        };
        known.picture = picture;
        drop(state);
        (self.listener)(VoicesNews::Account);
    }
}

/// Nothing of who it is.
fn log_account(service: Service, identity: &AccountIdentity) {
    let name = service.name();
    let what = if identity.is_named() {
        "with"
    } else {
        "without"
    };
    log::write(format_args!(
        "[voices] {name} tells of an account {what} a name"
    ));
}

#[cfg(test)]
impl<List: ServiceVoices> VoiceLists<List> {
    /// Has who is signed in read as if the last time were long ago, and waits for it.
    fn read_identity_again(&self) {
        let profile = super::tests::PROFILE;
        if let Some(known) = self.shared.state().identities.get_mut(&profile) {
            known.answered_at = known.answered_at.and_then(|when| when.checked_sub(PAUSE));
        }
        self.read_identity(profile);
        super::tests::wait_until(|| !self.is_reading());
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use split_core::account_identity::accounts_literal;
    use split_core::chatgpt::voices::ChatgptVoices;
    use split_core::google::voice_list::GoogleVoices;
    use split_core::voice_lists::voice_table;

    use super::super::tests::{COVE, PROFILE, SESSION, SIGNED_OUT, VOICES, temporary_file};
    use super::*;
    use crate::service_network::fixed_service::{FixedAnswer, FixedService};
    use crate::voice_lists::voice_file::VoiceFile;

    const USER: &str = "/backend-api/me";
    const PICTURE: &str = "pictures.made.up";
    const TOKEN: (&str, &str) = (SESSION, r#"{"accessToken":"made-up"}"#);
    const COVES: (&str, &str) = (VOICES, r#"{"voices":[{"voice":"cove","name":"Cove"}]}"#);
    const ADA: FixedAnswer = FixedAnswer::Bodies(&[
        TOKEN,
        COVES,
        (
            USER,
            r#"{"email":"ada@made.up","name":"Ada","picture":"https://pictures.made.up/a"}"#,
        ),
        (PICTURE, "GIF89a"),
    ]);
    const EVE: FixedAnswer = FixedAnswer::Bodies(&[TOKEN, COVES, (USER, r#"{"name":"Eve"}"#)]);

    struct Fixture {
        service: FixedService,
        lists: VoiceLists<ChatgptVoices>,
        told: Arc<Mutex<Vec<VoicesNews>>>,
    }

    impl Fixture {
        fn answering(answer: FixedAnswer, name: &str) -> Self {
            let service = FixedService::new(answer);
            let told = Arc::<Mutex<Vec<VoicesNews>>>::default();
            let telling = Arc::clone(&told);
            let lists = VoiceLists::new(service.network(), temporary_file(name), move |news| {
                telling.lock().unwrap().push(news);
            });
            Self {
                service,
                lists,
                told,
            }
        }

        fn shown(&self) -> String {
            let account = self.lists.account_of(PROFILE);
            accounts_literal(account.map(|account| (ChatgptVoices::SERVICE, account)))
        }

        fn told(&self) -> Vec<VoicesNews> {
            std::mem::take(&mut *self.told.lock().unwrap())
        }
    }

    #[test]
    fn who_is_signed_in_is_shown_with_the_picture_and_asked_anew() {
        const EXPECTED: &str = r#"{"OpenAI":{"name":"Ada","initials":"A","picture":"data:image/gif;base64,R0lGODlh"}}"#;
        let fixture = Fixture::answering(ADA, "identity");
        assert_eq!(fixture.shown(), "{}");
        fixture.lists.read_identity_again();
        assert_eq!(fixture.shown(), EXPECTED);
        assert_eq!(fixture.told(), [VoicesNews::Account; 2]);
        fixture.lists.read_identity(PROFILE);
        assert_eq!(fixture.service.count_of(USER), 1, "it was asked just now");
        fixture.lists.read_identity_again();
        assert_eq!(fixture.service.count_of(USER), 2);
        assert_eq!(fixture.service.count_of(PICTURE), 1, "it is the same one");
        assert_eq!(fixture.told(), []);
        assert_eq!(fixture.service.count_of(VOICES), 0);
    }

    #[test]
    fn somebody_else_has_other_voices_and_no_picture_of_the_last_one() {
        let fixture = Fixture::answering(ADA, "identity-other");
        fixture.lists.read_identity_again();
        fixture.told();
        fixture.service.answer_with(EVE);
        fixture.lists.read_identity_again();
        let eve = r#"{"OpenAI":{"name":"Eve","initials":"E","picture":null}}"#;
        assert_eq!(fixture.shown(), eve);
        assert_eq!(fixture.told(), [VoicesNews::Account, VoicesNews::Read]);
    }

    #[test]
    fn nobody_is_shown_who_is_not_known_to_be_signed_in() {
        let fixture = Fixture::answering(ADA, "identity-gone");
        fixture.lists.read_identity_again();
        fixture.told();
        fixture.service.answer_with(FixedAnswer::Status(500));
        fixture.lists.read_identity_again();
        assert_eq!(fixture.shown(), "{}");
        fixture.service.answer_with(ADA);
        fixture.lists.read_identity_again();
        fixture.told();
        fixture.service.answer_with(SIGNED_OUT);
        fixture.lists.read_identity_again();
        assert_eq!(fixture.shown(), "{}");
        assert!(fixture.lists.is_signed_out(PROFILE));
        assert_eq!(fixture.told(), [VoicesNews::Account, VoicesNews::SignedOut]);
        fixture.service.answer_with(ADA);
        fixture.lists.forget(PROFILE);
        assert_eq!(fixture.shown(), "{}");
    }

    #[test]
    fn a_first_answer_is_awaited_and_ends_that_also_with_nobody() {
        let silent = Fixture::answering(FixedAnswer::Never, "identity-silent");
        silent.lists.read_identity(PROFILE);
        assert_eq!(silent.shown(), r#"{"OpenAI":null}"#);
        silent.lists.end();
        assert_eq!((silent.shown().as_str(), silent.told()), ("{}", vec![]));
        let nameless = Fixture::answering(COVE, "identity-nameless");
        nameless.lists.read_identity_again();
        assert_eq!(nameless.shown(), "{}");
        assert_eq!(nameless.told(), [VoicesNews::Account]);
    }

    const GEMINI: &str = "gemini.google.com/app";
    const SCRIPT: &str = "gstatic.com";
    const VISITOR: FixedAnswer = FixedAnswer::Bodies(&[
        (
            GEMINI,
            r#"<script src="https://www.gstatic.com/d=1/m=_b"></script>"#,
        ),
        (
            SCRIPT,
            r#"[{name:"lyra",label:"Lyra",description:"Bright"}]"#,
        ),
    ]);
    const ACCOUNT: FixedAnswer = FixedAnswer::Bodies(&[
        (
            GEMINI,
            r#"{"SNlM0e":"made-up"}<a aria-label="Account: Ada (ada@made.up)">"#,
        ),
        (
            "batchexecute",
            r#"[["wrb.fr","ehqUIc","[[[\"E22\",\"en\",\"Polaris\",\"Bright\",[],\"male\"]]]",null,null,null,"generic"]]"#,
        ),
    ]);

    #[test]
    fn a_visitor_of_google_has_voices_and_an_account_has_its_own() {
        let service = FixedService::new(VISITOR);
        // Both were heard before, so that nobody has to say a text.
        let heard = r#"{"english":"en-US","gender":"male"}"#;
        let kept = format!(r#"{{"voices":[],"heard":{{"lyra":{heard},"E22":{heard}}}}}"#);
        let path = std::env::temp_dir().join("edgeplus-voice-lists-visitor.json");
        std::fs::write(&path, kept).unwrap();
        let file = VoiceFile::<GoogleVoices>::new(path.clone());
        let lists = VoiceLists::new(service.network(), file, |_| {});
        let has_voice = |id: &str| voice_table(lists.list_of(PROFILE).as_deref()).contains(id);
        lists.read_identity_again();
        assert!(lists.is_signed_out(PROFILE) && has_voice("google-lyra"));
        assert_eq!(lists.account_of(PROFILE), None);
        lists.read_identity_again();
        assert_eq!(
            service.count_of(SCRIPT),
            1,
            "they are known to be a visitor"
        );
        service.answer_with(ACCOUNT);
        lists.read_identity_again();
        assert!(!lists.is_signed_out(PROFILE) && has_voice("google-E22"));
        assert!(!has_voice("google-lyra") && lists.account_of(PROFILE).is_some());
        service.answer_with(VISITOR);
        lists.read_identity_again();
        assert!(lists.is_signed_out(PROFILE) && has_voice("google-lyra"));
        assert_eq!(lists.account_of(PROFILE), None);
        std::fs::remove_file(path).unwrap();
    }
}
