use serde::{Deserialize, Serialize};

use super::box_layout::ToldLayout;
use super::*;
use crate::node_script;

const MICROSOFT_VOICE: &str = "Microsoft Ava - English (United States)";
const CLAUDE_VOICE: &str = "Airy\u{2062}";
const CHATGPT_VOICE: &str = "Sol (Savvy and relaxed)\u{2064}";
const GOOGLE_VOICE: &str = "Nova (Calm)\u{2063}";
const PROMPT: &str = "Choose a voice";
const ARIA_VOICE: &str = "Microsoft Aria Online (Natural) - English (United States)";
const GUY_VOICE: &str = "Microsoft Guy Online (Natural) - English (United States)";
const HEBREW_VOICE: &str = "Microsoft הילה Online (Natural) - Hebrew (Israel)";

/// A voice in Edge's list.
#[derive(Debug, PartialEq, Eq, Deserialize)]
struct Row {
    value: String,
    text: String,
    /// What is shown in place of the text.
    label: Option<String>,
}

/// What the box shows.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Shown {
    providers: Vec<String>,
    provider: Option<String>,
    voice: String,
    /// Those that can be picked.
    voice_count: usize,
    /// What the DLL was told of the box.
    told_layouts: Vec<String>,
    /// Those for the provider's account that can be pressed.
    buttons: Vec<String>,
    /// Each with whose account it is.
    told_of_account: Vec<String>,
    /// Each with its name after its id.
    outputs: Vec<String>,
    output: Option<String>,
    told_of_output: Vec<String>,
    rows: Vec<Row>,
    /// How often a label was set or taken away.
    label_changes: usize,
}

/// What the page runs.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PageScripts {
    /// A function of all but [`box_literal`].
    script: String,
    show_outputs_function: &'static str,
}

/// Plays a scenario of `fake_voice_box.mjs`.
fn play(scenario: &str) -> Vec<Shown> {
    let page = "voice_providers/box/fake_voice_box.mjs";
    let scripts = PageScripts {
        script: format!(
            "(...given) => ({PICKER_SCRIPT})({}, ...given)",
            box_literal().unwrap()
        ),
        show_outputs_function: SHOW_OUTPUTS_FUNCTION,
    };
    node_script::ask(page, &[scenario], &scripts).expect("the box tells what it shows")
}

#[test]
fn the_outputs_are_listed_with_the_one_in_use_and_a_pick_is_told() {
    const WINDOWS_DEFAULT: &str = "default Windows default";
    const HEADSET: &str = "{headset} Headset";
    let steps = play("outputs");
    let listed: Vec<_> = steps
        .iter()
        .map(|step| (step.outputs.as_slice(), step.output.as_deref()))
        .collect();
    let both = [WINDOWS_DEFAULT.to_owned(), HEADSET.to_owned()];
    let nothing: (&[String], Option<&str>) = (&[], None);
    assert_eq!(listed[0], nothing, "a box without our lists shows none");
    assert_eq!(listed[1], (&both[..], Some("default")));
    assert_eq!(listed[2], (&both[..], Some("{headset}")));
    assert_eq!(listed[3], (&both[..1], Some("default")), "unplugged");
    assert_eq!(listed[4], (&both[..], Some("{headset}")), "plugged in");
    assert_eq!(listed[5], nothing, "no outputs are known");
    assert_eq!(listed[6], nothing, "still none");
    assert_eq!(listed[7], nothing, "with everybody off");
    for (i, step) in steps.iter().enumerate() {
        let want: &[&str] = if i == 2 { &["{headset}"] } else { &[] };
        assert_eq!(step.told_of_output, want, "step {i}");
    }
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
    assert_eq!(steps[0].providers, ["Microsoft", "Google", "Anthropic"]);
    assert_eq!(
        provider_and_voice(&steps),
        [
            (Some("Microsoft"), MICROSOFT_VOICE),
            (Some("Google"), GOOGLE_VOICE),
            (Some("Microsoft"), MICROSOFT_VOICE),
            (Some("Anthropic"), CLAUDE_VOICE),
            (Some("Anthropic"), CLAUDE_VOICE),
        ]
    );
}

#[test]
fn all_providers_are_listed_and_each_keeps_to_its_voices() {
    let steps = play("allProviders");
    assert_eq!(
        steps[0].providers,
        ["Microsoft", "Google", "Anthropic", "OpenAI"]
    );
    assert_eq!(
        provider_and_voice(&steps),
        [
            (Some("Microsoft"), MICROSOFT_VOICE),
            (Some("OpenAI"), CHATGPT_VOICE),
            (Some("OpenAI"), CHATGPT_VOICE),
            (Some("Anthropic"), CLAUDE_VOICE),
            (Some("Anthropic"), CLAUDE_VOICE),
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
            (Some("OpenAI"), "Sign in to ChatGPT for its voices"),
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
            (Some("Google"), GOOGLE_VOICE),
        ]
    );
}

/// What can be pressed after each step, and what the DLL was told in it.
fn buttons_and_told(steps: &[Shown]) -> Vec<(String, String)> {
    let steps = steps.iter();
    steps
        .map(|step| (step.buttons.join(", "), step.told_of_account.join(", ")))
        .collect()
}

