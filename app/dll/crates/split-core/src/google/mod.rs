//! What Google's speech service is asked and what it answers. Its speech needs no sign-in; only
//! the full list of its voices is asked for with that of Gemini's site.

pub mod account_number;
pub mod api_key_page;
mod app_page;
pub(crate) mod identity;
pub mod speech_receiver;
pub mod spoken_text;
pub mod text_chunks;
mod visitor_voices;
mod voice_call;
pub mod voice_list;
mod voice_reply;
pub mod voices;
pub mod wire;
pub mod words;
