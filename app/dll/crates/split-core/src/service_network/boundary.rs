//! What crosses the boundary with the DLL's C++ to have Edge's network code ask a service: the
//! requests, the functions that take them, and what comes back. Laid out as C++ reads it.

use std::ffi::c_void;

use super::site::{ProfileId, Site};

/// Names a request, a connection or a question. No two under way share one.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ExchangeId(pub u64);

/// How an address is asked.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HttpMethod {
    /// Reads.
    Get = 1,
    /// Sends something to be worked on.
    Post = 2,
    /// Changes a setting.
    Patch = 3,
}

impl HttpMethod {
    /// Each of them.
    pub const ALL: [Self; 3] = [Self::Get, Self::Post, Self::Patch];
}

/// Whether the user's sign-in goes along with a request.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cookies {
    /// Those that the profile has of the site.
    OfProfile = 1,
    /// None, and none that comes back is kept: for a server that is not the site's own.
    None = 2,
}

impl Cookies {
    /// Each of them.
    pub const ALL: [Self; 2] = [Self::OfProfile, Self::None];
}

/// A request to send. Its texts are UTF-8, good during the call.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct HttpRequestView {
    /// Which site is asked. The address is one of its, unless no cookies go along.
    pub site: Site,
    /// With whose sign-in.
    pub profile: ProfileId,
    /// Comes back with everything that arrives.
    pub id: ExchangeId,
    /// How it is asked.
    pub method: HttpMethod,
    /// Whether the sign-in goes along.
    pub cookies: Cookies,
    /// Where.
    pub address: *const u8,
    /// How many bytes it has.
    pub address_length: usize,
    /// `Name: value` lines, each with its line break of two characters.
    pub headers: *const u8,
    /// How many bytes they have.
    pub headers_length: usize,
    /// What is sent. Its kind stands in the headers.
    pub body: *const u8,
    /// How many bytes it has; 0 for none.
    pub body_length: usize,
}

/// A connection to open that stays, and carries whole messages both ways.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct SocketRequestView {
    /// Which site it is to. The address is one of its.
    pub site: Site,
    /// With whose sign-in.
    pub profile: ProfileId,
    /// Comes back with everything that arrives.
    pub id: ExchangeId,
    /// Where, in UTF-8, good during the call.
    pub address: *const u8,
    /// How many bytes it has.
    pub address_length: usize,
}

/// What C++ does for the speaker. Each may be called from any thread, copies what it is given, never
/// waits and must not throw. False: nothing will come. Else events follow, the last of an exchange
/// being [`Ended`](NetworkEventKind::Ended), [`Closed`](NetworkEventKind::Closed),
/// [`LastOrganization`](NetworkEventKind::LastOrganization) or [`Failed`](NetworkEventKind::Failed),
/// unless it was cancelled.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct NetworkCalls {
    /// What each of the others is called with.
    pub context: *mut c_void,
    /// Sends a request.
    pub load: unsafe extern "C" fn(context: *mut c_void, request: *const HttpRequestView) -> bool,
    /// Opens a connection.
    pub connect:
        unsafe extern "C" fn(context: *mut c_void, request: *const SocketRequestView) -> bool,
    /// Sends a message, in UTF-8, through the connection `socket`.
    pub send_text: unsafe extern "C" fn(
        context: *mut c_void,
        socket: ExchangeId,
        text: *const u8,
        length: usize,
    ) -> bool,
    /// Asks which organization the profile used last at claude.ai.
    pub ask_last_organization:
        unsafe extern "C" fn(context: *mut c_void, profile: ProfileId, id: ExchangeId) -> bool,
    /// Ends an exchange. What had not left yet never does.
    pub cancel: unsafe extern "C" fn(context: *mut c_void, id: ExchangeId),
}

/// What happened to an exchange.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkEventKind {
    /// A request was answered: the status, and the headers as `name: value` lines.
    Head = 1,
    /// The next bytes of the answer.
    Body = 2,
    /// The answer is whole.
    Ended = 3,
    /// A connection is open.
    Opened = 4,
    /// A whole message of text.
    Text = 5,
    /// A whole message of bytes.
    Binary = 6,
    /// The connection was closed, with this code.
    Closed = 7,
    /// The organization used last, or nothing when none is known.
    LastOrganization = 8,
    /// There is no answer, or not to its end, for this [`NetworkFailure`].
    Failed = 9,
}

impl NetworkEventKind {
    /// Each of them.
    pub const ALL: [Self; 9] = [
        Self::Head,
        Self::Body,
        Self::Ended,
        Self::Opened,
        Self::Text,
        Self::Binary,
        Self::Closed,
        Self::LastOrganization,
        Self::Failed,
    ];
}

/// Why an exchange failed.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkFailure {
    /// No browser window shows the profile.
    NoProfile = 1,
    /// The site wasn't reached, sent the request elsewhere, or went away in the middle.
    Unreachable = 2,
    /// The site didn't want the connection.
    HandshakeRefused = 3,
    /// The voices were switched off, or the DLL is going away.
    SwitchedOff = 4,
    /// The window has no account of the user's behind it: a Guest's.
    NoAccount = 5,
}

impl NetworkFailure {
    /// Each of them.
    pub const ALL: [Self; 5] = [
        Self::NoProfile,
        Self::Unreachable,
        Self::HandshakeRefused,
        Self::SwitchedOff,
        Self::NoAccount,
    ];
}

/// Something that happened to an exchange. C++ calls it `NetworkEvent`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct NetworkEventView {
    /// Which exchange.
    pub id: ExchangeId,
    /// A [`NetworkEventKind`], as its number.
    pub kind: i32,
    /// The HTTP status of a head, the code of a close, or the [`NetworkFailure`] of a failure, as its
    /// number. Else 0.
    pub status: i32,
    /// What arrived, good during the call.
    pub bytes: *const u8,
    /// How many bytes that is.
    pub length: usize,
}
