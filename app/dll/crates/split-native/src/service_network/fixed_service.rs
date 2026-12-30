//! A made-up network whose service always answers alike.

use std::sync::{Arc, Mutex};

use split_core::service_network::boundary::ExchangeId;
use split_core::service_network::edge_network::{EdgeNetwork, ServiceNetwork};
use split_core::service_network::exchange::request::{HttpRequest, SocketAddress};
use split_core::service_network::exchange::response::ResponseHead;
use split_core::service_network::exchange::{Arrivals, NetworkEvent};
use split_core::service_network::secrets::SecretBytes;
use split_core::service_network::site::ProfileId;

/// How every request is answered.
#[derive(Clone, Copy, Debug)]
pub(crate) enum FixedAnswer {
    /// With the body of the first whose address has the text in it.
    Bodies(&'static [(&'static str, &'static str)]),
    /// With this status of HTTP and nothing else.
    Status(i32),
    /// Not at all.
    Never,
    /// It can't be sent.
    NotAsked,
}

struct Shared {
    arrivals: Arrivals,
    answer: Mutex<FixedAnswer>,
    /// What a text becomes.
    packets: Vec<Vec<u8>>,
    /// The address of each request, and what it sent.
    asked: Mutex<Vec<(String, String)>>,
}

/// Its clones are the same one.
#[derive(Clone)]
pub(crate) struct FixedService(Arc<Shared>);

impl FixedService {
    pub(crate) fn new(answer: FixedAnswer) -> Self {
        Self::speaking(answer, Vec::new())
    }

    /// Every text comes back as `packets`.
    pub(crate) fn speaking(answer: FixedAnswer, packets: Vec<Vec<u8>>) -> Self {
        Self(Arc::new(Shared {
            arrivals: Arrivals::default(),
            answer: Mutex::new(answer),
            packets,
            asked: Mutex::default(),
        }))
    }

    pub(crate) fn network(&self) -> ServiceNetwork {
        ServiceNetwork::new(self.clone(), self.0.arrivals.clone())
    }

    pub(crate) fn answer_with(&self, answer: FixedAnswer) {
        *self.0.answer.lock().unwrap() = answer;
    }

    /// How many requests had `part` in their address.
    pub(crate) fn count_of(&self, part: &str) -> usize {
        let asked = self.0.asked.lock().unwrap();
        let has_part = |(address, _): &&(String, String)| address.contains(part);
        asked.iter().filter(has_part).count()
    }

    /// What the last request sent.
    pub(crate) fn last_sent(&self) -> String {
        let asked = self.0.asked.lock().unwrap();
        asked.last().unwrap().1.clone()
    }

    fn tell(&self, id: ExchangeId, event: NetworkEvent) {
        self.0.arrivals.take(id, event);
    }
}

impl EdgeNetwork for FixedService {
    fn load(&self, _profile: ProfileId, id: ExchangeId, request: &HttpRequest) -> bool {
        let address = request.address();
        let sent = String::from_utf8(request.body().to_vec()).unwrap();
        let asked = (address.to_owned(), sent);
        self.0.asked.lock().unwrap().push(asked);
        let answer = *self.0.answer.lock().unwrap();
        let (status, body) = match answer {
            FixedAnswer::NotAsked => return false,
            FixedAnswer::Never => return true,
            FixedAnswer::Status(status) => (status, ""),
            FixedAnswer::Bodies(bodies) => {
                let mut bodies = bodies.iter();
                let found = bodies.find(|(part, _)| address.contains(part));
                (200, found.map_or("", |(_, body)| body))
            }
        };
        self.tell(
            id,
            NetworkEvent::Head(ResponseHead::new(status, String::new())),
        );
        self.tell(id, NetworkEvent::Body(body.to_owned().into()));
        self.tell(id, NetworkEvent::Ended);
        true
    }

    fn connect(&self, _profile: ProfileId, id: ExchangeId, _address: &SocketAddress) -> bool {
        self.tell(id, NetworkEvent::Opened);
        true
    }

    fn send_text(&self, socket: ExchangeId, text: &str) -> bool {
        if text.contains("close_stream") {
            for packet in &self.0.packets {
                self.tell(
                    socket,
                    NetworkEvent::Binary(SecretBytes::new(packet.clone())),
                );
            }
            let complete = r#"{"type":"SpeechComplete"}"#.to_owned();
            self.tell(socket, NetworkEvent::Text(complete.into()));
        }
        true
    }

    fn ask_last_organization(&self, _profile: ProfileId, _id: ExchangeId) -> bool {
        false
    }

    fn cancel(&self, _id: ExchangeId) {}
}
