//! The DLL's logic that needs neither Edge nor Windows.

pub mod account_identity;
pub mod audio;
pub mod chatgpt;
pub mod claude;
pub mod edge_voices;
pub mod google;
#[cfg(test)]
mod node_script;
pub mod online_voices;
#[cfg(test)]
mod reader_voice_list;
pub mod service_network;
pub mod speech;
pub mod stop;
mod url_encoding;
pub mod voice_choice;
pub mod voice_lists;
pub mod voice_providers;
