//! The page of a service's site that asks the service.

use crate::service_page::script_request::ProfileId;
use crate::stop::StopToken;

/// Why a script gave no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptFailure {
    /// There is no page of the site, and none can be opened.
    NoPage,
    /// The page went away, or the script failed in it.
    NoAnswer,
    /// The stop was asked for first.
    Stopped,
}

/// Runs scripts in a page of a [`Site`](super::script_request::Site), in a world of their own: one that has the page's
/// origin but shares no variable with it. All scripts run in the same page and world, in order.
///
/// Edge hands back what a script gives at once and does not wait for a promise.
pub trait ServicePage: Send + Sync + 'static {
    /// Blocks until the page gave the string that `script` is worth, or `stop`. It finds a page or
    /// opens one first, and waits until it is loaded.
    ///
    /// # Errors
    /// When there is no answer to be had.
    fn run_script(&self, script: &str, stop: &StopToken) -> Result<String, ScriptFailure>;

    /// Has the page run `script` when it can and returns at once: the one who asks may be the one
    /// Edge's own thread is waiting for. Opens no page.
    fn post_script(&self, script: &str);
}

/// Every profile's page, of one site.
pub trait ServicePages: Send + Sync + 'static {
    /// One of them.
    type Page: ServicePage;

    /// The page of `profile`, found or opened with the first script it has to run.
    fn page_of(&self, profile: ProfileId) -> Self::Page;
}
