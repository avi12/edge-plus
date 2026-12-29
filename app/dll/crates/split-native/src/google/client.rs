//! Speaks a text with Google's speech service: the MP3 and the words are handed over as they
//! arrive. The text goes to Google, so only a voice the user picked may bring it here.

use super::api_key::{self, KeyTrust};
use super::word_segments::IcuSegmenter;
use crate::https::{HttpStatus, HttpsRequest, HttpsStream, Redirects, StreamEnd};
use crate::log;
use split_core::google::speech_receiver::{ReceiverState, SpeechReceiver};
use split_core::google::spoken_text::spoken_text_of;
use split_core::google::voices::GoogleVoiceId;
use split_core::google::wire::channel_url::{
    CHANNEL_HOST, ChannelRequest, REQUEST_ID_LIMIT, channel_target,
};
use split_core::google::wire::messages::speech_messages;
use split_core::online_voices::Service;
use split_core::speech::backend::SpeechSink;
use split_core::stop::StopToken;
use std::hash::{BuildHasher, RandomState};
use std::time::{Duration, Instant};

/// The listener waits in silence for the first answer, before a Microsoft voice takes over; looking
/// for another key is part of it. A good key brings the first audio within a second.
const FIRST_ANSWER_TIMEOUT: Duration = Duration::from_secs(5);
/// Gemini's page may take this much of it. It comes within half a second.
const KEY_PAGE_TIMEOUT: Duration = Duration::from_secs(2);
/// The longest the service may pause once it speaks. In 12 texts of 4 languages its replies came at
/// most a third of a second apart.
const NEXT_ANSWER_TIMEOUT: Duration = Duration::from_secs(5);

/// What to speak.
#[derive(Clone, Copy, Debug)]
pub struct SpeechRequest<'request> {
    /// UTF-16, at most `text_chunks::MAX_CHUNK_LENGTH` units.
    pub text: &'request [u16],
    /// Whose voice says it.
    pub voice: GoogleVoiceId,
}

/// How the speaking of a text ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SynthesisResult {
    /// All of it was handed over.
    Finished,
    /// A stop was asked for.
    Stopped,
    /// It can't be spoken, or not to its end.
    Failed,
}

/// What came of one request made with one key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Finished,
    Stopped,
    Failed,
    KeyRejected,
}

impl From<Outcome> for SynthesisResult {
    fn from(outcome: Outcome) -> Self {
        match outcome {
            Outcome::Finished => Self::Finished,
            Outcome::Stopped => Self::Stopped,
            Outcome::Failed | Outcome::KeyRejected => Self::Failed,
        }
    }
}

/// Whether the service has said anything about the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Begun,
    Missing,
}

/// Speaks `request` into `sink`, always at normal speed: the service ignores a rate. It blocks the
/// calling thread until the text is spoken or cannot be; a stop request ends it at once. When the
/// service does not take the key we have, it is read anew from Gemini's page, once, and a new one
/// is tried: for this text while there is time, else for the next one.
pub fn synthesize(
    request: &SpeechRequest<'_>,
    sink: &mut dyn SpeechSink,
    stop: &StopToken,
) -> SynthesisResult {
    if stop.is_stopped() {
        return SynthesisResult::Stopped;
    }

    let deadline = Instant::now() + FIRST_ANSWER_TIMEOUT;
    let known_key = api_key::current_key();
    let trusted_key = known_key
        .as_deref()
        .filter(|_| api_key::key_trust() == KeyTrust::Good);
    if let Some(key) = trusted_key {
        let outcome = try_key(request, sink, stop, &KeyAttempt { key, deadline });
        let is_over = outcome != Outcome::KeyRejected || Instant::now() >= deadline;
        if is_over {
            return outcome.into();
        }
    }

    log::write(format_args!(
        "[voices] reading the key of Google's speech service from its page"
    ));
    let page_deadline = deadline.min(Instant::now() + KEY_PAGE_TIMEOUT);
    let page_key = api_key::read_key_from_page(stop, page_deadline);
    if stop.is_stopped() {
        return SynthesisResult::Stopped;
    }
    // A key in doubt may be good: only the connection was dead.
    let untried_key = page_key
        .as_deref()
        .or(known_key.as_deref())
        .filter(|key| trusted_key != Some(*key));
    let Some(key) = untried_key else {
        return SynthesisResult::Failed;
    };
    try_key(request, sink, stop, &KeyAttempt { key, deadline }).into()
}

