//! The channel's reply, a run of `<length>\n<json>` chunks, put together from bytes that arrive
//! cut anywhere.

/// A chunk is some kilobytes; one of ten million characters is no chunk.
const MAX_LENGTH_DIGITS: usize = 7;
const LONGEST_UTF8: usize = 4;

/// Takes the bytes as they come and gives whole chunks.
#[derive(Debug, Default)]
pub(crate) struct ChunkReader {
    buffer: Vec<u8>,
    /// The bytes counted so far of the chunk being read.
    chunk_size: usize,
    /// The UTF-16 units of it still to come. Nothing between chunks.
    units_left: Option<usize>,
    is_malformed: bool,
}

impl ChunkReader {
    /// Adds what has arrived.
    pub(crate) fn append(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    /// The next whole chunk's JSON, or nothing until more bytes are in.
    pub(crate) fn next_chunk(&mut self) -> Option<Vec<u8>> {
        let units_to_come = match self.units_left {
            Some(units_left) => units_left,
            None => self.read_length()?,
        };
        let units_left = self.count_units(units_to_come);
        self.units_left = Some(units_left);
        if units_left > 0 {
            return None;
        }
        let json = self.buffer.drain(..self.chunk_size).collect();
        self.chunk_size = 0;
        self.units_left = None;
        Some(json)
    }

    /// The bytes were not chunks: no more will be read from them.
    pub(crate) fn is_malformed(&self) -> bool {
        self.is_malformed
    }

    /// Takes the length and its line end off the buffer once both are in.
    fn read_length(&mut self) -> Option<usize> {
        if self.is_malformed {
            return None;
        }
        // One byte more than the longest length: its line end.
        let line_end = self
            .buffer
            .iter()
            .take(MAX_LENGTH_DIGITS + 1)
            .position(|byte| *byte == b'\n');
        let Some(line_end) = line_end else {
            self.is_malformed = self.buffer.len() > MAX_LENGTH_DIGITS;
            return None;
        };
        let length = self.buffer.get(..line_end).and_then(parse_length);
        if length.is_none() {
            self.is_malformed = true;
            return None;
        }
        self.buffer.drain(..=line_end);
        length
    }

    /// Counts the chunk's characters from where the last count stopped, and says how many units
    /// are still to come. The length is in UTF-16 units and the bytes are UTF-8.
    fn count_units(&mut self, units_to_come: usize) -> usize {
        let mut units_left = units_to_come;
        while units_left > 0 {
            let Some(lead) = self.buffer.get(self.chunk_size) else {
                break;
            };
            let byte_count = utf8_length(*lead);
            let is_character_whole = byte_count <= self.buffer.len() - self.chunk_size;
            if !is_character_whole {
                break;
            }
            self.chunk_size += byte_count;
            let unit_count = if byte_count == LONGEST_UTF8 { 2 } else { 1 };
            units_left = units_left.saturating_sub(unit_count);
        }
        units_left
    }
}

/// Digits only: `parse` alone would take a plus sign too.
fn parse_length(digits: &[u8]) -> Option<usize> {
    if !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    str::from_utf8(digits).ok()?.parse().ok()
}

/// How many bytes the character that begins with `lead` takes.
fn utf8_length(lead: u8) -> usize {
    const LEAD_OF_TWO: u8 = 0xC0;
    const LEAD_OF_THREE: u8 = 0xE0;
    const LEAD_OF_FOUR: u8 = 0xF0;
    match lead {
        ..LEAD_OF_TWO => 1,
        LEAD_OF_TWO..LEAD_OF_THREE => 2,
        LEAD_OF_THREE..LEAD_OF_FOUR => 3,
        LEAD_OF_FOUR.. => LONGEST_UTF8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The chunks of `stream` when it arrives in pieces of `piece_size` bytes.
    fn read_in_pieces(stream: &str, piece_size: usize) -> Vec<String> {
        let mut reader = ChunkReader::default();
        let mut chunks = Vec::new();
        for piece in stream.as_bytes().chunks(piece_size) {
            reader.append(piece);
            while let Some(chunk) = reader.next_chunk() {
                chunks.push(String::from_utf8(chunk).unwrap());
            }
        }
        assert!(!reader.is_malformed(), "the stream is well formed");
        chunks
    }

    #[test]
    fn reads_chunks_cut_anywhere() {
        // The second one holds an emoji, two units in four bytes, and a Hebrew letter, one in two.
        let expected = ["[[1,[\"noop\"]]]", "[\"\u{1F600}\u{5E9}\"]\n", "", "[]"];
        let [first, second, third, fourth] = expected;
        let stream = format!("14\n{first}8\n{second}0\n{third}2\n{fourth}");
        for piece_size in 1..=stream.len() {
            assert_eq!(
                read_in_pieces(&stream, piece_size),
                expected,
                "pieces of {piece_size}"
            );
        }
    }

    #[test]
    fn reads_nothing_from_what_is_no_chunk() {
        let streams = [
            "<html>\n",
            "12x\n[]",
            "\n[]",
            "-1\n[]",
            "+2\n[]",
            "99999999",
            "99999999\n[]",
        ];
        for stream in streams {
            let mut reader = ChunkReader::default();
            reader.append(stream.as_bytes());
            assert_eq!(reader.next_chunk(), None, "{stream}");
            assert!(reader.is_malformed(), "{stream}");
            reader.append(b"2\n[]");
            assert_eq!(reader.next_chunk(), None, "nothing is read after that");
        }
    }

    #[test]
    fn waits_for_a_character_that_is_cut_off() {
        let mut reader = ChunkReader::default();
        reader.append(b"5\n[\xF0");
        assert_eq!(reader.next_chunk(), None);
        assert!(!reader.is_malformed());
    }
}
