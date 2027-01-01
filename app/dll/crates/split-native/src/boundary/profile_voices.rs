//! The voices there are: those of each service, and what is said of Edge's own.

use std::ffi::c_void;
use std::slice;

use split_core::google::account_number::AccountNumber;
use split_core::service_network::site::ProfileId;
use split_core::voice_lists::language_code::LanguageCode;

use super::{SpeakerHandle, TakeText, caught, copy_path, copy_wide, service_numbered};
use crate::voice_lists;

/// Has the voices of `profile` read from the service with the number `service`, unless they are known
/// or being read. Returns at once; the voices listener is told when they are there. Only when the
/// user switched the service on.
///
/// # Safety
/// `speaker` must come from [`split_speaker_new`](super::split_speaker_new) and not be freed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_read_voices(
    speaker: &SpeakerHandle,
    service: i32,
    profile: ProfileId,
) {
    caught("reading voices", || {
        if let Some(service) = service_numbered(service) {
            speaker.voice_lists.read(service, profile);
        }
    });
}

/// Has the voices of `profile` read once more from the service with the number `service`, which lists
/// them by language, those for `language` with them. Nothing happens for a language it was asked for
/// before, or for what is none. Otherwise as [`split_speaker_read_voices`].
///
/// # Safety
/// As for [`split_speaker_read_voices`], and `language` must be null or hold `language_length`
/// UTF-16 units.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_read_voices_in(
    speaker: &SpeakerHandle,
    service: i32,
    profile: ProfileId,
    language: *const u16,
    language_length: usize,
) {
    caught("reading voices for a language", || {
        // SAFETY: the caller vouches for the length.
        let language = unsafe { copy_wide(language, language_length) };
        let language = language.to_str().and_then(LanguageCode::of_tag);
        if let (Some(service), Some(language)) = (service_numbered(service), language) {
            speaker.voice_lists.read_in(service, profile, language);
        }
    });
}

/// Forgets every service's voices of `profile`, which is going away, and who is signed in there.
///
/// # Safety
/// As for [`split_speaker_read_voices`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_forget_voices(speaker: &SpeakerHandle, profile: ProfileId) {
    caught("forgetting voices", || {
        speaker.voice_lists.forget(profile);
        speaker.network.forget(profile);
    });
}

/// Whether the service said that nobody is signed in to it in `profile`.
///
/// # Safety
/// As for [`split_speaker_read_voices`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_is_signed_out(
    speaker: &SpeakerHandle,
    service: i32,
    profile: ProfileId,
) -> bool {
    caught("telling whether nobody is signed in", || {
        service_numbered(service)
            .is_some_and(|service| speaker.voice_lists.is_signed_out(service, profile))
    })
    .unwrap_or(false)
}

/// Has the service with the number `service` asked who is signed in to it in `profile`, unless it said so
/// a moment ago. Returns at once; the voices listener is told when that is known or somebody else. Only
/// when the user switched the service on.
///
/// # Safety
/// As for [`split_speaker_read_voices`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_read_account(
    speaker: &SpeakerHandle,
    service: i32,
    profile: ProfileId,
) {
    caught("reading an account", || {
        if let Some(service) = service_numbered(service) {
            speaker.voice_lists.read_identity(service, profile);
        }
    });
}

/// Tells that `profile` has a page at `address` open. One of Gemini names which of the Google accounts
/// that are signed in the user switched to, which is asked for from now on. Any other is passed over.
///
/// # Safety
/// As for [`split_speaker_read_voices`], and `address` must be null or hold `address_length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_see_page(
    speaker: &SpeakerHandle,
    profile: ProfileId,
    address: *const u8,
    address_length: usize,
) {
    caught("seeing a page", || {
        if address.is_null() {
            return;
        }
        // SAFETY: the caller vouches for the length, and it isn't null.
        let address = unsafe { slice::from_raw_parts(address, address_length) };
        let account = str::from_utf8(address)
            .ok()
            .and_then(AccountNumber::of_page);
        if let Some(account) = account {
            let network = speaker.network.of_profile(profile);
            network.use_google_account(account);
        }
    });
}

/// Gives `take` who is signed in to the services in `profile`, by the services' names, as an object
/// literal of a script in plain ASCII. It is for the user's own eyes: it must not be logged or kept.
///
/// # Safety
/// As for [`split_speaker_read_voices`], and `take` must keep to what [`TakeText`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_signed_in_accounts(
    speaker: &SpeakerHandle,
    profile: ProfileId,
    take: TakeText,
    context: *mut c_void,
) {
    caught("listing accounts", || {
        let literal = speaker.voice_lists.accounts_of(profile);
        // SAFETY: the caller vouches for `take` and its context.
        unsafe { take(context, literal.as_ptr(), literal.len()) };
    });
}

/// Ends what is being read from the service and forgets its lists, and who is signed in there. The file
/// that keeps the last list stays until [`split_remove_voices`]. Not from the voices listener.
///
/// # Safety
/// As for [`split_speaker_read_voices`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_end_voices(speaker: &SpeakerHandle, service: i32) {
    caught("ending voices", || {
        if let Some(service) = service_numbered(service) {
            speaker.voice_lists.end(service);
            speaker.network.forget_all(service);
        }
    });
}

/// Gives `take` the entries of the service's voices for `profile`, as the array of a JavaScript
/// table in plain ASCII: an empty one as long as none is known.
///
/// # Safety
/// As for [`split_speaker_read_voices`], and `take` must keep to what [`TakeText`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_voice_table(
    speaker: &SpeakerHandle,
    service: i32,
    profile: ProfileId,
    take: TakeText,
    context: *mut c_void,
) {
    caught("listing voices", || {
        let Some(service) = service_numbered(service) else {
            return;
        };
        let table = speaker.voice_lists.table_of(service, profile);
        // SAFETY: the caller vouches for `take` and its context.
        unsafe { take(context, table.as_ptr(), table.len()) };
    });
}

/// Has Microsoft's servers asked what they say of the voices in Edge's own list, unless that is known
/// or being read. Returns at once; the listener for it is told when there is more. Only when the user
/// switched a service on: without one the voice box is Edge's own.
///
/// # Safety
/// `speaker` must come from [`split_speaker_new`](super::split_speaker_new) and not be freed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_read_edge_voices(speaker: &SpeakerHandle) {
    caught("reading Edge's voices", || speaker.edge_voices.read());
}

/// Gives `take` what is known of the voices in Edge's own list, by their names there, as an object
/// literal of a script in plain ASCII.
///
/// # Safety
/// As for [`split_speaker_read_edge_voices`], and `take` must keep to what [`TakeText`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_edge_voice_details(
    speaker: &SpeakerHandle,
    take: TakeText,
    context: *mut c_void,
) {
    caught("describing Edge's voices", || {
        let literal = speaker.edge_voices.literal();
        // SAFETY: the caller vouches for `take` and its context.
        unsafe { take(context, literal.as_ptr(), literal.len()) };
    });
}

/// Deletes the last list of the service's voices from `folder`. A speaker that may still write it has
/// to be through with [`split_speaker_end_voices`] first.
///
/// # Safety
/// `folder` must be null or hold `folder_length` UTF-16 units.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_remove_voices(
    folder: *const u16,
    folder_length: usize,
    service: i32,
) {
    caught("deleting voices", || {
        // SAFETY: the caller vouches for the folder's length.
        let folder = unsafe { copy_path(folder, folder_length) };
        if let Some(service) = service_numbered(service) {
            voice_lists::remove_kept(&folder, service);
        }
    });
}
