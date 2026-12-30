//! Finds the frames of an MP3 file while it arrives: how long it plays, and whether the player can
//! take it. The service doesn't say at how many bits a second it writes, so the bytes alone tell
//! nothing.

use crate::audio::sound_format::SAMPLES_PER_SECOND;
use crate::service_network::failure::ServiceFailure;
use crate::service_network::speech::SoundFraming;

const HEADER_BYTES: usize = 4;
/// A tag in front of the sound: these letters, the version and flags, and its size.
const TAG_MARK: [u8; 3] = *b"ID3";
const TAG_HEADER_BYTES: usize = 10;
const SAMPLES_PER_LONG_FRAME: u32 = 1152;
const SAMPLES_PER_SHORT_FRAME: u32 = 576;
const BITS_PER_KILOBIT: u32 = 1000;

/// For MPEG 1, by the number in the header; 0 where there is none.
const KILOBITS_OF_MPEG_1: [u32; 16] = [
    0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0,
];
/// The same for MPEG 2 and 2.5.
const KILOBITS_OF_MPEG_2: [u32; 16] = [
    0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0,
];
/// For MPEG 1. Half of it for MPEG 2, a quarter for 2.5.
const SAMPLE_RATES: [u32; 3] = [44_100, 48_000, 32_000];

/// What a frame's header says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FrameHeader {
    /// With the header.
    byte_count: usize,
    sample_count: u32,
    samples_per_second: u32,
    is_mono: bool,
}

impl FrameHeader {
    /// None when no frame of layer 3 starts so.
    fn read([sync, version, rates, channels]: [u8; HEADER_BYTES]) -> Option<Self> {
        let is_layer_3 = sync == 0xFF && version & 0b1110_0110 == 0b1110_0010;
        if !is_layer_3 {
            return None;
        }
        let (rate_divisor, kilobits, sample_count) = match version >> 3 & 0b11 {
            0b11 => (1, KILOBITS_OF_MPEG_1, SAMPLES_PER_LONG_FRAME),
            0b10 => (2, KILOBITS_OF_MPEG_2, SAMPLES_PER_SHORT_FRAME),
            0b00 => (4, KILOBITS_OF_MPEG_2, SAMPLES_PER_SHORT_FRAME),
            _ => return None,
        };
        let kilobits = kilobits.get(usize::from(rates >> 4))?;
        if *kilobits == 0 {
            return None;
        }
        let samples_per_second = SAMPLE_RATES.get(usize::from(rates >> 2 & 0b11))? / rate_divisor;
        let padding = u32::from(rates >> 1 & 1);
        let bits_per_second = kilobits * BITS_PER_KILOBIT;
        let byte_count = sample_count / 8 * bits_per_second / samples_per_second + padding;
        Some(Self {
            byte_count: usize::try_from(byte_count).ok()?,
            sample_count,
            samples_per_second,
            is_mono: channels >> 6 == 0b11,
        })
    }
}

/// Counts the frames of a recording. Several files in a row are one recording.
#[derive(Debug, Default)]
pub struct Mp3Frames {
    /// Bytes that may be the start of a frame or a tag.
    pending: Vec<u8>,
    /// How many more bytes belong to what was recognized last.
    bytes_to_skip: usize,
    seconds: f64,
    has_begun: bool,
    has_other_kind: bool,
}

impl Mp3Frames {
    /// Takes the bytes that follow those before.
    pub fn add(&mut self, sound: &[u8]) {
        self.pending.extend_from_slice(sound);
        let mut start = 0;
        loop {
            let skipped = self.bytes_to_skip.min(self.pending.len() - start);
            self.bytes_to_skip -= skipped;
            start += skipped;
            let rest = self.pending.get(start..).unwrap_or_default();
            let Some(header) = rest.first_chunk::<HEADER_BYTES>().copied() else {
                break;
            };
            if header.starts_with(&TAG_MARK) {
                let Some(tag) = rest.first_chunk::<TAG_HEADER_BYTES>() else {
                    break;
                };
                self.bytes_to_skip = TAG_HEADER_BYTES + tag_size(tag);
            } else if let Some(frame) = FrameHeader::read(header) {
                self.bytes_to_skip = frame.byte_count;
                self.count(frame);
            } else {
                self.bytes_to_skip = 1;
            }
        }
        self.pending.drain(..start);
    }

