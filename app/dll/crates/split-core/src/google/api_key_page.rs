//! The speech service's key in Gemini's public page. The service answers only requests that carry
//! it, and every copy of the page holds it.

/// Where the page is.
pub const API_KEY_PAGE_HOST: &str = "gemini.google.com";
/// Its path there.
pub const API_KEY_PAGE_PATH: &str = "/app";
/// The most of the page a key can be spread over, with its quote.
pub const API_KEY_SPAN: usize = API_KEY_MARKER.len() + MAX_API_KEY_LENGTH + 1;

const API_KEY_MARKER: &str = "\"VVlN6d\":\"";
const MAX_API_KEY_LENGTH: usize = 128;

/// None when `page` does not hold the whole key.
pub fn find_api_key(page: &[u8]) -> Option<&str> {
    let marker = page
        .windows(API_KEY_MARKER.len())
        .position(|window| window == API_KEY_MARKER.as_bytes())?;
    let rest = page.get(marker + API_KEY_MARKER.len()..)?;
    let length = rest.iter().position(|byte| *byte == b'"')?;
    let key = str::from_utf8(rest.get(..length)?).ok()?;
    // The key goes into a header, which any other character could break.
    let is_key = !key.is_empty()
        && key.len() <= MAX_API_KEY_LENGTH
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'));
    is_key.then_some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_key_behind_its_marker() {
        let page = br#"<script>window.data = {"other":"x","VVlN6d":"Not-A_key1","z":1}"#;
        assert_eq!(find_api_key(page), Some("Not-A_key1"));
    }

    #[test]
    fn refuses_what_is_no_key() {
        let too_long = format!("\"VVlN6d\":\"{}\"", "a".repeat(MAX_API_KEY_LENGTH + 1));
        for page in [
            "<html>nothing here</html>",
            r#""VVlN6d":"""#,
            r#""VVlN6d":"a\r\nX-Header:1""#,
            &too_long,
        ] {
            assert_eq!(find_api_key(page.as_bytes()), None, "{page}");
        }
    }

    #[test]
    fn a_key_that_has_not_all_arrived() {
        let text = br#""VVlN6d":"abc""#;
        for length in 0..text.len() {
            assert_eq!(find_api_key(&text[..length]), None);
        }
        assert!(text.len() <= API_KEY_SPAN);
    }
}
