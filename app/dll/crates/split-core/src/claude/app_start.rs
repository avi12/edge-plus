//! What claude.ai hands each of Claude's apps as it starts, one setting of which lists the voices the
//! app offers, by language. The answer tells of the account too; only the voices are kept of it.

use serde::{Deserialize, Deserializer};

use super::organization::{OrganizationId, fetch_from_site};
use crate::service_network::boundary::HttpMethod;
use crate::service_network::edge_network::ProfileNetwork;
use crate::service_network::exchange::patience::Patience;
use crate::service_network::exchange::request::HttpRequest;
use crate::service_network::failure::ServiceFailure;
use crate::service_network::lenient::{known_entries, known_or_none};
use crate::service_network::site::Site;

/// Every setting of every app is in it.
const MOST_BYTES: usize = 32 * 1024 * 1024;

/// How the answer is asked for: which hash names a setting, and in what form they come.
const START_QUERY: [(&str, &str); 3] = [
    ("statsig_hashing_algorithm", "djb2"),
    ("growthbook_format", "sdk"),
    ("include_system_prompts", "false"),
];

#[derive(Deserialize)]
struct AppStart {
    org_growthbook: Option<Growthbook>,
}

#[derive(Deserialize)]
struct Growthbook {
    features: Option<Features>,
}

/// The settings, of which only one is read. The server names each by the hash of its name alone.
#[derive(Deserialize)]
struct Features {
    /// `mobile_deedee_config`.
    #[serde(default, rename = "3144359428", deserialize_with = "known_or_none")]
    voices: Option<Feature>,
}

/// A setting's value is that of its first rule that has one, else its default.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Feature {
    #[serde(default, deserialize_with = "known_entries")]
    rules: Vec<Rule>,
    #[serde(default, deserialize_with = "known_or_none")]
    default_value: Option<Setting>,
}

#[derive(Deserialize)]
struct Rule {
    /// Missing in a rule that doesn't decide the value.
    #[serde(default, deserialize_with = "stated")]
    force: Option<Stated>,
}

/// The value a rule states, whatever it is.
struct Stated(Option<Setting>);

fn stated<'de, Source: Deserializer<'de>>(source: Source) -> Result<Option<Stated>, Source::Error> {
    known_or_none(source).map(|setting| Some(Stated(setting)))
}

#[derive(Deserialize)]
struct Setting {
    #[serde(default, deserialize_with = "known_or_none")]
    speech_input: Option<SpeechInput>,
}

#[derive(Deserialize)]
struct SpeechInput {
    #[serde(default, deserialize_with = "known_entries")]
    supported_languages: Vec<ReturnedLanguage>,
}

/// The voices for one language: any field may be missing.
#[derive(Deserialize)]
pub(super) struct ReturnedLanguage {
    #[serde(default, deserialize_with = "known_or_none")]
    pub(super) code: Option<String>,
    #[serde(default, deserialize_with = "known_entries")]
    pub(super) voices: Vec<ReturnedVoice>,
}

#[derive(Deserialize)]
pub(super) struct ReturnedVoice {
    #[serde(default, deserialize_with = "known_or_none")]
    pub(super) id: Option<String>,
    #[serde(default, deserialize_with = "known_or_none")]
    pub(super) display_name: Option<String>,
    #[serde(default, deserialize_with = "known_or_none")]
    pub(super) gender: Option<String>,
}

impl Feature {
    fn into_value(self) -> Option<Setting> {
        let mut stated = self.rules.into_iter().filter_map(|rule| rule.force);
        match stated.next() {
            Some(Stated(value)) => value,
            None => self.default_value,
        }
    }
}

impl AppStart {
    fn into_languages(self) -> Option<Vec<ReturnedLanguage>> {
        let setting = self.org_growthbook?.features?.voices?.into_value()?;
        Some(setting.speech_input?.supported_languages)
    }
}

/// Blocks until the languages and their voices are there; none when the server names none.
///
/// # Errors
/// When the server doesn't say.
pub(super) fn fetch_languages(
    network: &ProfileNetwork,
    organization: &OrganizationId,
    patience: &Patience<'_>,
) -> Result<Vec<ReturnedLanguage>, ServiceFailure> {
    let path = format!("/edge-api/bootstrap/{}/app_start", organization.as_str());
    let request = HttpRequest::new(
        Site::Claude,
        HttpMethod::Get,
        &path,
        &START_QUERY,
        MOST_BYTES,
    );
    let start: AppStart = fetch_from_site(network, &request, patience)?.json(patience)?;
    Ok(start.into_languages().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes_in(start: &str) -> Vec<Option<String>> {
        let start: AppStart = serde_json::from_str(start).unwrap();
        let languages = start.into_languages().unwrap_or_default();
        languages
            .into_iter()
            .map(|language| language.code)
            .collect()
    }

    /// As the site's own code names a setting.
    #[test]
    fn the_setting_is_named_by_the_hash_of_its_name() {
        let hash = "mobile_deedee_config".bytes().fold(0_u32, |hash, byte| {
            hash.wrapping_mul(31).wrapping_add(u32::from(byte))
        });
        let start = format!(
            r#"{{"org_growthbook":{{"features":{{"{hash}":{{"defaultValue":{{"speech_input":
              {{"supported_languages":[{{"code":"he"}}]}}}}}}}}}}}}"#
        );
        assert_eq!(codes_in(&start), [Some("he".to_owned())]);
    }

    #[test]
    fn the_first_rule_with_a_value_decides_whatever_the_value_is() {
        let listing =
            |code| format!(r#"{{"speech_input":{{"supported_languages":[{{"code":"{code}"}}]}}}}"#);
        let start = |feature: &str| {
            format!(r#"{{"org_growthbook":{{"features":{{"3144359428":{feature}}}}}}}"#)
        };
        let (hebrew, french) = (listing("he"), listing("fr"));
        let code = |code: &str| vec![Some(code.to_owned())];
        for (feature, codes) in [
            (format!(r#"{{"defaultValue":{hebrew}}}"#), code("he")),
            (
                format!(
                    r#"{{"defaultValue":{hebrew},"rules":[{{"id":"a"}},{{"force":{french}}},{{"force":{hebrew}}}]}}"#
                ),
                code("fr"),
            ),
            (
                format!(r#"{{"defaultValue":{hebrew},"rules":[{{"force":null}}]}}"#),
                Vec::new(),
            ),
            (
                format!(r#"{{"defaultValue":{hebrew},"rules":[{{"force":false}}]}}"#),
                Vec::new(),
            ),
            (
                format!(r#"{{"defaultValue":false,"rules":[{{"force":{french}}}]}}"#),
                code("fr"),
            ),
            ("[]".to_owned(), Vec::new()),
        ] {
            assert_eq!(codes_in(&start(&feature)), codes, "{feature}");
        }
        for start in ["{}", r#"{"org_growthbook":null}"#] {
            assert_eq!(codes_in(start), []);
        }
    }
}
