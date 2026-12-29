use std::collections::BTreeMap;

use super::*;

const ARIA: &str = "Microsoft Aria Online (Natural) - English (United States)";
const AMINA: &str = "Microsoft Amina Online (Natural) - Arabic (Algeria)";
const AMINA_IN_ARABIC: &str =
    "Microsoft \u{623}\u{645}\u{64A}\u{646}\u{629} Online (Natural) - Arabic (Algeria)";

const OLDER: &str = r#"[
    {"Name":"voice (en-US, Aria)","Gender":"Female","LocaleName":"English (United States)",
     "FriendlyName":"Microsoft Aria Online (Natural) - English (United States)",
     "VoiceTag":{"ContentCategories":["News"],"VoicePersonalities":["Positive","Confident"]}},
    {"Name":"voice (ar-DZ, Amina)","Gender":"Female","LocaleName":"Arabic (Algeria)",
     "FriendlyName":"Microsoft Amina Online (Natural) - Arabic (Algeria)",
     "VoiceTag":{"VoicePersonalities":["Friendly","Positive"]}}
]"#;

const NEWER: &str = r#"[
    {"Name":"voice (en-US, Aria)","Gender":"Female","LocalName":"Aria",
     "LocaleName":"English (United States)","VoiceTag":{"VoicePersonalities":["expressive"]}},
    {"Name":"voice (ar-DZ, Amina)","Gender":"Female","LocalName":"\u0623\u0645\u064a\u0646\u0629",
     "LocaleName":"Arabic (Algeria)","VoiceTag":{"VoicePersonalities":["clear"]}},
    {"Name":"voice (en-US, Jo)","Gender":"Male","LocalName":"Jo",
     "LocaleName":"English (United States)","VoiceTag":{"VoicePersonalities":["deep","calm"]}}
]"#;

fn details_of(voices: &EdgeVoices) -> BTreeMap<String, String> {
    let literal = voices.details_literal();
    assert!(literal.is_ascii());
    serde_json::from_str(&literal).unwrap()
}

fn details_in(server: VoiceServer, answer: &str) -> BTreeMap<String, String> {
    let mut voices = EdgeVoices::default();
    assert!(voices.take_answer(server, answer.as_bytes()));
    details_of(&voices)
}

fn expected<const COUNT: usize>(details: [(&str, &str); COUNT]) -> BTreeMap<String, String> {
    let owned = details.map(|(name, words)| (name.to_owned(), words.to_owned()));
    owned.into()
}

#[test]
fn a_voice_is_known_by_the_names_of_both_servers_in_the_words_of_the_older() {
    let mut voices = EdgeVoices::default();
    assert_eq!(voices.details_literal(), NO_DETAILS);
    assert!(voices.take_answer(VoiceServer::Newer, NEWER.as_bytes()));
    assert_eq!(voices.missing().collect::<Vec<_>>(), [VoiceServer::Older]);
    assert!(voices.take_answer(VoiceServer::Older, OLDER.as_bytes()));
    assert_eq!(voices.missing().count(), 0);
    let all = expected([
        (ARIA, "Female \u{B7} Positive \u{B7} Confident"),
        (AMINA, "Female \u{B7} Friendly \u{B7} Positive"),
        (AMINA_IN_ARABIC, "Female \u{B7} Friendly \u{B7} Positive"),
        (
            "Microsoft Jo Online (Natural) - English (United States)",
            "Male \u{B7} Deep \u{B7} Calm",
        ),
    ]);
    assert_eq!(details_of(&voices), all);
}

#[test]
fn one_server_is_enough() {
    let older = details_in(VoiceServer::Older, OLDER);
    assert_eq!(older.len(), 2);
    let newer = details_in(VoiceServer::Newer, NEWER);
    assert_eq!(newer.len(), 3);
    assert_eq!(newer[ARIA], "Female \u{B7} Expressive");
    assert_eq!(newer[AMINA_IN_ARABIC], "Female \u{B7} Clear");
}

#[test]
fn what_a_server_leaves_out_is_left_out() {
    let answer = r#"[
        {"Name":"1","FriendlyName":"No gender","VoiceTag":{"VoicePersonalities":["Warm"]}},
        {"Name":"2","FriendlyName":"No words","Gender":"Male"},
        {"Name":"3","FriendlyName":"Null","Gender":"Male","VoiceTag":null},
        {"Name":"4","FriendlyName":"No personalities","Gender":"Male","VoiceTag":{}},
        {"Name":"5","FriendlyName":"Nothing","VoiceTag":{"VoicePersonalities":[""," "]}}
    ]"#;
    let all = expected([
        ("No gender", "Warm"),
        ("No words", "Male"),
        ("Null", "Male"),
        ("No personalities", "Male"),
    ]);
    assert_eq!(details_in(VoiceServer::Older, answer), all);
}

#[test]
fn a_malformed_voice_spoils_only_itself() {
    let answer = format!(
        r#"[null, 7, "voice", [], {{}}, {{"Name":"1"}},
            {{"Name":"2","FriendlyName":["no text"],"Gender":"Male"}},
            {{"Name":"3","FriendlyName":"A number","Gender":3}},
            {{"Name":"4","FriendlyName":"Other words","Gender":"Male","VoiceTag":"Warm"}},
            {}]"#,
        OLDER.trim_matches(['[', ']'])
    );
    assert_eq!(
        details_in(VoiceServer::Older, &answer),
        details_in(VoiceServer::Older, OLDER)
    );
}

#[test]
fn an_answer_without_voices_is_none() {
    let mut voices = EdgeVoices::default();
    let deep = "[".repeat(100_000);
    for answer in [
        "",
        "[]",
        "{}",
        "null",
        "[{}]",
        "<html>",
        "[{\"Name\":",
        &deep,
    ] {
        assert!(!voices.take_answer(VoiceServer::Older, answer.as_bytes()));
    }
    assert!(!voices.take_answer(VoiceServer::Newer, b"[\"\xFF\"]"));
    assert_eq!(voices.missing().count(), 2);
    assert_eq!(voices.details_literal(), NO_DETAILS);
}

#[test]
fn hostile_sizes_are_cut() {
    let voice = |i: usize, words: &str| {
        format!(
            r#"{{"Name":"{i}","FriendlyName":"{i}","Gender":"Male",
                "VoiceTag":{{"VoicePersonalities":["{words}"]}}}}"#
        )
    };
    let many: Vec<String> = (0..2 * MOST_SERVER_VOICES)
        .map(|i| voice(i, "Warm"))
        .collect();
    let answer = format!("[{}]", many.join(","));
    let kept = details_in(VoiceServer::Older, &answer);
    assert_eq!(kept.len(), MOST_SERVER_VOICES);

    let long_name = OLDER.replace("Microsoft Aria", &"Aria".repeat(100));
    assert_eq!(details_in(VoiceServer::Older, &long_name).len(), 1);
    let long_word = format!("[{}]", voice(1, &"warm".repeat(100)));
    assert_eq!(
        details_in(VoiceServer::Older, &long_word),
        expected([("1", "Male")])
    );
}

/// The literal stands in a script.
#[test]
fn what_a_server_says_stays_a_text_of_the_script() {
    let answer = r#"[{"Name":"1","FriendlyName":"\"});alert(1)//\u2028\\","Gender":"\u05d0\n"}]"#;
    let mut voices = EdgeVoices::default();
    assert!(voices.take_answer(VoiceServer::Older, answer.as_bytes()));
    assert_eq!(
        voices.details_literal(),
        r#"{"\"});alert(1)//\u2028\\":"\u05d0\n"}"#
    );
}
