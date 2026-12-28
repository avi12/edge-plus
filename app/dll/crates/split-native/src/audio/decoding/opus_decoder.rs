//! Windows' own Opus decoder. It is a Media Foundation transform, which COM creates; there is no
//! DirectX media object of it as there is of the MP3 decoder.

use std::mem::ManuallyDrop;
use std::{ptr, slice};

use split_core::audio::half_rate::HalfRate;
use split_core::audio::opus_packets::{OPUS_SAMPLES_PER_SECOND, PacketReader};
use split_core::audio::sound_format::CHANNEL_COUNT;
use split_core::speech::backend::SpeechDecoder;
use windows::Win32::Media::MediaFoundation::{
    CLSID_MSOpusDecoder, IMFMediaBuffer, IMFSample, IMFTransform, MF_E_TRANSFORM_NEED_MORE_INPUT,
    MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE,
    MFAudioFormat_Float, MFAudioFormat_Opus, MFMediaType_Audio, MFT_OUTPUT_DATA_BUFFER,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::Result;

use super::media_foundation::MediaFoundation;
use crate::audio::com_apartment::ComApartment;

/// Decodes one recording. It joins COM itself, so any thread can make one, and stays on it.
#[derive(Debug)]
pub struct OpusDecoder {
    decoder: IMFTransform,
    output: DecodedSound,
    packets: PacketReader,
    half_rate: HalfRate,
    /// Behind what was made with it.
    media_foundation: MediaFoundation,
    /// Last, for the decoder must be gone before COM is.
    _apartment: ComApartment,
}

/// Where the decoder puts what it decoded: a sample with one buffer, used again and again.
#[derive(Debug)]
struct DecodedSound {
    sample: IMFSample,
    buffer: IMFMediaBuffer,
    /// At 48 kHz.
    speech: Vec<f32>,
}

impl OpusDecoder {
    /// None on a computer without the decoder.
    pub fn create() -> Option<Self> {
        let apartment = ComApartment::join();
        let media_foundation = MediaFoundation::load().ok()?;
        // SAFETY: the class is a decoder that has this interface; COM checks both.
        let decoder: IMFTransform =
            unsafe { CoCreateInstance(&CLSID_MSOpusDecoder, None, CLSCTX_INPROC_SERVER) }.ok()?;
        set_types(&decoder, &media_foundation).ok()?;
        // SAFETY: the decoder has its types, and takes no pointers here.
        let output_info = unsafe { decoder.GetOutputStreamInfo(0) }.ok()?;
        let buffer = media_foundation.new_buffer(output_info.cbSize).ok()?;
        Some(Self {
            decoder,
            output: DecodedSound {
                sample: media_foundation.new_sample(&buffer).ok()?,
                buffer,
                speech: Vec::new(),
            },
            packets: PacketReader::default(),
            half_rate: HalfRate::default(),
            media_foundation,
            _apartment: apartment,
        })
    }

    fn decode_arrived(&mut self, speech: &mut Vec<f32>) -> Result<()> {
        while let Some(packet) = self.packets.next_packet() {
            // It says nothing: Opus sends one in place of silence.
            if packet.is_empty() {
                continue;
            }
            let packet = self.media_foundation.new_filled_buffer(packet)?;
            let packet = self.media_foundation.new_sample(&packet)?;
            // SAFETY: the sample is counted, so the decoder may keep it.
            unsafe { self.decoder.ProcessInput(0, &packet, 0) }?;
            while self.output.take_from(&self.decoder)? {
                self.half_rate.add(&self.output.speech, speech);
            }
        }
        Ok(())
    }
}

impl DecodedSound {
    /// Replaces `speech` with the next that `decoder` decoded. False when it wants more first.
    fn take_from(&mut self, decoder: &IMFTransform) -> Result<bool> {
        // SAFETY: the buffer is counted and used on this thread alone.
        unsafe { self.buffer.SetCurrentLength(0) }?;
        let mut taken = [MFT_OUTPUT_DATA_BUFFER {
            pSample: ManuallyDrop::new(Some(self.sample.clone())),
            ..Default::default()
        }];
        let mut status = 0;
        // SAFETY: the array and the status outlive the call, and the sample is counted.
        let processed = unsafe { decoder.ProcessOutput(0, &mut taken, &raw mut status) };
        let [taken] = taken;
        drop(ManuallyDrop::into_inner(taken.pSample));
        drop(ManuallyDrop::into_inner(taken.pEvents));
        match processed {
            Err(error) if error.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(false),
            processed => processed?,
        }
        self.read_samples()?;
        Ok(true)
    }

    fn read_samples(&mut self) -> Result<()> {
        let mut first = ptr::null_mut();
        let mut length = 0;
        // SAFETY: the pointers outlive the call, and what they get is good until `Unlock`.
        unsafe {
            self.buffer
                .Lock(&raw mut first, None, Some(&raw mut length))
        }?;
        // SAFETY: `Lock` gave this many bytes, which nobody writes while they are locked.
        let bytes = unsafe { slice::from_raw_parts(first, usize::try_from(length)?) };
        let (samples, _rest) = bytes.as_chunks();
        self.speech.clear();
        self.speech
            .extend(samples.iter().copied().map(f32::from_le_bytes));
        // SAFETY: locked above, and `bytes` is not used any more.
        unsafe { self.buffer.Unlock() }
    }
}

impl SpeechDecoder for OpusDecoder {
    fn decode(&mut self, sound: &[u8], speech: &mut Vec<f32>) -> bool {
        self.packets.add(sound);
        self.decode_arrived(speech).is_ok()
    }

    fn finish(&mut self, speech: &mut Vec<f32>) -> bool {
        self.half_rate.finish(speech);
        true
    }
}

fn set_types(decoder: &IMFTransform, media_foundation: &MediaFoundation) -> Result<()> {
    let opus = media_foundation.new_media_type()?;
    // SAFETY: the type copies the values and is counted, as is what the decoder offers.
    unsafe {
        opus.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        opus.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Opus)?;
        opus.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, OPUS_SAMPLES_PER_SECOND)?;
        opus.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, u32::from(CHANNEL_COUNT))?;
        decoder.SetInputType(0, &opus, 0)?;
        // It offers one kind of output, 48 kHz floats, and takes no other.
        let samples = decoder.GetOutputAvailableType(0, 0)?;
        samples.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float)?;
        decoder.SetOutputType(0, &samples, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use split_core::audio::sound_format::SAMPLES_PER_SECOND;

    /// 31 packets as Claude's service sends them, 20 ms each: a tone of 1 kHz, made with ffmpeg.
    const TONE: &[u8] = include_bytes!("testdata/tone.opus_packets");
    const PACKET_COUNT: usize = 31;
    const PACKET_SAMPLES: usize = 480;

    fn decode(sound: &[u8], piece: usize) -> Vec<f32> {
        let mut decoder = OpusDecoder::create().unwrap();
        let mut speech = Vec::new();
        for piece in sound.chunks(piece) {
            assert!(decoder.decode(piece, &mut speech));
        }
        assert!(decoder.finish(&mut speech));
        speech
    }

    #[test]
    fn decodes_pieces_of_any_size_to_the_same_sound() {
        let whole = decode(TONE, TONE.len());
        assert_eq!(whole.len(), PACKET_COUNT * PACKET_SAMPLES);
        for piece in [1, 100, 200] {
            assert_eq!(decode(TONE, piece), whole, "pieces of {piece}");
        }
    }

    #[test]
    fn the_tone_is_the_one_that_was_encoded() {
        let speech = decode(TONE, TONE.len());
        let middle = &speech[4_800..9_600];
        let rises = middle
            .windows(2)
            .filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0);
        let hertz = rises.count() * usize::try_from(SAMPLES_PER_SECOND).unwrap() / middle.len();
        assert!((995..=1_005).contains(&hertz), "{hertz}");
    }

    #[test]
    fn what_is_no_opus_gives_no_speech() {
        let mut decoder = OpusDecoder::create().unwrap();
        let mut speech = Vec::new();
        decoder.decode(&[4, 0, 0xFF, 0xFF, 0xFF, 0xFF], &mut speech);
        decoder.finish(&mut speech);
        assert_eq!(speech, Vec::<f32>::new());
    }
}
