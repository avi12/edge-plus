//! The asking of gemini.google.com, against a made-up service.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::*;
use crate::google::voice_list::GoogleVoices;
use crate::service_network::boundary::Cookies;
use crate::service_network::testing::fake_edge::{
    FakeNetwork, FakeService, Line, Received, SCRIPT_ORIGIN,
};
use crate::stop::StopSource;
use crate::voice_lists::{ServiceVoices, fetch_voices, voice_table};

const TOKEN: &str = "secret-token-1";
const VISITORS_SCRIPT: &str = r#"a=[{name:"lyra",label:"Lyra",description:"Bright"}]"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scenario {
    SignedIn,
    SignedOut,
    /// The list for visitors is no longer where it was.
    SignedOutWithoutList,
    /// The sign-in ended after the page was made.
    SignedOutMeanwhile,
    AppRefused,
    CallRefused,
    /// The app in place of the answer; it holds the token.
    PageInsteadOfAnswer,
    Offline,
}

fn app_with(values: &Value) -> String {
    format!("<script>window.WIZ_global_data = {values};</script>")
}

fn signed_in_app() -> String {
    app_with(&json!({ "cfb2h": "build-1", "FdrFJe": "-42", "SNlM0e": TOKEN, "TuX5cc": "en" }))
}

/// The token stands on a line of its own, which is passed over.
fn answer_with(list: Option<&str>, status: &Value) -> String {
    let answer = json!([
        ["wrb.fr", "ehqUIc", list, null, null, status, "generic"],
        ["di", 42]
    ]);
    let other = json!([["e", 4, null, null, TOKEN]]);
    format!(")]}}'\n\n512\n{answer}\n25\n{other}")
}

