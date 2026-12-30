//! A connection that stays open.

use super::patience::Patience;
use super::{Exchange, NetworkEvent};
use crate::service_network::failure::ServiceFailure;
use crate::service_network::secrets::SecretBytes;

/// What came through it.
pub(crate) enum SocketNews {
    Opened,
    Text(SecretBytes),
    Binary(SecretBytes),
    /// It is over, for the reason of this number.
    Closed(i32),
}

/// One connection, from its start on. Dropping it closes it.
pub(crate) struct Socket(Exchange);

impl Socket {
    pub(crate) const fn new(exchange: Exchange) -> Self {
        Self(exchange)
    }

    /// Blocks until something comes.
    ///
    /// # Errors
    /// When nothing does, or the site couldn't be reached or doesn't want the connection.
    pub(crate) fn next(&mut self, patience: &Patience<'_>) -> Result<SocketNews, ServiceFailure> {
        match self.0.next(patience)? {
            NetworkEvent::Opened => Ok(SocketNews::Opened),
            NetworkEvent::Text(text) => Ok(SocketNews::Text(text)),
            NetworkEvent::Binary(bytes) => Ok(SocketNews::Binary(bytes)),
            NetworkEvent::Closed { code } => Ok(SocketNews::Closed(code)),
            _ => Err(ServiceFailure::Unreadable),
        }
    }

    /// Sends `text`, only while somebody waits for what it brings. A connection that was closed
    /// meanwhile takes none, and why it was is what comes next.
    ///
    /// # Errors
    /// When nobody does.
    pub(crate) fn send_text(
        &self,
        text: &str,
        patience: &Patience<'_>,
    ) -> Result<(), ServiceFailure> {
        patience.check_wanted()?;
        let _is_taken = self.0.edge.send_text(self.0.id, text);
        Ok(())
    }
}
