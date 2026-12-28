//! The way back: which choices led to the best way through the sound, and so where each word is.

/// Where a word was found, in frames.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in super::super) struct FoundWord {
    pub(in super::super) start: usize,
    pub(in super::super) end: usize,
}

/// How the best way to each frame came there.
pub(super) struct Choices<T> {
    pub(super) first_frame: usize,
    pub(super) by_frame: Vec<T>,
}

impl<T: Copy> Choices<T> {
    fn made_at(&self, frame: usize) -> Option<T> {
        self.by_frame
            .get(frame.checked_sub(self.first_frame)?)
            .copied()
    }
}

pub(super) struct WordChoices {
    /// Where the pause before the word starts, by the frame at which it ends.
    pub(super) pauses: Choices<usize>,
    /// How long each sound lasts, by the frame at which it ends.
    pub(super) lengths: Vec<Choices<u8>>,
    /// Where the sounds that weren't looked for start, by the frame at which they end.
    pub(super) rest: Option<Choices<usize>>,
}

/// How many words and sounds of the next one the best way through all of the sound says.
#[derive(Clone, Copy, Debug)]
pub(super) struct WayEnd {
    pub(super) score: f32,
    pub(super) word_count: usize,
    pub(super) sound_count: usize,
}

impl WayEnd {
    /// Takes the way that is at the last frame now if it is the best so far.
    pub(super) fn compare(&mut self, reached: &[f32], word_count: usize, sound_count: usize) {
        let score = reached.last().copied().unwrap_or(f32::NEG_INFINITY);
        if score > self.score {
            *self = Self {
                score,
                word_count,
                sound_count,
            };
        }
    }
}

/// Follows the best way back from the end of the last word at `frame`, the last word first.
pub(super) fn trace(choices: &[WordChoices], frame: &mut usize) -> Option<Vec<FoundWord>> {
    let mut found = Vec::with_capacity(choices.len());
    for word in choices.iter().rev() {
        let end = *frame;
        if let Some(rest) = &word.rest {
            *frame = rest.made_at(*frame)?;
        }
        found.push(trace_sounds(word, word.lengths.len(), end, frame)?);
    }
    Some(found)
}

/// Follows the way back over the first `sound_count` sounds of a word and the pause before it.
fn trace_sounds(
    word: &WordChoices,
    sound_count: usize,
    end: usize,
    frame: &mut usize,
) -> Option<FoundWord> {
    for lengths in word.lengths.iter().take(sound_count).rev() {
        *frame = frame.checked_sub(usize::from(lengths.made_at(*frame)?))?;
    }
    let start = *frame;
    *frame = word.pauses.made_at(start)?;
    Some(FoundWord { start, end })
}

/// Follows the way back from the last frame, where a word may just be being said.
pub(super) fn trace_partly(
    choices: &[WordChoices],
    way_end: WayEnd,
    frame_count: usize,
) -> Option<Vec<FoundWord>> {
    if way_end.score == f32::NEG_INFINITY {
        return None;
    }
    let mut frame = frame_count;
    let last = choices.get(way_end.word_count)?;
    let partly = trace_sounds(last, way_end.sound_count, frame_count, &mut frame)?;
    let mut found = trace(choices.get(..way_end.word_count)?, &mut frame)?;
    found.reverse();
    if way_end.sound_count > 0 {
        found.push(partly);
    }
    Some(found)
}
