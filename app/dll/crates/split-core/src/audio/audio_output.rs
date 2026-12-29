//! Which playback device speech goes to, as the "Audio output" list in Read Aloud's voice box offers
//! it, and as it is kept and told to Edge.

use serde::{Deserialize, Serialize};

use crate::voice_lists::ascii_json;

/// The file of Edge+'s data folder that keeps the choice.
pub const OUTPUT_FILE_NAME: &str = "audio-output.json";

/// What Edge calls the device that is Windows' default, whichever that is at the time.
const WINDOWS_DEFAULT_ID: &str = "default";
const WINDOWS_DEFAULT_NAME: &str = "Windows default";

/// Windows' ids have some 55 characters.
const LONGEST_ID: usize = 256;

/// Where speech goes. In a script, in the file and to Edge it is its id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum AudioOutput {
    /// To Windows' default device, also when that becomes another one.
    #[default]
    WindowsDefault,
    /// To the device Windows has under this id.
    Device(String),
}

impl AudioOutput {
    /// The one `id` names. None when no device can have it.
    pub fn named(id: &str) -> Option<Self> {
        let can_be_id = !id.is_empty() && id.len() <= LONGEST_ID;
        can_be_id.then(|| id.to_owned().into())
    }

    /// The choice kept as `text`; Windows' default when it is none.
    pub fn from_kept(text: &str) -> Self {
        let kept: Option<String> = serde_json::from_str(text).ok();
        kept.and_then(|id| Self::named(&id)).unwrap_or_default()
    }

    /// What [`Self::from_kept`] reads.
    pub fn to_kept(&self) -> Option<String> {
        ascii_json(self)
    }

    /// The id Edge knows it by.
    pub fn id(&self) -> &str {
        match self {
            Self::WindowsDefault => WINDOWS_DEFAULT_ID,
            Self::Device(id) => id,
        }
    }
}

impl From<String> for AudioOutput {
    fn from(id: String) -> Self {
        if id == WINDOWS_DEFAULT_ID {
            Self::WindowsDefault
        } else {
            Self::Device(id)
        }
    }
}

impl From<AudioOutput> for String {
    fn from(output: AudioOutput) -> Self {
        output.id().to_owned()
    }
}

/// An output with what the list calls it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ListedOutput {
    /// What it is.
    pub id: AudioOutput,
    /// As Windows calls it.
    pub name: String,
}

/// What the list shows.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputList {
    in_use: AudioOutput,
    outputs: Vec<ListedOutput>,
}

impl OutputList {
    /// Windows' default and then `devices`, those there are now. `chosen` is shown when it is one of
    /// them, for a device that is unplugged gets no speech.
    pub fn new(chosen: AudioOutput, devices: Vec<ListedOutput>) -> Self {
        let windows_default = ListedOutput {
            id: AudioOutput::WindowsDefault,
            name: WINDOWS_DEFAULT_NAME.to_owned(),
        };
        let outputs: Vec<ListedOutput> = [windows_default].into_iter().chain(devices).collect();
        let is_there = outputs.iter().any(|output| output.id == chosen);
        Self {
            in_use: if is_there {
                chosen
            } else {
                AudioOutput::WindowsDefault
            },
            outputs,
        }
    }

    /// Where speech goes now.
    pub const fn in_use(&self) -> &AudioOutput {
        &self.in_use
    }

    /// The list as a literal of a script, in plain ASCII.
    pub fn to_literal(&self) -> Option<String> {
        ascii_json(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADSET: &str = "{0.0.0.00000000}.{3758c0b7-82eb-4de0-a283-39a9c5449b45}";

    fn headset() -> AudioOutput {
        AudioOutput::named(HEADSET).unwrap()
    }

    #[test]
    fn a_choice_is_read_again_as_it_was_kept() {
        for output in [AudioOutput::WindowsDefault, headset()] {
            let kept = output.to_kept().unwrap();
            assert_eq!(AudioOutput::from_kept(&kept), output);
        }
        assert_eq!(headset().to_kept().unwrap(), format!("\"{HEADSET}\""));
    }

    #[test]
    fn what_names_no_device_is_windows_default() {
        let endless = format!("\"{}\"", "a".repeat(LONGEST_ID + 1));
        for text in ["", "null", "\"\"", "{}", "\"default\"", &endless] {
            assert_eq!(
                AudioOutput::from_kept(text),
                AudioOutput::WindowsDefault,
                "{text}"
            );
        }
        assert_eq!(AudioOutput::named(""), None);
    }

    #[test]
    fn a_device_that_is_gone_is_not_shown_as_the_one_in_use() {
        let devices = vec![ListedOutput {
            id: headset(),
            name: "Kopfhörer".to_owned(),
        }];
        let with_headset = OutputList::new(headset(), devices);
        assert_eq!(
            with_headset.to_literal().unwrap(),
            format!(
                "{{\"inUse\":\"{HEADSET}\",\"outputs\":[\
                 {{\"id\":\"default\",\"name\":\"Windows default\"}},\
                 {{\"id\":\"{HEADSET}\",\"name\":\"Kopfh\\u00f6rer\"}}]}}"
            )
        );
        let without = OutputList::new(headset(), Vec::new());
        assert_eq!(without.in_use(), &AudioOutput::WindowsDefault);
    }
}
