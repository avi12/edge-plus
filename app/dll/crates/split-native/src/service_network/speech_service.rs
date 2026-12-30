//! A service that has texts said with the user's sign-in at its site.

use std::sync::Arc;

use split_core::online_voices::Service;
use split_core::service_network::edge_network::ServiceNetwork;
use split_core::service_network::failure::ServiceFailure;
use split_core::service_network::speech::{
    ProfileVoice, ServiceVoice, SpeechRequest, fetch_speech,
};
use split_core::speech::backend::SpeechSink;
use split_core::stop::StopToken;

use crate::google::word_segments::IcuSegmenter;
use crate::log;
use crate::voice_lists::AllVoiceLists;

/// Has texts said. They go to the service, in the name of the account that is signed in there, so only
/// a voice the user picked may bring one here.
#[derive(Debug)]
pub struct SpeechService {
    service: Service,
    network: ServiceNetwork,
    voice_lists: Arc<AllVoiceLists>,
}

impl SpeechService {
    /// Asks through `network`. A sign-in the service turns down takes its voices out of `voice_lists`.
    pub const fn new(
        service: Service,
        network: ServiceNetwork,
        voice_lists: Arc<AllVoiceLists>,
    ) -> Self {
        Self {
            service,
            network,
            voice_lists,
        }
    }

    /// Blocks until all of `text` was handed to `sink`; false when it couldn't be.
    pub fn fetch<V: ServiceVoice>(
        &self,
        text: &[u16],
        ProfileVoice { voice, profile }: ProfileVoice<V>,
        sink: &mut dyn SpeechSink,
        stop: &StopToken,
    ) -> bool {
        let request = SpeechRequest { text, voice };
        let network = self.network.of_profile(profile);
        let result = fetch_speech(&network, &request, &IcuSegmenter, sink, stop);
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
