//! Edge's network code as the tests have it: every request goes to a made-up service, which answers
//! on a thread of its own, as Edge does. No real address is ever asked.

use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::service_network::boundary::{Cookies, ExchangeId, HttpMethod, NetworkFailure};
use crate::service_network::edge_network::{EdgeNetwork, ProfileNetwork, ServiceNetwork};
use crate::service_network::exchange::request::{HttpRequest, SocketAddress};
use crate::service_network::exchange::response::ResponseHead;
use crate::service_network::exchange::{Arrivals, NetworkEvent};
use crate::service_network::secrets::SecretBytes;
use crate::service_network::site::{ProfileId, Site};

/// What each token of a made-up service starts with. No address may have it in it.
pub(crate) const TOKEN_MARK: &str = "secret-token-";
pub(crate) const PROFILE: ProfileId = ProfileId(4);
/// Where the pictures of accounts lie.
pub(crate) const PICTURE_ORIGIN: &str = "https://pictures.made.up";
/// Where the script of Gemini's page lies.
pub(crate) const SCRIPT_ORIGIN: &str = "https://scripts.gstatic.com";
/// Nobody is asked anything else without cookies.
const PUBLIC_ORIGINS: [&str; 2] = [PICTURE_ORIGIN, SCRIPT_ORIGIN];

const SETTLE_STEP: Duration = Duration::from_millis(2);
const LONGEST_SETTLING: Duration = Duration::from_secs(5);

/// When a request was given up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GivenUp {
    BeforeTheAnswer,
    InTheMiddle,
}

/// What reached the service.
#[derive(Clone, Debug)]
pub(crate) struct Received {
    pub(crate) id: ExchangeId,
    pub(crate) method: HttpMethod,
    pub(crate) cookies: Cookies,
    pub(crate) path: String,
    pub(crate) query: BTreeMap<String, String>,
    headers: String,
    pub(crate) body: String,
    pub(crate) given_up: Option<GivenUp>,
}

impl Received {
    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        let mut headers = self
            .headers
            .lines()
            .filter_map(|line| line.split_once(": "));
        headers
            .find(|(found, _)| *found == name)
            .map(|(_, value)| value)
    }

    /// The number of the token it came with.
    pub(crate) fn token(&self) -> Option<u32> {
        let (_, token) = self.header("Authorization")?.split_once(TOKEN_MARK)?;
        token.parse().ok()
    }

    /// The fields of its body, which is a form.
    pub(crate) fn form(&self) -> BTreeMap<String, String> {
        fields_of(&self.body)
    }
}

/// What came through one connection.
#[derive(Clone, Debug)]
pub(crate) struct Connection {
    pub(crate) id: ExchangeId,
    pub(crate) address: String,
    pub(crate) query: BTreeMap<String, String>,
    pub(crate) sent: Vec<serde_json::Value>,
    pub(crate) is_closed: bool,
}

/// A service that nobody asks for real. It is called on a thread of each exchange.
pub(crate) trait FakeService: Send + Sync + 'static {
    fn answer(&self, request: &Received, line: &Line);

    /// Somebody wants a connection.
    fn connect(&self, _connection: &Connection, line: &Line) {
        line.tell(NetworkEvent::Opened);
    }

    /// A message came through one.
    fn hear(&self, _connection: &Connection, _line: &Line) {}

    /// The organization used last.
    fn last_organization(&self) -> &'static str {
        ""
    }
}

#[derive(Default)]
struct Record {
    received: Mutex<Vec<Received>>,
    connections: Mutex<Vec<Connection>>,
    answered: Mutex<HashSet<ExchangeId>>,
    cookie_reads: Mutex<usize>,
}

fn locked<Value>(value: &Mutex<Value>) -> std::sync::MutexGuard<'_, Value> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The way back from the service for one exchange.
#[derive(Clone)]
pub(crate) struct Line {
    id: ExchangeId,
    arrivals: Arrivals,
    record: Arc<Record>,
}

impl Line {
    pub(crate) fn tell(&self, event: NetworkEvent) {
        self.arrivals.take(self.id, event);
    }

    /// Begins an answer.
    pub(crate) fn begin(&self, status: i32, headers: &str) {
        locked(&self.record.answered).insert(self.id);
        self.tell(NetworkEvent::Head(ResponseHead::new(
            status,
            headers.to_owned(),
        )));
    }

    pub(crate) fn piece(&self, bytes: &[u8]) {
        self.tell(NetworkEvent::Body(SecretBytes::new(bytes.to_vec())));
    }

    pub(crate) fn end(&self) {
        self.tell(NetworkEvent::Ended);
    }

    /// A whole answer.
    pub(crate) fn answer(&self, status: i32, headers: &str, body: &str) {
        self.begin(status, headers);
        // Cut anywhere, as they come.
        let (start, rest) = body.as_bytes().split_at(body.len() / 2);
        self.piece(start);
        self.piece(rest);
        self.end();
    }

    pub(crate) fn break_off(&self) {
        self.tell(NetworkEvent::Failed(NetworkFailure::Unreachable));
    }

    pub(crate) fn close(&self, code: i32) {
        self.note_closed();
        self.tell(NetworkEvent::Closed { code });
    }

    fn note_closed(&self) {
        let mut connections = locked(&self.record.connections);
        for connection in connections.iter_mut() {
            connection.is_closed |= connection.id == self.id;
        }
    }
}

struct FakeEdge {
    service: Arc<dyn FakeService>,
    arrivals: Arrivals,
    record: Arc<Record>,
}

impl FakeEdge {
    fn line(&self, id: ExchangeId) -> Line {
        Line {
            id,
            arrivals: self.arrivals.clone(),
            record: Arc::clone(&self.record),
        }
    }
}

