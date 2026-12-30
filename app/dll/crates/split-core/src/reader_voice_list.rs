//! The reader's list of our voices (`reader_prelude.h`): one entry for each voice, whatever the
//! languages of the page and the browser.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::node_script;
use crate::voice_choice::{PickedVoice, VoiceChoice};

const PRELUDE: &str = include_str!("../../../src/voices/edge/reader/reader_prelude.h");
const NOVA: &str = "Nova · Male · Calm\u{2063}";
const POLARIS: &str = "Polaris · Female · British Accent\u{2063}";
const ORBIT: &str = "Orbit · Male · Energetic\u{2064}";
const URSA_MINOR: &str = "Ursa Minor · Female · Bright\u{2064}";
/// A voice of an account.
const AIRY: &str = "Airy · Female\u{2062}";

/// Picks as Edge saved them under the names of today and before.
const SAVED_PICKS: [(&str, Option<&str>); 13] = [
    ("Nova · Male · Bright\u{2063}", Some(NOVA)),
    ("Nova (Bright)\u{2063}", Some(NOVA)),
    ("Nova (Calm) - English (United States)\u{2063}", Some(NOVA)),
    ("Nova\u{2063}", Some(NOVA)),
    ("Google Polaris - English (United Kingdom)", Some(POLARIS)),
    ("Airy (Soft)\u{2062}", Some(AIRY)),
    (
        "Orbit (Energetic · Deeper voice) - Hebrew\u{2064}",
        Some(ORBIT),
    ),
    ("Ursa Minor (Clear) - Hebrew\u{2064}", Some(URSA_MINOR)),
    ("Ursa Minor - English\u{2064}", Some(URSA_MINOR)),
    ("Stating Ursa Minor - English", Some(URSA_MINOR)),
    // It has its name of today, so nothing has to be found.
    (NOVA, None),
    // Of no service that is known.
    ("Nova", None),
    ("Ursa Major (Clear)\u{2064}", None),
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Scenario<'a> {
    source: &'a str,
    page_language: &'a str,
    languages: &'a [&'a str],
    saved: Vec<&'a str>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Shown {
    listed: Vec<Entry>,
    listed_in_private: Vec<String>,
    picked: Vec<Picked>,
    /// The voice that reads the page for a pick of each, made on a page of nobody knows what
    /// language, and made on an English one.
    carried: HashMap<String, Option<String>>,
    carried_from_english: HashMap<String, Option<String>>,
    gone: HashMap<String, Option<String>>,
    chatgpt_picks: ChatgptPicks,
    renamed: HashMap<String, Option<String>>,
    renamed_in_private: HashMap<String, Option<String>>,
    /// The voice of Edge's own that reads the page with each of them saved for it, and with `none`.
    saved_of_edges: HashMap<String, Option<String>>,
    english: HashMap<String, String>,
    text_locale: Option<String>,
    unlisted_language: Option<String>,
}

/// Which voice reads for a pick of `cove` or `juniper`, which are listed, and for one of `gone`, which
/// isn't.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChatgptPicks {
    juniper_in_account: HashMap<String, Option<MarkedReader>>,
    /// `ChatGPT` didn't say which voice the account reads in.
    unknown_account: HashMap<String, Option<MarkedReader>>,
    private_window: HashMap<String, Option<MarkedReader>>,
}

