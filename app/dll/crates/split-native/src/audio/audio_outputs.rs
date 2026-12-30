//! The playback devices there are, and which of them the user chose for every voice.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use split_core::audio::audio_output::{AudioOutput, ListedOutput, OUTPUT_FILE_NAME, OutputList};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, STGM_READ,
};
use windows::core::{HSTRING, Result};

use crate::voice_lists::save_whole;

/// The choice, for whoever plays speech, and what there is to choose from. Any thread; asks Windows
/// nothing.
#[derive(Debug)]
pub struct AudioOutputs {
    /// What keeps the choice; empty keeps none.
    folder: PathBuf,
    known: Mutex<Known>,
}

#[derive(Debug)]
struct Known {
    chosen: AudioOutput,
    /// Without it speech goes to Windows' default, whatever is chosen.
    is_choice_used: bool,
    /// Windows' last list; empty until there is one.
    devices: Vec<ListedOutput>,
}

impl Known {
    const fn in_use(&self) -> &AudioOutput {
        if self.is_choice_used {
            &self.chosen
        } else {
            &AudioOutput::WindowsDefault
        }
    }
}

impl AudioOutputs {
    /// With the choice kept in `folder`, which is used until [`Self::use_choice`] says otherwise.
    pub fn kept_in(folder: &Path) -> Self {
        let kept = fs::read_to_string(folder.join(OUTPUT_FILE_NAME)).unwrap_or_default();
        Self {
            folder: folder.to_owned(),
            known: Mutex::new(Known {
                chosen: AudioOutput::from_kept(&kept),
                is_choice_used: true,
                devices: Vec::new(),
            }),
        }
    }

    /// Has `output` used from now on, also by what is playing, unless the choice is not used at all.
    /// Whether that is kept, too.
    pub fn choose(&self, output: AudioOutput) -> bool {
        let kept = output.to_kept();
        self.lock().chosen = output;
        let has_folder = !self.folder.as_os_str().is_empty();
        has_folder
            && kept
                .is_some_and(|text| save_whole(&self.folder.join(OUTPUT_FILE_NAME), &text).is_ok())
    }

    /// Whether speech goes to what is chosen, or to Windows' default, from now on, also what is
    /// playing. The choice stays as it is.
    pub fn use_choice(&self, is_used: bool) {
        self.lock().is_choice_used = is_used;
    }

    /// What was chosen, whether there is such a device now or not; Windows' default while the choice
    /// is not used.
    pub(super) fn chosen(&self) -> AudioOutput {
        self.lock().in_use().clone()
    }

    /// Whether [`Self::chosen`] is `output`.
    pub(super) fn is_chosen(&self, output: &AudioOutput) -> bool {
        self.lock().in_use() == output
    }

    /// The devices there are now, and the one in use.
    pub fn list(&self) -> OutputList {
        let known = self.lock();
        OutputList::new(known.in_use().clone(), known.devices.clone())
    }

    /// Takes Windows' list. Whether it is another one than before.
    pub(super) fn set_devices(&self, devices: Vec<ListedOutput>) -> bool {
        let mut known = self.lock();
        let is_another = known.devices != devices;
        known.devices = devices;
        is_another
    }

    #[cfg(test)]
    pub(super) fn has_devices(&self) -> bool {
        !self.lock().devices.is_empty()
    }

    fn lock(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// This thread has to have joined COM.
pub(super) fn windows_devices() -> Result<IMMDeviceEnumerator> {
    // SAFETY: the class has this interface; COM checks both.
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER) }
}

/// The device `output` stands for: Windows' default in place of one that is gone.
pub(super) fn device_of(devices: &IMMDeviceEnumerator, output: &AudioOutput) -> Result<IMMDevice> {
    if let AudioOutput::Device(id) = output
        // SAFETY: the id ends with a zero and lives until the call returns.
        && let Ok(device) = unsafe { devices.GetDevice(&HSTRING::from(id)) }
        // SAFETY: takes no pointers.
        && unsafe { device.GetState() } == Ok(DEVICE_STATE_ACTIVE)
    {
        return Ok(device);
    }
    // SAFETY: takes no pointers.
    unsafe { devices.GetDefaultAudioEndpoint(eRender, eConsole) }
}

/// Windows' id of the device.
pub(super) fn id_of(device: &IMMDevice) -> Option<String> {
    // SAFETY: takes no pointers.
    let text = unsafe { device.GetId() }.ok()?;
    // SAFETY: Windows gave a text that ends with a zero.
    let id = unsafe { text.to_string() }.ok();
    // SAFETY: the text is ours to free, once, and was copied.
    unsafe { CoTaskMemFree(Some(text.0.cast_const().cast())) };
    id
}

