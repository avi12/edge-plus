//! A recording for the tests, which nobody hears.

/// How many samples a frame decodes to.
pub(super) const FRAME_SAMPLES: usize = 576;
/// Says MPEG-2 layer III, 64 kbps, 24 kHz, mono.
const FRAME_HEADER: [u8; 4] = [0xFF, 0xF3, 0x84, 0xC0];
/// What the decoder leaves out at the start: the delay every MP3 decoder has.
pub(super) const DELAY_SAMPLES: usize = 528;
const FRAME_BYTES: usize = 192;

/// `frames` times 24 ms of silence: a frame without a sound in it is zeros behind its header.
pub(super) fn silent_mp3(frames: usize) -> Vec<u8> {
    let mut frame = [0; FRAME_BYTES];
    frame[..FRAME_HEADER.len()].copy_from_slice(&FRAME_HEADER);
    frame.repeat(frames)
}
