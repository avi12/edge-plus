//! The script that runs in a page of gemini.google.com and the code that drives it, against a
//! made-up service. [`NodePage`] fails the test when a token leaves the page.

use serde::Deserialize;

use super::voice_list::GoogleVoices;
use crate::service_page::failure::ServiceFailure;
use crate::service_page::messages::RequestId;
use crate::service_page::node_page::NodePage;
use crate::stop::StopSource;
use crate::voice_lists::language_code::LanguageCode;
use crate::voice_lists::{fetch_voices, voice_table};

/// What reached the service.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Received {
    method: String,
    path: String,
    query: Query,
    has_token: bool,
    /// The batched calls, as they were sent.
    calls: Option<String>,
    is_redirect_refused: bool,
}

#[derive(Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Query {
    rpcids: Option<String>,
    #[serde(rename = "source-path")]
    source_path: Option<String>,
    #[serde(rename = "bl")]
    build: Option<String>,
    #[serde(rename = "f.sid")]
    session: Option<String>,
    #[serde(rename = "hl")]
    language: Option<String>,
    #[serde(rename = "rt")]
    framing: Option<String>,
}

fn fetch_from(scenario: &str) -> (Result<GoogleVoices, ServiceFailure>, Vec<Received>) {
    let page = NodePage::open("google/asking/fake_page.mjs", scenario);
    let languages = ["fr", "en"].map(|tag| LanguageCode::of_tag(tag).unwrap());
    let stop = StopSource::new().token();
    let list = fetch_voices(&page, RequestId(1), languages.to_vec(), &stop);
    (list, page.report("reportRequests()"))
}

#[test]
fn a_signed_in_page_lists_the_voices_and_does_nothing_else() {
    let (list, received) = fetch_from("signedIn");
    let table = voice_table(Some(&list.unwrap()));
    assert!(table.contains(r#""id":"google-koda""#), "{table}");
    // Only what the server named is listed.
    assert!(!table.contains("Polaris"), "{table}");
    let [app, call] = received.as_slice() else {
        panic!("two requests are all it takes: {received:?}");
    };
    assert_eq!((app.method.as_str(), app.path.as_str()), ("GET", "/app"));
    assert_eq!(app.query, Query::default());
    let some = |text: &str| Some(text.to_owned());
    let expected = Received {
        method: "POST".to_owned(),
        path: "/_/BardChatUi/data/batchexecute".to_owned(),
        query: Query {
            rpcids: some("ehqUIc"),
            source_path: some("/app"),
            build: some("build-1"),
            session: some("-42"),
            language: some("en"),
            framing: some("c"),
        },
        has_token: true,
        // The calls that read the list, in Gemini's language, a page's and the browser's other one,
        // English as everybody's and as America's, and none that writes a setting.
        calls: some(
            r#"[[["ehqUIc","[\"en\",true]",null,"1"],["ehqUIc","[\"en-US\",true]",null,"2"],["ehqUIc","[\"fr\",true]",null,"3"],["ehqUIc","[\"he\",true]",null,"4"]]]"#,
        ),
        is_redirect_refused: true,
    };
    assert_eq!(*call, expected);
}

#[test]
fn what_goes_wrong() {
    for (scenario, failure, request_count) in [
        ("signedOut", ServiceFailure::NotSignedIn, 1),
        ("signedOutMeanwhile", ServiceFailure::NotSignedIn, 2),
        ("appRefused", ServiceFailure::Refused, 1),
        ("callRefused", ServiceFailure::Refused, 2),
        ("pageInsteadOfAnswer", ServiceFailure::Refused, 2),
        ("offline", ServiceFailure::Closed, 1),
        ("elsewhere", ServiceFailure::Closed, 0),
    ] {
        let (list, received) = fetch_from(scenario);
        assert_eq!(list, Err(failure), "{scenario}");
        assert_eq!(received.len(), request_count, "{scenario}");
    }
}
