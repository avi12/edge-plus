//! The way to a page of a service's site: the DLL's C++ finds or opens it and runs the scripts in
//! it, on Edge's own thread.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::{fmt, slice};

use split_core::service_page::page::{ScriptFailure, ServicePage, ServicePages};
use split_core::service_page::script_request::{
    PageNeed, ProfileId, ScriptAnswer, ScriptOutcome, ScriptRequest, ScriptRequestId, Site,
};
use split_core::speech::speaker_parts::AskPage;
use split_core::stop::StopToken;

type Answer = Result<String, ScriptFailure>;

/// The C++ side: what to call, and with what.
struct Asked {
    ask: AskPage,
    context: *mut c_void,
}

// SAFETY: `PageBridge::new` asks for a function and a context that any thread may use.
unsafe impl Send for Asked {}
// SAFETY: as above.
unsafe impl Sync for Asked {}

struct Shared {
    asked: Asked,
    last_id: AtomicU64,
    waiting: Mutex<HashMap<ScriptRequestId, mpsc::Sender<Answer>>>,
}

/// Asks C++, and takes its answers to who is waiting for them. Its clones are the same one.
#[derive(Clone)]
pub struct PageBridge(Arc<Shared>);

impl PageBridge {
    /// # Safety
    /// `ask` must keep to what [`AskPage`] says and take `context`, from any thread, as long as this
    /// lives.
    pub unsafe fn new(ask: AskPage, context: *mut c_void) -> Self {
        Self(Arc::new(Shared {
            asked: Asked { ask, context },
            last_id: AtomicU64::new(0),
            waiting: Mutex::default(),
        }))
    }

    /// Hands an answer to who asked. Nobody may be waiting any more.
    ///
    /// # Safety
    /// `answer` must hold a text of its length.
    pub unsafe fn take_answer(&self, answer: &ScriptAnswer) {
        let Some(waiting) = self.waiting().remove(&answer.id) else {
            return;
        };
        // SAFETY: the caller vouches for the text and its length.
        let text = unsafe { copy_bytes(answer.text, answer.text_length) };
        // Who asked may have left since.
        let _sent = waiting.send(read_answer(answer.outcome, text));
    }

    fn waiting(&self) -> MutexGuard<'_, HashMap<ScriptRequestId, mpsc::Sender<Answer>>> {
        self.0
            .waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn next_id(&self) -> ScriptRequestId {
        ScriptRequestId(self.0.last_id.fetch_add(1, Ordering::Relaxed))
    }

    /// The pages of one site, as the service that is asked through them takes them.
    pub fn for_site(&self, site: Site) -> SitePages {
        SitePages {
            bridge: self.clone(),
            site,
        }
    }

    fn ask(&self, page: PageKey, id: ScriptRequestId, script: &str, need: PageNeed) -> bool {
        let request = ScriptRequest {
            site: page.site,
            profile: page.profile,
            id,
            script: script.as_ptr(),
            script_length: script.len(),
            need,
        };
        // SAFETY: `new` was vouched for both, and the request and its script outlive the call.
        unsafe { (self.0.asked.ask)(self.0.asked.context, &raw const request) }
    }

    fn run(&self, page: PageKey, script: &str, stop: &StopToken) -> Answer {
        let (answering, answered) = mpsc::channel();
        let stopping = answering.clone();
        let id = self.next_id();
        self.waiting().insert(id, answering);
        let _callback = stop.on_stop(move || {
            // The receiver lives longer than the callback.
            let _sent = stopping.send(Err(ScriptFailure::Stopped));
        });
        let answer = if self.ask(page, id, script, PageNeed::OpenIfNone) {
            // The callback holds a sender, so the channel can't close first.
            answered.recv().unwrap_or(Err(ScriptFailure::NoAnswer))
        } else {
            Err(ScriptFailure::NoPage)
        };
        self.waiting().remove(&id);
        answer
    }
}

impl fmt::Debug for PageBridge {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("PageBridge").finish_non_exhaustive()
    }
}

/// The pages of one site, one for each profile.
#[derive(Clone, Debug)]
pub struct SitePages {
    bridge: PageBridge,
    site: Site,
}

impl ServicePages for SitePages {
    type Page = ProfilePage;

    fn page_of(&self, profile: ProfileId) -> ProfilePage {
        ProfilePage {
            bridge: self.bridge.clone(),
            page: PageKey {
                site: self.site,
                profile,
            },
        }
    }
}

/// Which page: one for each site and profile.
#[derive(Clone, Copy, Debug)]
struct PageKey {
    site: Site,
    profile: ProfileId,
}

/// The page of one profile.
#[derive(Debug)]
pub struct ProfilePage {
    bridge: PageBridge,
    page: PageKey,
}

impl ServicePage for ProfilePage {
    fn run_script(&self, script: &str, stop: &StopToken) -> Answer {
        self.bridge.run(self.page, script, stop)
    }

    fn post_script(&self, script: &str) {
        let id = self.bridge.next_id();
        // Nobody waits for the answer, and with no page there is nothing to say.
        let _is_asked = self
            .bridge
            .ask(self.page, id, script, PageNeed::AlreadyInUse);
    }
}

