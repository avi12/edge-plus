use serde::{Deserialize, Serialize};

use super::box_layout::{ToldLayout, UnderVoices};
use super::*;
use crate::node_script;

mod edges_own;

const MICROSOFT_VOICE: &str = "Microsoft Ava - English (United States)";
const CLAUDE_VOICE: &str = "Airy · English\u{2062}";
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

/// The field for the language.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ShownLanguage {
    text: String,
    /// Those in its open list.
    listed: Vec<String>,
    /// The one the arrow keys are at.
    active: Option<String>,
    /// Whether the key pressed in this step was kept from Edge's own box.
    is_key_taken: bool,
}

/// The row that tells who is signed in.
#[derive(Debug, PartialEq, Eq, Deserialize)]
struct ShownRow {
    /// The picture's address, or the initials; none while it is empty.
    badge: Option<String>,
    text: Option<String>,
    title: Option<String>,
    button: Option<String>,
}

/// What the box shows.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Shown {
    providers: Vec<String>,
    provider: Option<String>,
    language: Option<ShownLanguage>,
    voice: String,
    /// Those that can be picked.
    voice_count: usize,
    /// What the DLL was told of the box.
    told_layouts: Vec<String>,
    /// Whether the button for that is shown.
    can_connect: bool,
    connect_label: Option<String>,
    /// Whose sign-in page was asked for.
    told_to_connect: Vec<String>,
    account: Option<ShownRow>,
    /// Who was asked for a page to sign in as somebody else.
    told_to_switch: Vec<String>,
    /// Each with its name after its id.
    outputs: Vec<String>,
    output: Option<String>,
    told_of_output: Vec<String>,
    rows: Vec<Row>,
    /// How often a label or the pick in a list was set, which would close it if it were open.
    list_writes: usize,
    /// Whether the voices are listed as Edge does, each to pick from and under its own text.
    is_list_edges_own: bool,
    /// Whether nothing of ours is around the voices.
    is_box_edges_own: bool,
}

/// What the page runs.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PageScripts {
    /// A function of all but [`box_literal`].
    script: String,
    show_accounts_function: &'static str,
    show_edge_voice_details_function: &'static str,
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
        show_accounts_function: SHOW_ACCOUNTS_FUNCTION,
        show_edge_voice_details_function: SHOW_EDGE_VOICE_DETAILS_FUNCTION,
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
    assert_eq!(
        listed[7],
        (&both[..], Some("{headset}")),
        "no service is on"
    );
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
            (Some("OpenAI"), NO_VOICES_HINT),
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

#[test]
fn a_provider_can_be_connected_only_while_nobody_is_signed_in_to_it() {
    let steps = play("connects");
    assert_eq!(
        provider_and_voice(&steps),
        [
            (Some("Microsoft"), MICROSOFT_VOICE),
            (Some("Anthropic"), NO_VOICES_HINT),
            (Some("Anthropic"), "Not signed in to Claude"),
            // The provider stays when the lists are put in anew.
            (Some("Anthropic"), "Not signed in to Claude"),
            (Some("Anthropic"), "Not signed in to Claude"),
            (Some("Anthropic"), PROMPT),
            (Some("Anthropic"), CLAUDE_VOICE),
            (Some("Anthropic"), "Not signed in to Claude"),
        ]
    );
    let can_connect: Vec<_> = steps.iter().map(|step| step.can_connect).collect();
    assert_eq!(
        can_connect,
        [false, false, true, true, true, false, false, true]
    );
    for (i, step) in steps.iter().enumerate() {
        let label = step.can_connect.then_some("Connect");
        assert_eq!(step.connect_label.as_deref(), label, "step {i}");
        let want: &[&str] = if i == 4 { &["Anthropic"] } else { &[] };
        assert_eq!(step.told_to_connect, want, "step {i}");
    }
}

#[test]
fn a_visitor_picks_from_the_voices_there_are_and_has_a_link_to_more() {
    let steps = play("isVisitor");
    let other = "Orbit (Warm)\u{2063}";
    assert_eq!(
        provider_and_voice(&steps),
        [
            (Some("Microsoft"), MICROSOFT_VOICE),
            (Some("Google"), GOOGLE_VOICE),
            (Some("Google"), GOOGLE_VOICE),
            (Some("Google"), GOOGLE_VOICE),
            (Some("Google"), other),
            // That one was the account's.
            (Some("Google"), PROMPT),
            (Some("Google"), GOOGLE_VOICE),
            // Picked elsewhere, and none was lost.
            (Some("Microsoft"), MICROSOFT_VOICE),
        ]
    );
    let link = Some("Sign in to Google to add more voices");
    let links: Vec<_> = steps
        .iter()
        .map(|step| step.connect_label.as_deref())
        .collect();
    assert_eq!(links, [None, link, link, None, None, link, link, None]);
    let accounts: Vec<_> = steps.iter().map(|step| step.account.is_some()).collect();
    assert_eq!(
        accounts,
        [false, false, false, true, true, false, false, false]
    );
    assert_eq!(steps[2].told_to_connect, ["Google"]);
}

