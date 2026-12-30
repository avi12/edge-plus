//! The services that are asked with the user's sign-in, through Edge's own network code.

pub(crate) mod edge_calls;
#[cfg(test)]
pub(crate) mod fixed_service;
pub mod speech_service;
