//! What a site is asked, and where. An address is always one of the site's own, but for what
//! anybody may have, which is asked for without the sign-in.

use crate::service_network::boundary::{Cookies, HttpMethod};
use crate::service_network::public_address::PublicAddress;
use crate::service_network::secrets::{AccessToken, SecretBytes};
use crate::service_network::site::Site;
use crate::url_encoding::form_of;

const LINE_BREAK: &str = "\r\n";
/// What a page of the site says it takes when its script names nothing.
const ACCEPT_ANYTHING: &str = "Accept: */*\r\n";
const FORM_TYPE: (&str, &str) = (
    "Content-Type",
    "application/x-www-form-urlencoded;charset=UTF-8",
);
const JSON_TYPE: (&str, &str) = ("Content-Type", "application/json");

/// One request. It may hold the account's token or the user's text, so it has no `Debug` that could
/// print it.
pub struct HttpRequest {
    site: Site,
    method: HttpMethod,
    cookies: Cookies,
    address: String,
    /// `Name: value` lines.
    headers: SecretBytes,
    body: SecretBytes,
    most_bytes: usize,
}

impl HttpRequest {
    /// Asks `site` at `path`, which starts with a slash, with the parameters of `query`. More than
    /// `most_bytes` is no answer to it.
    pub(crate) fn new(
        site: Site,
        method: HttpMethod,
        path: &str,
        query: &[(&str, &str)],
        most_bytes: usize,
    ) -> Self {
        Self {
            site,
            method,
            cookies: Cookies::OfProfile,
            address: address_of(site.origin(), path, query),
            headers: ACCEPT_ANYTHING.to_owned().into(),
            body: SecretBytes::default(),
            most_bytes,
        }
    }

    /// Asks for what a page of `site` shows or runs from `address`, wherever that is, as nobody.
    pub(crate) fn of_public(site: Site, address: &PublicAddress, most_bytes: usize) -> Self {
        Self {
            cookies: Cookies::None,
            address: address.as_str().to_owned(),
            ..Self::new(site, HttpMethod::Get, "", &[], most_bytes)
        }
    }

    /// With one more header. A value that would break out of its line is left out.
    #[must_use]
    pub(crate) fn with_header(self, (name, value): (&str, &str)) -> Self {
        let is_line = value.bytes().all(|byte| (b' '..=b'~').contains(&byte));
        if !is_line {
            return self;
        }
        let line = [name, ": ", value, LINE_BREAK].concat();
        let headers = SecretBytes::joined(&[self.headers, line.into()]);
        Self { headers, ..self }
    }

    /// Sends `fields` as a form.
    #[must_use]
    pub(crate) fn with_form(self, fields: &[(&str, &str)]) -> Self {
        Self {
            body: form_of(fields).into(),
            ..self.with_header(FORM_TYPE)
        }
    }

    /// Sends `json`, a text of JSON.
    #[must_use]
    pub(crate) fn with_json(self, json: String) -> Self {
        Self {
            body: json.into(),
            ..self.with_header(JSON_TYPE)
        }
    }

    /// Sent in the name of the account that `token` is of. Only to the site the token is from: a
    /// request to another stays without it.
    #[must_use]
    pub(crate) fn authorized(self, token: &AccessToken) -> Self {
        let is_to_its_site = self.site == Site::Chatgpt && self.cookies == Cookies::OfProfile;
        if !is_to_its_site || !token.is_usable() {
            return self;
        }
        let headers = self.headers.as_slice();
        let mut lines =
            Vec::with_capacity(headers.len() + token.header_length() + LINE_BREAK.len());
        lines.extend_from_slice(headers);
        token.push_header(&mut lines);
        lines.extend_from_slice(LINE_BREAK.as_bytes());
        Self {
            headers: SecretBytes::new(lines),
            ..self
        }
    }

    /// Which site it is to.
    pub const fn site(&self) -> Site {
        self.site
    }

    /// How it asks.
    pub const fn method(&self) -> HttpMethod {
        self.method
    }

    /// Whether the sign-in goes along.
    pub const fn cookies(&self) -> Cookies {
        self.cookies
    }

    /// Where it goes.
    pub fn address(&self) -> &str {
        &self.address
    }

    /// Its headers as `Name: value` lines, each with its line break.
    pub fn headers(&self) -> &[u8] {
        self.headers.as_slice()
    }

    /// What it sends; empty for none.
    pub fn body(&self) -> &[u8] {
        self.body.as_slice()
    }

    pub(crate) const fn most_bytes(&self) -> usize {
        self.most_bytes
    }
}

/// Where a connection goes that stays open.
#[derive(Clone, Debug)]
pub struct SocketAddress {
    site: Site,
    address: String,
    most_bytes: usize,
}

impl SocketAddress {
    /// As [`HttpRequest::new`].
    pub(crate) fn new(site: Site, path: &str, query: &[(&str, &str)], most_bytes: usize) -> Self {
        Self {
            site,
            address: address_of(site.socket_origin(), path, query),
            most_bytes,
        }
    }

    /// Which site it is of.
    pub const fn site(&self) -> Site {
        self.site
    }

    /// The whole of it.
    pub fn as_str(&self) -> &str {
        &self.address
    }

    pub(crate) const fn most_bytes(&self) -> usize {
        self.most_bytes
    }
}

fn address_of(origin: &str, path: &str, query: &[(&str, &str)]) -> String {
    let query = form_of(query);
    let separator = if query.is_empty() { "" } else { "?" };
    [origin, path, separator, &query].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "secret-token-1";

    fn request_to(site: Site) -> HttpRequest {
        HttpRequest::new(site, HttpMethod::Get, "/path", &[("voice", "a&b")], 1)
    }

    fn headers_of(request: &HttpRequest) -> &str {
        str::from_utf8(request.headers()).unwrap()
    }

    #[test]
    fn a_token_goes_to_its_own_site_only() {
        let token = || AccessToken::from(TOKEN.to_owned());
        let request = request_to(Site::Chatgpt).authorized(&token());
        assert_eq!(
            headers_of(&request),
            "Accept: */*\r\nAuthorization: Bearer secret-token-1\r\n"
        );
        assert_eq!(request.address(), "https://chatgpt.com/path?voice=a%26b");
        for site in [Site::Claude, Site::Gemini] {
            let request = request_to(site).authorized(&token());
            assert_eq!(headers_of(&request), ACCEPT_ANYTHING, "{site:?}");
        }
    }

    #[test]
    fn a_value_can_not_add_a_header() {
        for value in ["a\r\nCookie: b", "a\n", "\u{e9}"] {
            let request = request_to(Site::Chatgpt).with_header(("Name", value));
            assert_eq!(headers_of(&request), ACCEPT_ANYTHING, "{value:?}");
            let token = AccessToken::from(value.to_owned());
            let request = request_to(Site::Chatgpt).authorized(&token);
            assert_eq!(headers_of(&request), ACCEPT_ANYTHING, "{value:?}");
        }
    }

    #[test]
    fn what_is_sent_says_its_kind() {
        let request = request_to(Site::Gemini).with_form(&[("at", "1:2")]);
        assert_eq!(request.body(), b"at=1%3A2");
        assert_eq!(
            headers_of(&request),
            "Accept: */*\r\nContent-Type: application/x-www-form-urlencoded;charset=UTF-8\r\n"
        );
        let request = request_to(Site::Chatgpt).with_json("{}".to_owned());
        assert_eq!(request.body(), b"{}");
        assert!(headers_of(&request).ends_with("Content-Type: application/json\r\n"));
    }
}
