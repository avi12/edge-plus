//! Playing speech with Windows.

mod com_apartment;
pub mod decoding;
mod default_device_watch;
pub mod player;
mod player_state;
mod playing_thread;
mod sound_output;
#[cfg(test)]
mod test_recording;
