//! A service that has texts said through a page of its site.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use split_core::online_voices::Service;
use split_core::service_page::failure::ServiceFailure;
use split_core::service_page::messages::RequestId;
use split_core::service_page::page::ServicePages;
use split_core::service_page::speech::{PageVoice, ProfileVoice, SpeechRequest, fetch_speech};
use split_core::speech::backend::SpeechSink;
use split_core::stop::StopToken;

use crate::google::word_segments::IcuSegmenter;
use crate::log;
use crate::voice_lists::AllVoiceLists;

/// Has texts said. They go to the service, through a page the user is signed in to, so only a voice
/// the user picked may bring one here.
#[derive(Debug)]
pub struct SpeechService<Pages: ServicePages> {
    service: Service,
    pages: Pages,
    voice_lists: Arc<AllVoiceLists<Pages>>,
    last_request: AtomicU32,
}

impl<Pages: ServicePages> SpeechService<Pages> {
    /// Asks through `pages`, which are of the service's site. A sign-in it turns down takes the
    /// service's voices out of `voice_lists`.
    pub const fn new(
        service: Service,
        pages: Pages,
        voice_lists: Arc<AllVoiceLists<Pages>>,
    ) -> Self {
        Self {
            service,
            pages,
            voice_lists,
            last_request: AtomicU32::new(0),
        }
    }

    /// Blocks until all of `text` was handed to `sink`; false when it couldn't be.
    pub fn fetch<V: PageVoice>(
        &self,
        text: &[u16],
        ProfileVoice { voice, profile }: ProfileVoice<V>,
        sink: &mut dyn SpeechSink,
        stop: &StopToken,
    ) -> bool {
        let request = SpeechRequest {
            id: RequestId(self.last_request.fetch_add(1, Ordering::Relaxed)),
            text,
            voice,
        };
        let page = self.pages.page_of(profile);
        let result = fetch_speech(&page, &request, &IcuSegmenter, sink, stop);
        if let Err(failure) = result {
            log_failure(self.service, "speech", failure);
            if failure == ServiceFailure::NotSignedIn {
                self.voice_lists.sign_in_ended(self.service, profile);
            }
        }
        result.is_ok()
    }
}

/// `wanted` is what the service was asked for.
pub(crate) fn log_failure(service: Service, wanted: &str, failure: ServiceFailure) {
    if failure != ServiceFailure::Stopped {
        let name = service.name();
        log::write(format_args!("[voices] {name}'s {wanted}: {failure}"));
    }
}
