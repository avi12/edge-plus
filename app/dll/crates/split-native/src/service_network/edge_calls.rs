//! The way to Edge's network code: the functions of the DLL's C++ that ask it, and what they tell of
//! the answers.

use std::fmt;

use split_core::service_network::boundary::{
    ExchangeId, HttpRequestView, NetworkCalls, NetworkEventKind, NetworkEventView, NetworkFailure,
    SocketRequestView,
};
use split_core::service_network::edge_network::EdgeNetwork;
use split_core::service_network::exchange::NetworkEvent;
use split_core::service_network::exchange::request::{HttpRequest, SocketAddress};
use split_core::service_network::exchange::response::ResponseHead;
use split_core::service_network::secrets::SecretBytes;
use split_core::service_network::site::ProfileId;

use crate::foreign_memory::copy_foreign;

/// Asks C++.
pub(crate) struct EdgeCalls(NetworkCalls);

// SAFETY: `EdgeCalls::new` asks for functions and a context that any thread may use.
unsafe impl Send for EdgeCalls {}
// SAFETY: as above.
unsafe impl Sync for EdgeCalls {}

impl EdgeCalls {
    /// # Safety
    /// Every function of `calls` must keep to what [`NetworkCalls`] says and take its context, from any
    /// thread, as long as this lives.
    pub(crate) const unsafe fn new(calls: NetworkCalls) -> Self {
        Self(calls)
    }
}

impl fmt::Debug for EdgeCalls {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("EdgeCalls").finish_non_exhaustive()
    }
}

impl EdgeNetwork for EdgeCalls {
    fn load(&self, profile: ProfileId, id: ExchangeId, request: &HttpRequest) -> bool {
        let view = HttpRequestView {
            site: request.site(),
            profile,
            id,
            method: request.method(),
            cookies: request.cookies(),
            address: request.address().as_ptr(),
            address_length: request.address().len(),
            headers: request.headers().as_ptr(),
            headers_length: request.headers().len(),
            body: request.body().as_ptr(),
            body_length: request.body().len(),
        };
        // SAFETY: `new`'s caller vouched for the function, and `request` outlives the call.
        unsafe { (self.0.load)(self.0.context, &raw const view) }
    }

    fn connect(&self, profile: ProfileId, id: ExchangeId, address: &SocketAddress) -> bool {
        let view = SocketRequestView {
            site: address.site(),
            profile,
            id,
            address: address.as_str().as_ptr(),
            address_length: address.as_str().len(),
        };
        // SAFETY: as in `load`.
        unsafe { (self.0.connect)(self.0.context, &raw const view) }
    }

    fn send_text(&self, socket: ExchangeId, text: &str) -> bool {
        // SAFETY: as in `load`.
        unsafe { (self.0.send_text)(self.0.context, socket, text.as_ptr(), text.len()) }
    }

    fn ask_last_organization(&self, profile: ProfileId, id: ExchangeId) -> bool {
        // SAFETY: `new`'s caller vouched for the function.
        unsafe { (self.0.ask_last_organization)(self.0.context, profile, id) }
    }

    fn cancel(&self, id: ExchangeId) {
        // SAFETY: as above.
        unsafe { (self.0.cancel)(self.0.context, id) }
    }
}