#[test]
fn a_window_without_an_account_of_its_own_has_nothing_to_connect() {
    let steps = play("isPrivate");
    assert!(steps.iter().all(|step| !step.can_connect));
    assert_eq!(
        provider_and_voice(&steps)[1..],
        [
            (Some("Anthropic"), CLAUDE_VOICE),
            (Some("OpenAI"), "Not signed in to ChatGPT"),
        ]
    );
    // It is told whose account is borrowed.
    let account = steps[1].account.as_ref().unwrap();
    assert_eq!(account.text.as_deref(), Some("Signed in as Ada"));
    assert_eq!(account.title.as_deref(), Some("Ada"));
    assert_eq!(account.button, None);
}

#[test]
fn the_dll_is_told_what_the_height_of_the_box_follows_from() {
    const LINK: &str = "Link";
    const NOTHING: &str = "Nothing";
    const LANGUAGES: &str = "Nothing, languages";
    let shown_by = |text: &String| {
        let told = ToldLayout::from_text(text).unwrap();
        assert_eq!(told.box_name, "the box");
        let languages = if told.layout.has_language_list {
            ", languages"
        } else {
            ""
        };
        format!("{:?}{languages}", told.layout.under_voices)
    };
    let told = |scenario| {
        let layouts = |step: Shown| step.told_layouts.iter().map(shown_by).collect::<Vec<_>>();
        let steps = play(scenario).into_iter();
        steps
            .map(|step| layouts(step).join(" "))
            .collect::<Vec<_>>()
    };
    assert_eq!(told("browses"), [LINK, NOTHING, LINK, LANGUAGES, ""]);
    assert_eq!(
        told("connects"),
        [LINK, NOTHING, LINK, LINK, "", LANGUAGES, "", LINK]
    );
    assert_eq!(told("isPrivate"), [LINK, "Account, languages", NOTHING]);
    // Once, and not of the voice Edge has the page show first.
    assert_eq!(told("opensAnew"), [NOTHING]);
    // Anew as the box is shown again.
    assert_eq!(told("hides"), [LINK, NOTHING, "", NOTHING]);
    assert_eq!(told("isMadeHidden"), ["", LINK]);
    // Nothing once the script has left.
    assert_eq!(told("leaves"), [LINK, NOTHING, ""]);
    // The room is there before the answer.
    assert_eq!(
        told("showsAccount"),
        [LINK, "Account", "", "", "", LINK, "Account", "", NOTHING]
    );
}

