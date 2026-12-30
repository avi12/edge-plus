//! One request, connection or question under way: what arrives waits here until the thread that
//! asked takes it. Leaving it early takes it back.

pub mod patience;
pub mod request;
pub mod response;
pub(crate) mod socket;

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::boundary::{ExchangeId, NetworkFailure};
use super::edge_network::EdgeNetwork;
use super::failure::ServiceFailure;
use super::secrets::SecretBytes;
use patience::Patience;
use response::ResponseHead;

/// Something that happened to an exchange, with bytes of our own.
pub enum NetworkEvent {
    /// A request was answered.
    Head(ResponseHead),
    /// The next bytes of the answer.
    Body(SecretBytes),
    /// The answer is whole.
    Ended,
    /// A connection is open.
    Opened,
    /// A message of text.
    Text(SecretBytes),
    /// A message of bytes.
    Binary(SecretBytes),
    /// The connection was closed.
    Closed {
        /// Why, as its protocol numbers it.
        code: i32,
    },
    /// The organization used last at claude.ai; empty when none is known.
    LastOrganization(SecretBytes),
    /// There is no answer, or not to its end.
    Failed(NetworkFailure),
}

impl NetworkEvent {
    /// Whether nothing follows it.
    const fn is_last(&self) -> bool {
        match self {
            Self::Ended | Self::Closed { .. } | Self::LastOrganization(_) | Self::Failed(_) => true,
            Self::Head(_) | Self::Body(_) | Self::Opened | Self::Text(_) | Self::Binary(_) => false,
        }
    }

    fn byte_count(&self) -> usize {
        match self {
            Self::Head(head) => head.byte_count(),
            Self::Body(bytes)
            | Self::Text(bytes)
            | Self::Binary(bytes)
            | Self::LastOrganization(bytes) => bytes.as_slice().len(),
            Self::Ended | Self::Opened | Self::Closed { .. } | Self::Failed(_) => 0,
        }
    }
}

/// What wakes the thread that asked.
enum Arrival {
    Event(NetworkEvent),
    /// More came than an answer of its kind has.
    TooMuch,
    /// A stop was asked for.
    Stop,
}

struct Awaited {
    arrivals: Sender<Arrival>,
    bytes_left: usize,
}

#[derive(Default)]
struct Shared {
    last_id: AtomicU64,
    awaited: Mutex<HashMap<ExchangeId, Awaited>>,
}

/// Takes what happens to the exchanges to the threads that asked. Its clones are the same one.
#[derive(Clone, Default)]
pub struct Arrivals(Arc<Shared>);

impl Arrivals {
    /// Hands `event` to the thread that waits for `id`, if one still does. Returns at once.
    pub fn take(&self, id: ExchangeId, event: NetworkEvent) {
        let mut awaited = self.awaited();
        let Some(exchange) = awaited.get_mut(&id) else {
            return;
        };
        let bytes_left = exchange.bytes_left.checked_sub(event.byte_count());
        let is_last = event.is_last() || bytes_left.is_none();
        exchange.bytes_left = bytes_left.unwrap_or_default();
        let arrival = match bytes_left {
            Some(_) => Arrival::Event(event),
            None => Arrival::TooMuch,
        };
        // Who asked may be leaving.
        let _taken = exchange.arrivals.send(arrival);
        if is_last {
            awaited.remove(&id);
        }
    }

    /// `most_bytes` may arrive.
    fn expect(&self, most_bytes: usize) -> (ExchangeId, Sender<Arrival>, Receiver<Arrival>) {
        let id = ExchangeId(self.0.last_id.fetch_add(1, Ordering::Relaxed) + 1);
        let (sender, receiver) = channel();
        let exchange = Awaited {
            arrivals: sender.clone(),
            bytes_left: most_bytes,
        };
        self.awaited().insert(id, exchange);
        (id, sender, receiver)
    }

    fn awaited(&self) -> MutexGuard<'_, HashMap<ExchangeId, Awaited>> {
        self.0
            .awaited
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.awaited().is_empty()
    }
}

impl fmt::Debug for Arrivals {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Arrivals").finish_non_exhaustive()
    }
}

/// One of them, held by who asked. Dropping it ends it at once: what had not left yet never does.
pub(crate) struct Exchange {
    edge: Arc<dyn EdgeNetwork>,
    arrivals: Arrivals,
    id: ExchangeId,
    /// Wakes the thread that waits for `arrived`.
    waking: Sender<Arrival>,
    arrived: Receiver<Arrival>,
    /// Whether nothing more will come.
    is_over: bool,
}

impl Exchange {
    /// Has `ask` begin one, of which at most `most_bytes` may arrive. Nothing is asked once nobody
    /// waits for it any more.
    ///
    /// # Errors
    /// When it can't begin.
    pub(super) fn begin(
        edge: &Arc<dyn EdgeNetwork>,
        arrivals: &Arrivals,
        most_bytes: usize,
        patience: &Patience<'_>,
        ask: impl FnOnce(ExchangeId) -> bool,
    ) -> Result<Self, ServiceFailure> {
        patience.check_wanted()?;
        // Before it is asked: an answer can be there before `ask` returns.
        let (id, waking, arrived) = arrivals.expect(most_bytes);
        let mut exchange = Self {
            edge: Arc::clone(edge),
            arrivals: arrivals.clone(),
            id,
            waking,
            arrived,
            is_over: false,
        };
        if ask(id) {
            return Ok(exchange);
        }
        exchange.is_over = true;
        exchange.arrivals.awaited().remove(&id);
        Err(ServiceFailure::NotAsked)
    }

    /// Blocks until something happens to it.
    ///
    /// # Errors
    /// When nothing does before `patience` ends, too much came, or it failed.
    pub(super) fn next(&mut self, patience: &Patience<'_>) -> Result<NetworkEvent, ServiceFailure> {
        let waking = self.waking.clone();
        let _callback = patience.stop().on_stop(move || {
            // The receiver lives longer than the callback.
            let _sent = waking.send(Arrival::Stop);
        });
        loop {
            patience.check_wanted()?;
            match self.arrived.recv_timeout(patience.left()) {
                Ok(Arrival::Event(event)) => {
                    self.is_over |= event.is_last();
                    return match event {
                        NetworkEvent::Failed(failure) => Err(failure.into()),
                        event => Ok(event),
                    };
                }
                Ok(Arrival::TooMuch) => return Err(ServiceFailure::Unreadable),
                // Also one that somebody asked for who waited here before.
                Ok(Arrival::Stop) => {}
                Err(RecvTimeoutError::Timeout) => return Err(ServiceFailure::Silent),
                // It can't be: `waking` is a sender too.
                Err(RecvTimeoutError::Disconnected) => return Err(ServiceFailure::Closed),
            }
        }
    }
}

impl Drop for Exchange {
    fn drop(&mut self) {
        if !self.is_over {
            self.arrivals.awaited().remove(&self.id);
            self.edge.cancel(self.id);
        }
    }
}
