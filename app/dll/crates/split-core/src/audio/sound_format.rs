//! How the voices' recordings come, and the one format they are decoded to: mono, 24,000 samples a
//! second. That is also what the device is given; Windows converts it to the device's own format.

use crate::chatgpt::mp3_frames::Mp3Frames;

use super::opus_packets::{OPUS_SAMPLES_PER_SECOND, PacketReader, sample_count_of};

/// Samples in a second of sound.
pub const SAMPLES_PER_SECOND: u32 = 24_000;
/// Mono.
pub const CHANNEL_COUNT: u16 = 1;
/// The recordings' 64 kbps.
pub const MP3_BYTES_PER_SECOND: u32 = 8_000;
/// One MP3 frame: 24 ms of speech.
pub const MP3_FRAME_BYTES: u16 = 192;
/// Two MP3 frames.
const MP3_PIECE_BYTES: usize = 384;
/// About as much speech at the 32 kbps of the recordings that come as Opus.
const OPUS_PIECE_BYTES: usize = 200;

/// What the bytes of a recording are. They may be cut into pieces anywhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundFormat {
    /// MP3 at 64 kbps, 24 kHz, mono.
    Mp3,
    /// MP3 at a bit rate nobody knows before it comes; always 24 kHz, mono (other formats are refused).
    Mp3OfAnyBitRate,
    /// Opus, mono, each packet as [`frame_packet`](super::opus_packets::frame_packet) writes it.
    OpusPackets,
}

impl SoundFormat {
    /// How much of a recording is decoded at a time: 48 ms of speech.
    pub(super) const fn piece_bytes(self) -> usize {
        match self {
            Self::Mp3 | Self::Mp3OfAnyBitRate => MP3_PIECE_BYTES,
            Self::OpusPackets => OPUS_PIECE_BYTES,
        }
    }
}

/// How much speech the bytes of a recording are, told without decoding them.
#[derive(Debug)]
pub(crate) enum SoundLength {
    Mp3 {
        byte_count: u32,
    },
    Mp3OfAnyBitRate(Mp3Frames),
    OpusPackets {
        reader: PacketReader,
        /// At the 48 kHz that Opus counts in.
        sample_count: u32,
    },
}

impl SoundLength {
    pub(crate) fn new(format: SoundFormat) -> Self {
        match format {
            SoundFormat::Mp3 => Self::Mp3 { byte_count: 0 },
            SoundFormat::Mp3OfAnyBitRate => Self::Mp3OfAnyBitRate(Mp3Frames::default()),
            SoundFormat::OpusPackets => Self::OpusPackets {
                reader: PacketReader::default(),
                sample_count: 0,
            },
        }
    }

    /// Counts the bytes that follow those counted before.
    pub(crate) fn add(&mut self, sound: &[u8]) {
        match self {
            Self::Mp3 { byte_count } => {
                let added = u32::try_from(sound.len()).unwrap_or(u32::MAX);
                *byte_count = byte_count.saturating_add(added);
            }
            Self::Mp3OfAnyBitRate(frames) => frames.add(sound),
            Self::OpusPackets {
                reader,
                sample_count,
            } => {
                reader.add(sound);
                while let Some(packet) = reader.next_packet() {
                    *sample_count = sample_count.saturating_add(sample_count_of(packet));
                }
            }
        }
    }

    pub(crate) fn seconds(&self) -> f64 {
        match self {
            Self::Mp3 { byte_count } => f64::from(*byte_count) / f64::from(MP3_BYTES_PER_SECOND),
            Self::Mp3OfAnyBitRate(frames) => frames.seconds(),
            Self::OpusPackets { sample_count, .. } => {
                f64::from(*sample_count) / f64::from(OPUS_SAMPLES_PER_SECOND)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::opus_packets::frame_packet;

    /// What Claude's service sends: 20 ms, one frame, mono.
    const PACKET: [u8; 3] = [0x78, 1, 2];

    #[test]
    fn counts_speech_in_pieces_of_any_size() {
        let mut packets = Vec::new();
        for _ in 0..50 {
            frame_packet(&PACKET, &mut packets);
        }
        for (format, sound) in [
            (SoundFormat::Mp3, vec![0; 8_000]),
            (SoundFormat::OpusPackets, packets),
        ] {
            for piece in [1, 7, sound.len()] {
                let mut length = SoundLength::new(format);
                for piece in sound.chunks(piece) {
                    length.add(piece);
                }
                assert!((length.seconds() - 1.0).abs() < 1e-9, "{format:?}");
            }
        }
    }
}
