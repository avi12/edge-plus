//! Which site is asked, and with whose sign-in.

/// The site a service belongs to.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Site {
    /// claude.ai.
    Claude = 1,
    /// chatgpt.com.
    Chatgpt = 2,
    /// gemini.google.com. It is only asked for Gemini's voices; speech comes from elsewhere.
    Gemini = 3,
}

impl Site {
    /// Each of them.
    pub const ALL: [Self; 3] = [Self::Claude, Self::Chatgpt, Self::Gemini];

    /// What every address at it starts with. Its requests come from here too, so that the site sees
    /// those of its own pages.
    pub const fn origin(self) -> &'static str {
        match self {
            Self::Claude => "https://claude.ai",
            Self::Chatgpt => "https://chatgpt.com",
            Self::Gemini => "https://gemini.google.com",
        }
    }

    /// The same for a connection that stays open.
    pub(crate) const fn socket_origin(self) -> &'static str {
        match self {
            Self::Claude => "wss://claude.ai",
            Self::Chatgpt => "wss://chatgpt.com",
            Self::Gemini => "wss://gemini.google.com",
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

/// Names the Edge profile whose sign-in is used. C++ compares it and never follows it. A private
/// window names the regular profile it was opened from, whose sign-in it speaks with.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ProfileId(pub usize);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_of_its_own_site() {
        for site in Site::ALL {
            assert!(site.sign_in_address().starts_with(site.origin()));
            let (_, host) = site.origin().split_once("://").unwrap();
            assert_eq!(site.socket_origin(), format!("wss://{host}"));
        }
    }
}
