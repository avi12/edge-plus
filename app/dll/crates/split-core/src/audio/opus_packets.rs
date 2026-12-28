//! Opus packets in a stream of bytes: each behind its length, for Opus itself doesn't say where one
//! ends.

/// What Opus counts in, whatever the sound was made from.
pub const OPUS_SAMPLES_PER_SECOND: u32 = 48_000;
/// 2.5 ms, the shortest frame.
const SHORTEST_FRAME_SAMPLES: u32 = 120;

/// Adds `packet` to `stream`. One too long to be Opus is left out.
pub fn frame_packet(packet: &[u8], stream: &mut Vec<u8>) {
    if let Ok(length) = u16::try_from(packet.len()) {
        stream.extend_from_slice(&length.to_le_bytes());
        stream.extend_from_slice(packet);
    }
}

/// Takes the packets out of a stream that arrives in pieces of any size.
#[derive(Debug, Default)]
pub struct PacketReader {
    arrived: Vec<u8>,
    /// Up to where `arrived` was read.
    read_end: usize,
}

impl PacketReader {
    /// Adds the bytes that follow those added before.
    pub fn add(&mut self, piece: &[u8]) {
        self.arrived.drain(..self.read_end);
        self.read_end = 0;
        self.arrived.extend_from_slice(piece);
    }

    /// The next packet, once all of it is there.
    pub fn next_packet(&mut self) -> Option<&[u8]> {
        let rest = self.arrived.get(self.read_end..)?;
        let (length, rest) = rest.split_first_chunk()?;
        let packet = rest.get(..usize::from(u16::from_le_bytes(*length)))?;
        self.read_end += length.len() + packet.len();
        Some(packet)
    }
}

/// How many samples a packet decodes to at 48 kHz. Its first byte names a configuration, which has
/// a frame length, and how many frames follow (RFC 6716, section 3.1).
pub(super) fn sample_count_of(packet: &[u8]) -> u32 {
    const MOST_FRAMES: u8 = 63;
    let Some(head) = packet.first() else {
        return 0;
    };
    let configuration = head >> 3;
    let frame_samples = SHORTEST_FRAME_SAMPLES
        * match (configuration, configuration % 4) {
            // Below 12 SILK alone: 10, 20, 40 and 60 ms. Up to 15 with CELT: 10 and 20 ms. From
            // there CELT alone: 2.5, 5, 10 and 20 ms.
            (..12, 3) => 24,
            (..12, 2) => 16,
            (..12, 1) | (12..16, 1 | 3) | (16.., 3) => 8,
            (..12, 0) | (12..16, _) | (16.., 2) => 4,
            (_, 1) => 2,
            (_, _) => 1,
        };
    let frame_count = match head % 4 {
        0 => 1,
        1 | 2 => 2,
        _ => packet.get(1).map_or(0, |count| count & MOST_FRAMES),
    };
    frame_samples * u32::from(frame_count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packets_come_out_as_they_went_in() {
        let packets = [vec![1, 2, 3], vec![], vec![7; 400]];
        let mut stream = Vec::new();
        for packet in &packets {
            frame_packet(packet, &mut stream);
        }
        for piece in [1, 5, stream.len()] {
            let mut reader = PacketReader::default();
            let mut found = Vec::new();
            for piece in stream.chunks(piece) {
                reader.add(piece);
                while let Some(packet) = reader.next_packet() {
                    found.push(packet.to_vec());
                }
            }
            assert_eq!(found, packets, "pieces of {piece}");
        }
    }

    #[test]
    fn what_is_too_long_is_left_out() {
        let mut stream = Vec::new();
        frame_packet(&vec![0; 70_000], &mut stream);
        assert_eq!(stream, Vec::<u8>::new());
    }

    #[test]
    fn knows_how_long_a_packet_is() {
        for (packet, milliseconds) in [
            (&[0x78][..], 20),
            (&[0x79], 40),
            (&[0x7B, 3], 60),
            (&[0x18], 60),
            (&[0x60], 10),
            (&[0x68], 20),
            (&[0x7B], 0),
            (&[], 0),
        ] {
            assert_eq!(sample_count_of(packet), milliseconds * 48, "{packet:?}");
        }
    }
}
