//! Has a text said by a service, through a page of its site.

use super::asking::ask;
use super::failure::ServiceFailure;
use super::messages::{ArrivedSound, PageRequest, PageScript, RequestId};
use super::page::ServicePage;
use super::script_request::ProfileId;
use crate::google::words::WordSegmenter;
use crate::speech::backend::SpeechSink;
use crate::speech::voice::Voice;
use crate::stop::StopToken;

/// A voice whose service speaks through a page of its site.
pub trait PageVoice: Voice {
    /// How the service is asked.
    const SCRIPT: &'static PageScript;
    /// What becomes of the pieces of sound that arrive.
    type Framing: SoundFraming;

    /// The id a request names; none leaves the voice to the service.
    fn requested_id(self) -> Option<String>;
}

/// Makes of the pieces the page passes on what the player's decoder reads.
pub trait SoundFraming: Default {
    /// Why a text that "was said" with no sound in it was not.
    const FAILURE_WITHOUT_SOUND: ServiceFailure;

    /// Takes the piece that follows those before, and adds to `ready` what can be played.
    ///
    /// # Errors
    /// When it is no sound the player can take.
    fn take(&mut self, piece: &[u8], ready: &mut Vec<u8>) -> Result<(), ServiceFailure>;
}

/// A voice, and who is reading: the service speaks to a signed-in profile only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProfileVoice<V> {
    /// Which voice.
    pub voice: V,
    /// Whose sign-in is used.
    pub profile: ProfileId,
}

/// A text to ask for.
#[derive(Clone, Copy, Debug)]
pub struct SpeechRequest<'text, V> {
    /// A new one each time.
    pub id: RequestId,
    /// In UTF-16, no longer than the voice's [`longest_request`](Voice::longest_request).
    pub text: &'text [u16],
    /// Whose voice says it.
    pub voice: V,
}

impl<V: PageVoice> SpeechRequest<'_, V> {
    pub(crate) fn page_request(&self) -> PageRequest {
        PageRequest::for_speech(V::SCRIPT, self.id, self.voice.requested_id(), self.text)
    }
}

/// Blocks until all of the request's speech was handed to `sink`.
///
/// # Errors
/// When it wasn't. What had arrived was handed over still.
pub fn fetch_speech<V: PageVoice>(
    page: &impl ServicePage,
    request: &SpeechRequest<'_, V>,
    segmenter: &dyn WordSegmenter,
    sink: &mut dyn SpeechSink,
    stop: &StopToken,
) -> Result<(), ServiceFailure> {
    sink.add_untimed_words(&segmenter.list_words(request.text));
    let mut framing = V::Framing::default();
    let mut ready = Vec::new();
    let mut is_heard = false;
    ask(page, request.page_request(), stop, |news: ArrivedSound| {
        for piece in &news.sound {
            framing.take(&piece.0, &mut ready)?;
        }
        if !ready.is_empty() {
            sink.add_audio(&ready);
            ready.clear();
            is_heard = true;
        }
        Ok(())
    })?;
    // Another voice has to read a text that came without a sound.
    if is_heard {
        Ok(())
    } else {
        Err(V::Framing::FAILURE_WITHOUT_SOUND)
    }
}