impl FakeService for Scenario {
    fn answer(&self, request: &Received, line: &Line) {
        let is_app = request.path == "/app";
        match self {
            Self::Offline => line.break_off(),
            Self::AppRefused => line.answer(500, "", TOKEN),
            Self::SignedOut if request.path == "/js/d=0/m=hhkX1d" => {
                assert_eq!(request.cookies, Cookies::None);
                line.answer(200, "", VISITORS_SCRIPT);
            }
            Self::SignedOut | Self::SignedOutWithoutList => {
                let app = app_with(&json!({ "cfb2h": "build-1", "FdrFJe": "-42" }));
                let script = format!(r#"<script src="{SCRIPT_ORIGIN}/js/d=1/m=_b"></script>"#);
                line.answer(200, "", &(app + &script));
            }
            _ if is_app => line.answer(200, "", &signed_in_app()),
            Self::PageInsteadOfAnswer => line.answer(200, "", &signed_in_app()),
            Self::CallRefused => line.answer(400, "", TOKEN),
            Self::SignedOutMeanwhile => line.answer(200, "", &answer_with(None, &json!([7]))),
            Self::SignedIn => {
                let list = json!([
                    [
                        [
                            "orbit",
                            "en",
                            "Orbit",
                            "Energetic",
                            ["a sample"],
                            "male",
                            "bye"
                        ],
                        [
                            "koda",
                            "en",
                            "Koda",
                            null,
                            ["a sample"],
                            null,
                            "bye",
                            false,
                            false
                        ],
                    ],
                    ["orbit", "en", "Hi."],
                ]);
                line.answer(200, "", &answer_with(Some(&list.to_string()), &Value::Null));
            }
        }
    }
}

fn tag(name: &str) -> LanguageTag {
    LanguageTag::try_from(name.to_owned()).unwrap()
}

fn fetch_from(scenario: Scenario) -> (Result<GoogleVoices, ServiceFailure>, Vec<Received>) {
    let network = FakeNetwork::of(scenario);
    let languages = ["fr", "en", "en-US", "he", "en"].map(tag);
    let stop = StopSource::new().token();
    let list = fetch_voices(&network.profile(), &languages, &stop);
    assert!(network.is_idle());
    (list, network.received())
}

#[test]
fn a_signed_in_account_lists_the_voices_and_nothing_else_is_done() {
    let (list, received) = fetch_from(Scenario::SignedIn);
    let table = voice_table(Some(&list.unwrap()));
    assert!(table.contains(r#""id":"google-koda""#), "{table}");
    // Only what the server named is listed.
    assert!(!table.contains("Polaris"), "{table}");
    let [app, call] = received.as_slice() else {
        panic!("two requests are all it takes: {received:?}");
    };
    assert_eq!((app.method, app.path.as_str()), (HttpMethod::Get, "/app"));
    assert!(app.query.is_empty());
    assert_eq!(call.method, HttpMethod::Post);
    assert_eq!(call.path, "/_/BardChatUi/data/batchexecute");
    let owned = |(name, value): (&str, &str)| (name.to_owned(), value.to_owned());
    let query = [
        ("rpcids", "ehqUIc"),
        ("source-path", "/app"),
        ("bl", "build-1"),
        ("f.sid", "-42"),
        ("hl", "en"),
        ("rt", "c"),
    ];
    assert_eq!(call.query, BTreeMap::from(query.map(owned)));
    // The calls that read the list, in Gemini's language, a page's and the browser's other one,
    // English as everybody's and as America's, and none that writes a setting.
    let calls = r#"[[["ehqUIc","[\"en\",true]",null,"1"],["ehqUIc","[\"en-US\",true]",null,"2"],["ehqUIc","[\"fr\",true]",null,"3"],["ehqUIc","[\"he\",true]",null,"4"]]]"#;
    let form = [("f.req", calls), ("at", TOKEN)];
    assert_eq!(call.form(), BTreeMap::from(form.map(owned)));
}

#[test]
fn a_visitor_gets_the_voices_that_the_page_has_for_one() {
    let (list, received) = fetch_from(Scenario::SignedOut);
    let list = list.unwrap();
    assert!(list.is_of_visitor());
    let table = voice_table(Some(&list));
    assert!(table.contains(r#""id":"google-lyra""#), "{table}");
    assert!(!table.contains(r#""language":"#), "{table}");
    assert_eq!(received.len(), 2);
    let (list, _) = fetch_from(Scenario::SignedIn);
    assert!(!list.unwrap().is_of_visitor());
}

#[test]
fn what_goes_wrong() {
    for (scenario, failure, request_count) in [
        (
            Scenario::SignedOutWithoutList,
            ServiceFailure::NotSignedIn,
            2,
        ),
        (Scenario::SignedOutMeanwhile, ServiceFailure::NotSignedIn, 2),
        (Scenario::AppRefused, ServiceFailure::Refused, 1),
        (Scenario::CallRefused, ServiceFailure::Refused, 2),
        (Scenario::PageInsteadOfAnswer, ServiceFailure::Refused, 2),
        (Scenario::Offline, ServiceFailure::Closed, 1),
    ] {
        let (list, received) = fetch_from(scenario);
        assert_eq!(list, Err(failure), "{scenario:?}");
        assert_eq!(received.len(), request_count, "{scenario:?}");
    }
}

#[test]
fn each_language_is_asked_for_once_and_english_when_none_is_known() {
    let asked = |gemini: Option<&str>, wanted: &[&str]| {
        let wanted: Vec<LanguageTag> = wanted.iter().copied().map(tag).collect();
        let languages = languages_to_ask_for(gemini.map(tag).as_ref(), &wanted);
        languages
            .iter()
            .map(|tag| tag.as_str().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(asked(Some("fr"), &["fr-CA", "he"]), ["fr", "he"]);
    assert_eq!(asked(None, &["pt-BR", "pt-PT"]), ["pt-BR"]);
    assert_eq!(asked(None, &[]), ["en"]);
    // Gemini in Hebrew states the code that was given up long ago.
    assert_eq!(asked(Some("iw"), &["he-IL"]), ["iw"]);
    let calls = calls_for(&[tag("en-GB")]).unwrap();
    assert!(calls.contains(r#"[\"en\",true]"#), "{calls}");
    assert!(calls.contains(r#"[\"en-US\",true]"#), "{calls}");
}