/// What `view` tells. A kind or a failure we don't know ends the exchange.
///
/// # Safety
/// `view` must hold bytes of its length.
pub(crate) unsafe fn read_event(view: &NetworkEventView) -> NetworkEvent {
    let mut kinds = NetworkEventKind::ALL.into_iter();
    let Some(kind) = kinds.find(|kind| *kind as i32 == view.kind) else {
        return NetworkEvent::Failed(NetworkFailure::Unreachable);
    };
    // SAFETY: the caller vouches for the bytes and their length.
    let bytes = || unsafe { copy_foreign(view.bytes, view.length) };
    match kind {
        NetworkEventKind::Head => {
            let headers = String::from_utf8_lossy(&bytes()).into_owned();
            NetworkEvent::Head(ResponseHead::new(view.status, headers))
        }
        NetworkEventKind::Body => NetworkEvent::Body(SecretBytes::new(bytes())),
        NetworkEventKind::Ended => NetworkEvent::Ended,
        NetworkEventKind::Opened => NetworkEvent::Opened,
        NetworkEventKind::Text => NetworkEvent::Text(SecretBytes::new(bytes())),
        NetworkEventKind::Binary => NetworkEvent::Binary(SecretBytes::new(bytes())),
        NetworkEventKind::Closed => NetworkEvent::Closed { code: view.status },
        NetworkEventKind::LastOrganization => {
            NetworkEvent::LastOrganization(SecretBytes::new(bytes()))
        }
        NetworkEventKind::Failed => {
            let mut failures = NetworkFailure::ALL.into_iter();
            let failure = failures.find(|failure| *failure as i32 == view.status);
            NetworkEvent::Failed(failure.unwrap_or(NetworkFailure::Unreachable))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use split_core::chatgpt::voices::ChatgptVoices;
    use split_core::service_network::boundary::HttpMethod;
    use split_core::service_network::edge_network::ServiceNetwork;
    use split_core::service_network::exchange::Arrivals;
    use split_core::service_network::failure::ServiceFailure;
    use split_core::service_network::site::Site;
    use split_core::stop::StopSource;
    use split_core::voice_lists::fetch_voices;
    use std::ffi::c_void;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::thread;
    use std::time::Duration;

    const PROFILE: ProfileId = ProfileId(4);
    const PATIENCE: Duration = Duration::from_secs(5);

    /// What the C++ of a test was asked.
    #[derive(Debug, PartialEq)]
    enum Call {
        Load {
            site: Site,
            profile: ProfileId,
            id: ExchangeId,
            method: HttpMethod,
            address: String,
            headers: String,
            body: String,
        },
        Cancel(ExchangeId),
    }

    unsafe fn text_at(start: *const u8, length: usize) -> String {
        // SAFETY: the caller vouches for it.
        String::from_utf8(unsafe { copy_foreign(start, length) }).unwrap()
    }

    unsafe extern "C" fn note_load(calls: *mut c_void, request: *const HttpRequestView) -> bool {
        // SAFETY: each test hands over its own `Sender`, and a request that is good for the call.
        let (calls, request) = unsafe { (&*calls.cast::<Sender<Call>>(), &*request) };
        // SAFETY: as above.
        let call = unsafe {
            Call::Load {
                site: request.site,
                profile: request.profile,
                id: request.id,
                method: request.method,
                address: text_at(request.address, request.address_length),
                headers: text_at(request.headers, request.headers_length),
                body: text_at(request.body, request.body_length),
            }
        };
        calls.send(call).is_ok()
    }

    unsafe extern "C" fn note_cancel(calls: *mut c_void, id: ExchangeId) {
        // SAFETY: as in `note_load`.
        let calls = unsafe { &*calls.cast::<Sender<Call>>() };
        calls.send(Call::Cancel(id)).unwrap();
    }

    unsafe extern "C" fn refuse_load(_: *mut c_void, _: *const HttpRequestView) -> bool {
        false
    }
    unsafe extern "C" fn refuse_socket(_: *mut c_void, _: *const SocketRequestView) -> bool {
        false
    }
    unsafe extern "C" fn refuse_text(
        _: *mut c_void,
        _: ExchangeId,
        _: *const u8,
        _: usize,
    ) -> bool {
        false
    }
    unsafe extern "C" fn refuse_cookie(_: *mut c_void, _: ProfileId, _: ExchangeId) -> bool {
        false
    }

    /// C++ as a test has it, which notes its calls.
    struct Cpp {
        /// Its own place in memory: C++'s context.
        _calls: Box<Sender<Call>>,
        asked: Receiver<Call>,
        arrivals: Arrivals,
        network: ServiceNetwork,
    }

    impl Cpp {
        fn new(load: unsafe extern "C" fn(*mut c_void, *const HttpRequestView) -> bool) -> Self {
            let (sender, asked) = channel();
            let calls = Box::new(sender);
            // SAFETY: the functions take the `Sender` that lives as long as the network.
            let edge = unsafe {
                EdgeCalls::new(NetworkCalls {
                    context: (&raw const *calls).cast_mut().cast(),
                    load,
                    connect: refuse_socket,
                    send_text: refuse_text,
                    ask_last_organization: refuse_cookie,
                    cancel: note_cancel,
                })
            };
            let arrivals = Arrivals::default();
            Self {
                _calls: calls,
                asked,
                network: ServiceNetwork::new(edge, arrivals.clone()),
                arrivals,
            }
        }

        fn next_load(&self) -> (ExchangeId, String, String) {
            let call = self.asked.recv_timeout(PATIENCE).unwrap();
            let Call::Load {
                site,
                profile,
                id,
                method,
                address,
                headers,
                body,
            } = call
            else {
                panic!("nothing is given up: {call:?}")
            };
            assert_eq!(
                (site, profile, method),
                (Site::Chatgpt, PROFILE, HttpMethod::Get)
            );
            assert_eq!(body, "");
            (id, address, headers)
        }

        fn tell(&self, id: ExchangeId, kind: NetworkEventKind, status: i32, bytes: &str) {
            let view = NetworkEventView {
                id,
                kind: kind as i32,
                status,
                bytes: bytes.as_ptr(),
                length: bytes.len(),
            };
            // SAFETY: the bytes have that length.
            self.arrivals.take(id, unsafe { read_event(&view) });
        }

        fn answer(&self, id: ExchangeId, body: &str) {
            let headers = "content-type: application/json\n";
            self.tell(id, NetworkEventKind::Head, 200, headers);
            self.tell(id, NetworkEventKind::Body, 0, body);
            self.tell(id, NetworkEventKind::Ended, 0, "");
        }
    }

    #[test]
    fn an_answer_comes_to_who_asked() {
        let cpp = Cpp::new(note_load);
        let stop = StopSource::new().token();
        let profile = cpp.network.of_profile(PROFILE);
        thread::scope(|scope| {
            let reading = scope.spawn(|| fetch_voices::<ChatgptVoices>(&profile, &[], &stop));
            let (session, address, headers) = cpp.next_load();
            assert_eq!(address, "https://chatgpt.com/api/auth/session");
            assert_eq!(headers, "Accept: */*\r\n");
            // One that nobody waits for goes nowhere.
            cpp.answer(ExchangeId(999), "{}");
            cpp.answer(session, r#"{"accessToken":"secret-token-1"}"#);
            let (voices, address, headers) = cpp.next_load();
            assert_ne!(voices, session);
            assert_eq!(address, "https://chatgpt.com/backend-api/settings/voices");
            let lines = "Accept: */*\r\nAuthorization: Bearer secret-token-1\r\n";
            assert_eq!(headers, lines);
            cpp.answer(voices, r#"{"voices":[{"voice":"cove","name":"Cove"}]}"#);
            let list = reading.join().unwrap().unwrap();
            assert_eq!(list.offered()[0].name, "Cove");
        });
        assert_eq!(cpp.asked.try_iter().count(), 0, "nothing was given up");
    }

    #[test]
    fn a_stop_takes_the_request_back() {
        let cpp = Cpp::new(note_load);
        let source = StopSource::new();
        let stop = source.token();
        let profile = cpp.network.of_profile(PROFILE);
        thread::scope(|scope| {
            let reading = scope.spawn(|| fetch_voices::<ChatgptVoices>(&profile, &[], &stop));
            let (session, _, _) = cpp.next_load();
            source.stop();
            assert_eq!(reading.join().unwrap(), Err(ServiceFailure::Stopped));
            assert_eq!(cpp.asked.try_recv(), Ok(Call::Cancel(session)));
        });
    }

    #[test]
    fn why_there_is_no_answer_is_told() {
        let stop = StopSource::new().token();
        let refusing = Cpp::new(refuse_load);
        let profile = refusing.network.of_profile(PROFILE);
        let list = fetch_voices::<ChatgptVoices>(&profile, &[], &stop);
        assert_eq!(list, Err(ServiceFailure::NotAsked));
        for (status, expected) in [
            (NetworkFailure::NoProfile as i32, ServiceFailure::NotAsked),
            (NetworkFailure::Unreachable as i32, ServiceFailure::Closed),
            (NetworkFailure::SwitchedOff as i32, ServiceFailure::Stopped),
            (
                NetworkFailure::NoAccount as i32,
                ServiceFailure::NotSignedIn,
            ),
            (99, ServiceFailure::Closed),
        ] {
            let cpp = Cpp::new(note_load);
            let profile = cpp.network.of_profile(PROFILE);
            thread::scope(|scope| {
                let reading = scope.spawn(|| fetch_voices::<ChatgptVoices>(&profile, &[], &stop));
                let (session, _, _) = cpp.next_load();
                cpp.tell(session, NetworkEventKind::Failed, status, "");
                assert_eq!(reading.join().unwrap(), Err(expected), "{status}");
            });
            assert_eq!(cpp.asked.try_iter().count(), 0, "it is over already");
        }
    }

    #[test]
    fn what_is_not_known_ends_the_exchange() {
        let view = NetworkEventView {
            id: ExchangeId(1),
            kind: 0,
            status: 0,
            bytes: std::ptr::null(),
            length: 7,
        };
        // SAFETY: null needs no length.
        let event = unsafe { read_event(&view) };
        assert!(matches!(
            event,
            NetworkEvent::Failed(NetworkFailure::Unreachable)
        ));
    }
}
