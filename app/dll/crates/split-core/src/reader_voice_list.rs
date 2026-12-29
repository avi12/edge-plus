//! The reader's list of our voices (`reader_prelude.h`): one entry for each voice, whatever the
//! languages of the page and the browser.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::node_script;
use crate::voice_choice::VoiceChoice;

const PRELUDE: &str = include_str!("../../../src/voices/edge/reader/reader_prelude.h");
const NOVA: &str = "Nova (Calm) - en-US\u{2063}";
const POLARIS: &str = "Polaris - en-GB\u{2063}";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Scenario<'a> {
    source: &'a str,
    page_language: &'a str,
    languages: &'a [&'a str],
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Shown {
    listed: Vec<Entry>,
    picked: Vec<Picked>,
    carried: HashMap<String, Option<String>>,
    renamed: Vec<Option<String>>,
    renamed_in_private: Vec<Option<String>>,
    english: HashMap<String, String>,
    text_locale: Option<String>,
    unlisted_language: Option<String>,
}

/// What a pick of one listed voice is kept as, and the voice that gives back.
#[derive(Debug, Deserialize)]
struct Picked {
    pick: VoiceChoice,
    back: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Entry {
    name: String,
    lang: String,
}

/// The text of the list script: what is between the first `R"js(` after its comment and `)js"`.
fn voice_list_source() -> &'static str {
    let from = PRELUDE
        .find("const listOurVoices")
        .expect("the list script");
    let rest = &PRELUDE[from..];
    &rest[..rest.find(")js\"").expect("the end of the raw string")]
}

fn run(page_language: &str, languages: &[&str]) -> Shown {
    let scenario = Scenario {
        source: voice_list_source(),
        page_language,
        languages,
    };
    node_script::ask("reader_voice_list.mjs", &[], &scenario).expect("the list tells what it shows")
}

fn ours(listed: &Shown) -> Vec<(&str, &str)> {
    listed
        .listed
        .iter()
        .filter(|entry| entry.name.ends_with('\u{2063}'))
        .map(|entry| (entry.name.as_str(), entry.lang.as_str()))
        .collect()
}

#[test]
fn a_voice_is_listed_once_with_the_same_name_on_every_page() {
    for page in ["he", "fr", "en", "ja"] {
        let listed = run(page, &["he-IL", "en-US", "fr-FR"]);
        let names: Vec<&str> = ours(&listed).iter().map(|(name, _)| *name).collect();
        assert_eq!(names, [NOVA, POLARIS], "{page}");
    }
}

