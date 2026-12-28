//! Why a page of a service's site gave no speech, or no list of the service's voices.

use std::fmt;

use super::page::ScriptFailure;

/// Why an answer didn't come, or not to its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceFailure {
    /// Nobody is signed in at the site.
    NotSignedIn,
    /// The account has several organizations that chat, and nothing says which one is meant.
    SeveralOrganizations,
    /// The service doesn't want to: another plan, or a changed service.
    Refused,
    /// The site wants to be shown that this is a person. Nothing here does that.
    Challenged,
    /// The account has asked for as much as it may for now.
    LimitReached,
    /// The connection or the page went away.
    Closed,
    /// Nothing came for too long, or no sound with a text that "was said".
    Silent,
    /// There is no page of the site to ask.
    NoPage,
    /// The page answered what can't be read.
    Unreadable,
    /// What came is no sound of the kind the player can take.
    UnknownSound,
    /// The stop was asked for.
    Stopped,
}

impl fmt::Display for ServiceFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotSignedIn => "nobody is signed in",
            Self::SeveralOrganizations => "the account has several organizations to choose from",
            Self::Refused => "the service refused",
            Self::Challenged => "the site asks for a check that this is a person",
            Self::LimitReached => "the account's limit is reached",
            Self::Closed => "the connection was closed",
            Self::Silent => "the service fell silent",
            Self::NoPage => "there is no page to ask",
            Self::Unreadable => "the page's answer can't be read",
            Self::UnknownSound => "the sound is of another kind",
            Self::Stopped => "stopped",
        })
    }
}

impl std::error::Error for ServiceFailure {}

impl From<ScriptFailure> for ServiceFailure {
    fn from(failure: ScriptFailure) -> Self {
        match failure {
            ScriptFailure::NoPage => Self::NoPage,
            ScriptFailure::NoAnswer => Self::Closed,
            ScriptFailure::Stopped => Self::Stopped,
        }
    }
}
