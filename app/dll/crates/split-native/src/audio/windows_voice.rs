//! Windows' own voices. Edge has one speech object for all of them, which follows no choice by itself.

use std::ffi::c_void;

use split_core::audio::audio_output::AudioOutput;
use windows::Win32::Foundation::E_POINTER;
use windows::Win32::Media::Speech::{ISpObjectToken, ISpVoice, SpObjectToken};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::{HSTRING, Interface, Result};

/// What Windows' speech puts in front of a device's id.
const DEVICE_TOKENS: &str =
    r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Speech\AudioOutput\TokenEnums\MMAudioOut\";

/// Has what `voice` says from now on heard from `output`.
///
/// # Safety
/// `voice` must be null or an `ISpVoice` that this thread may use.
pub(crate) unsafe fn speak_to(voice: *mut c_void, output: &AudioOutput) -> Result<()> {
    // SAFETY: the caller vouches for it.
    let voice = unsafe { ISpVoice::from_raw_borrowed(&voice) }.ok_or(E_POINTER)?;
    let AudioOutput::Device(id) = output else {
        // SAFETY: no output stands for Windows' default one.
        return unsafe { voice.SetOutput(None, true) };
    };
    // SAFETY: the class has this interface; COM checks both.
    let device: ISpObjectToken =
        unsafe { CoCreateInstance(&SpObjectToken, None, CLSCTX_INPROC_SERVER) }?;
    let name = HSTRING::from(format!("{DEVICE_TOKENS}{id}"));
    // SAFETY: the name ends with a zero and lives until the call returns.
    unsafe { device.SetId(None, &name, false) }?;
    // SAFETY: the voice counts what it is given.
    unsafe { voice.SetOutput(&device, true) }
}

/// They only choose an output, and say nothing.
#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::ptr::null_mut;

    use windows::Win32::Media::Speech::SpVoice;

    use super::super::audio_outputs::{AudioOutputs, device_of, id_of, windows_devices};
    use super::super::com_apartment::ComApartment;
    use super::*;

    #[test]
    fn windows_voices_take_the_device_that_is_windows_default_by_its_id() {
        let _apartment = ComApartment::join();
        let devices = windows_devices().unwrap();
        let outputs = AudioOutputs::kept_in(Path::new(""));
        let Ok(device) = device_of(&devices, &outputs.chosen()) else {
            return;
        };
        let device = AudioOutput::named(&id_of(&device).unwrap()).unwrap();
        // SAFETY: the class has this interface; COM checks both.
        let voice: ISpVoice =
            unsafe { CoCreateInstance(&SpVoice, None, CLSCTX_INPROC_SERVER) }.unwrap();
        for output in [device, AudioOutput::WindowsDefault] {
            // SAFETY: the voice was made on this thread and outlives the call.
            unsafe { speak_to(voice.as_raw(), &output) }.unwrap();
        }
        let gone = AudioOutput::named("{gone}").unwrap();
        // SAFETY: as above.
        assert!(unsafe { speak_to(voice.as_raw(), &gone) }.is_err());
        // SAFETY: null is allowed.
        assert!(unsafe { speak_to(null_mut(), &gone) }.is_err());
    }
}
