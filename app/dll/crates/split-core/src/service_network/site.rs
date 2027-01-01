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
            Self::Gemini => {
                "https://accounts.google.com/ServiceLogin?continue=https%3A%2F%2Fgemini.google.com%2Fapp"
            }
        }
    }

    /// Where a user who is signed in to it signs in as somebody else, in a tab of Edge. Each site's own
    /// button for that goes there: the plain page for signing in sends them on at once. Claude's signs
    /// them out first.
    pub const fn switch_account_address(self) -> &'static str {
        match self {
            Self::Claude => {
                "https://claude.ai/logout?returnTo=%2Flogin%3Ffrom%3Dlogout%26selectAccount%3Dtrue"
            }
            Self::Chatgpt => {
                "https://chatgpt.com/auth/login?next=%2F%3Faccount_switch%3Dtrue%26account_switch_login%3Dadd_account"
            }
            Self::Gemini => {
                "https://accounts.google.com/AccountChooser?continue=https%3A%2F%2Fgemini.google.com%2Fapp"
            }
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
            // Google's sites have one page for that between them.
            let sign_in_origin = match site {
                Site::Gemini => "https://accounts.google.com/",
                Site::Claude | Site::Chatgpt => site.origin(),
            };
            assert!(site.sign_in_address().starts_with(sign_in_origin));
            assert!(site.switch_account_address().starts_with(sign_in_origin));
            let (_, host) = site.origin().split_once("://").unwrap();
            assert_eq!(site.socket_origin(), format!("wss://{host}"));
        }
    }
}
