//! Why an action the window asked for failed. Only a `User` error carries a
//! sentence written for the user; anything else is logged, and the window says
//! `wording::ACTION_FAILED` instead of a raw message.

use std::io;

#[derive(Debug, thiserror::Error)]
pub(crate) enum ActionError {
    /// Worded for the user (wording.rs); shown as it is.
    #[error("{0}")]
    User(String),
    /// For the log only.
    #[error("{0}")]
    Internal(String),
}

pub(crate) type ActionResult<T> = Result<T, ActionError>;

impl From<io::Error> for ActionError {
    fn from(error: io::Error) -> Self {
        Self::Internal(error.to_string())
    }
}