/// A voice that reads, and what its texts are marked with.
#[derive(Debug, Deserialize)]
struct MarkedReader {
    name: String,
    id: String,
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
        saved: SAVED_PICKS.iter().map(|(saved, _)| *saved).collect(),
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
fn a_voice_of_an_account_says_so_in_an_inprivate_window() {
    let listed = run("en", &["en-US"]);
    let names = &listed.listed_in_private;
    let of_account: Vec<&str> = names
        .iter()
        .filter_map(|name| name.strip_suffix('\u{2062}'))
        .collect();
    assert_eq!(of_account, ["Airy · Female · private", "Mellow · private"]);
    assert!(names.iter().any(|name| name == NOVA));
    assert!(listed.listed.iter().any(|entry| entry.name == AIRY));
}

#[test]
fn a_page_lists_the_voices_stated_for_its_language() {
    let stated = |page: &str, languages: &[&str]| {
        let mut names: Vec<String> = Vec::new();
        for entry in run(page, languages).listed {
            if let Some(name) = entry.name.strip_suffix('\u{2064}') {
                names.push(name.to_owned());
            }
        }
        names
    };
    let english = [
        "Capella · Female · Serene · Higher voice · British Accent",
        "Flare · Female · American Accent",
        "Glow · Male",
        "Orbit · Male · Energetic",
        "Pavo",
        "Ursa · Female · Engaged",
        "Ursa Minor · Female · Bright",
    ];
    let hebrew = [
        "Capella · Female · רגוע · British Accent",
        "Orbit · Male · אנרגטי",
    ];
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
    assert_eq!(reader_of("en", "Dana").as_deref(), Some("Dana · English"));
    assert_eq!(reader_of("he", "Dana").as_deref(), Some("Gila · Hebrew"));
    assert_eq!(reader_of("he", "Dan").as_deref(), Some("Gil · Hebrew"));
    assert_eq!(reader_of("en", "Gil").as_deref(), Some("Dan · English"));
    // No woman reads French there, so a man does.
    assert_eq!(reader_of("fr", "Dana").as_deref(), Some("Luc · French"));
}

/// A French voice may be wanted for English pages: it stays for them, and for them alone.
#[test]
fn a_pick_of_another_language_stays_for_the_pages_it_was_made_on() {
    let reader_of = |page: &str, picked: &str| {
        let name = run(page, &["en-US"]).carried_from_english[picked].clone();
        name.map(|name| name.trim_end_matches('\u{2061}').to_owned())
    };
    assert_eq!(reader_of("en", "Gil").as_deref(), Some("Gil · Hebrew"));
    assert_eq!(reader_of("en-GB", "Gil").as_deref(), Some("Gil · Hebrew"));
    assert_eq!(reader_of("fr", "Gil").as_deref(), Some("Luc · French"));
    assert_eq!(reader_of("he", "Gil").as_deref(), Some("Gil · Hebrew"));
}

#[test]
fn the_voices_of_the_pages_own_country_come_first() {
    let reader_of = |page: &str, languages: &[&str]| {
        let name = run(page, languages).carried["Dana"].clone().unwrap();
        name.trim_end_matches('\u{2061}').to_owned()
    };
    assert_eq!(reader_of("fr-CA", &["en-US"]), "Luc · French (Canada)");
    assert_eq!(reader_of("fr-FR", &["en-US"]), "Luc · French");
    assert_eq!(
        reader_of("fr", &["en-US", "fr-CA"]),
        "Luc · French (Canada)"
    );
    assert_eq!(reader_of("es", &["en-US"]), "Eva · Spanish");
    assert_eq!(
        reader_of("es-MX", &["en-US"]),
        "Elsa · Spanish (Latin America)"
    );
}

#[test]
fn norwegian_is_one_language_whichever_code_a_page_has_for_it() {
    for page in ["no", "nb", "nb-NO", "nn"] {
        let shown = run(page, &["en-US"]);
        let kari = shown
            .listed
            .iter()
            .find(|voice| voice.name.starts_with("Kari"));
        assert_eq!(
            kari.map(|voice| voice.lang.as_str()),
            Some("nb-NO"),
            "{page}"
        );
        let reader = shown.carried["Dana"].as_deref();
        assert!(
            reader.is_some_and(|name| name.starts_with("Kari")),
            "{page}"
        );
    }
}

#[test]
fn a_voice_no_longer_listed_gives_way_to_the_first_of_its_service() {
    let reader_of = |page: &str, service: &str| run(page, &["en-US"]).gone[service].clone();
    assert_eq!(reader_of("en", "google").as_deref(), Some(NOVA));
    assert_eq!(reader_of("he", "google").as_deref(), Some(NOVA));
    let hebrew = reader_of("he", "speaking");
    assert!(hebrew.is_some_and(|name| name.starts_with("Gila")));
    // A service with no list offers no other voice, and nobody else's voice is taken.
    assert_eq!(reader_of("en", "unlisted"), None);
}

/// Reading in another of `ChatGPT`'s voices sets that voice in the user's account, so one that is
/// gone gives way to the account's own only.
#[test]
fn a_chatgpt_voice_no_longer_listed_gives_way_to_the_one_set_in_the_account() {
    let picks = run("en", &["en-US"]).chatgpt_picks;
    let reader_of = |picks: &HashMap<String, Option<MarkedReader>>, pick: &str| {
        let reader = picks[pick].as_ref();
        reader.map(|reader| (reader.name.clone(), reader.id.clone()))
    };
    let reader = |name: &str, id: &str| Some((format!("{name}\u{2060}"), id.to_owned()));
    let known = |pick| reader_of(&picks.juniper_in_account, pick);
    assert_eq!(known("cove"), reader("Cove", "chatgpt-cove"));
    // The same voice twice: picked, it is set in the account again when it has to be, and in the place
    // of another it never is.
    assert_eq!(known("juniper"), reader("Juniper", "chatgpt-juniper"));
    assert_eq!(known("gone"), reader("Juniper", "chatgpt-*"));
    let unknown = |pick| reader_of(&picks.unknown_account, pick);
    assert_eq!(unknown("cove"), reader("Cove", "chatgpt-cove"));
    assert_eq!(unknown("gone"), None);
    // An InPrivate window's text goes to an account only after a pick made there.
    assert_eq!(reader_of(&picks.private_window, "gone"), None);
}

/// Edge knows a voice by its name alone, so two of one name would be one.
#[test]
fn voices_picked_by_language_name_it_and_are_listed_on_every_page_its_own_first() {
    let listed = |page| {
        let mut names = Vec::new();
        for entry in run(page, &["en-US"]).listed {
            if let Some(name) = entry.name.strip_suffix('\u{2061}') {
                names.push(name.to_owned());
            }
        }
        names
    };
    let french = listed("fr");
    let others = [
        "Dan · English",
        "Dana · English",
        "Gila · Hebrew",
        "Gil · Hebrew",
        "Eva · Spanish",
        "Elsa · Spanish (Latin America)",
    ];
    assert_eq!(french[..2], ["Luc · French", "Luc · French (Canada)"]);
    assert_eq!(french[2..8], others);
    // There is none for Japanese, so English stands in.
    let japanese = listed("ja");
    assert_eq!(japanese[..2], ["Dan · English", "Dana · English"]);
    assert_eq!(japanese.len(), french.len());
}

#[test]
fn the_fallback_follows_the_text_language() {
    assert_eq!(run("he", &["en-US"]).text_locale.as_deref(), Some("he-IL"));
    assert_eq!(run("fr", &["en-US"]).text_locale.as_deref(), Some("fr-FR"));
    assert_eq!(run("en", &["en-US"]).text_locale.as_deref(), Some("en-US"));
}

#[test]
fn a_voice_of_edges_own_is_one_for_the_page() {
    let reads = |page, saved: &str| run(page, &["en-US"]).saved_of_edges[saved].clone();
    let ava = "Microsoft Ava - en-US";
    let hila = "Microsoft Hila - he-IL";
    assert_eq!(reads("he", ava).as_deref(), Some(hila));
    assert_eq!(reads("he", "none").as_deref(), Some(hila));
    assert_eq!(reads("en", hila).as_deref(), Some(ava));
    assert_eq!(
        reads("en-GB", hila).as_deref(),
        Some("Microsoft Sonia - en-GB")
    );
    let zira = "Microsoft Zira";
    assert_eq!(reads("en", zira).as_deref(), Some(zira), "it reads English");
    assert_eq!(
        reads("no", ava).as_deref(),
        Some("Microsoft Pernille - nb-NO")
    );
    assert_eq!(reads("ja", ava), None);
}

#[test]
fn a_saved_pick_finds_its_voice_under_the_new_name() {
    let english = run("en", &["en-US"]);
    for (saved, expected) in SAVED_PICKS {
        assert_eq!(english.renamed[saved].as_deref(), expected, "{saved}");
        // An InPrivate window's text goes to an account only after a pick made there.
        let in_private = expected.filter(|name| *name != AIRY);
        let found = english.renamed_in_private[saved].as_deref();
        assert_eq!(found, in_private, "{saved}");
    }
    let hebrew = run("he", &["en-US"]).renamed;
    let orbit = hebrew["Orbit (Energetic · Deeper voice) - Hebrew\u{2064}"].as_deref();
    assert_eq!(orbit, Some("Orbit · Male · אנרגטי\u{2064}"));
    // A voice of one English only reads no Hebrew page.
    assert_eq!(hebrew["Google Polaris - English (United Kingdom)"], None);
}

#[test]
fn a_pick_is_kept_by_id_and_given_back_where_the_voice_reads_the_page() {
    let back_of = |page: &str, pick: VoiceChoice| {
        let listed = run(page, &["he-IL", "en-US"]);
        let mut picked = listed.picked.into_iter();
        picked.find(|one| one.pick == pick).and_then(|one| one.back)
    };
    let pick_of = |voice| VoiceChoice {
        voice,
        page_language: None,
    };
    let nova = pick_of(PickedVoice::Added("google-nova".to_owned()));
    let polaris = pick_of(PickedVoice::Added("google-E22".to_owned()));
    let hila = pick_of(PickedVoice::Edges("Microsoft Hila - he-IL".to_owned()));
    assert_eq!(back_of("he", nova.clone()).as_deref(), Some(NOVA));
    assert_eq!(back_of("en", nova).as_deref(), Some(NOVA));
    // It reads no Hebrew, but another voice of the service does.
    assert_eq!(back_of("he", polaris.clone()).as_deref(), Some(NOVA));
    assert_eq!(back_of("en", polaris).as_deref(), Some(POLARIS));
    assert!(back_of("he", hila.clone()).is_some());
    assert_eq!(back_of("en", hila), None);
}
