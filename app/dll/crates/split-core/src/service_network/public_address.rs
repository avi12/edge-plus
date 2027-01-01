//! An address of something that anybody may have: it is asked for without the sign-in, wherever it
//! lies.

const SECURE_START: &str = "https://";
const LONGEST_ADDRESS: usize = 4096;

/// One.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct PublicAddress(String);

impl PublicAddress {
    /// None for what is not on the web, or not asked for in secret, and for one with an `@`, before which
    /// a name could pass for the server's.
    pub(crate) fn new(address: String) -> Option<Self> {
        let rest = address.strip_prefix(SECURE_START)?;
        let has_host = rest.starts_with(|first: char| first.is_ascii_alphanumeric());
        let is_address = has_host
            && address.len() <= LONGEST_ADDRESS
            && address
                .bytes()
                .all(|byte| byte.is_ascii_graphic() && byte != b'@');
        is_address.then_some(Self(address))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether its server is one of `domain`.
    pub(crate) fn is_within(&self, domain: &str) -> bool {
        let rest = self.0.strip_prefix(SECURE_START).unwrap_or_default();
        let host = rest.split(['/', '?', '#', ':', '\\']).next();
        let subdomain = host.and_then(|host| host.strip_suffix(domain));
        subdomain.is_some_and(|name| name.is_empty() || name.ends_with('.'))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_secure_address_is_one() {
        let is_address = |text: &str| PublicAddress::new(text.to_owned()).is_some();
        assert!(is_address("https://cdn.example/a.png?size=1"));
        for text in [
            "",
            "http://cdn.example/a.png",
            "data:image/png;base64,AA==",
            "https://",
            "https:///a.png",
            "https://cdn.example/a b",
            "https://cdn.example@other.example/a",
            "https://cdn.example/a\r\nCookie: b",
        ] {
            assert!(!is_address(text), "{text:?}");
        }
        let long = format!("https://a/{}", "a".repeat(LONGEST_ADDRESS));
        assert!(!is_address(&long));
    }

    #[test]
    fn a_server_is_told_by_the_end_of_its_name() {
        let is_within = |text: &str| {
            let address = PublicAddress::new(text.to_owned()).unwrap();
            address.is_within("gstatic.com")
        };
        assert!(is_within("https://gstatic.com/a"));
        assert!(is_within("https://www.gstatic.com/a"));
        for text in [
            "https://evilgstatic.com/a",
            "https://a.example/gstatic.com",
            "https://a.example?.gstatic.com",
            "https://www.gstatic.com.a.example/",
        ] {
            assert!(!is_within(text), "{text}");
        }
    }
}