impl EdgeNetwork for FakeEdge {
    fn load(&self, profile: ProfileId, id: ExchangeId, request: &HttpRequest) -> bool {
        assert_eq!(profile, PROFILE);
        let origin = match request.cookies() {
            Cookies::OfProfile => request.site().origin(),
            Cookies::None => PUBLIC_ORIGINS
                .into_iter()
                .find(|origin| request.address().starts_with(origin))
                .unwrap(),
        };
        let (path, query) = parts_of(request.address(), origin);
        let text = |bytes: &[u8]| String::from_utf8(bytes.to_vec()).unwrap();
        let received = Received {
            id,
            method: request.method(),
            cookies: request.cookies(),
            path,
            query,
            headers: text(request.headers()),
            body: text(request.body()),
            given_up: None,
        };
        assert_eq!(received.header("Accept"), Some("*/*"));
        let has_token = received.headers.contains(TOKEN_MARK);
        assert!(!has_token || origin == Site::Chatgpt.origin());
        locked(&self.record.received).push(received.clone());
        let (service, line) = (Arc::clone(&self.service), self.line(id));
        thread::spawn(move || service.answer(&received, &line));
        true
    }

    fn connect(&self, profile: ProfileId, id: ExchangeId, address: &SocketAddress) -> bool {
        assert_eq!(profile, PROFILE);
        let origin = address.site().socket_origin();
        let (path, query) = parts_of(address.as_str(), origin);
        let connection = Connection {
            id,
            address: format!("{origin}{path}"),
            query,
            sent: Vec::new(),
            is_closed: false,
        };
        locked(&self.record.connections).push(connection.clone());
        let (service, line) = (Arc::clone(&self.service), self.line(id));
        thread::spawn(move || service.connect(&connection, &line));
        true
    }

    fn send_text(&self, socket: ExchangeId, text: &str) -> bool {
        let mut connections = locked(&self.record.connections);
        let mut open = connections.iter_mut();
        let Some(connection) = open.find(|open| open.id == socket && !open.is_closed) else {
            return false;
        };
        connection.sent.push(serde_json::from_str(text).unwrap());
        let connection = connection.clone();
        let (service, line) = (Arc::clone(&self.service), self.line(socket));
        thread::spawn(move || service.hear(&connection, &line));
        true
    }

    fn ask_last_organization(&self, profile: ProfileId, id: ExchangeId) -> bool {
        assert_eq!(profile, PROFILE);
        *locked(&self.record.cookie_reads) += 1;
        let name = self.service.last_organization().to_owned();
        self.line(id)
            .tell(NetworkEvent::LastOrganization(name.into()));
        true
    }

    fn cancel(&self, id: ExchangeId) {
        self.line(id).note_closed();
        let is_answered = locked(&self.record.answered).contains(&id);
        for request in locked(&self.record.received).iter_mut() {
            if request.id == id {
                request.given_up = Some(if is_answered {
                    GivenUp::InTheMiddle
                } else {
                    GivenUp::BeforeTheAnswer
                });
            }
        }
    }
}

/// The network of one test.
pub(crate) struct FakeNetwork {
    network: ServiceNetwork,
    arrivals: Arrivals,
    record: Arc<Record>,
}

impl FakeNetwork {
    pub(crate) fn of(service: impl FakeService) -> Self {
        let (arrivals, record) = (Arrivals::default(), Arc::<Record>::default());
        let edge = FakeEdge {
            service: Arc::new(service),
            arrivals: arrivals.clone(),
            record: Arc::clone(&record),
        };
        Self {
            network: ServiceNetwork::new(edge, arrivals.clone()),
            arrivals,
            record,
        }
    }

    pub(crate) const fn network(&self) -> &ServiceNetwork {
        &self.network
    }

    pub(crate) fn profile(&self) -> ProfileNetwork {
        self.network.of_profile(PROFILE)
    }

    pub(crate) fn received(&self) -> Vec<Received> {
        locked(&self.record.received).clone()
    }

    pub(crate) fn received_at(&self, path_end: &str) -> Vec<Received> {
        let mut received = self.received();
        received.retain(|request| request.path.ends_with(path_end));
        received
    }

    pub(crate) fn connections(&self) -> Vec<Connection> {
        locked(&self.record.connections).clone()
    }

    pub(crate) fn cookie_reads(&self) -> usize {
        *locked(&self.record.cookie_reads)
    }

    /// Whether nobody waits for anything any more.
    pub(crate) fn is_idle(&self) -> bool {
        self.arrivals.is_empty()
    }

    pub(crate) fn wait_until(&self, is_so: impl Fn(&Self) -> bool) {
        let begun = Instant::now();
        while !is_so(self) {
            assert!(begun.elapsed() < LONGEST_SETTLING);
            thread::sleep(SETTLE_STEP);
        }
    }
}

/// The path and the query of `address`, which has to be one of the site at `origin`.
fn parts_of(address: &str, origin: &str) -> (String, BTreeMap<String, String>) {
    assert!(!address.contains(TOKEN_MARK));
    let target = address.strip_prefix(origin).unwrap();
    assert!(target.starts_with('/'));
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    (path.to_owned(), fields_of(query))
}

fn fields_of(form: &str) -> BTreeMap<String, String> {
    let fields = form.split('&').filter_map(|field| field.split_once('='));
    fields
        .map(|(name, value)| (decoded(name), decoded(value)))
        .collect()
}

fn decoded(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.as_bytes();
    while let [first, following @ ..] = rest {
        rest = following;
        if *first != b'%' {
            bytes.push(*first);
            continue;
        }
        let (digits, following) = following.split_at(2);
        bytes.push(u8::from_str_radix(str::from_utf8(digits).unwrap(), 16).unwrap());
        rest = following;
    }
    String::from_utf8(bytes).unwrap()
}
