//! Asking Google's speech service.
//!
//! The service is the one behind Gemini's Listen button. It is private to Google and can change at
//! any time. Neither a text nor the key is ever logged.

mod api_key;
pub mod client;
mod https_stream;
mod internet;
pub(crate) mod voice_sample;
pub mod word_segments;