#[test]
fn an_account_is_disconnected_and_connected_with_its_provider_kept_in_view() {
    const SIGNED_IN: &str = "Switch account, Disconnect";
    let steps = play("disconnects");
    let shown = buttons_and_told(&steps);
    let expected = [
        ("", ""),
        ("", ""),
        (SIGNED_IN, ""),
        (SIGNED_IN, "disconnect Anthropic"),
        ("Connect", ""),
        ("Connect", "connect Anthropic"),
        (SIGNED_IN, ""),
        (SIGNED_IN, "switch-account Anthropic"),
        ("", ""),
    ];
    assert_eq!(
        shown,
        expected.map(|(buttons, told)| (buttons.to_owned(), told.to_owned()))
    );
    assert_eq!(
        provider_and_voice(&steps)[3..],
        [
            (Some("Anthropic"), CLAUDE_VOICE),
            (Some("Anthropic"), "Disconnected"),
            (Some("Anthropic"), "Disconnected"),
            (Some("Anthropic"), PROMPT),
            (Some("Anthropic"), PROMPT),
            (Some("Microsoft"), MICROSOFT_VOICE),
        ]
    );
}

#[test]
fn a_provider_without_voices_offers_to_sign_in() {
    let steps = play("signsIn");
    let shown = buttons_and_told(&steps);
    let expected = [
        ("", ""),
        ("Sign in", ""),
        ("Sign in", ""),
        ("Sign in", "sign-in OpenAI"),
    ];
    assert_eq!(
        shown,
        expected.map(|(buttons, told)| (buttons.to_owned(), told.to_owned()))
    );
}

#[test]
fn a_window_without_an_account_of_its_own_has_no_buttons_for_one() {
    let steps = play("isPrivate");
    assert!(steps.iter().all(|step| step.buttons.is_empty()));
    assert_eq!(
        provider_and_voice(&steps)[1..],
        [
            (Some("Anthropic"), CLAUDE_VOICE),
            (Some("OpenAI"), "Disconnected"),
        ]
    );
}

#[test]
fn the_dll_is_told_when_the_line_under_the_voices_comes_and_goes() {
    const SHOWN: &str = "shown";
    const HIDDEN: &str = "hidden";
    let line_in = |text: &String| {
        let told = ToldLayout::from_text(text).unwrap();
        assert_eq!(told.box_name, "the box");
        if told.layout.is_line_shown {
            SHOWN
        } else {
            HIDDEN
        }
    };
    let told = |scenario| {
        let lines = |step: Shown| step.told_layouts.iter().map(line_in).collect::<Vec<_>>();
        let steps = play(scenario).into_iter();
        steps.map(|step| lines(step).join(" ")).collect::<Vec<_>>()
    };
    // An account has its buttons there, and Google's speech needs none.
    assert_eq!(told("browses"), [SHOWN, HIDDEN, SHOWN, "", ""]);
    // Without a voice to pick too, which no pick tells of.
    assert_eq!(told("signsIn"), [SHOWN, "", "", ""]);
    assert_eq!(told("isPrivate"), [SHOWN, HIDDEN, ""]);
    // Once, and not of the voice Edge has the page show first.
    assert_eq!(told("opensAnew"), [HIDDEN]);
    // Anew as the box is shown again.
    assert_eq!(told("hides"), [SHOWN, HIDDEN, "", HIDDEN]);
    assert_eq!(told("isMadeHidden"), ["", SHOWN]);
    // Nothing once the script has left.
    assert_eq!(told("leaves"), [SHOWN, HIDDEN, ""]);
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
            (Some("Anthropic"), CLAUDE_VOICE),
            (Some("Anthropic"), CLAUDE_VOICE),
            (Some("Anthropic"), CLAUDE_VOICE),
        ]
    );
    assert!(steps.iter().all(|step| step.voice_count == 1));
}

/// The list as Edge wrote it, but for the labels of its online voices.
fn rows_with(online_labels: [Option<&str>; 3]) -> Vec<Row> {
    let unlabeled =
        [MICROSOFT_VOICE, GOOGLE_VOICE, CLAUDE_VOICE, CHATGPT_VOICE].map(|voice| (voice, None));
    let online = [ARIA_VOICE, GUY_VOICE, HEBREW_VOICE]
        .into_iter()
        .zip(online_labels);
    unlabeled
        .into_iter()
        .chain(online)
        .map(|(voice, label)| Row {
            value: voice.to_owned(),
            text: voice.to_owned(),
            label: label.map(str::to_owned),
        })
        .collect()
}

#[test]
fn edges_online_voices_are_worded_like_the_added_ones() {
    let mut steps = play("words");
    let known_rows = rows_with([
        Some("Aria · Female · Positive · Confident · English (United States)"),
        Some("Guy · English (United States)"),
        Some("הילה · Female · Friendly · Hebrew (Israel)"),
    ]);
    // Before anything is known of them.
    assert_eq!(
        steps[0].rows,
        rows_with([
            Some("Aria · English (United States)"),
            Some("Guy · English (United States)"),
            Some("הילה · Hebrew (Israel)"),
        ])
    );
    assert_eq!(steps[1].rows, known_rows);
    // Looked at again.
    assert_eq!(steps[2].rows, known_rows);
    assert_eq!(steps[2].label_changes, 0);
    // Each voice in another option, then all in new ones.
    steps[3].rows.reverse();
    assert_eq!(steps[3].rows, known_rows);
    assert_eq!(steps[4].rows, known_rows);
    // With the list of providers gone.
    assert_eq!(steps[5].rows, rows_with([None; 3]));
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
