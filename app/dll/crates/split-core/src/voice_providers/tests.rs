use std::io::Write;
use std::process::{Command, Stdio};

use serde::Deserialize;

use super::*;

const MICROSOFT_VOICE: &str = "Microsoft Ava - English (United States)";
const CLAUDE_VOICE: &str = "Airy\u{2062}";
const CHATGPT_VOICE: &str = "Sol (Savvy and relaxed)\u{2064}";
const GOOGLE_VOICE: &str = "Nova (Calm)\u{2063}";
const PROMPT: &str = "Choose a voice";

/// What the box shows.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Shown {
    providers: Vec<String>,
    provider: Option<String>,
    voice: String,
    /// Those that can be picked.
    voice_count: usize,
}

/// Plays a scenario of `fake_voice_box.mjs`.
fn play(scenario: &str) -> Vec<Shown> {
    let page = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/voice_providers/fake_voice_box.mjs"
    );
    let mut process = Command::new("node")
        .args([page, scenario])
        .env_remove("NO_COLOR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("Node is needed");
    let script = format!(
        "(offered) => ({PICKER_SCRIPT})({}, offered)",
        box_literal().unwrap()
    );
    let line = serde_json::to_string(&script).unwrap();
    process
        .stdin
        .take()
        .unwrap()
        .write_all(line.as_bytes())
        .unwrap();
    let output = process.wait_with_output().unwrap();
    serde_json::from_slice(&output.stdout).expect("the box tells what it shows")
}

fn provider_and_voice(steps: &[Shown]) -> Vec<(Option<&str>, &str)> {
    steps
        .iter()
        .map(|step| (step.provider.as_deref(), step.voice.as_str()))
        .collect()
}

#[test]
fn a_provider_chosen_puts_a_voice_of_it_in_use() {
    let steps = play("browses");
    assert_eq!(steps[0].providers, ["Microsoft", "Google", "Claude"]);
    assert_eq!(
        provider_and_voice(&steps),
        [
            (Some("Microsoft"), MICROSOFT_VOICE),
            (Some("Google"), GOOGLE_VOICE),
            (Some("Microsoft"), MICROSOFT_VOICE),
            (Some("Claude"), CLAUDE_VOICE),
            (Some("Claude"), CLAUDE_VOICE),
        ]
    );
}

#[test]
fn all_providers_are_listed_and_each_keeps_to_its_voices() {
    let steps = play("allProviders");
    assert_eq!(
        steps[0].providers,
        ["Microsoft", "Google", "Claude", "ChatGPT"]
    );
    assert_eq!(
        provider_and_voice(&steps),
        [
            (Some("Microsoft"), MICROSOFT_VOICE),
            (Some("ChatGPT"), CHATGPT_VOICE),
            (Some("ChatGPT"), CHATGPT_VOICE),
            (Some("Claude"), CLAUDE_VOICE),
            (Some("Claude"), CLAUDE_VOICE),
        ]
    );
}

#[test]
fn a_provider_without_voices_says_why() {
    let steps = play("withoutVoices");
    assert_eq!(
        provider_and_voice(&steps),
        [
            (None, MICROSOFT_VOICE),
            (Some("Microsoft"), MICROSOFT_VOICE),
            (Some("ChatGPT"), "Sign in to ChatGPT for its voices"),
            (Some("Microsoft"), MICROSOFT_VOICE),
        ]
    );
}

#[test]
fn a_box_that_was_hidden_shows_the_voice_in_use() {
    let steps = play("hides");
    assert_eq!(steps[0].providers, ["Microsoft", "Google"]);
    assert_eq!(
        provider_and_voice(&steps),
        [
            (Some("Microsoft"), MICROSOFT_VOICE),
            (Some("Google"), GOOGLE_VOICE),
            (Some("Google"), GOOGLE_VOICE),
        ]
    );
}

#[test]
fn a_provider_goes_back_to_the_voice_last_used_of_it() {
    const OTHER: &str = "Orbit (Warm)\u{2063}";
    let steps = play("goesBack");
    assert_eq!(
        provider_and_voice(&steps)[2..],
        [
            (Some("Google"), GOOGLE_VOICE),
            (Some("Google"), OTHER),
            (Some("Microsoft"), MICROSOFT_VOICE),
            (Some("Microsoft"), MICROSOFT_VOICE),
            (Some("Google"), OTHER),
        ]
    );
}

#[test]
fn edges_own_provider_waits_for_a_pick_when_no_voice_of_it_is_known() {
    assert_eq!(
        provider_and_voice(&play("knowsNoMicrosoftVoice"))[1..],
        [
            (Some("Google"), GOOGLE_VOICE),
            (Some("Microsoft"), PROMPT),
            (Some("Google"), GOOGLE_VOICE),
        ]
    );
}

#[test]
fn the_provider_follows_the_voice_edge_uses() {
    assert_eq!(
        provider_and_voice(&play("followsEdge")),
        [
            (Some("Microsoft"), MICROSOFT_VOICE),
            (Some("Google"), GOOGLE_VOICE),
            (Some("Microsoft"), MICROSOFT_VOICE),
            (Some("Google"), GOOGLE_VOICE),
        ]
    );
}

#[test]
fn nothing_is_left_when_no_service_is_on() {
    let steps = play("leaves");
    let last = steps.last().unwrap();
    assert_eq!(last.providers, [""; 0]);
    assert_eq!(last.provider, None);
    assert_eq!(last.voice, GOOGLE_VOICE);
    assert_eq!(last.voice_count, 4);
}

#[test]
fn a_typed_letter_picks_no_voice_of_another_provider() {
    let steps = play("types");
    assert_eq!(
        provider_and_voice(&steps),
        [
            (Some("Microsoft"), MICROSOFT_VOICE),
            (Some("Microsoft"), MICROSOFT_VOICE),
            (Some("Microsoft"), MICROSOFT_VOICE),
            (Some("Microsoft"), MICROSOFT_VOICE),
            (Some("Claude"), CLAUDE_VOICE),
            (Some("Claude"), CLAUDE_VOICE),
            (Some("Claude"), CLAUDE_VOICE),
        ]
    );
    assert!(steps.iter().all(|step| step.voice_count == 1));
}

#[test]
fn every_service_is_a_provider_once() {
    let services = VOICE_PROVIDERS.map(|provider| provider.service);
    assert_eq!(
        services.iter().filter(|service| service.is_none()).count(),
        1
    );
    for service in Service::ALL {
        let count = services.iter().filter(|listed| **listed == Some(service));
        assert_eq!(count.count(), 1, "{service:?}");
    }
}

#[test]
fn the_script_is_plain_ascii() {
    assert!(PICKER_SCRIPT.is_ascii());
    assert!(box_literal().unwrap().is_ascii());
}
