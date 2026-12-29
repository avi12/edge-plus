//! Playing speech with Windows.

pub mod audio_outputs;
mod com_apartment;
pub mod decoding;
mod device_watch;
pub(crate) mod output_watch;
pub mod player;
mod player_state;
mod playing_thread;
mod sound_output;
#[cfg(test)]
mod test_recording;
pub(crate) mod windows_voice;
