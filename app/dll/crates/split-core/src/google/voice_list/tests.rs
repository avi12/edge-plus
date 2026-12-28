//! What becomes of the server's replies, and of the list that was kept.

use super::*;
use crate::voice_lists::voice_table;

/// A full `ehqUIc` reply, framed as the batched endpoint sends it, carrying `answer`.
fn reply_of(answer: &str) -> String {
    let row = format!(r#"["wrb.fr","ehqUIc",{answer:?},null,null,null,"generic"]"#);
    [
        ")]}'",
        "",
        "512",
        &format!("[{row},[\"di\",42]]"),
        "27",
        "[[\"e\",4]]",
    ]
    .join("\n")
}

/// The server's own list, a few voices, Polaris and Lyra and Nova absent, one brand-new voice.
fn server_answer() -> String {
    let voices = [
        r#"["E20","en","Flare","","sample","female","bye",false,false]"#,
        r#"["orbit","en","Orbit","Energetic \u00b7 Deeper voice",["s"],"male","bye",false,false]"#,
        r#"["koda","en","Koda","Warm \u00b7 Mid-range voice",["s"],"male","bye",false,false]"#,
    ];
    format!("[[{}],[\"E20\",\"en\",\"Hi.\"]]", voices.join(","))
}

fn list_from(answer: &str) -> GoogleVoices {
    GoogleVoices::read(reply_of(answer)).unwrap()
}

#[test]
fn reads_each_voice_in_the_server_order() {
    let list = list_from(&server_answer());
    let ids: Vec<&str> = list
        .voices
        .iter()
        .map(|voice| voice.server_id.as_str())
        .collect();
    assert_eq!(ids, ["E20", "orbit", "koda"]);
    let orbit = &list.voices[1];
    assert_eq!(orbit.name, "Orbit");
    assert_eq!(
        orbit.description.as_deref(),
        Some("Energetic \u{b7} Deeper voice")
    );
    assert_eq!(orbit.sounds_like(), Some(Gender::Male));
    // Flare's empty description is none, not an empty string.
    assert_eq!(list.voices[0].description, None);
}

#[test]
fn a_reply_without_the_answer_row_is_none() {
    for reply in ["", ")]}'\n\n[[\"di\",1]]", "not json at all"] {
        let read = GoogleVoices::read(reply.to_owned());
        assert_eq!(read, Err(ServiceFailure::Unreadable), "{reply:?}");
    }
}

#[test]
fn a_malformed_voice_is_dropped_and_the_rest_kept() {
    let voices = [
        r#"["E20","en"]"#,                                     // too short
        r#"["../else","en","Else","","s","female","bye"]"#,    // bad id
        r#"["vega","en","Vega","Bright","s","female","bye"]"#, // good
    ];
    let answer = format!("[[{}],[\"x\"]]", voices.join(","));
    let list = list_from(&answer);
    let ids: Vec<&str> = list
        .voices
        .iter()
        .map(|voice| voice.server_id.as_str())
        .collect();
    assert_eq!(ids, ["vega"]);
}

#[test]
fn a_hostile_reply_is_cut_down() {
    let long = "x".repeat(500);
    let voice = |index: usize| {
        format!(r#"["v{index}","en","N{index}","{long}",["s"],"neutral","bye",false,false]"#)
    };
    let voices: Vec<String> = (0..MOST_VOICES * 2).map(voice).collect();
    let answer = format!("[[{}],[\"x\"]]", voices.join(","));
    let list = list_from(&answer);
    assert_eq!(list.voices.len(), MOST_VOICES);
    assert_eq!(list.voices[0].description, None);
    assert_eq!(list.voices[0].sounds_like(), None);
}

#[test]
fn a_null_description_or_gender_keeps_the_voice() {
    // A brand-new voice the server states neither a description nor a gender for: both cells are
    // a JSON null. The voice must survive with both fields none, not be dropped.
    let voices = [r#"["koda","en","Koda",null,["s"],null,"bye",false,false]"#];
    let answer = format!("[[{}],[\"x\"]]", voices.join(","));
    let list = list_from(&answer);
    assert_eq!(list.voices.len(), 1);
    assert_eq!(list.voices[0].server_id.as_str(), "koda");
    assert_eq!(list.voices[0].description, None);
    assert_eq!(list.voices[0].gender, None);
    // Nobody guesses its gender.
    assert!(!voice_table(Some(&list)).contains(r#""id":"google-koda","isFemale""#));
}

#[test]
fn an_over_long_name_is_dropped() {
    let long = "x".repeat(500);
    let voices = [
        format!(r#"["big","en","{long}","",["s"],"female","bye",false,false]"#),
        r#"["vega","en","Vega","Bright",["s"],"female","bye",false,false]"#.to_owned(),
    ];
    let answer = format!("[[{}],[\"x\"]]", voices.join(","));
    let list = list_from(&answer);
    let ids: Vec<&str> = list
        .voices
        .iter()
        .map(|voice| voice.server_id.as_str())
        .collect();
    assert_eq!(ids, ["vega"]);
}

/// The voices of `list` as they are listed.
fn names_listed(list: Option<&GoogleVoices>) -> Vec<String> {
    let table: Vec<serde_json::Value> = serde_json::from_str(&voice_table(list)).unwrap();
    table
        .iter()
        .map(|voice| voice["name"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn no_voice_is_listed_that_the_server_never_named() {
    let none: [&str; 0] = [];
    assert_eq!(names_listed(None), none);
    assert_eq!(names_listed(Some(&GoogleVoices::default())), none);
    let list = list_from(&server_answer());
    assert_eq!(names_listed(Some(&list)), ["Flare", "Koda", "Orbit"]);
}

#[test]
fn a_voice_a_later_list_leaves_out_stays_and_is_told_anew_when_it_returns() {
    let first = list_from(&server_answer());
    let voices = [
        r#"["orbit","en","Orbit","Calm",["s"],"male","bye"]"#,
        r#"["ursa","en","Ursa","Engaged",["s"],"female","bye"]"#,
    ];
    let second = list_from(&format!("[[{}]]", voices.join(","))).with_kept(&first);
    assert_eq!(
        names_listed(Some(&second)),
        ["Flare", "Koda", "Orbit", "Ursa"]
    );
    let orbit = second.voices.iter().find(|voice| voice.name == "Orbit");
    assert_eq!(orbit.unwrap().description.as_deref(), Some("Calm"));
}

#[test]
fn a_voice_named_twice_is_one() {
    let voice = r#"["koda","en","Koda","Warm",["s"],"male","bye"]"#;
    let list = list_from(&format!("[[{voice},{voice}]]"));
    assert_eq!(list.voices.len(), 1);
}

#[test]
fn the_cache_comes_back_as_it_was_kept() {
    let list = list_from(&server_answer());
    let kept = list.to_text().unwrap();
    let read = GoogleVoices::from_text(&kept).unwrap();
    assert_eq!(read, list);
    // A broken file is none, and nothing is listed until the server is asked again.
    assert_eq!(GoogleVoices::from_text("{ not json"), None);
}

#[test]
fn a_refused_call_says_why() {
    for (status, failure) in [
        ("[7]", ServiceFailure::NotSignedIn),
        ("[3]", ServiceFailure::Refused),
        ("null", ServiceFailure::Refused),
    ] {
        let row = format!(r#"[["wrb.fr","ehqUIc",null,null,null,{status},"generic"],["di",30]]"#);
        assert_eq!(GoogleVoices::read(row), Err(failure), "{status}");
    }
}

#[test]
fn a_voice_is_listed_under_the_english_the_server_names() {
    let voices = [
        r#"["one","en-GB","One",null,[],null,"bye"]"#,
        r#"["two","fr","Two",null,[],null,"bye"]"#,
    ];
    let list = list_from(&format!("[[{}]]", voices.join(",")));
    let english: Vec<EnglishLocale> = list.voices.iter().map(ServerVoice::english).collect();
    assert_eq!(
        english,
        [EnglishLocale::Britain, EnglishLocale::UnitedStates]
    );
}

#[test]
fn the_servers_words_are_plain_ascii_in_the_table() {
    let voice = r#"["koda","en","Koda","Warm \u00b7 voice",["s"],"male","bye",false,false]"#;
    let table = voice_table(Some(&list_from(&format!("[[{voice}]]"))));
    assert!(table.is_ascii(), "{table}");
    let koda = r#"{"service":"Google","name":"Koda","description":"Warm \u00b7 voice","id":"google-koda","isFemale":false,"english":"en-US","readsAnyLanguage":true,"tag":"\u2063"}"#;
    assert!(table.contains(koda), "{table}");
}

/// Whoever can write into the folder can't get another id into a mark.
#[test]
fn a_kept_list_with_a_broken_id_is_none() {
    let kept = r#"{"voices":[{"server_id":"../x","name":"X","description":null,"gender":null,"language":"en"}]}"#;
    assert_eq!(GoogleVoices::from_text(kept), None);
}
