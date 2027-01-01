//! Who is signed in to Google. Its sites say it in the bar at their top: the round button of the account
//! is a link that a screen reader reads as "Google Account: Ada Lovelace (ada@example.com)", in the
//! page's language, around the picture.

use super::app_page::{AppPage, attribute_in};
use crate::account_identity::AccountIdentity;
use crate::service_network::edge_network::ProfileNetwork;
use crate::service_network::exchange::patience::Patience;
use crate::service_network::failure::ServiceFailure;

/// Blocks until it is known. Of an account that the page doesn't name only that it is there.
///
/// # Errors
/// When nobody is signed in, or the site doesn't say.
pub(crate) fn fetch(
    network: &ProfileNetwork,
    patience: &Patience<'_>,
) -> Result<AccountIdentity, ServiceFailure> {
    let page = AppPage::fetch(network, patience)?;
    if page.request_token().is_none() {
        return Err(ServiceFailure::NotSignedIn);
    }
    Ok(account_in(page.html()).unwrap_or_else(AccountIdentity::unnamed))
}

/// The account whose button is in `html`.
fn account_in(html: &str) -> Option<AccountIdentity> {
    let mut links = html.split("<a ").skip(1);
    links.find_map(|link| {
        let (attributes, content) = link.split_once('>')?;
        let label = attribute_in(&format!("a {attributes}"), "aria-label")?;
        let (name, email) = name_and_email_in(&label)?;
        let content = content.split("</a>").next()?;
        let picture = content
            .split_once("<img")
            .and_then(|(_, image)| attribute_in(image.split('>').next()?, "src"));
        AccountIdentity::new(Some(name), Some(email), picture)
    })
}

/// None for the label of any other link.
fn name_and_email_in(label: &str) -> Option<(String, String)> {
    let (before, rest) = label.rsplit_once('(')?;
    let (email, _) = rest.split_once(')')?;
    let name = before.split_once(':').map_or(before, |(_, name)| name);
    let plain = |text: &str| text.trim_matches(is_space_or_mark).to_owned();
    email.contains('@').then(|| (plain(name), plain(email)))
}

/// A mark keeps what it stands at in its own direction, and is not seen.
fn is_space_or_mark(character: char) -> bool {
    let is_mark = matches!(
        character,
        '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
    );
    is_mark || character.is_whitespace()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::google::account_number::AccountNumber;
    use crate::service_network::testing::fake_edge::{FakeNetwork, FakeService, Line, Received};
    use crate::stop::StopSource;
    use std::time::Duration;

    const BUTTON: &str = r#"<a class="b" aria-label="Google Account: Ada &quot;A&quot; King  &#10;(ada@made.up)" href="https://accounts.google.com/SignOutOptions?a&amp;b" tabindex="0"><span><img class="c" src="https://pictures.made.up/a=s32&amp;b" srcset="https://pictures.made.up/a=s64 2x" alt=""></span></a>"#;
    const OTHER_LINKS: &str =
        r#"<a aria-label="Google apps" href="/apps">apps (9)</a><a href="/b">(eve@made.up)</a>"#;

    fn named(name: &str, email: &str, picture: Option<&str>) -> AccountIdentity {
        let owned = |text: &str| Some(text.to_owned());
        AccountIdentity::new(owned(name), owned(email), picture.and_then(owned)).unwrap()
    }

    #[test]
    fn the_button_of_the_account_names_it() {
        let found = account_in(&format!("{OTHER_LINKS}{BUTTON}{OTHER_LINKS}"));
        let picture = Some("https://pictures.made.up/a=s32&b");
        let expected = named(r#"Ada "A" King"#, "ada@made.up", picture);
        assert_eq!(found, Some(expected));
        assert!(account_in(OTHER_LINKS).is_none());
        let hebrew = "\u{5D7}\u{5E9}\u{5D1}\u{5D5}\u{5DF} Google: \u{200F}\u{5E2}\u{5D3}\u{5D4}\u{200E} \n(\u{200E}ada@made.up)";
        let expected = ("\u{5E2}\u{5D3}\u{5D4}".to_owned(), "ada@made.up".to_owned());
        assert_eq!(name_and_email_in(hebrew), Some(expected));
    }

    /// A site with a page for the first account and one for the second.
    struct Gemini(&'static str, &'static str);

    impl FakeService for Gemini {
        fn answer(&self, request: &Received, line: &Line) {
            let Self(first, second) = self;
            let is_second = request.path == "/u/1/app";
            let page = if is_second { second } else { first };
            let status = if page.is_empty() { 302 } else { 200 };
            line.answer(status, "", page);
        }
    }

    #[test]
    fn an_account_is_known_by_the_page_whatever_it_says_of_it() {
        const SIGNED_IN: &str = r#"{"SNlM0e":"secret-token-1"}"#;
        const ADA: &str = r#"{"SNlM0e":"secret-token-1"}<a aria-label="Account: Ada (a@made.up)">"#;
        const EVE: &str = r#"{"SNlM0e":"secret-token-2"}<a aria-label="Account: Eve (e@made.up)">"#;
        let ada = || Ok(named("Ada", "a@made.up", None));
        let eve = || Ok(named("Eve", "e@made.up", None));
        let second = AccountNumber::of_page("https://gemini.google.com/u/1/app");
        for (i, (site, number, expected)) in [
            (Gemini(ADA, EVE), None, ada()),
            (Gemini(ADA, EVE), second, eve()),
            // The one that was switched to has signed out.
            (Gemini(ADA, ""), second, ada()),
            (Gemini(SIGNED_IN, ""), None, Ok(AccountIdentity::unnamed())),
            (Gemini(BUTTON, ""), None, Err(ServiceFailure::NotSignedIn)),
            (Gemini("", ""), None, Err(ServiceFailure::Refused)),
        ]
        .into_iter()
        .enumerate()
        {
            let network = FakeNetwork::of(site).profile();
            if let Some(number) = number {
                network.use_google_account(number);
            }
            let stop = StopSource::new().token();
            let found = fetch(&network, &Patience::new(Duration::from_secs(5), &stop));
            assert_eq!(found, expected, "case {i}");
        }
    }
}