    fn count(&mut self, frame: FrameHeader) {
        self.has_begun = true;
        self.seconds += f64::from(frame.sample_count) / f64::from(frame.samples_per_second);
        let is_playable = frame.is_mono && frame.samples_per_second == SAMPLES_PER_SECOND;
        self.has_other_kind |= !is_playable;
    }

    /// How long the frames play.
    pub const fn seconds(&self) -> f64 {
        self.seconds
    }

    /// Whether there was a frame yet.
    pub const fn has_begun(&self) -> bool {
        self.has_begun
    }

    /// Whether some of it isn't what the decoder is set up for: mono, at [`SAMPLES_PER_SECOND`]. It
    /// would play at a wrong speed.
    pub const fn has_other_kind(&self) -> bool {
        self.has_other_kind
    }
}

/// How many bytes follow the tag's header. Seven bits of each byte count.
fn tag_size(header: &[u8; TAG_HEADER_BYTES]) -> usize {
    let [.., first, second, third, last] = *header;
    [first, second, third, last]
        .into_iter()
        .fold(0, |size, byte| size << 7 | usize::from(byte & 0x7F))
}

/// Passes the bytes of `ChatGPT`'s files on, once they are known to be sound.
#[derive(Debug, Default)]
pub struct Mp3Framing {
    frames: Mp3Frames,
    held_back: Vec<u8>,
}

impl SoundFraming for Mp3Framing {
    const FAILURE_WITHOUT_SOUND: ServiceFailure = ServiceFailure::UnknownSound;

    fn take(&mut self, piece: &[u8], ready: &mut Vec<u8>) -> Result<(), ServiceFailure> {
        self.frames.add(piece);
        self.held_back.extend_from_slice(piece);
        if self.frames.has_other_kind() {
            return Err(ServiceFailure::UnknownSound);
        }
        if self.frames.has_begun() {
            ready.append(&mut self.held_back);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 24 kHz mono at 64, 128 and 160 kbps: 24 ms each.
    const FRAMES: [([u8; HEADER_BYTES], usize); 3] = [
        ([0xFF, 0xF3, 0x84, 0xC4], 192),
        ([0xFF, 0xF3, 0xC4, 0xC4], 384),
        ([0xFF, 0xF3, 0xE4, 0xC4], 480),
    ];

    fn frame(header: [u8; HEADER_BYTES], byte_count: usize) -> Vec<u8> {
        let mut frame = header.to_vec();
        frame.resize(byte_count, 0xFF);
        frame
    }

    #[test]
    fn counts_time_at_any_bit_rate_in_pieces_of_any_size() {
        for (header, byte_count) in FRAMES {
            let mut file = b"ID3\x04\0\0\0\0\x01\x02".to_vec();
            file.extend([0xFF, 0xF3].repeat(65));
            file.extend(frame(header, byte_count).repeat(50));
            let files = file.repeat(2);
            for piece in [1, 7, files.len()] {
                let mut frames = Mp3Frames::default();
                assert!(!frames.has_begun());
                for piece in files.chunks(piece) {
                    frames.add(piece);
                }
                assert!((frames.seconds() - 2.4).abs() < 1e-9, "{byte_count}");
                assert!(frames.has_begun() && !frames.has_other_kind());
            }
        }
    }

    #[test]
    fn knows_what_the_player_can_not_take() {
        // 44.1 kHz stereo, and 24 kHz stereo.
        for header in [[0xFF, 0xFB, 0x90, 0x00], [0xFF, 0xF3, 0x84, 0x00]] {
            let mut frames = Mp3Frames::default();
            frames.add(&header);
            assert!(frames.has_other_kind());
        }
    }

    #[test]
    fn what_is_no_mp3_has_no_frames() {
        let mut frames = Mp3Frames::default();
        frames.add(b"<!DOCTYPE html><html></html>");
        assert!(!frames.has_begun());
    }
}
