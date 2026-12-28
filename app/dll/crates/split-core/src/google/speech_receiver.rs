//! The channel's bytes turned into the MP3 and the words of one text, as they come.

use super::wire::chunk_json::read_chunk;
use super::wire::chunk_reader::ChunkReader;
use super::wire::messages::{Reply, read_reply};
use super::words::WordSegmenter;
use super::words::word_reader::WordReader;
use crate::speech::backend::SpeechSink;
use crate::stop::StopToken;

/// How far the speech of a text has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReceiverState {
    /// There is more to come.
    Listening,
    /// All of it was handed over.
    Finished,
    /// The service does not speak this text.
    TurnedDown {
        /// The service's own code for it.
        error_code: u64,
    },
    /// The service answers in a way we don't know.
    Unreadable,
}

/// Receives the speech of one text.
pub struct SpeechReceiver<'call> {
    sink: &'call mut dyn SpeechSink,
    stop: &'call StopToken,
    chunks: ChunkReader,
    words: WordReader<'call>,
    state: ReceiverState,
    reply_count: usize,
}

impl<'call> SpeechReceiver<'call> {
    /// A receiver of the speech of `text` (UTF-16), which goes to `sink`.
    pub fn new(
        text: &'call [u16],
        segmenter: &'call dyn WordSegmenter,
        sink: &'call mut dyn SpeechSink,
        stop: &'call StopToken,
    ) -> Self {
        Self {
            sink,
            stop,
            chunks: ChunkReader::default(),
            words: WordReader::new(text, segmenter),
            state: ReceiverState::Listening,
            reply_count: 0,
        }
    }

    /// Takes the next bytes of the channel, split anywhere.
    pub fn receive(&mut self, bytes: &[u8]) -> ReceiverState {
        self.chunks.append(bytes);
        while self.state == ReceiverState::Listening
            && let Some(json) = self.chunks.next_chunk()
        {
            self.receive_chunk(&json);
        }
        if self.chunks.is_malformed() {
            self.state = ReceiverState::Unreadable;
        }
        self.state
    }

    /// How often the service has said something about the text, rather than only kept the channel
    /// open.
    pub fn reply_count(&self) -> usize {
        self.reply_count
    }

    fn receive_chunk(&mut self, json: &[u8]) {
        let Some(replies) = read_chunk(json) else {
            self.state = ReceiverState::Unreadable;
            return;
        };
        for bytes in replies {
            if self.state != ReceiverState::Listening {
                return;
            }
            match read_reply(&bytes) {
                Some(reply) => self.receive_reply(&reply),
                None => self.state = ReceiverState::Unreadable,
            }
        }
    }

    fn receive_reply(&mut self, reply: &Reply<'_>) {
        self.reply_count += 1;
        if let Some(error_code) = reply.error_code {
            self.state = ReceiverState::TurnedDown { error_code };
            return;
        }
        // The sink hears nothing more once a stop is asked for, by itself or by another thread.
        if self.stop.is_stopped() {
            return;
        }
        if !reply.audio.is_empty() {
            self.sink.add_audio(reply.audio);
        }
        if let Some(word) = reply.mark.and_then(|mark| self.words.read(&mark)) {
            self.sink.add_word(word);
        }
        if reply.is_last {
            self.state = ReceiverState::Finished;
        }
    }
}

