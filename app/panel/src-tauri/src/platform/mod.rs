//! The core's own plumbing: paths, settings, the log, and the actions the
//! window asks for.

pub(crate) mod actions;
pub(crate) mod identity;
pub(crate) mod json_text;
pub(crate) mod locking;
pub(crate) mod paths;
pub(crate) mod service;
pub(crate) mod settings;

#[path = "shared.g.rs"]
pub(crate) mod shared;
#[cfg(test)]
pub(crate) mod test_folder;
