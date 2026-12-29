//! What crosses the boundary with the DLL's C++ to run a script in a page of a service's site: the request and
//! its answer, laid out as C++ reads them.

/// Whose site a page is of.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Site {
    /// claude.ai.
    Claude = 1,
    /// chatgpt.com.
    Chatgpt = 2,
    /// gemini.google.com. Its page only lists Gemini's voices; synthesis needs no page.
    Gemini = 3,
}

impl Site {
    /// Each of them.
    pub const ALL: [Self; 3] = [Self::Claude, Self::Chatgpt, Self::Gemini];

    /// Where a page of it is from, as `location.origin` says. The scripts ask nobody when they find
    /// themselves elsewhere.
    pub const fn origin(self) -> &'static str {
        match self {
            Self::Claude => "https://claude.ai",
            Self::Chatgpt => "https://chatgpt.com",
            Self::Gemini => "https://gemini.google.com",
        }
    }

    /// The page of it that is opened: a small text file, not the site's app. Signed out, an app
    /// shows a sign-in page so busy that a script waits there for up to 90 seconds, while the text
    /// file is answered at once and nothing of the site runs.
    pub const fn page_address(self) -> &'static str {
        match self {
            Self::Claude => "https://claude.ai/robots.txt",
            Self::Chatgpt => "https://chatgpt.com/robots.txt",
            Self::Gemini => "https://gemini.google.com/robots.txt",
        }
    }

    /// Where the user signs in to it, in a tab of Edge.
    pub const fn sign_in_address(self) -> &'static str {
        match self {
            Self::Claude => "https://claude.ai/login",
            Self::Chatgpt => "https://chatgpt.com/auth/login",
            Self::Gemini => "https://gemini.google.com/app",
        }
    }
}

/// Names the Edge profile whose sign-in a page has. C++ compares it and never follows it. A private
/// window names the regular profile it was opened from, whose page it speaks through.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ProfileId(pub usize);

/// Names a request. No two under way share one.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ScriptRequestId(pub u64);

/// Which page will do for a script.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageNeed {
    /// One is opened when there is none.
    OpenIfNone = 1,
    /// Only the one the scripts before it ran in.
    AlreadyInUse = 2,
}

impl PageNeed {
    /// Each of them.
    pub const ALL: [Self; 2] = [Self::OpenIfNone, Self::AlreadyInUse];
}

/// A script to run.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ScriptRequest {
    /// Of which site the page is.
    pub site: Site,
    /// Whose page.
    pub profile: ProfileId,
    /// Comes back with the answer.
    pub id: ScriptRequestId,
    /// UTF-8, good during the call.
    pub script: *const u8,
    /// How many bytes it has.
    pub script_length: usize,
    /// Which page.
    pub need: PageNeed,
}

/// What became of a script.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptOutcome {
    /// It gave a string.
    Answered = 1,
    /// It threw, or gave something else.
    NoString = 2,
    /// There is no page: no window of that profile, no network, or claude.ai didn't load.
    NoPage = 3,
    /// The page was closed, left or loaded again, and what a script kept there is gone.
    PageGone = 4,
    /// The page is too busy.
    TimedOut = 5,
    /// The voices were switched off, or the DLL is going away.
    Closed = 6,
}

impl ScriptOutcome {
    /// Each of them.
    pub const ALL: [Self; 6] = [
        Self::Answered,
        Self::NoString,
        Self::NoPage,
        Self::PageGone,
        Self::TimedOut,
        Self::Closed,
    ];
}

/// The answer to a [`ScriptRequest`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ScriptAnswer {
    /// Whose answer.
    pub id: ScriptRequestId,
    /// A [`ScriptOutcome`], as its number.
    pub outcome: i32,
    /// UTF-8, good during the call. Empty unless the script gave a string.
    pub text: *const u8,
    /// How many bytes it has.
    pub text_length: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_of_its_own_site() {
        for site in Site::ALL {
            for address in [site.page_address(), site.sign_in_address()] {
                assert!(address.starts_with(site.origin()), "{site:?}");
            }
        }
    }
}
