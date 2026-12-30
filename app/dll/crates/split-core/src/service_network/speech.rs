//! Has a text said by a service that speaks to signed-in users of its site.

use std::time::Duration;

use super::edge_network::ProfileNetwork;
use super::exchange::patience::Patience;
use super::failure::ServiceFailure;
use super::site::ProfileId;
use crate::google::words::WordSegmenter;
use crate::speech::backend::SpeechSink;
use crate::speech::voice::Voice;
use crate::stop::StopToken;

/// Takes the pieces of sound as they arrive: a packet, or a part of a file cut anywhere.
pub type TakeSound<'sound> = dyn FnMut(&[u8]) -> Result<(), ServiceFailure> + 'sound;

/// A voice whose service speaks to signed-in users of its site.
pub trait ServiceVoice: Voice {
    /// The first sound takes the sign-in to be looked up and the speech to be made.
    const PATIENCE_AT_FIRST: Duration;
    /// What becomes of the pieces of sound that arrive.
    type Framing: SoundFraming;

    /// Blocks until the service said all of `text`, whose sound goes to `take`.
    ///
    /// # Errors
    /// When it didn't, or `take` found the sound unfit.
    fn say(
        self,
        text: &str,
        network: &ProfileNetwork,
        patience: Patience<'_>,
        take: &mut TakeSound<'_>,
    ) -> Result<(), ServiceFailure>;
}

/// Makes of the pieces that arrive what the player's decoder reads.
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
    /// In UTF-16, no longer than the voice's [`longest_request`](Voice::longest_request).
    pub text: &'text [u16],
    /// Whose voice says it.
    pub voice: V,
}

/// Blocks until all of the request's speech was handed to `sink`.
///
/// # Errors
/// When it wasn't. What had arrived was handed over still.
pub fn fetch_speech<V: ServiceVoice>(
    network: &ProfileNetwork,
    request: &SpeechRequest<'_, V>,
    segmenter: &dyn WordSegmenter,
    sink: &mut dyn SpeechSink,
    stop: &StopToken,
) -> Result<(), ServiceFailure> {
    sink.add_untimed_words(&segmenter.list_words(request.text));
    let text = String::from_utf16_lossy(request.text);
    let mut framing = V::Framing::default();
    let mut ready = Vec::new();
    let mut is_heard = false;
    let mut take = |piece: &[u8]| {
        framing.take(piece, &mut ready)?;
        if !ready.is_empty() {
            sink.add_audio(&ready);
            ready.clear();
            is_heard = true;
        }
        Ok(())
    };
    let patience = Patience::new(V::PATIENCE_AT_FIRST, stop);
    request.voice.say(&text, network, patience, &mut take)?;
    // Another voice has to read a text that came without a sound.
    if is_heard {
        Ok(())
    } else {
        Err(V::Framing::FAILURE_WITHOUT_SOUND)
    }
}
