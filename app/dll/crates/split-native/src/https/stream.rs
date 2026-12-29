//! One HTTPS GET, its body handed over as it arrives, and stopped at once from any thread. It sends
//! no cookies and no credentials.
//!
//! `WinHTTP` works in the background and the calling thread waits for it beside the stop request. So
//! only the thread that uses the handles closes them: closing one under a blocked call is a race
//! `WinHTTP` does not allow.

use super::internet::{InternetHandle, Session, succeeded};
use crate::event::{Event, EventReset};
use crate::log;
use split_core::stop::{StopCallback, StopToken};
use std::ffi::c_void;
use std::io;
use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;
use windows_sys::Win32::Foundation::{ERROR_SUCCESS, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::Networking::WinHttp::{
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ASYNC_RESULT, WINHTTP_CALLBACK_STATUS_DATA_AVAILABLE,
    WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE, WINHTTP_CALLBACK_STATUS_READ_COMPLETE,
    WINHTTP_CALLBACK_STATUS_REQUEST_ERROR, WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE,
    WINHTTP_DISABLE_AUTHENTICATION, WINHTTP_DISABLE_COOKIES, WINHTTP_DISABLE_REDIRECTS,
    WINHTTP_FLAG_ESCAPE_DISABLE, WINHTTP_FLAG_SECURE, WINHTTP_OPTION_DISABLE_FEATURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpConnect, WinHttpOpenRequest,
    WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest,
};
use windows_sys::Win32::System::Threading::WaitForMultipleObjects;
use windows_sys::w;

/// The HTTP statuses that make a difference here.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HttpStatus {
    /// The answer has what was asked for.
    Success = 200,
    BadRequest = 400,
    Unauthorized = 401,
    Forbidden = 403,
}

impl TryFrom<u32> for HttpStatus {
    type Error = u32;

    /// Gives back a status that makes none.
    fn try_from(status: u32) -> Result<Self, u32> {
        [
            Self::Success,
            Self::BadRequest,
            Self::Unauthorized,
            Self::Forbidden,
        ]
        .into_iter()
        .find(|known| *known as u32 == status)
        .ok_or(status)
    }
}

/// The statuses that tell how an operation ended.
const OPERATION_ENDS: u32 = WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE
    | WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE
    | WINHTTP_CALLBACK_STATUS_DATA_AVAILABLE
    | WINHTTP_CALLBACK_STATUS_READ_COMPLETE
    | WINHTTP_CALLBACK_STATUS_REQUEST_ERROR;

const BUFFER_SIZE: usize = 16 * 1024;

/// What the stream does when the answer is somewhere else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Redirects {
    /// Asks there, but only ever another https address.
    Follow,
    /// Takes the redirect for the answer.
    Refuse,
}

/// What to ask for.
pub(crate) struct HttpsRequest<'request> {
    /// Whose server it is, as the log names them.
    pub(crate) owner: &'static str,
    pub(crate) host: &'request str,
    /// The path and the query, ready to send.
    pub(crate) target: &'request str,
    pub(crate) redirects: Redirects,
}

/// Why nothing more comes from a stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StreamEnd {
    /// The answer is complete.
    Complete,
    /// A stop was asked for.
    Stopped,
    /// The deadline passed.
    TimedOut,
    /// The log says why.
    Failed,
}

#[derive(Clone, Copy)]
enum Operation {
    Open,
    Send,
    Receive,
    Wait,
    Read,
}

impl Operation {
    fn name(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Send => "send",
            Self::Receive => "receive",
            Self::Wait => "wait",
            Self::Read => "read",
        }
    }
}

/// How the operation that ran in the background ended. Written by `WinHTTP`'s thread before the
/// event is set, read after; there is one operation at a time.
struct Exchange {
    operation_ended: Event,
    error: AtomicU32,
    arrived_size: AtomicU32,
}

impl Exchange {
    fn end_operation(&self, error: u32, arrived_size: u32) {
        self.error.store(error, Ordering::Relaxed);
        self.arrived_size.store(arrived_size, Ordering::Relaxed);
        self.operation_ended.signal();
    }

    fn arrived_size(&self) -> u32 {
        self.arrived_size.load(Ordering::Relaxed)
    }
}

/// An answer that is arriving. The fields go in this order: the handles are closed and the
/// session's last callback is over before the memory `WinHTTP` writes to goes.
pub(crate) struct HttpsStream {
    owner: &'static str,
    request: InternetHandle,
    _connection: InternetHandle,
    _session: Session,
    exchange: Arc<Exchange>,
    // While a read runs, only WinHTTP touches what is in it.
    buffer: Vec<u8>,
    end: Option<StreamEnd>,
    _stop_signal: StopCallback,
    stop_requested: Arc<Event>,
}

