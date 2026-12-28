//! Scripts that stand beside the sources, run by Node. The tests of page scripts need it, as the
//! rest of the repository does.

use std::io::Write;
use std::process::{Child, Command, Stdio};

use serde::Serialize;
use serde::de::DeserializeOwned;

const SOURCES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src");

/// Starts `script` in the folder of the sources, where its path begins.
pub(crate) fn start(script: &str, arguments: &[&str]) -> Child {
    Command::new("node")
        .current_dir(SOURCES)
        .arg(script)
        .args(arguments)
        .env_remove("NO_COLOR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("Node is needed")
}

/// Gives `input` to a script that reads all of it before it answers.
pub(crate) fn ask<Answer: DeserializeOwned>(
    script: &str,
    arguments: &[&str],
    input: &impl Serialize,
) -> serde_json::Result<Answer> {
    let mut process = start(script, arguments);
    let input = serde_json::to_vec(input).unwrap();
    // Closes the pipe as well, which the script waits for.
    process.stdin.take().unwrap().write_all(&input).unwrap();
    let output = process.wait_with_output().unwrap();
    serde_json::from_slice(&output.stdout)
}
