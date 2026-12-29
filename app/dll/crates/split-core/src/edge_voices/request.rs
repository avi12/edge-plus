//! How Microsoft's two servers are asked for their voices, as the extension inside Edge asks them.
//! What is sent is the same in every Edge of a version: nothing in it is the user's.

use std::fmt::{self, Write as _};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// What every Edge asks with: it is in msedge.dll, the same in all of them.
const EDGE_KEY: &str = "6A5AA1D4EAFF4E9FB37E23D68491D6F4";

/// The newer server takes a proof for this long.
const PROOF_LIFETIME: Duration = Duration::from_mins(5);

/// From the start of Windows' clock, 1601, to that of Unix', in days.
const WINDOWS_EPOCH_OFFSET: Duration = Duration::from_hours(134_774 * 24);
const NANOSECONDS_PER_WINDOWS_TICK: u128 = 100;

/// A server that lists Microsoft's voices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VoiceServer {
    /// Names them in Latin letters.
    Older,
    /// Names them in their own script. It turns a request down now and then.
    Newer,
}

/// Where a list is, and what asks for it. It holds the key, so it has no `Debug` that could print it.
#[derive(Clone)]
pub struct ListAddress {
    /// The server.
    pub host: &'static str,
    /// The path and the query, ready to send.
    pub target: String,
}

impl VoiceServer {
    /// Both.
    pub const ALL: [Self; 2] = [Self::Older, Self::Newer];

    /// Where its list is, for an Edge of `edge_version` at the time `now`. `sha256` hashes a text for
    /// it. None when that failed.
    pub fn list_address(
        self,
        edge_version: &str,
        now: SystemTime,
        sha256: impl FnOnce(&str) -> Option<[u8; 32]>,
    ) -> Option<ListAddress> {
        Some(match self {
            Self::Older => ListAddress {
                host: "speech.platform.bing.com",
                target: format!(
                    "/consumer/speech/synthesize/readaloud/voices/list?trustedclienttoken={EDGE_KEY}"
                ),
            },
            Self::Newer => ListAddress {
                host: "api.msedgeservices.com",
                target: format!(
                    "/tts/cognitiveservices/voices/list?Ocp-Apim-Subscription-Key={EDGE_KEY}\
                     &Sec-MS-GEC={}&Sec-MS-GEC-Version=1-{edge_version}",
                    hexadecimal(&sha256(&proof_text(now))?)
                ),
            },
        })
    }
}

/// As the log names it.
impl fmt::Display for VoiceServer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Older => "older",
            Self::Newer => "newer",
        })
    }
}

/// What the newer server wants the hash of: the time in Windows' ticks, down to five minutes, and
/// the key.
fn proof_text(now: SystemTime) -> String {
    let since_epoch = now.duration_since(UNIX_EPOCH).unwrap_or_default() + WINDOWS_EPOCH_OFFSET;
    let window = since_epoch.as_nanos() / PROOF_LIFETIME.as_nanos();
    let ticks = window * PROOF_LIFETIME.as_nanos() / NANOSECONDS_PER_WINDOWS_TICK;
    format!("{ticks}{EDGE_KEY}")
}

fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        // A String takes everything.
        let _written = write!(text, "{byte:02X}");
        text
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDGE_VERSION: &str = "159.0.4402.78";

    /// 2026-12-29 12:34:56 UTC.
    fn noon() -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(1_798_547_696)
    }

    #[test]
    fn the_proof_is_of_the_time_in_windows_ticks_down_to_five_minutes() {
        // Without the key, which a failure would print.
        let ticks_after = |seconds| {
            let proof = proof_text(noon() + Duration::from_secs(seconds));
            proof.strip_suffix(EDGE_KEY).map(str::to_owned)
        };
        assert_eq!(ticks_after(0).as_deref(), Some("134430210000000000"));
        assert_eq!(ticks_after(3), ticks_after(0));
        assert_eq!(ticks_after(4).as_deref(), Some("134430213000000000"));
    }

    #[test]
    fn only_the_newer_server_wants_a_proof_and_a_version() {
        let hash = |_: &str| Some([0xAB; 32]);
        let older = VoiceServer::Older.list_address(EDGE_VERSION, noon(), |_| None);
        assert!(older.is_some_and(|address| !address.target.contains(EDGE_VERSION)));
        let newer = VoiceServer::Newer.list_address(EDGE_VERSION, noon(), hash);
        let proof = format!("&Sec-MS-GEC={}&", "AB".repeat(32));
        let version = format!("-Version=1-{EDGE_VERSION}");
        assert!(newer.is_some_and(|address| {
            address.target.contains(&proof) && address.target.ends_with(&version)
        }));
        let unhashed = VoiceServer::Newer.list_address(EDGE_VERSION, noon(), |_| None);
        assert!(unhashed.is_none());
    }
}
