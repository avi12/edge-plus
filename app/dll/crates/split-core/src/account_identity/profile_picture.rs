//! The picture of an account. It lies on a server that is not the service's own, so it is asked for
//! without anybody's cookies, and whatever comes is only taken for a picture when it is one.

use std::fmt;

use super::{AccountIdentity, PATIENCE};
use crate::google::wire::base64::encode_base64;
use crate::online_voices::Service;
use crate::service_network::edge_network::ProfileNetwork;
use crate::service_network::exchange::patience::Patience;
use crate::service_network::exchange::request::HttpRequest;
use crate::service_network::failure::ServiceFailure;
use crate::stop::StopToken;

/// It is shown 24 pixels wide.
const MOST_BYTES: usize = 512 * 1024;
const LONGEST_ADDRESS: usize = 2048;
const SECURE_START: &str = "https://";

/// Where a picture lies.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct PictureAddress(String);

impl PictureAddress {
    /// None for what is not on the web, or not asked for in secret.
    pub(super) fn new(address: String) -> Option<Self> {
        let rest = address.strip_prefix(SECURE_START)?;
        let has_host = rest.starts_with(|first: char| first.is_ascii_alphanumeric());
        let is_address = has_host
            && address.len() <= LONGEST_ADDRESS
            && address.bytes().all(|byte| byte.is_ascii_graphic());
        is_address.then_some(Self(address))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// The kinds of pictures that are shown. None of them can hold a script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PictureKind {
    Png,
    Jpeg,
    Gif,
    Webp,
}

impl PictureKind {
    /// Told by how the file begins, whatever its server calls it.
    fn of(picture: &[u8]) -> Option<Self> {
        match picture {
            [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n', ..] => Some(Self::Png),
            [0xFF, 0xD8, 0xFF, ..] => Some(Self::Jpeg),
            [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Some(Self::Gif),
            [
                b'R',
                b'I',
                b'F',
                b'F',
                _,
                _,
                _,
                _,
                b'W',
                b'E',
                b'B',
                b'P',
                ..,
            ] => Some(Self::Webp),
            _ => None,
        }
    }

    const fn media_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Gif => "image/gif",
            Self::Webp => "image/webp",
        }
    }
}

/// A picture as the address of an image that has all of it: the voice box may load nothing itself.
#[derive(Clone, PartialEq, Eq)]
pub struct ProfilePicture(String);

impl ProfilePicture {
    fn new(picture: &[u8]) -> Option<Self> {
        let media_type = PictureKind::of(picture)?.media_type();
        let encoded = encode_base64(picture);
        Some(Self(format!("data:{media_type};base64,{encoded}")))
    }

    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

/// Tells nothing of the user.
impl fmt::Debug for ProfilePicture {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ProfilePicture")
    }
}

/// Blocks until the picture of `identity`, somebody at `service`, is there. None when there is none.
///
/// # Errors
/// When it can't be had.
pub fn fetch_picture(
    service: Service,
    identity: &AccountIdentity,
    network: &ProfileNetwork,
    stop: &StopToken,
) -> Result<Option<ProfilePicture>, ServiceFailure> {
    let Some(address) = &identity.picture else {
        return Ok(None);
    };
    let patience = Patience::new(PATIENCE, stop);
    let request = HttpRequest::of_picture(service.site(), address, MOST_BYTES);
    let response = network.fetch(&request, &patience)?;
    response.head.check(|_status| ServiceFailure::Refused)?;
    let picture = response.whole(&patience)?;
    let picture = ProfilePicture::new(picture.as_slice());
    picture.map(Some).ok_or(ServiceFailure::Unreadable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_told_by_its_first_bytes() {
        let uri_of = |bytes: &[u8]| ProfilePicture::new(bytes).map(|picture| picture.0);
        for (bytes, expected) in [
            (
                &b"\x89PNG\r\n\x1a\n"[..],
                "data:image/png;base64,iVBORw0KGgo=",
            ),
            (b"\xFF\xD8\xFF", "data:image/jpeg;base64,/9j/"),
            (b"GIF89a", "data:image/gif;base64,R0lGODlh"),
            (
                b"RIFF\0\0\0\0WEBP",
                "data:image/webp;base64,UklGRgAAAABXRUJQ",
            ),
        ] {
            assert_eq!(uri_of(bytes).as_deref(), Some(expected));
        }
        for bytes in [&b""[..], b"<svg xmlns=", b"<!doctype html>", b"RIFF"] {
            assert_eq!(uri_of(bytes), None);
        }
    }

    #[test]
    fn only_a_secure_address_is_one() {
        let is_address = |text: &str| PictureAddress::new(text.to_owned()).is_some();
        assert!(is_address("https://cdn.example/a.png?size=1"));
        for text in [
            "",
            "http://cdn.example/a.png",
            "data:image/png;base64,AA==",
            "https://",
            "https:///a.png",
            "https://cdn.example/a b",
            "https://cdn.example/a\r\nCookie: b",
        ] {
            assert!(!is_address(text), "{text:?}");
        }
        assert!(!is_address(&format!(
            "https://a/{}",
            "a".repeat(LONGEST_ADDRESS)
        )));
    }
}