impl HttpsStream {
    /// Sends the request and waits for the answer's headers.
    pub(crate) fn open(
        request: &HttpsRequest<'_>,
        stop: &StopToken,
        deadline: Instant,
    ) -> Result<Self, StreamEnd> {
        let mut stream = Self::prepare(request, stop)
            .map_err(|error| fail(request.owner, Operation::Open, &error))?;
        let context = Arc::as_ptr(&stream.exchange).expose_provenance();
        // SAFETY: the request is open, sends neither headers nor a body, and its context stays
        // until the last callback is over.
        let is_sending = unsafe {
            WinHttpSendRequest(
                stream.request.as_ptr(),
                ptr::null(),
                0,
                ptr::null(),
                0,
                0,
                context,
            )
        };
        stream.await_operation(is_sending, Operation::Send, deadline)?;
        // SAFETY: the request is open and sent.
        let is_receiving =
            unsafe { WinHttpReceiveResponse(stream.request.as_ptr(), ptr::null_mut()) };
        stream.await_operation(is_receiving, Operation::Receive, deadline)?;
        Ok(stream)
    }

    fn prepare(request: &HttpsRequest<'_>, stop: &StopToken) -> io::Result<Self> {
        let exchange = Arc::new(Exchange {
            operation_ended: Event::new(EventReset::Automatic)?,
            error: AtomicU32::new(ERROR_SUCCESS),
            arrived_size: AtomicU32::new(0),
        });
        let stop_requested = Arc::new(Event::new(EventReset::Never)?);
        let session = Session::open(Some(on_status), OPERATION_ENDS)?;
        let connection = connect(&session, request.host)?;
        let handle = open_request(&connection, request)?;
        let stop_signal = stop.on_stop({
            let stop_requested = Arc::clone(&stop_requested);
            move || stop_requested.signal()
        });
        Ok(Self {
            owner: request.owner,
            request: handle,
            _connection: connection,
            _session: session,
            exchange,
            buffer: vec![0; BUFFER_SIZE],
            end: None,
            _stop_signal: stop_signal,
            stop_requested,
        })
    }

    /// The HTTP status; 0 without one.
    pub(crate) fn status(&self) -> u32 {
        let mut status = 0_u32;
        let mut size = u32::BITS / u8::BITS;
        // SAFETY: the request has its headers, and `status` has the `size` bytes of a number.
        unsafe {
            WinHttpQueryHeaders(
                self.request.as_ptr(),
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                ptr::null(),
                (&raw mut status).cast(),
                &raw mut size,
                ptr::null_mut(),
            )
        };
        status
    }

    /// Waits for the next bytes of the body, however few.
    pub(crate) fn read(&mut self, deadline: Instant) -> Result<&[u8], StreamEnd> {
        // An operation that was given up may still be running.
        if let Some(end) = self.end {
            return Err(end);
        }
        // A read of its own waits until it has filled the buffer, so it is asked for no more than
        // there is.
        // SAFETY: the request is open, and the size comes with the callback.
        let is_asking =
            unsafe { WinHttpQueryDataAvailable(self.request.as_ptr(), ptr::null_mut()) };
        self.await_operation(is_asking, Operation::Wait, deadline)?;
        let arrived_size = self.exchange.arrived_size();
        if arrived_size == 0 {
            self.end = Some(StreamEnd::Complete);
            return Err(StreamEnd::Complete);
        }
        let capacity = u32::try_from(self.buffer.len()).unwrap_or(u32::MAX);
        // SAFETY: the buffer has at least as many bytes, stays where it is until the last callback
        // is over, and is not touched before the read ends.
        let is_reading = unsafe {
            WinHttpReadData(
                self.request.as_ptr(),
                self.buffer.as_mut_ptr().cast(),
                arrived_size.min(capacity),
                ptr::null_mut(),
            )
        };
        self.await_operation(is_reading, Operation::Read, deadline)?;
        let read_size = usize::try_from(self.exchange.arrived_size()).unwrap_or(usize::MAX);
        Ok(self.buffer.get(..read_size).unwrap_or_default())
    }

    /// Waits for the operation that was just started, if it was.
    fn await_operation(
        &mut self,
        is_started: i32,
        operation: Operation,
        deadline: Instant,
    ) -> Result<(), StreamEnd> {
        let outcome = succeeded(is_started)
            .map_err(|error| fail(self.owner, operation, &error))
            .and_then(|()| self.wait(operation, deadline));
        self.end = outcome.err();
        outcome
    }

