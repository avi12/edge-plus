//! The replies in one chunk of the channel.
//!
//! A chunk is a JSON list of `[number, payload]`, and a reply's payload is one base64 string in a
//! list. The channel's own messages carry more, or one word.

use serde::Deserialize;
use serde::de::IgnoredAny;

use super::base64::decode_base64;

/// The channel's sign of life, which reads as base64 too.
const NOOP: &str = "noop";

/// One message of the channel, with its number.
#[derive(Deserialize)]
struct ChannelMessage(
    #[expect(dead_code, reason = "read only so that another shape is refused")] u64,
    Payload,
);

#[derive(Deserialize)]
#[serde(untagged)]
enum Payload {
    /// One string in a list: base64, or [`NOOP`].
    Text([String; 1]),
    /// The channel's own business.
    Other(IgnoredAny),
}

/// Each reply's bytes, in order. Nothing when the chunk has another shape.
pub(crate) fn read_chunk(json: &[u8]) -> Option<Vec<Vec<u8>>> {
    let messages: Vec<ChannelMessage> = serde_json::from_slice(json).ok()?;
    Some(
        messages
            .into_iter()
            .filter_map(|ChannelMessage(_, payload)| reply_of(&payload))
            .collect(),
    )
}

/// The bytes a payload carries, or nothing for one that is no reply.
fn reply_of(payload: &Payload) -> Option<Vec<u8>> {
    match payload {
        Payload::Text([text]) if text != NOOP => decode_base64(text.as_bytes()),
        Payload::Text(_) | Payload::Other(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_replies_among_the_channels_own_messages() {
        let json = concat!(
            r#"[[1,["Zm9v"]],[2,["noop"]],[3,["close"]],[4,[["Zm9v"],null,{"a":"]"}]],"#,
            r#" [5 , [ "Zg\u003d\u003d" ] ] ]"#,
            "\n"
        );
        assert_eq!(
            read_chunk(json.as_bytes()),
            Some(vec![b"foo".to_vec(), b"f".to_vec()])
        );
    }

    #[test]
    fn reads_an_escaped_slash() {
        assert_eq!(
            read_chunk(br#"[[1,["\/\/\/\/"]]]"#),
            Some(vec![vec![0xFF; 3]])
        );
    }

    #[test]
    fn finds_no_reply_in_other_payloads() {
        assert_eq!(read_chunk(b"[]"), Some(Vec::new()), "an empty chunk");
        let others = br#"[[1,["Zm9v","Zm9v"]],[2,"Zm9v"],[3,-1.5e3],[4,[]]]"#;
        assert_eq!(read_chunk(others), Some(Vec::new()));
    }

    #[test]
    fn rejects_a_chunk_cut_off_anywhere() {
        let whole = br#"[[1,["Zm9v",{"a":["\"",1]}]],[2,["Zg=="]]]"#;
        assert!(read_chunk(whole).is_some());
        for i in 0..whole.len() {
            assert_eq!(read_chunk(&whole[..i]), None, "the first {i} bytes");
        }
    }

    #[test]
    fn rejects_another_shape() {
        let shapes = [
            "{}",
            "[1]",
            "[[1]]",
            "[[\"1\",[]]]",
            "[[1,[]],]",
            "[[1,[]]]x",
            "[[1,]]]",
            "[[1,\"\\",
            "[[1,\"\\u00",
        ];
        for json in shapes {
            assert_eq!(read_chunk(json.as_bytes()), None, "{json}");
        }
    }
}
