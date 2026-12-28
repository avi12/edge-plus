//! The protobuf wire format, as much of it as the speech service's messages use
//! (<https://protobuf.dev/programming-guides/encoding/>).
//!
//! A reply is read without trusting it: bytes that are no message give nothing.

/// A field's number in its message.
#[derive(Clone, Copy, Debug)]
pub(super) struct Field(pub(super) u32);

/// How a field's value is laid out. The format has more, which the service does not use.
#[derive(Clone, Copy)]
enum WireType {
    Varint,
    Fixed64,
    Bytes,
    Fixed32,
}

// A field's tag is its number above its wire type.
const WIRE_TYPE_BITS: u32 = 3;
const WIRE_TYPE_MASK: u64 = 7;

// A varint carries seven bits a byte, lowest first; the top bit says that more follow.
const VARINT_BITS: u32 = 7;
const VARINT_MASK: u8 = 0x7F;
const MORE_FOLLOW: u8 = 0x80;

impl WireType {
    const fn code(self) -> u64 {
        match self {
            Self::Varint => 0,
            Self::Fixed64 => 1,
            Self::Bytes => 2,
            Self::Fixed32 => 5,
        }
    }

    fn of_tag(tag: u64) -> Option<Self> {
        let code = tag & WIRE_TYPE_MASK;
        [Self::Varint, Self::Fixed64, Self::Bytes, Self::Fixed32]
            .into_iter()
            .find(|wire_type| wire_type.code() == code)
    }
}

#[derive(Clone, Copy, Debug)]
enum FieldValue<'a> {
    Number(u64),
    Real(f64),
    Block(&'a [u8]),
}

struct ByteReader<'a> {
    rest: &'a [u8],
}

impl<'a> ByteReader<'a> {
    fn read_varint(&mut self) -> Option<u64> {
        let mut value = 0;
        let mut shift = 0;
        while shift < u64::BITS {
            let (byte, rest) = self.rest.split_first()?;
            self.rest = rest;
            value |= u64::from(byte & VARINT_MASK) << shift;
            let is_last_byte = byte & MORE_FOLLOW == 0;
            if is_last_byte {
                return Some(value);
            }
            shift += VARINT_BITS;
        }
        None
    }

    fn read_block(&mut self) -> Option<&'a [u8]> {
        let count = usize::try_from(self.read_varint()?).ok()?;
        let (block, rest) = self.rest.split_at_checked(count)?;
        self.rest = rest;
        Some(block)
    }

    fn read_fixed<const SIZE: usize>(&mut self) -> Option<[u8; SIZE]> {
        let (bytes, rest) = self.rest.split_first_chunk()?;
        self.rest = rest;
        Some(*bytes)
    }

    fn read_value(&mut self, wire_type: WireType) -> Option<FieldValue<'a>> {
        match wire_type {
            WireType::Varint => self.read_varint().map(FieldValue::Number),
            WireType::Fixed64 => self
                .read_fixed()
                .map(|bytes| FieldValue::Real(f64::from_le_bytes(bytes))),
            WireType::Fixed32 => self
                .read_fixed()
                .map(|bytes| FieldValue::Real(f32::from_le_bytes(bytes).into())),
            WireType::Bytes => self.read_block().map(FieldValue::Block),
        }
    }
}

/// Builds a message field by field.
#[derive(Default)]
#[must_use]
pub(super) struct MessageWriter {
    bytes: Vec<u8>,
}

impl MessageWriter {
    pub(super) fn number(mut self, field: impl Into<Field>, value: u64) -> Self {
        self.append_tag(field.into(), WireType::Varint);
        self.append_varint(value);
        self
    }

    pub(super) fn text(self, field: impl Into<Field>, text: &str) -> Self {
        self.block(field, text.as_bytes())
    }

    pub(super) fn block(mut self, field: impl Into<Field>, block: &[u8]) -> Self {
        self.append_tag(field.into(), WireType::Bytes);
        self.append_varint(u64::try_from(block.len()).unwrap_or(u64::MAX));
        self.bytes.extend_from_slice(block);
        self
    }

    pub(super) fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    fn append_tag(&mut self, field: Field, wire_type: WireType) {
        self.append_varint((u64::from(field.0) << WIRE_TYPE_BITS) | wire_type.code());
    }

    fn append_varint(&mut self, value: u64) {
        let mut rest = value;
        loop {
            let [low, ..] = rest.to_le_bytes();
            rest >>= VARINT_BITS;
            if rest == 0 {
                self.bytes.push(low);
                return;
            }
            self.bytes.push(low | MORE_FOLLOW);
        }
    }
}

/// A message that was read. Its blocks are views into the bytes it came from.
#[derive(Debug)]
pub(super) struct Message<'a> {
    fields: Vec<(u64, FieldValue<'a>)>,
}

