//! What becomes of the server's replies, and of the list that was kept.

use std::mem;
use std::sync::Mutex;

use super::*;
use crate::voice_lists::SpokenSample;
use crate::voice_lists::voice_table;

/// A full `ehqUIc` reply, framed as the batched endpoint sends it, carrying `answer`.
fn reply_of(answer: &str) -> String {
    let row = format!(r#"["wrb.fr","ehqUIc",{answer:?},null,null,null,"1"]"#);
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
    GoogleVoices::read(reply_of(answer).lines()).unwrap()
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
    assert_eq!(orbit.gender.as_deref(), Some("male"));
    // Flare's empty description is none, not an empty string.
    assert_eq!(list.voices[0].description, None);
}

#[test]
fn a_reply_without_the_answer_row_is_none() {
    for reply in ["", ")]}'\n\n[[\"di\",1]]", "not json at all"] {
        let read = GoogleVoices::read(reply.lines());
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
    let voices: Vec<String> = (0..MOST_ENTRIES * 2).map(voice).collect();
    let answer = format!("[[{}],[\"x\"]]", voices.join(","));
    let list = list_from(&answer);
    assert_eq!(list.voices.len(), MOST_ENTRIES);
    assert_eq!(list.voices[0].description, None);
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

/// The rows of `list` for `language`, as the reader writes them.
fn rows_of(list: &GoogleVoices, language: &str) -> Vec<String> {
    let table: Vec<serde_json::Value> = serde_json::from_str(&voice_table(Some(list))).unwrap();
    let of_language = table.iter().filter(|voice| voice["language"] == language);
    of_language
        .map(|voice| [&voice["name"], &voice["description"]].map(|text| text.as_str().unwrap()))
        .map(|[name, words]| format!("{name}: {words}"))
        .collect()
}

#[test]
fn a_row_has_the_gender_the_words_and_the_accent_by_name() {
    let voices = [
        r#"["orbit","en","Orbit","Energetic \u00b7 Deeper voice",[],"male","bye"]"#,
        r#"["koda","en","Koda",null,[],"neutral","bye"]"#,
        r#"["vega","en","Vega","Bright",[],null,"bye"]"#,
        r#"["one","en","One","Australian Accent \u00b7 Warm",[],"female","bye"]"#,
        r#"["bare","en","Bare",null,[],null,"bye"]"#,
    ];
    let list = list_from(&format!("[[{}]]", voices.join(",")));
    let expected = [
        "Bare: ",
        "Koda: Neutral",
        "One: Female · Warm · Australian Accent",
        "Orbit: Male · Energetic · Deeper voice",
        "Vega: Bright",
    ];
    assert_eq!(rows_of(&list, "en"), expected);
}

#[test]
fn both_answers_for_english_make_one_row_whichever_comes_first() {
    let answer = |language: &str, words: &str| {
        let capella = format!(r#"["capella","{language}","Capella","{words}",[],"female","bye"]"#);
        // Its words are the same in both.
        let orbit = format!(r#"["orbit","{language}","Orbit","Energetic",[],"male","bye"]"#);
        reply_of(&format!("[[{capella},{orbit}]]"))
    };
    let everybodys = answer("en", r"Serene \u00b7 Higher voice");
    let americas = answer("en-US", r"British Accent \u00b7 Higher voice");
    let hebrew = answer("he", "רגוע");
    let list_of = |answers: [&str; 3]| GoogleVoices::read(answers.join("\n").lines()).unwrap();
    for list in [
        list_of([&everybodys, &americas, &hebrew]),
        list_of([&hebrew, &americas, &everybodys]),
    ] {
        let capella = "Capella: Female · Serene · Higher voice · British Accent";
        assert_eq!(rows_of(&list, "en"), [capella, "Orbit: Male · Energetic"]);
        // The words for another language don't name how she says English.
        let in_hebrew = [
            "Capella: Female · רגוע · British Accent",
            "Orbit: Male · Energetic",
        ];
        assert_eq!(rows_of(&list, "he"), in_hebrew);
        let kept = GoogleVoices::from_text(&list.to_text().unwrap()).unwrap();
        assert_eq!(rows_of(&kept, "en"), rows_of(&list, "en"));
    }
}

#[test]
fn a_voice_without_words_is_listed_with_the_accent_that_was_heard() {
    let voices = ["en", "he"].map(|language| {
        let voices = [
            ("E20", "Flare", "female"),
            ("E22", "Polaris", "female"),
            ("E5", "Glow", "male"),
        ];
        let voices = voices.map(|(id, name, gender)| {
            format!(r#"["{id}","{language}","{name}","",[],"{gender}","bye"]"#)
        });
        voices.join(",")
    });
    let mut list = list_from(&format!("[[{}]]", voices.join(",")));
    for (id, english) in [
        ("E20", EnglishLocale::UnitedStates),
        ("E22", EnglishLocale::Britain),
        // Its sound lies between the two.
        ("E5", EnglishLocale::Unstated),
    ] {
        let id = GoogleVoiceId::new(id).unwrap();
        list.heard.insert(id, heard_as(english));
    }
    let rows = [
        "Flare: Female · American Accent",
        "Glow: Male",
        "Polaris: Female · British Accent",
    ];
    assert_eq!(rows_of(&list, "en"), rows);
    assert_eq!(rows_of(&list, "he"), rows);
}

#[test]
fn a_voice_is_kept_once_for_each_language_and_a_language_without_a_list_is_left_out() {
    let english = r#"[[["orbit","en","Orbit","Energetic",["s"],"male","bye"]]]"#;
    let french = r#"[[["orbit","fr","Orbit","Dynamique",["s"],"male","bye"]]]"#;
    let refused = r#"[["wrb.fr","ehqUIc",null,null,null,[3],"3"],["di",30]]"#;
    let reply = [&reply_of(english), refused, &reply_of(french)].join("\n");
    let list = GoogleVoices::read(reply.lines()).unwrap();
    let languages: Vec<Option<LanguageCode>> = list
        .voices
        .iter()
        .map(|voice| voice.language.clone())
        .collect();
    assert_eq!(languages, ["en", "fr"].map(LanguageCode::of_tag));
    let table = voice_table(Some(&list));
    assert!(table.contains(r#""language":"fr""#), "{table}");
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
        assert_eq!(GoogleVoices::read(row.lines()), Err(failure), "{status}");
    }
}

#[test]
fn a_voice_is_listed_under_the_english_whose_accent_the_server_names() {
    let voices = [
        r#"["one","en-US","One","British Accent \u00b7 Higher voice",[],null,"bye"]"#,
        r#"["two","en-US","Two","Bright \u00b7 Higher voice",[],null,"bye"]"#,
        // The words for another language needn't name the accent.
        r#"["one","he","One","Serene",[],null,"bye"]"#,
        // Only the accent itself counts, not words that hold its name.
        r#"["three","en-US","Three","Not a British Accent",[],null,"bye"]"#,
        r#"["four","en-US","Four","",[],null,"bye"]"#,
    ];
    let list = list_from(&format!("[[{}]]", voices.join(",")));
    let british = EnglishLocale::Britain;
    let american = EnglishLocale::UnitedStates;
    let expected = [
        british,
        american,
        british,
        american,
        // Nothing is said of it, and it wasn't heard.
        EnglishLocale::Unstated,
    ];
    assert_eq!(english_of_all(&list), expected);
}

fn english_of_all(list: &GoogleVoices) -> Vec<EnglishLocale> {
    let ids = list.voices.iter().map(|voice| voice.server_id);
    ids.map(|id| list.english_of(id)).collect()
}

#[test]
fn only_a_voice_whose_accent_google_does_not_name_is_heard_and_once() {
    let asked = Mutex::new(Vec::new());
    let sample = |id: GoogleVoiceId, _: &str| {
        asked.lock().unwrap().push(id.as_str().to_owned());
        // Silence, of which no accent can be told.
        Some(SpokenSample {
            sound: vec![0.0; 48_000],
            gender: Some("female".to_owned()),
        })
    };
    let capella = r#"["capella","en-US","Capella","British Accent",[],"female","bye"]"#;
    let hebrew = r#"["orbit","he","Orbit","אנרגטי",[],"male","bye"]"#;
    let answer = server_answer().replacen("[[", &format!("[[{capella},{hebrew},"), 1);
    let mut list = list_from(&answer);
    list.hear(None, &sample);
    let mut heard = mem::take(&mut *asked.lock().unwrap());
    heard.sort();
    assert_eq!(heard, ["E20", "koda", "orbit"]);
    // It stays known in the file and when the list is read anew.
    let kept = GoogleVoices::from_text(&list.to_text().unwrap()).unwrap();
    assert_eq!(kept, list);
    let mut next = list_from(&answer);
    next.hear(Some(&kept), &sample);
    assert_eq!(next, list);
    assert!(asked.lock().unwrap().is_empty());
}

fn heard_as(english: EnglishLocale) -> HeardVoice {
    HeardVoice {
        english,
        gender: None,
    }
}

#[test]
fn a_voice_is_of_the_gender_that_was_heard_where_the_list_says_none() {
    let id = GoogleVoiceId::new("orbit").unwrap();
    let voice = ServerVoice {
        server_id: id,
        name: "Orbit".to_owned(),
        description: Some("Deep \u{B7} British Accent".to_owned()),
        gender: None,
        language: None,
    };
    let mut list = GoogleVoices::of(vec![voice]);
    assert_eq!(list.unheard(), [id], "its gender isn't known");
    list.hear(None, &|_, _| {
        Some(SpokenSample {
            sound: Vec::new(),
            gender: Some("male".to_owned()),
        })
    });
    assert_eq!(list.gender_of(id), Some("male"));
    assert_eq!(list.unheard(), []);
    let table = voice_table(Some(&list));
    let words = r#""description":"Male \u00b7 Deep \u00b7 British Accent""#;
    assert!(table.contains(words), "{table}");
}

#[test]
fn what_was_heard_is_the_english_of_a_voice_without_words() {
    let mut list = list_from(&server_answer());
    let flare = list.voices[0].server_id;
    let british = EnglishLocale::Britain;
    list.heard.insert(flare, heard_as(british));
    let american = EnglishLocale::UnitedStates;
    assert_eq!(english_of_all(&list), [british, american, american]);
}

#[test]
fn a_voice_that_was_heard_has_an_accent_beside_words_that_name_none() {
    let mut list = list_from(&server_answer());
    assert_eq!(
        rows_of(&list, "en")[2],
        "Orbit: Male · Energetic · Deeper voice"
    );
    for (heard, accent) in [
        (EnglishLocale::Britain, "British Accent"),
        (EnglishLocale::UnitedStates, "American Accent"),
        // The sound doesn't tell, and Google's words would name another than America's.
        (EnglishLocale::Unstated, "American Accent"),
    ] {
        let orbit = GoogleVoiceId::new("orbit").unwrap();
        list.heard.insert(orbit, heard_as(heard));
        let row = format!("Orbit: Male · Energetic · Deeper voice · {accent}");
        assert_eq!(rows_of(&list, "en")[2], row, "{heard:?}");
    }
}

#[test]
fn a_voice_that_could_not_be_heard_is_asked_again_with_the_next_list() {
    let mut list = list_from(&server_answer());
    list.hear(None, &|_, _| None);
    assert_eq!(english_of_all(&list)[0], EnglishLocale::Unstated);
    assert!(list.heard.is_empty());
}

#[test]
fn a_list_kept_before_anything_was_heard_is_read() {
    let kept = r#"{"voices":[{"server_id":"E20","name":"Flare","description":null,"gender":null,"language":"en"}]}"#;
    let list = GoogleVoices::from_text(kept).unwrap();
    assert_eq!(english_of_all(&list), [EnglishLocale::Unstated]);
}

#[test]
fn the_servers_words_are_plain_ascii_in_the_table() {
    let voice = r#"["koda","en","Koda","Warm \u00b7 voice",["s"],"male","bye",false,false]"#;
    let table = voice_table(Some(&list_from(&format!("[[{voice}]]"))));
    assert!(table.is_ascii(), "{table}");
    let koda = r#"{"service":"Google","name":"Koda","description":"Male \u00b7 Warm \u00b7 voice","id":"google-koda","isFemale":false,"english":"en-US","language":"en","hasLanguageList":false,"readsAnyLanguage":true,"tag":"\u2063"}"#;
    assert!(table.contains(koda), "{table}");
}

/// Whoever can write into the folder can't get another id into a mark.
#[test]
fn a_kept_list_with_a_broken_id_is_none() {
    let kept = r#"{"voices":[{"server_id":"../x","name":"X","description":null,"gender":null,"language":"en"}]}"#;
    assert_eq!(GoogleVoices::from_text(kept), None);
}

#[test]
fn a_mark_that_is_no_language_leaves_the_voice_without_one() {
    let list = list_from(r#"[[["koda","\"];alert(1)","Koda",null,[],null,"bye"]]]"#);
    assert_eq!(list.voices[0].language, None);
}