/// Those that can play now, with the names Windows gives them.
pub(super) fn active_devices(devices: &IMMDeviceEnumerator) -> Result<Vec<ListedOutput>> {
    // SAFETY: takes no pointers.
    let active = unsafe { devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) }?;
    // SAFETY: takes no pointers.
    let count = unsafe { active.GetCount() }?;
    let listed = (0..count).filter_map(|i| {
        // SAFETY: takes no pointers.
        let device = unsafe { active.Item(i) }.ok()?;
        Some(ListedOutput {
            id: AudioOutput::named(&id_of(&device)?)?,
            name: name_of(&device).ok()?,
        })
    });
    Ok(listed.collect())
}

/// As Windows' own settings name it: "Speakers (Realtek Audio)".
fn name_of(device: &IMMDevice) -> Result<String> {
    // SAFETY: takes no pointers.
    let properties = unsafe { device.OpenPropertyStore(STGM_READ) }?;
    let key = PKEY_Device_FriendlyName;
    // SAFETY: the key lives until the call returns.
    let name = unsafe { properties.GetValue(&raw const key) }?;
    Ok(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::super::com_apartment::ComApartment;
    use super::*;

    #[test]
    fn a_choice_is_kept_until_the_next_one() {
        let folder = std::env::temp_dir().join("edgeplus-audio-output");
        fs::create_dir_all(&folder).unwrap();
        let _absent = fs::remove_file(folder.join(OUTPUT_FILE_NAME));
        assert_eq!(
            AudioOutputs::kept_in(&folder).chosen(),
            AudioOutput::WindowsDefault
        );
        let headset = AudioOutput::named("{0.0.0.00000000}.{headset}").unwrap();
        for output in [headset, AudioOutput::WindowsDefault] {
            let outputs = AudioOutputs::kept_in(&folder);
            assert!(outputs.choose(output.clone()));
            assert_eq!(outputs.chosen(), output);
            assert_eq!(AudioOutputs::kept_in(&folder).chosen(), output);
        }
        fs::remove_dir_all(folder).unwrap();
        assert!(!AudioOutputs::kept_in(Path::new("")).choose(AudioOutput::WindowsDefault));
    }

    /// A player looks at `is_chosen` on every beat, so what is playing moves over, too.
    #[test]
    fn a_choice_that_is_not_used_gives_way_to_windows_default_and_is_kept() {
        let folder = std::env::temp_dir().join("edgeplus-unused-audio-output");
        fs::create_dir_all(&folder).unwrap();
        let [headset, speakers] = ["{headset}", "{speakers}"].map(|id| ListedOutput {
            id: AudioOutput::named(id).unwrap(),
            name: id.to_owned(),
        });
        let outputs = AudioOutputs::kept_in(&folder);
        outputs.set_devices(vec![headset.clone(), speakers.clone()]);
        assert!(outputs.choose(headset.id.clone()));
        let assert_in_use = |output: &AudioOutput| {
            assert_eq!(outputs.chosen(), *output);
            assert_eq!(outputs.list().in_use(), output);
            for other in [&headset.id, &speakers.id, &AudioOutput::WindowsDefault] {
                assert_eq!(outputs.is_chosen(other), other == output);
            }
        };
        assert_in_use(&headset.id);
        outputs.use_choice(false);
        assert_in_use(&AudioOutput::WindowsDefault);
        assert!(outputs.choose(speakers.id.clone()));
        assert_in_use(&AudioOutput::WindowsDefault);
        assert_eq!(AudioOutputs::kept_in(&folder).chosen(), speakers.id);
        outputs.use_choice(true);
        assert_in_use(&speakers.id);
        fs::remove_dir_all(folder).unwrap();
    }

    /// On a computer without a playback device both pass.
    #[test]
    fn each_device_is_found_by_its_id_and_has_a_name() {
        let _apartment = ComApartment::join();
        let devices = windows_devices().unwrap();
        for listed in active_devices(&devices).unwrap() {
            assert_ne!(listed.name, "");
            let device = device_of(&devices, &listed.id).unwrap();
            assert_eq!(id_of(&device).as_deref(), Some(listed.id.id()));
        }
    }

    #[test]
    fn a_device_that_is_gone_gives_way_to_windows_default() {
        let _apartment = ComApartment::join();
        let devices = windows_devices().unwrap();
        let gone = AudioOutput::named("{0.0.0.00000000}.{gone}").unwrap();
        let used = device_of(&devices, &gone).ok();
        let windows_default = device_of(&devices, &AudioOutput::WindowsDefault).ok();
        assert_eq!(
            used.as_ref().and_then(id_of),
            windows_default.as_ref().and_then(id_of)
        );
    }
}