fn read_answer(outcome: i32, text: Vec<u8>) -> Answer {
    let outcome = ScriptOutcome::ALL
        .into_iter()
        .find(|known| *known as i32 == outcome)
        .ok_or(ScriptFailure::NoAnswer)?;
    match outcome {
        ScriptOutcome::Answered => {
            String::from_utf8(text).map_err(|_not_utf8| ScriptFailure::NoAnswer)
        }
        ScriptOutcome::NoString | ScriptOutcome::PageGone | ScriptOutcome::TimedOut => {
            Err(ScriptFailure::NoAnswer)
        }
        ScriptOutcome::NoPage => Err(ScriptFailure::NoPage),
        ScriptOutcome::Closed => Err(ScriptFailure::Stopped),
    }
}

/// # Safety
/// `text` must be null or hold `length` bytes.
unsafe fn copy_bytes(text: *const u8, length: usize) -> Vec<u8> {
    if text.is_null() {
        return Vec::new();
    }
    // SAFETY: the caller vouches for it.
    unsafe { slice::from_raw_parts(text, length) }.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use split_core::stop::StopSource;
    use std::ptr;
    use std::thread;
    use std::time::Duration;

    const PROFILE: ProfileId = ProfileId(9);

    /// What the C++ of a test was asked.
    type Calls = Mutex<mpsc::Sender<(Site, ProfileId, ScriptRequestId, String, PageNeed)>>;

    unsafe extern "C" fn note(calls: *mut c_void, request: *const ScriptRequest) -> bool {
        // SAFETY: each test hands over its own `Calls`, and a request that is good for the call.
        let (calls, request) = unsafe { (&*calls.cast::<Calls>(), &*request) };
        // SAFETY: as above.
        let script = unsafe { copy_bytes(request.script, request.script_length) };
        let script = String::from_utf8(script).unwrap();
        let call = (
            request.site,
            request.profile,
            request.id,
            script,
            request.need,
        );
        calls.lock().unwrap().send(call).unwrap();
        true
    }

    unsafe extern "C" fn refuse(_context: *mut c_void, _request: *const ScriptRequest) -> bool {
        false
    }

    fn answer(bridge: &PageBridge, id: ScriptRequestId, outcome: i32, text: &str) {
        let answer = ScriptAnswer {
            id,
            outcome,
            text: text.as_ptr(),
            text_length: text.len(),
        };
        // SAFETY: the text has that length.
        unsafe { bridge.take_answer(&answer) };
    }

    #[test]
    fn an_answer_comes_to_who_asked() {
        let (sender, asked) = mpsc::channel();
        let calls: Calls = Mutex::new(sender);
        let context = (&raw const calls).cast_mut().cast();
        // SAFETY: `calls` outlives the bridge.
        let bridge = unsafe { PageBridge::new(note, context) };
        let page = bridge.for_site(Site::Claude).page_of(PROFILE);
        let expected = [
            (ScriptOutcome::Answered as i32, Ok("said".to_owned())),
            (ScriptOutcome::NoPage as i32, Err(ScriptFailure::NoPage)),
            (ScriptOutcome::PageGone as i32, Err(ScriptFailure::NoAnswer)),
            (ScriptOutcome::Closed as i32, Err(ScriptFailure::Stopped)),
            (0, Err(ScriptFailure::NoAnswer)),
        ];
        for (outcome, result) in expected {
            thread::scope(|scope| {
                let running = scope.spawn(|| page.run_script("one", &StopSource::new().token()));
                let (site, profile, id, script, need) = asked.recv().unwrap();
                assert_eq!(
                    (site, profile, script.as_str()),
                    (Site::Claude, PROFILE, "one")
                );
                assert_eq!(need, PageNeed::OpenIfNone);
                // Someone else's answer first.
                answer(&bridge, ScriptRequestId(u64::MAX), outcome, "other");
                answer(&bridge, id, outcome, "said");
                assert_eq!(running.join().unwrap(), result);
            });
        }
        page.post_script("two");
        assert_eq!(asked.recv().unwrap().4, PageNeed::AlreadyInUse);
        assert!(bridge.waiting().is_empty());
    }

    #[test]
    fn a_stop_ends_the_wait() {
        let (sender, asked) = mpsc::channel();
        let calls: Calls = Mutex::new(sender);
        let context = (&raw const calls).cast_mut().cast();
        // SAFETY: `calls` outlives the bridge.
        let bridge = unsafe { PageBridge::new(note, context) };
        let source = StopSource::new();
        thread::scope(|scope| {
            let token = source.token();
            let page = bridge.for_site(Site::Claude).page_of(PROFILE);
            let running = scope.spawn(move || page.run_script("one", &token));
            let (_, _, id, _, _) = asked.recv_timeout(Duration::from_secs(5)).unwrap();
            source.stop();
            assert_eq!(running.join().unwrap(), Err(ScriptFailure::Stopped));
            answer(&bridge, id, ScriptOutcome::Answered as i32, "late");
        });
        assert!(bridge.waiting().is_empty());
    }

    #[test]
    fn a_closed_bridge_has_no_page() {
        // SAFETY: `refuse` touches neither of its arguments.
        let bridge = unsafe { PageBridge::new(refuse, ptr::null_mut()) };
        let page = bridge.for_site(Site::Claude).page_of(PROFILE);
        let answer = page.run_script("one", &StopSource::new().token());
        assert_eq!(answer, Err(ScriptFailure::NoPage));
    }
}
