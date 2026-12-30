//! Texts: said, stopped, paused and prepared.

use split_core::online_voices::OnlineVoice;
use split_core::speech::utterance::{PlaybackSettings, Utterance, UtteranceId, UtteranceView};

use super::{SpeakerHandle, caught, service_numbered};
use crate::foreign_memory::copy_foreign;
use crate::log;

/// Replaces what is being said. False when the service can have no such voice: then nothing changes
/// and no report comes.
///
/// # Safety
/// `speaker` must come from [`split_speaker_new`](super::split_speaker_new) and not be freed yet, and `utterance` must hold a
/// text of its length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_speak(
    speaker: &SpeakerHandle,
    utterance: &UtteranceView,
) -> bool {
    let is_taken = caught("speaking", || {
        let Some(voice) = voice_of(utterance) else {
            log::write(format_args!("[voices] there is no such voice"));
            return false;
        };
        speaker.speaker.speak(Utterance {
            id: UtteranceId(utterance.utterance),
            // SAFETY: the caller vouches for the text and its length.
            text: unsafe { copy_foreign(utterance.text, utterance.text_length) },
            voice,
            settings: PlaybackSettings {
                rate: utterance.rate,
                volume: utterance.volume,
            },
        });
        true
    });
    is_taken.unwrap_or(false)
}

/// Fetches the start of a text that will be spoken later. Only its text and voice count.
///
/// # Safety
/// As for [`split_speaker_speak`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_preload(speaker: &SpeakerHandle, utterance: &UtteranceView) {
    caught("preloading", || {
        if let Some(voice) = voice_of(utterance) {
            // SAFETY: the caller vouches for the text and its length.
            let text = unsafe { copy_foreign(utterance.text, utterance.text_length) };
            speaker.speaker.preload(text, voice);
        }
    });
}

/// After it returns, no report about what was being said comes any more.
///
/// # Safety
/// `speaker` must come from [`split_speaker_new`](super::split_speaker_new) and not be freed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_stop(speaker: &SpeakerHandle) {
    caught("stopping", || speaker.speaker.stop());
}

/// Silences what is being said and keeps the place.
///
/// # Safety
/// As for [`split_speaker_stop`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_pause(speaker: &SpeakerHandle) {
    caught("pausing", || speaker.speaker.pause());
}

/// Goes on from where it was paused.
///
/// # Safety
/// As for [`split_speaker_stop`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_resume(speaker: &SpeakerHandle) {
    caught("resuming", || speaker.speaker.resume());
}

pub(super) fn voice_of(utterance: &UtteranceView) -> Option<OnlineVoice> {
    let service = service_numbered(utterance.service)?;
    // SAFETY: C++ vouched for the text and its length when it made the view.
    let id = unsafe { copy_foreign(utterance.voice, utterance.voice_length) };
    OnlineVoice::named(service, str::from_utf8(&id).ok()?, utterance.profile)
}
