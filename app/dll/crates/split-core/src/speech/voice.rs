//! What a speaker has to know of the voices of a service.

use std::fmt::Debug;

use crate::audio::sound_format::SoundFormat;

/// Names a voice of one service, or of several.
pub trait Voice: Copy + Debug + Eq + Send + Sync + 'static {
    /// How its recordings come.
    fn sound_format(self) -> SoundFormat;
    /// The longest text to ask it for at once, in UTF-16 units; at least 1.
    fn longest_request(self) -> usize;
    /// The longest text for the first request: shorter makes the speech start sooner. At least 1.
    fn first_request(self) -> usize {
        self.longest_request()
    }
}
