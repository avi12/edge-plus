//! The speech service's own formats: the request, and the chunks, messages and marks it answers
//! with.

pub(crate) mod base64;
pub mod channel_url;
pub(crate) mod chunk_json;
pub(crate) mod chunk_reader;
pub mod messages;
mod protobuf;
