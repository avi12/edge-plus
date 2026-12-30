//! The playback devices speech goes to.

use std::ffi::c_void;

use split_core::audio::audio_output::AudioOutput;

use super::{SpeakerHandle, TakeText, caught, copy_wide};
use crate::audio::windows_voice;
use crate::foreign_memory::copy_foreign;

/// Gives `take` the playback device that speech goes to, by the id Edge knows it by.
///
/// # Safety
/// `speaker` must come from [`split_speaker_new`](super::split_speaker_new) and not be freed yet, and `take` must keep to what
/// [`TakeText`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_audio_output(
    speaker: &SpeakerHandle,
    take: TakeText,
    context: *mut c_void,
) {
    caught("finding the audio output", || {
        let list = speaker.outputs.list();
        let id = list.in_use().id();
        // SAFETY: the caller vouches for `take` and its context.
        unsafe { take(context, id.as_ptr(), id.len()) };
    });
}

/// Gives `take` the playback devices there are and the one speech goes to, as a literal of the voice
/// box's script in plain ASCII.
///
/// # Safety
/// As for [`split_audio_output`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_audio_output_list(
    speaker: &SpeakerHandle,
    take: TakeText,
    context: *mut c_void,
) {
    caught("listing the audio outputs", || {
        if let Some(literal) = speaker.outputs.list().to_literal() {
            // SAFETY: the caller vouches for `take` and its context.
            unsafe { take(context, literal.as_ptr(), literal.len()) };
        }
    });
}

/// Has speech go to the playback device `id` names from now on, that of the services at once. Whether
/// it names one and is kept for the next time.
///
/// # Safety
/// `speaker` must come from [`split_speaker_new`](super::split_speaker_new) and not be freed yet, and `id` must be null or hold
/// `id_length` UTF-16 units.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_choose_audio_output(
    speaker: &SpeakerHandle,
    id: *const u16,
    id_length: usize,
) -> bool {
    caught("choosing the audio output", || {
        // SAFETY: the caller vouches for the length.
        let id = unsafe { copy_wide(id, id_length) };
        let output = id.to_str().and_then(AudioOutput::named);
        output.is_some_and(|output| speaker.outputs.choose(output))
    })
    .unwrap_or(false)
}

/// Whether speech goes to the chosen playback device, as it does until this is told, or to Windows'
/// default from now on, that of the services at once. The choice is kept, also one made meanwhile.
#[unsafe(no_mangle)]
pub extern "C" fn split_use_chosen_audio_output(speaker: &SpeakerHandle, is_used: bool) {
    caught("switching the audio output", || {
        speaker.outputs.use_choice(is_used);
    });
}

/// Has what the `ISpVoice` at `voice` says from now on heard from the playback device `id` names.
/// Whether it will.
///
/// # Safety
/// `voice` must be null or an `ISpVoice` that this thread may use, and `id` must hold `id_length`
/// bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_set_windows_voice_output(
    voice: *mut c_void,
    id: *const u8,
    id_length: usize,
) -> bool {
    caught("choosing the output of Windows' voices", || {
        // SAFETY: the caller vouches for the length.
        let id = unsafe { copy_foreign(id, id_length) };
        let output = str::from_utf8(&id).ok().and_then(AudioOutput::named);
        // SAFETY: the caller vouches for the voice.
        output.is_some_and(|output| unsafe { windows_voice::speak_to(voice, &output) }.is_ok())
    })
    .unwrap_or(false)
}
