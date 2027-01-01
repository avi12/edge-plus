//! What is known of one profile's voices, and when its service is asked again.

use std::mem;
use std::sync::Arc;
use std::time::{Duration, Instant};

use split_core::service_network::failure::ServiceFailure;
use split_core::voice_lists::{ServiceVoices, VoicesNews};

/// A list that couldn't be read is not asked for again sooner, however many readers open: the
/// account may have a limit.
pub(crate) const PAUSE_AFTER_FAILURE: Duration = Duration::from_mins(1);

/// The same while nobody is signed in: the user may be doing that right now.
const PAUSE_SIGNED_OUT: Duration = Duration::from_secs(5);

/// How long an account's voices are taken for those of whoever is signed in, for that may be somebody
/// else by now.
pub(super) const LONGEST_TRUST: Duration = Duration::from_mins(5);

/// Tells the readings of a service's lists apart: one that was replaced has nothing more to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ReadingId(pub(super) u32);

/// A reading that has ended.
struct Ended {
    failure: Option<ServiceFailure>,
    when: Instant,
}

/// The voices of one profile.
pub(super) struct KnownList<List> {
    /// The profile's own, as they were read last. A failing connection takes none away.
    list: Option<Arc<List>>,
    /// The last reading. None until the first one has ended.
    last: Option<Ended>,
    /// The one that is under way.
    awaited: Option<ReadingId>,
    /// Whether it was told that the sign-in ended, and nobody was seen signed in since.
    is_end_told: bool,
}

impl<List> Default for KnownList<List> {
    fn default() -> Self {
        Self {
            list: None,
            last: None,
            awaited: None,
            is_end_told: false,
        }
    }
}

impl<List: ServiceVoices> KnownList<List> {
    /// The profile's own voices, also while they are read anew.
    pub(super) fn list(&self) -> Option<&Arc<List>> {
        self.list.as_ref()
    }

    fn failure(&self) -> Option<ServiceFailure> {
        self.last.as_ref()?.failure
    }

    /// Whether the service said last that nobody is signed in. Some have voices for a visitor too.
    pub(super) fn is_signed_out(&self) -> bool {
        let is_visitor = self.list.as_ref().is_some_and(|list| list.is_of_visitor());
        is_visitor || self.failure() == Some(ServiceFailure::NotSignedIn)
    }

    /// Whether no other list may stand in for the profile's own.
    pub(super) fn is_known_to_have_none(&self) -> bool {
        self.is_signed_out() || (self.failure().is_some() && self.awaited.is_none())
    }

    /// Whether the last reading failed so recently that the service is left alone.
    pub(super) fn is_resting(&self) -> bool {
        self.failure().is_some() && !self.is_outdated()
    }

    /// Whether the service should be asked for the list.
    pub(super) fn is_due(&self) -> bool {
        self.awaited.is_none() && self.is_outdated()
    }

    fn is_outdated(&self) -> bool {
        let Some(last) = &self.last else {
            return true;
        };
        let good_for = match last.failure {
            None => LONGEST_TRUST,
            Some(ServiceFailure::NotSignedIn) => PAUSE_SIGNED_OUT,
            Some(_) => PAUSE_AFTER_FAILURE,
        };
        last.when.elapsed() >= good_for
    }

    /// The list is being read by `id`, which takes the place of a reading under way.
    pub(super) fn wait_for(&mut self, id: ReadingId) {
        self.awaited = Some(id);
    }

    /// Whether it is `id` that reads the list.
    pub(super) fn is_waiting_for(&self, id: ReadingId) -> bool {
        self.awaited == Some(id)
    }

    /// The awaited reading has ended. None when that leaves all as it was.
    pub(super) fn end_with(
        &mut self,
        result: Result<Arc<List>, ServiceFailure>,
    ) -> Option<VoicesNews> {
        self.awaited = None;
        let was_signed_out = self.is_signed_out();
        self.end(result.as_ref().err().copied());
        match result {
            Ok(list) => {
                let is_new = self.list.as_ref() != Some(&list);
                self.list = Some(list);
                self.is_end_told = false;
                is_new.then_some(VoicesNews::Read)
            }
            Err(ServiceFailure::NotSignedIn) => {
                self.list = None;
                (!was_signed_out).then_some(VoicesNews::SignedOut)
            }
            Err(_) => None,
        }
    }

    /// The site no longer took the sign-in for a text, whether or not there was a list. None when that
    /// was told already: the texts that follow are turned down too.
    pub(super) fn end_sign_in(&mut self) -> Option<VoicesNews> {
        if self.list.take().is_some() {
            self.end(Some(ServiceFailure::NotSignedIn));
        }
        let is_told = mem::replace(&mut self.is_end_told, true);
        (!is_told).then_some(VoicesNews::SignInEnded)
    }

    fn end(&mut self, failure: Option<ServiceFailure>) {
        self.last = Some(Ended {
            failure,
            when: Instant::now(),
        });
    }

    /// As if the last reading had ended `earlier` than it did.
    #[cfg(test)]
    pub(super) fn age(&mut self, earlier: Duration) {
        let last = self.last.as_mut().unwrap();
        last.when = last.when.checked_sub(earlier).unwrap();
    }
}