/// A key to make a request with, and when the first answer has to be there.
struct KeyAttempt<'key> {
    key: &'key str,
    deadline: Instant,
}

/// [`speak_with_key`], and what it tells about the key.
fn try_key(
    request: &SpeechRequest<'_>,
    sink: &mut dyn SpeechSink,
    stop: &StopToken,
    attempt: &KeyAttempt<'_>,
) -> Outcome {
    let outcome = speak_with_key(request, sink, stop, attempt);
    match outcome {
        Outcome::Finished => api_key::set_key_trust(KeyTrust::Good),
        Outcome::KeyRejected => api_key::set_key_trust(KeyTrust::InDoubt),
        Outcome::Stopped | Outcome::Failed => {}
    }
    outcome
}

fn speak_with_key(
    request: &SpeechRequest<'_>,
    sink: &mut dyn SpeechSink,
    stop: &StopToken,
    attempt: &KeyAttempt<'_>,
) -> Outcome {
    let begin = Instant::now();
    let mut deadline = attempt.deadline;
    let channel = HttpsRequest {
        owner: Service::Google.name(),
        host: CHANNEL_HOST,
        target: &channel_target_for(request, attempt.key),
        redirects: Redirects::Refuse,
    };
    let mut stream = match HttpsStream::open(&channel, stop, deadline) {
        Ok(stream) => stream,
        Err(StreamEnd::Stopped) => return Outcome::Stopped,
        Err(StreamEnd::Complete | StreamEnd::TimedOut | StreamEnd::Failed) => {
            return Outcome::Failed;
        }
    };
    let status = stream.status();
    if HttpStatus::try_from(status) != Ok(HttpStatus::Success) {
        return outcome_of_http_status(status);
    }

    let mut receiver = SpeechReceiver::new(request.text, &IcuSegmenter, sink, stop);
    let mut answer = Answer::Missing;
    loop {
        let bytes = match stream.read(deadline) {
            Ok(bytes) => bytes,
            Err(end) => return outcome_of_end(end, answer),
        };
        let earlier_reply_count = receiver.reply_count();
        let state = receiver.receive(bytes);
        let is_reply = receiver.reply_count() > earlier_reply_count;
        if is_reply && answer == Answer::Missing {
            answer = Answer::Begun;
            log::write(format_args!(
                "[voices] Google answered after {} ms",
                begin.elapsed().as_millis()
            ));
        }
        if let Some(outcome) = outcome_of_received(state) {
            return outcome;
        }
        // What only keeps the channel open comes from a service that is stuck, too.
        if is_reply {
            deadline = Instant::now() + NEXT_ANSWER_TIMEOUT;
        }
    }
}

fn channel_target_for(request: &SpeechRequest<'_>, api_key: &str) -> String {
    let text = String::from_utf16_lossy(&spoken_text_of(request.text));
    channel_target(&ChannelRequest {
        api_key,
        messages: &speech_messages(&text, request.voice),
        request_id: random_request_id(),
    })
}

fn random_request_id() -> u32 {
    let random = RandomState::new().hash_one(()) % u64::from(REQUEST_ID_LIMIT);
    u32::try_from(random).unwrap_or_default()
}

fn outcome_of_http_status(status: u32) -> Outcome {
    log::write(format_args!(
        "[voices] Google answered with HTTP status {status}"
    ));
    match HttpStatus::try_from(status) {
        Ok(HttpStatus::BadRequest | HttpStatus::Unauthorized | HttpStatus::Forbidden) => {
            Outcome::KeyRejected
        }
        Ok(HttpStatus::Success) | Err(_) => Outcome::Failed,
    }
}

/// A stream that ended before the text did. With a key the service does not take, it keeps the
/// channel open and says nothing.
fn outcome_of_end(end: StreamEnd, answer: Answer) -> Outcome {
    match (end, answer) {
        (StreamEnd::Stopped, _) => Outcome::Stopped,
        (StreamEnd::Failed, _) => Outcome::Failed,
        (StreamEnd::Complete | StreamEnd::TimedOut, Answer::Missing) => {
            log::write(format_args!("[voices] Google did not answer"));
            Outcome::KeyRejected
        }
        (StreamEnd::Complete | StreamEnd::TimedOut, Answer::Begun) => {
            log::write(format_args!(
                "[voices] Google stopped before the end of the text"
            ));
            Outcome::Failed
        }
    }
}

