//! Read Aloud's voice box: the voice last picked in it, and how high it is.

use std::ffi::c_void;

use split_core::voice_providers::box_layout::{BoxLayout, ToldLayout, VoiceBoxLists};

use super::{TakeText, caught, copy_path, copy_wide, service_numbered};
use crate::foreign_memory::copy_foreign;
use crate::voice_choice;

/// Gives `take` the voice last picked, as kept in `folder`, as a literal of the reader's script;
/// nothing is given when none was picked.
///
/// # Safety
/// `folder` must be null or hold `folder_length` UTF-16 units, and `take` must keep to what
/// [`TakeText`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_kept_voice(
    folder: *const u16,
    folder_length: usize,
    take: TakeText,
    context: *mut c_void,
) {
    caught("reading the picked voice", || {
        // SAFETY: the caller vouches for the folder's length.
        let folder = unsafe { copy_path(folder, folder_length) };
        let Some(literal) = voice_choice::kept_in(&folder).and_then(|kept| kept.to_literal())
        else {
            return;
        };
        // SAFETY: the caller vouches for `take` and its context.
        unsafe { take(context, literal.as_ptr(), literal.len()) };
    });
}

/// How much higher than Edge makes it a voice box is likely to be, before its script tells: by the
/// voice last picked, as kept in `folder`, the services whose voices are `offered`, by their
/// numbers, and the `lists` that stand there with or without a service.
///
/// # Safety
/// `folder` must be null or hold `folder_length` UTF-16 units, and `offered` be null or hold
/// `offered_count` numbers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_likely_voice_box_growth(
    folder: *const u16,
    folder_length: usize,
    offered: *const i32,
    offered_count: usize,
    lists: VoiceBoxLists,
) -> i32 {
    caught("guessing the height of a voice box", || {
        // SAFETY: the caller vouches for the folder's length.
        let folder = unsafe { copy_path(folder, folder_length) };
        // SAFETY: the caller vouches for the count.
        let offered = unsafe { copy_foreign(offered, offered_count) };
        let offered: Vec<_> = offered.into_iter().filter_map(service_numbered).collect();
        let kept = voice_choice::kept_in(&folder).and_then(|kept| kept.voice.service());
        BoxLayout::likely(kept, &offered, lists).growth()
    })
    .unwrap_or_default()
}

/// How much higher than Edge makes it a voice box is, as its script `told`. `take` is given the
/// box's name; nothing when it tells of no box.
///
/// # Safety
/// `told` must be null or hold `told_length` bytes, and `take` must keep to what [`TakeText`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_told_voice_box_growth(
    told: *const u8,
    told_length: usize,
    take: TakeText,
    context: *mut c_void,
) -> i32 {
    caught("reading the height of a voice box", || {
        // SAFETY: the caller vouches for the length.
        let told = unsafe { copy_foreign(told, told_length) };
        let Some(told) = str::from_utf8(&told).ok().and_then(ToldLayout::from_text) else {
            return 0;
        };
        // SAFETY: the caller vouches for `take` and its context.
        unsafe { take(context, told.box_name.as_ptr(), told.box_name.len()) };
        told.layout.growth()
    })
    .unwrap_or_default()
}

/// Keeps in `folder` the pick that a reader's script told. Whether it was one and is kept.
///
/// # Safety
/// `folder` and `told` must each be null or hold as many UTF-16 units as their length says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_keep_voice(
    folder: *const u16,
    folder_length: usize,
    told: *const u16,
    told_length: usize,
) -> bool {
    caught("keeping the picked voice", || {
        // SAFETY: the caller vouches for both lengths.
        let folder = unsafe { copy_path(folder, folder_length) };
        // SAFETY: as above.
        let told = unsafe { copy_wide(told, told_length) };
        told.to_str()
            .is_some_and(|told| voice_choice::keep_in(&folder, told))
    })
    .unwrap_or(false)
}
