//! Asks a service through a page of its site, whichever service it is.

use std::time::{Duration, Instant, SystemTime};

use serde::de::DeserializeOwned;

use super::failure::ServiceFailure;
use super::messages::{PageNews, PageRequest};
use super::page::ServicePage;
use crate::stop::StopToken;

/// How often the page is asked for what arrived. Only while something is being fetched.
const DRAIN_INTERVAL: Duration = Duration::from_millis(50);
/// A service that says nothing for so long in the middle won't any more.
const PATIENCE: Duration = Duration::from_secs(5);

/// Blocks until the page has all of the answer. `take_content` is given it as it arrives.
///
/// # Errors
/// When it didn't come whole, or `take_content` found it unfit.
pub(crate) fn ask<Content>(
    page: &impl ServicePage,
    request: PageRequest,
    stop: &StopToken,
    mut take_content: impl FnMut(Content) -> Result<(), ServiceFailure>,
) -> Result<(), ServiceFailure>
where
    Content: DeserializeOwned + Default + PartialEq,
{
    let script = request.start_script().ok_or(ServiceFailure::Unreadable)?;
    let mut patience = request.patience_at_first();
    let mut answer = ArrivingAnswer {
        page,
        request,
        stop,
        is_over: false,
    };
    page.run_script(&script, stop)?;
    loop {
        let news = answer.wait_for_news(patience)?;
        patience = PATIENCE;
        answer.is_over = news.outcome.is_some();
        take_content(news.content)?;
        if let Some(outcome) = news.outcome {
            return outcome.result();
        }
        if stop.wait(DRAIN_INTERVAL) {
            return Err(ServiceFailure::Stopped);
        }
    }
}

/// What the page was asked for. However it is left, the page doesn't go on with it.
struct ArrivingAnswer<'request, P: ServicePage> {
    page: &'request P,
    request: PageRequest,
    stop: &'request StopToken,
    is_over: bool,
}

impl<P: ServicePage> ArrivingAnswer<'_, P> {
    /// Blocks until something arrived. This is the one place that knows how it gets here: a script
    /// can't wait for it, so the page is asked again and again.
    fn wait_for_news<Content>(
        &self,
        patience: Duration,
    ) -> Result<PageNews<Content>, ServiceFailure>
    where
        Content: DeserializeOwned + Default + PartialEq,
    {
        let begun = Instant::now();
        while begun.elapsed() < patience {
            let script = self.request.drain_script(SystemTime::now());
            let answer = self.page.run_script(&script, self.stop)?;
            // The page was loaded again, or another request took its place.
            if answer.is_empty() {
                return Err(ServiceFailure::Closed);
            }
            let news = PageNews::read(&answer).ok_or(ServiceFailure::Unreadable)?;
            if !news.is_empty() {
                return Ok(news);
            }
            if self.stop.wait(DRAIN_INTERVAL) {
                return Err(ServiceFailure::Stopped);
            }
        }
        Err(ServiceFailure::Silent)
    }
}

impl<P: ServicePage> Drop for ArrivingAnswer<'_, P> {
    fn drop(&mut self) {
        if !self.is_over {
            self.page.post_script(&self.request.stop_script());
        }
    }
}