#[test]
fn who_is_signed_in_stands_under_the_voices() {
    let steps = play("showsAccount");
    let row = |badge: &str| ShownRow {
        badge: Some(badge.to_owned()),
        text: Some("Signed in as Ada Lovelace".to_owned()),
        title: Some("Ada Lovelace".to_owned()),
        button: Some("Switch account".to_owned()),
    };
    let asked = ShownRow {
        badge: None,
        text: None,
        title: None,
        button: None,
    };
    let nameless = ShownRow {
        badge: None,
        text: Some("Signed in".to_owned()),
        title: Some(String::new()),
        button: Some("Switch account".to_owned()),
    };
    let shown: Vec<_> = steps.iter().map(|step| step.account.as_ref()).collect();
    let (ada, with_picture) = (row("AL"), row("data:picture"));
    assert_eq!(
        shown,
        [
            // Of Microsoft's voices there is no account.
            None,
            Some(&asked),
            Some(&ada),
            Some(&with_picture),
            Some(&with_picture),
            // Signed out, whatever was known.
            None,
            Some(&ada),
            Some(&nameless),
            None,
        ]
    );
    for (i, step) in steps.iter().enumerate() {
        let want: &[&str] = if i == 4 { &["OpenAI"] } else { &[] };
        assert_eq!(step.told_to_switch, want, "step {i}");
        assert_eq!(step.told_to_connect, [""; 0], "step {i}");
    }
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
fn nothing_is_left_when_nothing_is_on() {
    let steps = play("leaves");
    let last = steps.last().unwrap();
    assert_eq!(last.providers, [""; 0]);
    assert_eq!(last.provider, None);
    assert_eq!(last.voice, GOOGLE_VOICE);
    assert_eq!(last.voice_count, 4);
    assert!(last.is_list_edges_own && last.is_box_edges_own);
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
    // Claude's has its language for the field, whatever is known of Edge's.
    let has_lists = online_labels.iter().any(Option::is_some);
    let others = [
        (MICROSOFT_VOICE, None),
        (GOOGLE_VOICE, None),
        (CLAUDE_VOICE, has_lists.then_some("Airy")),
        (CHATGPT_VOICE, None),
    ];
    let online = [ARIA_VOICE, GUY_VOICE, HEBREW_VOICE]
        .into_iter()
        .zip(online_labels);
    others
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
    assert_eq!(steps[2].list_writes, 0);
    // Each voice in another option, then all in new ones.
    steps[3].rows.reverse();
    assert_eq!(steps[3].rows, known_rows);
    assert_eq!(steps[4].rows, known_rows);
    // With the list of providers gone.
    assert_eq!(steps[5].rows, rows_with([None; 3]));
}

const FRENCH_VOICE: &str = "Calm · Female · French\u{2062}";
const OTHER_FRENCH_VOICE: &str = "Bright · Male · French\u{2062}";
const CANADIAN_VOICE: &str = "Calm · Female · French (Canada)\u{2062}";

/// The language, the voice in use and the number of those to pick from.
fn languages_and_voices(steps: &[Shown]) -> Vec<(Option<&str>, &str, usize)> {
    steps
        .iter()
        .map(|step| {
            let language = step.language.as_ref().map(|shown| shown.text.as_str());
            (language, step.voice.as_str(), step.voice_count)
        })
        .collect()
}

#[test]
fn a_language_chosen_puts_a_voice_of_it_in_use() {
    let steps = play("languages");
    let english = (Some("English"), CLAUDE_VOICE, 2);
    assert_eq!(
        languages_and_voices(&steps),
        [
            (None, MICROSOFT_VOICE, 1),
            (None, GOOGLE_VOICE, 1),
            english,
            english,
            english,
            english,
            (Some("French"), FRENCH_VOICE, 2),
            (Some("French"), OTHER_FRENCH_VOICE, 2),
            (None, MICROSOFT_VOICE, 1),
            // The page is in English.
            english,
            // Picked elsewhere.
            (Some("French (Canada)"), CANADIAN_VOICE, 1),
        ]
    );
    let opened = steps[4].language.as_ref().unwrap();
    assert_eq!(opened.listed, ["English", "French", "French (Canada)"]);
    assert_eq!(opened.active.as_deref(), Some("English"));
    // The field has the language.
    let label_of = |voice: &str| {
        let row = steps[6].rows.iter().find(|row| row.value == voice);
        row.and_then(|row| row.label.clone())
    };
    assert_eq!(label_of(FRENCH_VOICE).as_deref(), Some("Calm · Female"));
    assert_eq!(label_of(CLAUDE_VOICE).as_deref(), Some("Airy"));
}

#[test]
fn the_languages_with_the_typed_text_are_listed() {
    let steps = play("typesLanguage");
    let shown: Vec<_> = steps
        .iter()
        .map(|step| {
            let field = step.language.as_ref().unwrap();
            let listed = field.listed.join(", ");
            let active = field.active.as_deref().unwrap_or_default();
            (field.text.as_str(), listed, active, field.is_key_taken)
        })
        .collect();
    let all = "English, French, French (Canada)";
    let both_french = "French, French (Canada)";
    let expected = [
        ("English", "", "", false),
        ("CANA", "French (Canada)", "French (Canada)", false),
        // The first Escape closes the list and the second one Edge's box.
        ("CANA", "", "", true),
        ("CANA", "", "", false),
        ("English", "", "", false),
        ("fren", both_french, "French", false),
        // Edge telling of its voices again leaves what is being typed.
        ("fren", both_french, "French", false),
        ("fren", both_french, "French (Canada)", true),
        ("fren", both_french, "French (Canada)", true),
        ("fren", both_french, "French", true),
        ("french", both_french, "French", false),
        // Left with a language in it.
        ("French", "", "", false),
        ("Klingon", "", "", false),
        ("Klingon", "", "", false),
        ("French", "", "", false),
        ("", all, "English", false),
        ("English", "", "", false),
    ];
    assert_eq!(
        shown,
        expected.map(|(text, listed, active, is_taken)| (
            text,
            listed.to_owned(),
            active,
            is_taken
        ))
    );
    let voice_after = |step: usize| steps[step].voice.as_str();
    assert_eq!(voice_after(10), CLAUDE_VOICE, "nothing is picked by typing");
    assert_eq!(voice_after(11), FRENCH_VOICE);
    assert_eq!(voice_after(14), FRENCH_VOICE, "no language picks nothing");
    assert_eq!(voice_after(16), CLAUDE_VOICE);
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
