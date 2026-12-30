//! Reads the parts of an answer that nobody promised: any may be missing, or be of another kind one
//! day, and then spoils only itself.

use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer};

#[derive(Deserialize)]
#[serde(untagged)]
enum KnownOrNot<Value> {
    Known(Value),
    Other(IgnoredAny),
}

/// For a field with `#[serde(default)]`: none when it is missing or no `Value`. Not for a secret, as
/// serde keeps a copy of what it tries.
pub(crate) fn known_or_none<'de, Source, Value>(
    source: Source,
) -> Result<Option<Value>, Source::Error>
where
    Source: Deserializer<'de>,
    Value: Deserialize<'de>,
{
    Ok(match KnownOrNot::deserialize(source)? {
        KnownOrNot::Known(value) => Some(value),
        KnownOrNot::Other(_) => None,
    })
}

/// The same for a list, whose entries are read each by itself. Empty when it is missing or no list.
pub(crate) fn known_entries<'de, Source, Value>(source: Source) -> Result<Vec<Value>, Source::Error>
where
    Source: Deserializer<'de>,
    Value: Deserialize<'de>,
{
    let entries: Option<Vec<KnownOrNot<Value>>> = known_or_none(source)?;
    let known = entries
        .into_iter()
        .flatten()
        .filter_map(|entry| match entry {
            KnownOrNot::Known(value) => Some(value),
            KnownOrNot::Other(_) => None,
        });
    Ok(known.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, Deserialize)]
    struct Voice {
        #[serde(default, deserialize_with = "known_or_none")]
        name: Option<String>,
    }

    #[derive(Debug, PartialEq, Deserialize)]
    struct Answer {
        #[serde(default, deserialize_with = "known_entries")]
        voices: Vec<Voice>,
    }

    #[test]
    fn what_is_of_another_kind_spoils_only_itself() {
        let read = |text| {
            let answer: Answer = serde_json::from_str(text).unwrap();
            let names = answer.voices.into_iter().map(|voice| voice.name);
            names.collect::<Vec<_>>()
        };
        let sol = || Some("Sol".to_owned());
        assert_eq!(
            read(r#"{"voices":[{"name":"Sol","new":[1]},7,{"name":7},{}]}"#),
            [sol(), None, None]
        );
        for text in ["{}", r#"{"voices":null}"#, r#"{"voices":{"name":"Sol"}}"#] {
            assert_eq!(read(text), []);
        }
    }
}
