//! The `WebChannel` request that carries our messages to the speech service.
//!
//! All of them go in the url of one GET, and the replies stream back in its body, which
//! `chunk_reader` takes apart.

use super::base64::encode_base64;

/// The server to ask.
pub const CHANNEL_HOST: &str = "speechs3proto2-pa.googleapis.com";
/// The request id is any number below this.
pub const REQUEST_ID_LIMIT: u32 = 100_000;

const CHANNEL_PATH: &str = "/s3web/prod/streaming/channel";

/// What one request says. It holds the key, so it has no `Debug` that could print it.
#[derive(Clone, Copy)]
pub struct ChannelRequest<'a> {
    /// The key the service wants.
    pub api_key: &'a str,
    /// The messages, in order.
    pub messages: &'a [Vec<u8>],
    /// Any number below [`REQUEST_ID_LIMIT`].
    pub request_id: u32,
}

fn hex_digit(value: u8) -> char {
    const FIRST_LETTER: u8 = 10;
    char::from(match value {
        ..FIRST_LETTER => b'0' + value,
        _ => b'A' + (value - FIRST_LETTER),
    })
}

fn percent_encode(text: &str) -> String {
    const HEX_DIGIT_BITS: u32 = 4;
    const LOW_DIGIT_MASK: u8 = 0x0F;
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        let is_plain = byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.');
        if is_plain {
            encoded.push(char::from(byte));
            continue;
        }
        encoded.push('%');
        encoded.push(hex_digit(byte >> HEX_DIGIT_BITS));
        encoded.push(hex_digit(byte & LOW_DIGIT_MASK));
    }
    encoded
}

/// The headers the page would send, which the channel takes in its query.
fn channel_headers(api_key: &str) -> String {
    format!(
        "X-Goog-Api-Key:{api_key}\r\nX-Server-Timeout:600\r\n\
         X-WebChannel-Content-Type:application/x-protobuf\r\n"
    )
}

/// A form of its own inside the query, so its values are encoded here and once more with the
/// query.
fn channel_messages(messages: &[Vec<u8>]) -> String {
    let mut form = format!("count={}&ofs=0", messages.len());
    for (i, message) in messages.iter().enumerate() {
        let data = percent_encode(&encode_base64(message));
        form.extend(["&req", &i.to_string(), "___data__=", &data]);
    }
    form
}

/// The path and query to ask [`CHANNEL_HOST`] for.
pub fn channel_target(request: &ChannelRequest) -> String {
    let parameters = [
        ("VER", "8"),
        ("RID", &request.request_id.to_string()),
        ("CVER", "22"),
        ("X-HTTP-Session-Id", "gsessionid"),
        ("$httpHeaders", &channel_headers(request.api_key)),
        ("$req", &channel_messages(request.messages)),
        ("SID", "null"),
        ("t", "1"),
    ];
    let mut target = String::from(CHANNEL_PATH);
    let mut separator = "?";
    for (name, value) in parameters {
        target.extend([
            separator,
            &percent_encode(name),
            "=",
            &percent_encode(value),
        ]);
        separator = "&";
    }
    target
}

#[cfg(test)]
mod tests {
    use super::super::messages::speech_messages;
    use super::*;
    use crate::google::voices::GoogleVoiceId;

    /// What the TypeScript client this one was ported from asks for, and the service answers:
    /// "Hi", an emoji, a Hebrew word and "?>~", in the voice "orbit".
    const KNOWN_TARGET: &str = "/s3web/prod/streaming/channel?VER=8&RID=12345&CVER=22\
        &X-HTTP-Session-Id=gsessionid\
        &%24httpHeaders=X-Goog-Api-Key%3Atest-key_1%0D%0A\
        X-Server-Timeout%3A600%0D%0A\
        X-WebChannel-Content-Type%3Aapplication%2Fx-protobuf%0D%0A\
        &%24req=count%3D3%26ofs%3D0\
        %26req0___data__%3DCgtzeW50aGVzaXplcoLHjwEREgRiYXJkggEIYmFyZC13ZWI%253D\
        %26req1___data__%3D4vqGaiEKE0hpIPCfmIAg16nXnNeV150%252FPn4iBW9yYml0UAj4AQE%253D\
        %26req2___data__%3DGAE%253D\
        &SID=null&t=1";

    #[test]
    fn asks_for_the_url_the_service_is_known_to_take() {
        let messages = speech_messages(
            "Hi \u{1F600} \u{5E9}\u{5DC}\u{5D5}\u{5DD}?>~",
            GoogleVoiceId::new("orbit").unwrap(),
        );
        let request = ChannelRequest {
            api_key: "test-key_1",
            messages: &messages,
            request_id: 12345,
        };
        assert_eq!(channel_target(&request), KNOWN_TARGET);
    }
}