/// The answers the service was seen to send, and ones it should not.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::google::words::TextRange;
    use crate::speech::{SpeechSeconds, SpokenWord};
    use crate::stop::StopSource;
    use std::fmt::Write;

    const STATUS: u32 = 1;
    const ERROR_CODE: u32 = 2;
    const SPEECH: u32 = 28_599_812;
    const AUDIO: u32 = 1;
    const IS_END_OF_DATA: u32 = 2;
    const TIMING: u32 = 5;
    const POSITION: u32 = 2;
    const KIND: u32 = 3;
    const SECONDS: u32 = 4;
    const CHARACTER: u32 = 3;

    /// Words are what stands between spaces.
    struct SpaceSegmenter;

    impl WordSegmenter for SpaceSegmenter {
        fn list_words(&self, text: &[u16]) -> Vec<TextRange> {
            let mut start = 0;
            text.split(|unit| *unit == 0x20)
                .map(|word| {
                    let range = TextRange {
                        start,
                        end: start + word.len(),
                    };
                    start = range.end + 1;
                    range
                })
                .collect()
        }

        fn is_silent(&self, code_point: u32) -> bool {
            code_point == 0x20
        }
    }

    fn varint(mut value: u64) -> Vec<u8> {
        let mut bytes = Vec::new();
        while value > 0x7F {
            bytes.push(u8::try_from(value & 0x7F).unwrap() | 0x80);
            value >>= 7;
        }
        bytes.push(u8::try_from(value).unwrap());
        bytes
    }

    fn number(field: u32, value: u64) -> Vec<u8> {
        [varint(u64::from(field) << 3), varint(value)].concat()
    }

    fn real(field: u32, value: f64) -> Vec<u8> {
        [
            varint(u64::from(field) << 3 | 1),
            value.to_le_bytes().to_vec(),
        ]
        .concat()
    }

    fn block(field: u32, bytes: &[u8]) -> Vec<u8> {
        let length = varint(bytes.len().try_into().unwrap());
        [varint(u64::from(field) << 3 | 2), length, bytes.to_vec()].concat()
    }

    fn audio(mp3: &[u8]) -> Vec<u8> {
        block(SPEECH, &block(AUDIO, mp3))
    }

    fn end() -> Vec<u8> {
        block(SPEECH, &number(IS_END_OF_DATA, 1))
    }

    fn mark(kind: u64, character: u64, seconds: f64) -> Vec<u8> {
        let timing = [
            block(POSITION, &number(CHARACTER, character)),
            number(KIND, kind),
            real(SECONDS, seconds),
        ]
        .concat();
        block(SPEECH, &block(TIMING, &timing))
    }

    fn base64(bytes: &[u8]) -> String {
        const DIGITS: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut text = String::new();
        for group in bytes.chunks(3) {
            let bits = (0..3).fold(0, |bits, i| {
                bits << 8 | usize::from(group.get(i).copied().unwrap_or_default())
            });
            for i in 0..4 {
                let digit = char::from(DIGITS[bits >> (18 - 6 * i) & 0x3F]);
                text.push(if i > group.len() { '=' } else { digit });
            }
        }
        text
    }

    fn stream(replies: &[Vec<u8>]) -> Vec<u8> {
        let mut stream = "14\n[[1,[\"noop\"]]]".to_owned();
        for reply in replies {
            let json = format!("[[2,[\"{}\"]]]\n", base64(reply));
            write!(stream, "{}\n{json}", json.len()).unwrap();
        }
        stream.into_bytes()
    }

    #[derive(Default)]
    struct Recorder {
        audio_size: usize,
        words: Vec<SpokenWord>,
        stop_at_sound: Option<StopSource>,
    }

    impl SpeechSink for Recorder {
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

    struct Heard {
        state: ReceiverState,
        reply_count: usize,
        recorder: Recorder,
    }

    /// Receives `stream` cut in the middle, the way the network does.
    fn listen(text: &str, stream: &[u8]) -> Heard {
        let text: Vec<u16> = text.encode_utf16().collect();
        let stop = StopSource::new().token();
        let mut recorder = Recorder::default();
        let mut receiver = SpeechReceiver::new(&text, &SpaceSegmenter, &mut recorder, &stop);
        let (first, second) = stream.split_at(stream.len() / 2);
        receiver.receive(first);
        let state = receiver.receive(second);
        let reply_count = receiver.reply_count();
        Heard {
            state,
            reply_count,
            recorder,
        }
    }

    #[test]
    fn hands_over_sound_and_words_up_to_the_end() {
        let replies = [
            audio(&[1, 2, 3]),
            mark(1, 2, 0.25),
            mark(2, 7, 0.5),
            end(),
            audio(&[4]),
        ];
        let heard = listen("\u{1F600} there", &stream(&replies));
        assert_eq!(heard.state, ReceiverState::Finished);
        assert_eq!(heard.reply_count, 4);
        assert_eq!(heard.recorder.audio_size, 3);
        // An emoji is one character to the service and two units to us.
        let word = SpokenWord {
            start: 3,
            length: 5,
            seconds: SpeechSeconds(0.25),
        };
        assert_eq!(heard.recorder.words, [word]);
    }

    #[test]
    fn tells_the_endings_apart() {
        let turned_down = [number(STATUS, 2), number(ERROR_CODE, 7)].concat();
        assert_eq!(
            listen("Hello", &stream(&[turned_down])).state,
            ReceiverState::TurnedDown { error_code: 7 }
        );
        let done = listen("Hello", &stream(&[number(STATUS, 1)]));
        assert_eq!(done.state, ReceiverState::Finished);

        let dropped = listen("Hello", &stream(&[audio(&[1])]));
        assert_eq!(dropped.state, ReceiverState::Listening);
        assert_eq!(dropped.reply_count, 1);
        let silent = listen("Hello", &stream(&[]));
        assert_eq!(silent.state, ReceiverState::Listening);
        assert_eq!(silent.reply_count, 0, "a sign of life is no answer");
    }

    #[test]
    fn gives_up_on_what_it_cannot_read() {
        let no_message = stream(&[vec![0x0B]]);
        let no_message_inside = stream(&[block(SPEECH, &[0x0B])]);
        let streams: [&[u8]; 4] = [
            b"<html>\n</html>",
            b"2\n{}",
            &no_message,
            &no_message_inside,
        ];
        for stream in streams {
            assert_eq!(listen("Hello", stream).state, ReceiverState::Unreadable);
        }
    }

    #[test]
    fn odd_marks_do_not_end_the_speech() {
        let replies = [
            mark(2, u64::MAX, 0.1),
            mark(1, 0, f64::NAN),
            mark(9, 3, 1.0),
            mark(1, 6, 0.5),
            mark(2, u64::MAX, 0.7),
            end(),
        ];
        let heard = listen("Hello there", &stream(&replies));
        assert_eq!(heard.state, ReceiverState::Finished);
        for word in heard.recorder.words {
            assert!(word.start + word.length <= 11 && word.seconds.0 >= 0.0);
        }
    }

    #[test]
    fn nothing_is_handed_over_after_a_stop() {
        let source = StopSource::new();
        let stop = source.token();
        let mut recorder = Recorder {
            stop_at_sound: Some(source),
            ..Recorder::default()
        };
        let mut receiver = SpeechReceiver::new(&[], &SpaceSegmenter, &mut recorder, &stop);
        let stream = stream(&[audio(&[1]), audio(&[2]), end()]);
        assert_eq!(receiver.receive(&stream), ReceiverState::Listening);
        assert_eq!(recorder.audio_size, 1);
    }
}