/// None while there is more to come.
fn outcome_of_received(state: ReceiverState) -> Option<Outcome> {
    match state {
        ReceiverState::Listening => None,
        ReceiverState::Finished => Some(Outcome::Finished),
        ReceiverState::TurnedDown { error_code } => {
            log::write(format_args!(
                "[voices] Google could not speak this text (error {error_code})"
            ));
            Some(Outcome::Failed)
        }
        ReceiverState::Unreadable => {
            log::write(format_args!("[voices] Google's answer cannot be read"));
            Some(Outcome::Failed)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use split_core::google::words::TextRange;
    use split_core::speech::SpokenWord;
    use split_core::stop::StopSource;

    /// Stops the speech at its first sound when it has a source for that.
    #[derive(Default)]
    struct Heard {
        audio_size: usize,
        words: Vec<SpokenWord>,
        stop_at_sound: Option<StopSource>,
    }

    impl SpeechSink for Heard {
        fn add_audio(&mut self, mp3: &[u8]) {
            self.audio_size += mp3.len();
            if let Some(source) = &self.stop_at_sound {
                source.stop();
            }
        }

        fn add_untimed_words(&mut self, _words: &[TextRange]) {}

        fn add_word(&mut self, word: SpokenWord) {
            self.words.push(word);
        }
    }

    fn request_voice() -> GoogleVoiceId {
        GoogleVoiceId::new("lyra").unwrap()
    }

    fn invented_text() -> Vec<u16> {
        "\u{1F600} The \"purple\" teapot sings."
            .encode_utf16()
            .collect()
    }

    #[test]
    fn a_stop_before_the_start_asks_nobody() {
        let source = StopSource::new();
        source.stop();
        let request = SpeechRequest {
            text: &invented_text(),
            voice: request_voice(),
        };
        let mut heard = Heard::default();
        let result = synthesize(&request, &mut heard, &source.token());
        assert_eq!(result, SynthesisResult::Stopped);
        assert_eq!(heard.audio_size, 0);
    }

    #[test]
    fn silence_puts_the_key_in_doubt() {
        for end in [StreamEnd::Complete, StreamEnd::TimedOut] {
            assert_eq!(outcome_of_end(end, Answer::Missing), Outcome::KeyRejected);
            assert_eq!(outcome_of_end(end, Answer::Begun), Outcome::Failed);
        }
        assert_eq!(outcome_of_http_status(403), Outcome::KeyRejected);
        assert_eq!(outcome_of_http_status(500), Outcome::Failed);
    }

    #[test]
    #[ignore = "asks Google"]
    fn speaks_a_text_with_its_words() {
        let text = invented_text();
        let request = SpeechRequest {
            text: &text,
            voice: request_voice(),
        };
        let mut heard = Heard::default();
        let result = synthesize(&request, &mut heard, &StopSource::new().token());
        assert_eq!(result, SynthesisResult::Finished);
        assert!(heard.audio_size > 8_000, "a second of 64 kbps at least");
        let words: Vec<String> = heard
            .words
            .iter()
            .map(|word| String::from_utf16_lossy(&text[word.start..word.start + word.length]))
            .collect();
        for word in ["The", "purple", "teapot", "sings"] {
            assert!(
                words.iter().any(|heard| heard == word),
                "{word} in {words:?}"
            );
        }
    }

    #[test]
    #[ignore = "asks Google"]
    fn a_stop_at_the_first_sound_ends_it() {
        let source = StopSource::new();
        let mut heard = Heard {
            stop_at_sound: Some(source.clone()),
            ..Heard::default()
        };
        let request = SpeechRequest {
            text: &invented_text(),
            voice: request_voice(),
        };
        let result = synthesize(&request, &mut heard, &source.token());
        assert_eq!(result, SynthesisResult::Stopped);
        assert!(
            heard.words.is_empty(),
            "nothing is handed over after a stop"
        );
    }
}
