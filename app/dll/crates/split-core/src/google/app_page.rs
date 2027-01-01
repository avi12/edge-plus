//! Gemini's app, as the site gives it to whoever asks: it holds what the site's calls have to carry, who
//! is signed in, and where its scripts are. A visitor gets it too.

use super::account_number::AccountNumber;
use crate::service_network::boundary::HttpMethod;
use crate::service_network::edge_network::ProfileNetwork;
use crate::service_network::exchange::patience::Patience;
use crate::service_network::exchange::request::HttpRequest;
use crate::service_network::exchange::response::Response;
use crate::service_network::failure::ServiceFailure;
use crate::service_network::secrets::SecretBytes;
use crate::service_network::site::Site;

const PATH: &str = "/app";
/// It has less than one.
const MOST_BYTES: usize = 8 * 1024 * 1024;
/// The value that the site's calls for an account have to carry: there for a signed-in one only.
const REQUEST_TOKEN: &str = "SNlM0e";

/// The page. It has no `Debug` that could print what is in it.
pub(super) struct AppPage {
    html: SecretBytes,
    account: AccountNumber,
}

impl AppPage {
    /// Blocks until it is there, for the account that the user switched to. When nobody is signed in as
    /// that one any more, for the first one.
    ///
    /// # Errors
    /// When the site doesn't give it.
    pub(super) fn fetch(
        network: &ProfileNetwork,
        patience: &Patience<'_>,
    ) -> Result<Self, ServiceFailure> {
        let account = network.google_account();
        let page = Self::fetch_of(account, network, patience);
        let is_account_gone =
            matches!(page, Err(ServiceFailure::Refused)) && account != AccountNumber::default();
        if !is_account_gone {
            return page;
        }
        network.forget_google_account();
        Self::fetch_of(AccountNumber::default(), network, patience)
    }

    fn fetch_of(
        account: AccountNumber,
        network: &ProfileNetwork,
        patience: &Patience<'_>,
    ) -> Result<Self, ServiceFailure> {
        let path = account.path(PATH);
        let request = HttpRequest::new(Site::Gemini, HttpMethod::Get, &path, &[], MOST_BYTES);
        let html = fetch_from_site(network, &request, patience)?.whole(patience)?;
        Ok(Self { html, account })
    }

    /// Whose it is.
    pub(super) const fn account(&self) -> AccountNumber {
        self.account
    }

    /// Where it is.
    pub(super) fn path(&self) -> String {
        self.account.path(PATH)
    }

    /// None when nobody is signed in.
    pub(super) fn request_token(&self) -> Option<SecretBytes> {
        let token = self.value(REQUEST_TOKEN)?;
        (!token.is_empty()).then(|| token.into())
    }

    /// The text that the page's script calls `name`.
    pub(super) fn value(&self, name: &str) -> Option<String> {
        value_in(self.html.as_slice(), name)
    }

    pub(super) fn html(&self) -> &str {
        self.html.as_text()
    }
}

fn value_in(page: &[u8], name: &str) -> Option<String> {
    let marker = format!("\"{name}\":");
    let start = page
        .windows(marker.len())
        .position(|window| window == marker.as_bytes())?;
    let rest = page.get(start + marker.len()..)?;
    let mut texts = serde_json::Deserializer::from_slice(rest).into_iter::<String>();
    texts.next()?.ok()
}

/// The value of the attribute `name` in `tag`, which starts with the tag's name.
pub(super) fn attribute_in(tag: &str, name: &str) -> Option<String> {
    let (_, rest) = tag.split_once(&format!(" {name}=\""))?;
    let (value, _) = rest.split_once('"')?;
    Some(unescaped(value))
}

/// `text` of HTML as it is read. What isn't known stays as it is.
fn unescaped(text: &str) -> String {
    let mut pieces = text.split('&');
    let mut plain = pieces.next().unwrap_or_default().to_owned();
    for piece in pieces {
        let named = piece.split_once(';');
        let character = named.and_then(|(name, rest)| Some((character_named(name)?, rest)));
        if let Some((character, rest)) = character {
            plain.push(character);
            plain.push_str(rest);
        } else {
            plain.push('&');
            plain.push_str(piece);
        }
    }
    plain
}

fn character_named(name: &str) -> Option<char> {
    const HEXADECIMAL: u32 = 16;
    match name {
        "amp" => Some('&'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "lt" => Some('<'),
        "gt" => Some('>'),
        _ => {
            let number = name.strip_prefix('#')?;
            let code = number.strip_prefix(['x', 'X']).map_or_else(
                || number.parse().ok(),
                |digits| u32::from_str_radix(digits, HEXADECIMAL).ok(),
            );
            char::from_u32(code?)
        }
    }
}

/// Blocks until the site begins to give what `request` asks for.
///
/// # Errors
/// When it doesn't.
pub(super) fn fetch_from_site(
    network: &ProfileNetwork,
    request: &HttpRequest,
    patience: &Patience<'_>,
) -> Result<Response, ServiceFailure> {
    let response = network.fetch(request, patience)?;
    response.head.check(|_status| ServiceFailure::Refused)?;
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_read_as_the_text_it_is() {
        let page = br#"{"other":"SNlM0e","SNlM0e":"a\u003d:\/1","cfb2h":7}"#;
        assert_eq!(value_in(page, "SNlM0e").as_deref(), Some("a=:/1"));
        assert_eq!(value_in(page, "cfb2h"), None);
        assert_eq!(value_in(page, "missing"), None);
    }

    #[test]
    fn an_attribute_is_read_as_a_page_shows_it() {
        let tag =
            r#"a data-src="other" src="a?b&amp;c" alt="&#39;&#x5D0;&quot; &nbsp; & &#x110000;""#;
        assert_eq!(attribute_in(tag, "src").as_deref(), Some("a?b&c"));
        let alt = attribute_in(tag, "alt");
        assert_eq!(alt.as_deref(), Some("'\u{5D0}\" &nbsp; & &#x110000;"));
        assert_eq!(attribute_in(tag, "href"), None);
    }
}
