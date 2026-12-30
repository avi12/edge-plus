//! Sets the voice of the account, as the site's own voice settings do. The service reads every text in
//! that voice: it heeds none in the address of a text (heard), and the site names none.

use std::time::{Duration, Instant};

use super::account::{ChatgptAccount, failure_of};
use super::voices::ChatgptVoiceId;
use crate::service_network::boundary::HttpMethod;
use crate::service_network::edge_network::ProfileNetwork;
use crate::service_network::exchange::patience::Patience;
use crate::service_network::exchange::request::HttpRequest;
use crate::service_network::exchange::response::Load;
use crate::service_network::failure::ServiceFailure;
use crate::service_network::site::Site;

const SETTING_PATH: &str = "/backend-api/settings/account_user_setting";
const ACCOUNT_HEADER: &str = "ChatGPT-Account-ID";
/// It says little more than that it was done.
const MOST_BYTES: usize = 1024 * 1024;
const LONGEST_CHANGE: Duration = Duration::from_secs(5);

/// A change that was sent. It is let go to its end whatever becomes of the text it was sent for: one
/// that is given up could still reach the service after the next one.
pub(super) struct VoiceChange {
    voice: ChatgptVoiceId,
    sent_at: Instant,
    load: Load,
}

impl ChatgptAccount {
    /// Blocks until texts are read in `voice`. Another change that is under way ends first, and nothing
    /// is changed when `voice` is set already.
    ///
    /// # Errors
    /// When it can't be set: a text is never read in another voice than was picked.
    pub(super) fn set_voice(
        &self,
        voice: ChatgptVoiceId,
        network: &ProfileNetwork,
        patience: &Patience<'_>,
    ) -> Result<(), ServiceFailure> {
        // Whatever became of it, the next one can go out.
        let _earlier = self.finish_change(patience)?;
        if self.state().voice == Some(voice) {
            return Ok(());
        }
        let request = HttpRequest::new(
            Site::Chatgpt,
            HttpMethod::Patch,
            SETTING_PATH,
            &[("feature", "voice_name"), ("value", voice.as_str())],
            MOST_BYTES,
        );
        // In a statement of its own, so that the lock is free again for the next one.
        let account_id = self.state().id().map(str::to_owned);
        let request = self.authorize(match &account_id {
            Some(id) => request.with_header((ACCOUNT_HEADER, id)),
            None => request,
        })?;
        self.state().voice = None;
        let change = VoiceChange {
            voice,
            sent_at: Instant::now(),
            load: network.send(&request, patience)?,
        };
        self.state().change = Some(change);
        self.finish_change(patience)?
    }

    /// Blocks until texts are read in the voice the account has: a change that is under way ends first,
    /// and none is sent.
    ///
    /// # Errors
    /// When nobody waits any more.
    pub(super) fn leave_voice(&self, patience: &Patience<'_>) -> Result<(), ServiceFailure> {
        // Whatever became of it, the account has a voice.
        let _earlier = self.finish_change(patience)?;
        Ok(())
    }

    /// Blocks until the change that was sent last is done, and gives what became of it.
    ///
    /// # Errors
    /// When nobody waits any more. It goes on by itself then.
    fn finish_change(
        &self,
        patience: &Patience<'_>,
    ) -> Result<Result<(), ServiceFailure>, ServiceFailure> {
        // Taken out in a statement of its own, so that the lock isn't held during the wait.
        let change = self.state().change.take();
        let Some(mut change) = change else {
            return Ok(Ok(()));
        };
        let last_moment = change.sent_at + LONGEST_CHANGE;
        let head = change.load.wait_for_head(&patience.ending_by(last_moment));
        let has_time_left = Instant::now() < last_moment;
        let is_left_alone = match head {
            Err(ServiceFailure::Stopped) => true,
            Err(ServiceFailure::Silent) => has_time_left,
            _ => false,
        };
        let result = head.and_then(|head| head.check(failure_of));
        let mut state = self.state();
        if is_left_alone {
            state.change = Some(change);
            return result.map(Ok);
        }
        // With another sign-in the user may have picked another voice since.
        let is_of_this_sign_in = state
            .signed_in_since()
            .is_some_and(|since| since <= change.sent_at);
        if result.is_ok() && is_of_this_sign_in {
            state.voice = Some(change.voice);
        }
        Ok(result)
    }
}
