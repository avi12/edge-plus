//! The voices Gemini offers a visitor. The call that lists an account's voices turns one without a
//! sign-in away, but the script of Gemini Live's page has a list of its own, with fewer of them. It is in
//! English whatever the page's language, and says no gender.

use super::app_page::{AppPage, attribute_in, fetch_from_site};
use super::voice_list::ServerVoice;
use super::voices::GoogleVoiceId;
use crate::service_network::edge_network::ProfileNetwork;
use crate::service_network::exchange::patience::Patience;
use crate::service_network::exchange::request::HttpRequest;
use crate::service_network::failure::ServiceFailure;
use crate::service_network::public_address::PublicAddress;
use crate::service_network::site::Site;
use crate::voice_lists::kept_words;

/// The page names one script, which has what all its parts share; the same address with another
/// name has another part.
const SHARED_PART: &str = "/m=_b";
/// Google's name for the part with Gemini Live's page.
const LIVE_PART: &str = "/m=hhkX1d";
/// A part comes with all it needs, or, eight times smaller, alone.
const WITH_ALL_IT_NEEDS: &str = "/d=1/";
const ALONE: &str = "/d=0/";
/// Google's scripts are nowhere else.
const SCRIPTS_DOMAIN: &str = "gstatic.com";
/// It has half of one.
const MOST_BYTES: usize = 8 * 1024 * 1024;

/// Blocks until the voices are there that the script of `page` names.
///
/// # Errors
/// When there are none: the script is another than it was, or can't be had.
pub(super) fn fetch(
    network: &ProfileNetwork,
    page: &AppPage,
    patience: &Patience<'_>,
) -> Result<Vec<ServerVoice>, ServiceFailure> {
    let address = script_address(page.html()).ok_or(ServiceFailure::Unreadable)?;
    let request = HttpRequest::of_public(Site::Gemini, &address, MOST_BYTES);
    let script = fetch_from_site(network, &request, patience)?.whole(patience)?;
    let voices: Vec<ServerVoice> = voices_in(script.as_text()).collect();
    if voices.is_empty() {
        return Err(ServiceFailure::Unreadable);
    }
    Ok(voices)
}

fn script_address(html: &str) -> Option<PublicAddress> {
    let mut scripts = html.split("<script").skip(1);
    let shared = scripts.find_map(|script| {
        let address = attribute_in(script.split('>').next()?, "src")?;
        address.contains(SHARED_PART).then_some(address)
    })?;
    let live = shared
        .replace(WITH_ALL_IT_NEEDS, ALONE)
        .replace(SHARED_PART, LIVE_PART);
    PublicAddress::new(live).filter(|address| address.is_within(SCRIPTS_DOMAIN))
}

fn voices_in(script: &str) -> impl Iterator<Item = ServerVoice> {
    script.split("{name:").skip(1).filter_map(read_voice)
}

/// `"<id>",label:"<name>",description:"<words>"}`, with a line break after any comma.
fn read_voice(entry: &str) -> Option<ServerVoice> {
    let (id, rest) = text_at(entry)?;
    let (name, rest) = text_at(value_of("label:", rest)?)?;
    let (description, rest) = text_at(value_of("description:", rest)?)?;
    if !rest.starts_with('}') {
        return None;
    }
    Some(ServerVoice {
        server_id: GoogleVoiceId::new(&id)?,
        name: kept_words(Some(name))?,
        description: kept_words(Some(description)),
        gender: None,
        language: None,
    })
}

fn value_of<'script>(key: &str, rest: &'script str) -> Option<&'script str> {
    rest.strip_prefix(',')?.trim_start().strip_prefix(key)
}

/// The text that `script` starts with, and what follows it.
fn text_at(script: &str) -> Option<(String, &str)> {
    let mut texts = serde_json::Deserializer::from_str(script).into_iter::<String>();
    let text = texts.next()?.ok()?;
    Some((text, script.get(texts.byte_offset()..)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_voices_stand_among_other_things() {
        let script = concat!(
            r#"a={name:"x"};b={name:c,label:"d",description:"e"};v=[{name:"orbit","#,
            "\n",
            r#"label:"Orbit",description:"Energetic \u00b7 Deeper voice"},{name:"bare",label:"Bare",description:""},"#,
            r#"{name:"../x",label:"Bad",description:"x"},{name:"more",label:"More",description:"x",b:1}]"#
        );
        let voices: Vec<_> = voices_in(script)
            .map(|voice| (voice.name, voice.description))
            .collect();
        let words = "Energetic \u{b7} Deeper voice".to_owned();
        assert_eq!(
            voices,
            [("Orbit".to_owned(), Some(words)), ("Bare".to_owned(), None)]
        );
    }

    #[test]
    fn the_script_is_the_part_of_gemini_live_from_googles_server() {
        let address = |source: &str| {
            let html =
                format!(r#"<script>a</script><script nonce="n" src="{source}" async></script>"#);
            script_address(&html).map(|address| address.as_str().to_owned())
        };
        assert_eq!(
            address("https://www.gstatic.com/_/js/k=a/d=1/ed=1/m=_b?wli=1&amp;b").as_deref(),
            Some("https://www.gstatic.com/_/js/k=a/d=0/ed=1/m=hhkX1d?wli=1&b")
        );
        assert_eq!(address("https://www.gstatic.com/other.js"), None);
        assert_eq!(address("https://made.up/d=1/m=_b"), None);
    }
}