impl<'a> Message<'a> {
    /// Nothing when the bytes are no message.
    pub(super) fn parse(bytes: &'a [u8]) -> Option<Self> {
        let mut fields = Vec::new();
        let mut reader = ByteReader { rest: bytes };
        while !reader.rest.is_empty() {
            let tag = reader.read_varint()?;
            let value = reader.read_value(WireType::of_tag(tag)?)?;
            fields.push((tag >> WIRE_TYPE_BITS, value));
        }
        Some(Self { fields })
    }

    pub(super) fn number(&self, field: impl Into<Field>) -> Option<u64> {
        match self.find(field.into())? {
            FieldValue::Number(number) => Some(number),
            FieldValue::Real(_) | FieldValue::Block(_) => None,
        }
    }

    pub(super) fn real(&self, field: impl Into<Field>) -> Option<f64> {
        match self.find(field.into())? {
            FieldValue::Real(real) => Some(real),
            FieldValue::Number(_) | FieldValue::Block(_) => None,
        }
    }

    pub(super) fn block(&self, field: impl Into<Field>) -> Option<&'a [u8]> {
        match self.find(field.into())? {
            FieldValue::Block(block) => Some(block),
            FieldValue::Number(_) | FieldValue::Real(_) => None,
        }
    }

    /// The message inside a field: one without fields when it is not there, nothing when it
    /// cannot be read.
    pub(super) fn child(&self, field: impl Into<Field>) -> Option<Self> {
        Self::parse(self.block(field).unwrap_or_default())
    }

    /// The last one counts when a field comes twice.
    fn find(&self, field: Field) -> Option<FieldValue<'a>> {
        let asked_for = u64::from(field.0);
        self.fields
            .iter()
            .rev()
            .find(|(number, _)| *number == asked_for)
            .map(|(_, value)| *value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: Field = Field(1);
    const SECOND: Field = Field(2);
    const THIRD: Field = Field(3);
    const LARGE: Field = Field(28_599_812);

    #[test]
    fn writes_the_formats_own_examples() {
        let number = MessageWriter::default().number(FIRST, 150).into_bytes();
        assert_eq!(number, [0x08, 0x96, 0x01]);
        let text = MessageWriter::default()
            .text(SECOND, "testing")
            .into_bytes();
        assert_eq!(text, b"\x12\x07testing");
        let nested = MessageWriter::default().block(THIRD, &number).into_bytes();
        assert_eq!(nested, [0x1A, 0x03, 0x08, 0x96, 0x01]);
    }

    #[test]
    fn reads_what_was_written() {
        let inner = MessageWriter::default().number(FIRST, 1).into_bytes();
        let bytes = MessageWriter::default()
            .number(FIRST, u64::MAX)
            .text(SECOND, "one")
            .text(SECOND, "two")
            .block(LARGE, &inner)
            .into_bytes();
        let message = Message::parse(&bytes).unwrap();
        assert_eq!(message.number(FIRST), Some(u64::MAX));
        assert_eq!(
            message.block(SECOND),
            Some(b"two".as_slice()),
            "the last of two counts"
        );
        assert_eq!(
            message.number(SECOND),
            None,
            "a field of another kind is not there"
        );
        assert_eq!(
            message.real(FIRST),
            None,
            "a field of another kind is not there"
        );
        assert_eq!(message.number(THIRD), None, "a field that is not there");
        assert_eq!(message.child(LARGE).unwrap().number(FIRST), Some(1));
        let missing = message.child(THIRD).unwrap();
        assert_eq!(
            missing.number(FIRST),
            None,
            "a message that is not there has no fields"
        );
    }

    #[test]
    fn reads_floats_of_both_sizes() {
        let bytes = [0x09, 0, 0, 0, 0, 0, 0, 0xD0, 0x3F, 0x15, 0, 0, 0, 0x3F];
        let message = Message::parse(&bytes).unwrap();
        assert_eq!(message.real(FIRST), Some(0.25));
        assert_eq!(message.real(SECOND), Some(0.5));
    }

    #[test]
    fn rejects_malformed_bytes() {
        assert!(Message::parse(&[]).is_some(), "no bytes, no fields");
        let malformed: [(&[u8], &str); 7] = [
            (&[0x08], "a number that is not there"),
            (&[0x08, 0x96], "a number that is cut off"),
            (b"\x12\x07t", "a text that is cut off"),
            (
                b"\x12\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\x01t",
                "a text longer than memory",
            ),
            (&[0x09, 0, 0, 0], "a float that is cut off"),
            (&[0x0B], "a wire type that is not used"),
            (&[0xFF; 20], "a number that never ends"),
        ];
        for (bytes, what) in malformed {
            assert!(Message::parse(bytes).is_none(), "{what}");
        }
    }
}