    fn wait(&self, operation: Operation, deadline: Instant) -> Result<(), StreamEnd> {
        const STOPPED: u32 = WAIT_OBJECT_0;
        const ENDED: u32 = WAIT_OBJECT_0 + 1;
        let events = [
            self.stop_requested.handle(),
            self.exchange.operation_ended.handle(),
        ];
        // SAFETY: both events are open as long as `self`.
        let outcome =
            unsafe { WaitForMultipleObjects(2, events.as_ptr(), 0, milliseconds_until(deadline)) };
        match outcome {
            STOPPED => Err(StreamEnd::Stopped),
            ENDED => match self.exchange.error.load(Ordering::Relaxed) {
                ERROR_SUCCESS => Ok(()),
                error => Err(fail(self.owner, operation, &os_error(error))),
            },
            WAIT_TIMEOUT => Err(StreamEnd::TimedOut),
            _ => Err(fail(self.owner, operation, &io::Error::last_os_error())),
        }
    }
}

fn connect(session: &Session, host: &str) -> io::Result<InternetHandle> {
    let host = terminated(host);
    // SAFETY: the session is open and the host terminated.
    unsafe {
        InternetHandle::from_opened(WinHttpConnect(
            session.as_ptr(),
            host.as_ptr(),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ))
    }
}

fn open_request(
    connection: &InternetHandle,
    request: &HttpsRequest<'_>,
) -> io::Result<InternetHandle> {
    let target = terminated(request.target);
    // SAFETY: the connection is open, the verb and the target are terminated, the rest is optional.
    let handle = unsafe {
        InternetHandle::from_opened(WinHttpOpenRequest(
            connection.as_ptr(),
            w!("GET"),
            target.as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE | WINHTTP_FLAG_ESCAPE_DISABLE,
        ))
    }?;
    let without_credentials = WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION;
    let disabled = match request.redirects {
        Redirects::Follow => without_credentials,
        Redirects::Refuse => without_credentials | WINHTTP_DISABLE_REDIRECTS,
    };
    // SAFETY: the option takes a u32 of flags.
    unsafe { handle.set_option(WINHTTP_OPTION_DISABLE_FEATURE, &disabled) }?;
    Ok(handle)
}

/// Called on `WinHTTP`'s threads, one operation at a time.
unsafe extern "system" fn on_status(
    _handle: *mut c_void,
    context: usize,
    status: u32,
    information: *mut c_void,
    information_size: u32,
) {
    // SAFETY: the context is null or the exchange of a stream, which waits for the last callback
    // before it lets go of it.
    let exchange = unsafe { ptr::with_exposed_provenance::<Exchange>(context).as_ref() };
    let Some(exchange) = exchange else {
        return;
    };
    match status {
        WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE
        | WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE => exchange.end_operation(ERROR_SUCCESS, 0),
        WINHTTP_CALLBACK_STATUS_DATA_AVAILABLE => {
            // SAFETY: with this status comes a DWORD.
            let arrived_size = unsafe { information.cast::<u32>().read_unaligned() };
            exchange.end_operation(ERROR_SUCCESS, arrived_size);
        }
        WINHTTP_CALLBACK_STATUS_READ_COMPLETE => {
            exchange.end_operation(ERROR_SUCCESS, information_size);
        }
        WINHTTP_CALLBACK_STATUS_REQUEST_ERROR => {
            // SAFETY: with this status comes a WINHTTP_ASYNC_RESULT.
            let result = unsafe { information.cast::<WINHTTP_ASYNC_RESULT>().read_unaligned() };
            exchange.end_operation(result.dwError, 0);
        }
        _ => {}
    }
}

fn terminated(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn os_error(code: u32) -> io::Error {
    io::Error::from_raw_os_error(code.cast_signed())
}

fn milliseconds_until(deadline: Instant) -> u32 {
    const NANOSECONDS: u128 = 1_000_000;
    // Behind it comes INFINITE.
    const LONGEST: u32 = u32::MAX - 1;
    let left = deadline.saturating_duration_since(Instant::now());
    u32::try_from(left.as_nanos().div_ceil(NANOSECONDS)).map_or(LONGEST, |left| left.min(LONGEST))
}

fn fail(owner: &str, operation: Operation, error: &io::Error) -> StreamEnd {
    log::write(format_args!(
        "[voices] {owner}: {} failed ({})",
        operation.name(),
        error.raw_os_error().unwrap_or_default()
    ));
    StreamEnd::Failed
}
