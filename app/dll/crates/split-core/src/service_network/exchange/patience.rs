//! How long an answer is waited for.

use std::time::{Duration, Instant};

use crate::service_network::failure::ServiceFailure;
use crate::stop::StopToken;

/// A service that says nothing for so long in the middle won't any more.
const IN_THE_MIDDLE: Duration = Duration::from_secs(5);

/// Until when somebody waits for the answer to a text, or for a list of voices, however many requests
/// it takes.
#[derive(Clone, Debug)]
pub struct Patience<'stop> {
    stop: &'stop StopToken,
    until: Instant,
}

impl<'stop> Patience<'stop> {
    /// The first part of the answer may take `at_first`: the sign-in is looked up, and the speech
    /// made. A `stop` ends the wait at once.
    pub fn new(at_first: Duration, stop: &'stop StopToken) -> Self {
        Self {
            stop,
            until: Instant::now() + at_first,
        }
    }

    /// A part of the answer came, and the next may take its time again.
    pub(crate) fn renew(&mut self) {
        self.until = Instant::now() + IN_THE_MIDDLE;
    }

    /// The same, but until `moment` at the latest.
    pub(crate) fn ending_by(&self, moment: Instant) -> Self {
        Self {
            stop: self.stop,
            until: self.until.min(moment),
        }
    }

    /// # Errors
    /// When a stop was asked for: nothing may be sent for it any more.
    pub(crate) fn check_wanted(&self) -> Result<(), ServiceFailure> {
        if self.stop.is_stopped() {
            return Err(ServiceFailure::Stopped);
        }
        Ok(())
    }

    pub(super) const fn stop(&self) -> &'stop StopToken {
        self.stop
    }

    /// How much there is still.
    pub(crate) fn left(&self) -> Duration {
        self.until.saturating_duration_since(Instant::now())
    }
}
