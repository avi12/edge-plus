//! A page in a process of Node's: a service's page script and the code that drives it, against a
//! made-up service.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout};
use std::sync::Mutex;

use serde::de::DeserializeOwned;

use super::page::{ScriptFailure, ServicePage};
use crate::node_script;
use crate::stop::StopToken;

/// What each token of a fake service starts with, and that in base64 at each of its three offsets.
const TOKEN_TRACES: [&str; 4] = [
    "secret-token-",
    "c2VjcmV0LXRva2Vu",
    "NlY3JldC10b2tlbi",
    "zZWNyZXQtdG9rZW",
];

struct Pipes {
    scripts: ChildStdin,
    answers: BufReader<ChildStdout>,
}

pub(crate) struct NodePage {
    process: Child,
    pipes: Mutex<Pipes>,
}

impl NodePage {
    /// `fake_page` is a script beside the sources of a service, which exports the page's globals.
    pub(crate) fn open(fake_page: &str, scenario: &str) -> Self {
        let mut process = node_script::start("service_page/fake_page.mjs", &[scenario, fake_page]);
        let pipes = Pipes {
            scripts: process.stdin.take().unwrap(),
            answers: BufReader::new(process.stdout.take().unwrap()),
        };
        Self {
            process,
            pipes: Mutex::new(pipes),
        }
    }

    /// Every string that crosses goes through here.
    pub(crate) fn run(&self, script: &str) -> String {
        let mut pipes = self.pipes.lock().unwrap();
        let line = serde_json::to_string(script).unwrap();
        writeln!(pipes.scripts, "{line}").unwrap();
        let mut answer = String::new();
        pipes.answers.read_line(&mut answer).unwrap();
        drop(pipes);
        for trace in TOKEN_TRACES {
            assert!(!answer.contains(trace), "the token left the page");
        }
        serde_json::from_str(&answer).expect("a script gives a string")
    }

    /// What the fake service tells of itself.
    pub(crate) fn report<Report: DeserializeOwned>(&self, script: &str) -> Report {
        serde_json::from_str(&self.run(script)).unwrap()
    }
}

impl Drop for NodePage {
    fn drop(&mut self) {
        let _ended = self.process.kill();
        let _waited = self.process.wait();
    }
}

impl ServicePage for NodePage {
    fn run_script(&self, script: &str, _stop: &StopToken) -> Result<String, ScriptFailure> {
        Ok(self.run(script))
    }

    fn post_script(&self, script: &str) {
        self.run(script);
    }
}
