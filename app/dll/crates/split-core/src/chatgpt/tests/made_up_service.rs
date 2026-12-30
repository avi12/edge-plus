//! A `ChatGPT` that nobody asks for real.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use serde_json::json;

use crate::service_network::testing::fake_edge::{FakeService, Line, Received, TOKEN_MARK};

const PIECE_COUNT: usize = 20;
const FRAMES_PER_PIECE: usize = 3;
/// Of 24 kHz mono at 128 kbps.
const FRAME_BYTES: usize = 384;
const FRAME_HEADER: [u8; 4] = [0xFF, 0xF3, 0xC4, 0xC4];
pub(super) const SOUND_BYTES: usize = PIECE_COUNT * FRAMES_PER_PIECE * FRAME_BYTES;

const HTML: &str = "content-type: text/html\r\n";
const MP3: &str = "content-type: audio/mpeg\r\noai-read-aloud-model: latest\r\n";
const CHALLENGE: &str = "content-type: text/html\r\ncf-mitigated: challenge\r\n";
pub(super) const SLOW_CHANGE: Duration = Duration::from_millis(200);

pub(super) const SESSION: &str = "/api/auth/session";
pub(super) const SETTING: &str = "/backend-api/settings/account_user_setting";
pub(super) const SPEECH: &str = "/backend-api/read-aloud/synthesize";

/// What the made-up service does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Scenario {
    Speaks,
    /// The first token serves one text and is then out of date.
    TokenExpires,
    TokenNeverGood,
    SignedOut,
    NobodySignedIn,
    SessionRefused,
    SessionChallenged,
    Offline,
    SessionTooLong,
    VoiceNotSet,
    /// The first change takes long.
    FirstVoiceSlow,
    /// How the text is turned down.
    TextRefused(i32),
    TextChallenged,
    /// The site's own page in place of the sound; it holds the token.
    PageInsteadOfSound,
    NoMp3,
    Empty,
    Cut,
    Hangs,
    HangsInTheMiddle,
    VoicesRefused,
    VoicesChanged,
}

pub(super) struct Service {
    scenario: Scenario,
    token_count: AtomicU32,
    text_count: AtomicU32,
    change_count: AtomicU32,
    account_voice: Mutex<String>,
    /// The voice that was set as each text came.
    read_in: Mutex<Vec<String>>,
}

impl Service {
    pub(super) fn new(scenario: Scenario) -> Self {
        Self {
            scenario,
            token_count: AtomicU32::new(0),
            text_count: AtomicU32::new(0),
            change_count: AtomicU32::new(0),
            account_voice: Mutex::new("glimmer".to_owned()),
            read_in: Mutex::default(),
        }
    }

    pub(super) fn read_in(&self) -> Vec<String> {
        self.read_in.lock().unwrap().clone()
    }

    fn account_voice(&self) -> MutexGuard<'_, String> {
        self.account_voice
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn sign_in(&self, line: &Line) {
        let page = format!("<html>{TOKEN_MARK}1</html>");
        match self.scenario {
            Scenario::Offline => line.break_off(),
            Scenario::SignedOut => line.answer(200, "", r#"{"WARNING_BANNER":"do not share"}"#),
            Scenario::NobodySignedIn => line.answer(200, "", "null"),
            Scenario::SessionRefused => line.answer(403, HTML, &page),
            Scenario::SessionChallenged => line.answer(403, CHALLENGE, &page),
            Scenario::SessionTooLong => line.answer(200, "", &" ".repeat(2 * 1024 * 1024)),
            _ => {
                let count = self.token_count.fetch_add(1, Ordering::Relaxed) + 1;
                let session = json!({
                    "user": { "email": "made@up" },
                    "account": { "id": "made-up-account" },
                    "accessToken": format!("{TOKEN_MARK}{count}"),
                });
                line.answer(200, "", &session.to_string());
            }
        }
    }

    fn set_voice(&self, request: &Received, line: &Line) {
        if self.scenario == Scenario::VoiceNotSet {
            line.answer(403, HTML, "");
            return;
        }
        let is_first = self.change_count.fetch_add(1, Ordering::Relaxed) == 0;
        if is_first && self.scenario == Scenario::FirstVoiceSlow {
            thread::sleep(SLOW_CHANGE);
        }
        self.account_voice().clone_from(&request.query["value"]);
        line.answer(200, "", "{}");
    }

    fn read_aloud(&self, request: &Received, line: &Line) {
        let read_in = self.account_voice().clone();
        self.read_in.lock().unwrap().push(read_in);
        let is_first = self.text_count.fetch_add(1, Ordering::Relaxed) == 0;
        let is_token_old = match self.scenario {
            Scenario::TokenExpires => !is_first && request.token() < Some(2),
            Scenario::TokenNeverGood => true,
            _ => false,
        };
        let page = format!("<html>{TOKEN_MARK}1</html>");
        match self.scenario {
            _ if is_token_old => line.answer(401, HTML, &page),
            Scenario::TextRefused(status) => line.answer(status, HTML, &page),
            Scenario::TextChallenged => line.answer(403, CHALLENGE, &page),
            Scenario::PageInsteadOfSound => line.answer(200, HTML, &page),
            Scenario::NoMp3 => line.answer(200, "Content-Type: audio/wav\r\n", "RIFF no such"),
            Scenario::Empty => line.answer(200, MP3, ""),
            Scenario::Hangs => {}
            Scenario::HangsInTheMiddle => speak(line, 2),
            Scenario::Cut => {
                speak(line, 2);
                line.break_off();
            }
            _ => {
                speak(line, PIECE_COUNT);
                line.end();
            }
        }
    }

    fn list_voices(&self, line: &Line) {
        match self.scenario {
            Scenario::VoicesRefused => line.answer(403, HTML, ""),
            Scenario::VoicesChanged => line.answer(200, "", r#"{"other":[]}"#),
            _ => {
                let voices = json!({
                    "selected": "glimmer",
                    "voices": [
                        {
                            "voice": "fathom",
                            "name": "Arbor",
                            "description": "Easygoing and versatile",
                            "accent": "American",
                            "preview_url": "https://chatgpt.com/preview",
                        },
                        {
                            "voice": "glimmer",
                            "name": "Sol",
                            "description": "Savvy and relaxed",
                            "accent": null,
                        },
                    ],
                });
                line.answer(200, "", &voices.to_string());
            }
        }
    }
}

/// The first piece is cut where nothing can be told of it yet.
fn speak(line: &Line, count: usize) {
    line.begin(200, MP3);
    let mut frame = FRAME_HEADER.to_vec();
    frame.resize(FRAME_BYTES, 0);
    let sound = frame.repeat(FRAMES_PER_PIECE);
    for i in 0..count {
        let (start, rest) = sound.split_at(usize::from(i == 0));
        line.piece(start);
        line.piece(rest);
    }
}

impl FakeService for Arc<Service> {
    fn answer(&self, request: &Received, line: &Line) {
        match request.path.as_str() {
            SESSION => self.sign_in(line),
            SETTING => self.set_voice(request, line),
            SPEECH => self.read_aloud(request, line),
            "/backend-api/settings/voices" => self.list_voices(line),
            path => panic!("nothing else is asked for: {path}"),
        }
    }
}