#[test]
fn a_multilingual_voice_follows_the_page_so_edge_restores_a_pick() {
    let langs = |page| {
        let listed = run(page, &["he-IL", "en-US", "fr-FR"]);
        ours(&listed)
            .iter()
            .map(|(_, lang)| lang.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(langs("he"), ["he-IL", "en-GB"]);
    assert_eq!(langs("fr"), ["fr-FR", "en-GB"]);
    assert_eq!(langs("en"), ["en-US", "en-GB"]);
    assert_eq!(langs("ja"), ["en-US", "en-GB"]);
}

#[test]
fn a_name_says_nothing_the_box_already_says() {
    let listed = run("he", &["he-IL"]);
    let names: Vec<&str> = ours(&listed).iter().map(|(name, _)| *name).collect();
    assert_eq!(names, [NOVA, POLARIS]);
    let is_repeating = |name: &&str| name.contains("Google") || name.contains("Multilingual");
    assert!(!names.iter().any(is_repeating));
}

#[test]
fn an_english_that_every_voice_of_a_service_has_is_in_no_name() {
    let listed = run("en", &["en-US"]);
    let names: Vec<&str> = listed
        .listed
        .iter()
        .map(|entry| entry.name.as_str())
        .filter(|name| name.ends_with('\u{2062}'))
        .collect();
    assert_eq!(names, ["Airy\u{2062}", "Mellow\u{2062}"]);
}

#[test]
fn a_page_lists_the_voices_stated_for_its_language_and_says_which_it_is() {
    let stated = |page: &str, languages: &[&str]| {
        let mut names: Vec<String> = Vec::new();
        for entry in run(page, languages).listed {
            if let Some(name) = entry.name.strip_suffix('\u{2064}') {
                names.push(name.to_owned());
            }
        }
        names
    };
    // Of English, a name says which.
    let english = [
        "Capella (British Accent) - English (United Kingdom)",
        "Flare (Female) - English (United States)",
        "Glow (Male) - English",
        "Orbit (Energetic) - English (United States)",
        "Pavo (Female) - English (United Kingdom)",
        "Ursa (Engaged) - English (United States)",
    ];
    let hebrew = ["Lyra (ברור) - Hebrew", "Orbit (אנרגטי) - Hebrew"];
    assert_eq!(stated("en", &["en-US", "he"]), english);
    assert_eq!(stated("he", &["en-US", "he"]), hebrew);
    // The service states no list for Japanese: the browser's own languages decide.
    assert_eq!(stated("ja", &["en-US", "he"]), english);
    assert_eq!(stated("ja", &["fr-FR", "en-US"]).len(), english.len());
}

#[test]
fn an_accent_moves_no_voice_and_ours_come_behind_microsofts() {
    let listed = run("en", &["en-US"]).listed;
    let place_of = |start: &str| {
        listed
            .iter()
            .position(|entry| entry.name.starts_with(start))
    };
    let places = ["Microsoft Ava", "Orbit", "Pavo", "Ursa", "Microsoft Hila"].map(place_of);
    assert!(places.is_sorted() && places[0].is_some(), "{places:?}");
}

#[test]
fn a_voice_of_unknown_english_reads_with_that_of_the_browser() {
    let english_of = |id: &str, languages: &[&str]| run("en", languages).english[id].clone();
    assert_eq!(english_of("stating-E5", &["en-GB"]), "en-GB");
    assert_eq!(english_of("stating-E5", &["he-IL"]), "en-US");
    // What is known of a voice doesn't follow the browser.
    assert_eq!(english_of("stating-E20", &["en-GB"]), "en-US");
}

#[test]
fn a_language_the_service_was_not_asked_for_is_told() {
    let unlisted = |page| run(page, &["en-US"]).unlisted_language;
    assert_eq!(unlisted("ja-JP").as_deref(), Some("ja"));
    assert_eq!(unlisted("he"), None);
    assert_eq!(unlisted("en-GB"), None);
    assert_eq!(unlisted(""), None);
    // One service has a voice for French, another was not asked for any.
    assert_eq!(unlisted("fr").as_deref(), Some("fr"));
}

#[test]
fn a_pick_stands_for_the_most_like_it_on_a_page_of_another_language() {
    let reader_of = |page: &str, picked: &str| {
        let name = run(page, &["en-US"]).carried[picked].clone();
        name.map(|name| name.trim_end_matches('\u{2061}').to_owned())
    };
    assert_eq!(reader_of("en", "Dana").as_deref(), Some("Dana - English"));
    assert_eq!(reader_of("he", "Dana").as_deref(), Some("Gila - Hebrew"));
    assert_eq!(reader_of("he", "Dan").as_deref(), Some("Gil - Hebrew"));
    assert_eq!(reader_of("en", "Gil").as_deref(), Some("Dan - English"));
    // No woman reads French there, so the man does.
    let luc = "Luc - French (Canada)";
    assert_eq!(reader_of("fr", "Dana").as_deref(), Some(luc));
}

#[test]
fn the_fallback_follows_the_text_language() {
    assert_eq!(run("he", &["en-US"]).text_locale.as_deref(), Some("he-IL"));
    assert_eq!(run("fr", &["en-US"]).text_locale.as_deref(), Some("fr-FR"));
    assert_eq!(run("en", &["en-US"]).text_locale.as_deref(), Some("en-US"));
}

#[test]
fn a_saved_pick_finds_its_voice_under_the_new_name() {
    let airy = "Airy\u{2062}";
    let expected = |names: [Option<&str>; 6]| names.map(|name| name.map(str::to_owned));
    let english = run("en", &["en-US"]);
    assert_eq!(
        english.renamed,
        expected([
            Some(NOVA),
            Some(POLARIS),
            Some(airy),
            None,
            None,
            Some(NOVA)
        ])
    );
    // A voice of one English only reads no Hebrew page.
    let hebrew = run("he", &["en-US"]).renamed;
    assert_eq!(
        hebrew,
        expected([Some(NOVA), None, Some(airy), None, None, Some(NOVA)])
    );
    // An InPrivate window's text goes to an account only after a pick made there.
    assert_eq!(
        english.renamed_in_private,
        expected([Some(NOVA), Some(POLARIS), None, None, None, Some(NOVA)])
    );
}

#[test]
fn a_pick_is_kept_by_id_and_given_back_where_the_voice_reads_the_page() {
    let back_of = |page: &str, pick: VoiceChoice| {
        let listed = run(page, &["he-IL", "en-US"]);
        let mut picked = listed.picked.into_iter();
        picked.find(|one| one.pick == pick).and_then(|one| one.back)
    };
    let nova = VoiceChoice::Added("google-nova".to_owned());
    let polaris = VoiceChoice::Added("google-E22".to_owned());
    let hila = VoiceChoice::Edges("Microsoft Hila - he-IL".to_owned());
    assert_eq!(back_of("he", nova.clone()).as_deref(), Some(NOVA));
    assert_eq!(back_of("en", nova).as_deref(), Some(NOVA));
    // It reads no Hebrew, but another voice of the service does.
    assert_eq!(back_of("he", polaris.clone()).as_deref(), Some(NOVA));
    assert_eq!(back_of("en", polaris).as_deref(), Some(POLARIS));
    assert!(back_of("he", hila.clone()).is_some());
    assert_eq!(back_of("en", hila), None);
}
