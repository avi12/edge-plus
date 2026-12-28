//! Windows' own MP3 decoder. It is asked for as a DirectX media object, which COM alone creates:
//! Windows editions without Media Foundation refuse it there, where linking Media Foundation would
//! stop the DLL loading.

use std::mem::ManuallyDrop;
use std::ptr;

use split_core::audio::sound_format::{
    CHANNEL_COUNT, MP3_BYTES_PER_SECOND, MP3_FRAME_BYTES, SAMPLES_PER_SECOND,
};
use split_core::speech::backend::SpeechDecoder;
use windows::Win32::Media::Audio::{WAVE_FORMAT_PCM, WAVEFORMATEX};
use windows::Win32::Media::DirectShow::{MPEGLAYER3_FLAG_PADDING_ISO, MPEGLAYER3WAVEFORMAT};
use windows::Win32::Media::DxMediaObjects::{
    DMO_MEDIA_TYPE, DMO_OUTPUT_DATA_BUFFER, DMO_OUTPUT_DATA_BUFFERF_INCOMPLETE, IMediaBuffer,
    IMediaObject,
};
use windows::Win32::Media::KernelStreaming::{
    KSDATAFORMAT_SPECIFIER_WAVEFORMATEX, KSDATAFORMAT_TYPE_AUDIO,
};
use windows::Win32::Media::MediaFoundation::CMP3DecMediaObject;
use windows::Win32::Media::Multimedia::{
    MPEGLAYER3_ID_MPEG, MPEGLAYER3_WFX_EXTRA_BYTES, WAVE_FORMAT_MPEGLAYER3,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::{ComObject, GUID};

use super::media_buffer::MediaBuffer;
use crate::audio::com_apartment::ComApartment;

/// A quarter of a second of 16-bit samples.
const OUTPUT_BYTES: usize = 12_000;
/// What a sample of -1 is in 16 bits.
const FULL_SCALE: f32 = 32_768.0;

/// Decodes one recording. It joins COM itself, so any thread can make one, and stays on it.
#[derive(Debug)]
pub struct Mp3Decoder {
    decoder: IMediaObject,
    output: ComObject<MediaBuffer>,
    /// Last, for the decoder must be gone before COM is.
    _apartment: ComApartment,
}

impl Mp3Decoder {
    /// None on a computer without the decoder.
    pub fn create() -> Option<Self> {
        let apartment = ComApartment::join();
        // SAFETY: the class is a decoder that has this interface; COM checks both.
        let decoder: IMediaObject =
            unsafe { CoCreateInstance(&CMP3DecMediaObject, None, CLSCTX_INPROC_SERVER) }.ok()?;
        set_types(&decoder).ok()?;
        Some(Self {
            decoder,
            output: ComObject::new(MediaBuffer::with_capacity(OUTPUT_BYTES)),
            _apartment: apartment,
        })
    }

    fn take_output(&self, speech: &mut Vec<f32>) -> windows::core::Result<()> {
        let mut has_more = true;
        while has_more {
            self.output.clear();
            let mut taken = [DMO_OUTPUT_DATA_BUFFER {
                pBuffer: ManuallyDrop::new(Some(self.output.to_interface())),
                ..Default::default()
            }];
            let mut status = 0;
            // SAFETY: the array and the status outlive the call, and the buffer is counted.
            let processed = unsafe { self.decoder.ProcessOutput(0, &mut taken, &raw mut status) };
            let [taken] = taken;
            drop(ManuallyDrop::into_inner(taken.pBuffer));
            processed?;
            self.append_samples(speech);
            has_more = taken.dwStatus & DMO_OUTPUT_DATA_BUFFERF_INCOMPLETE.0.cast_unsigned() != 0;
        }
        Ok(())
    }

    fn append_samples(&self, speech: &mut Vec<f32>) {
        let mut bytes = self.output.filled();
        while let (Some(low), Some(high)) = (bytes.next(), bytes.next()) {
            speech.push(f32::from(i16::from_le_bytes([low, high])) / FULL_SCALE);
        }
    }
}

impl SpeechDecoder for Mp3Decoder {
    fn decode(&mut self, mp3: &[u8], speech: &mut Vec<f32>) -> bool {
        if mp3.is_empty() {
            return true;
        }
        let Some(input) = MediaBuffer::filled_with(mp3) else {
            return false;
        };
        let input = IMediaBuffer::from(input);
        // SAFETY: the buffer is counted, so the decoder may keep it.
        let taken = unsafe { self.decoder.ProcessInput(0, &input, 0, 0, 0) };
        taken.is_ok() && self.take_output(speech).is_ok()
    }

    fn finish(&mut self, speech: &mut Vec<f32>) -> bool {
        // SAFETY: takes no pointers.
        let told = unsafe { self.decoder.Discontinuity(0) };
        told.is_ok() && self.take_output(speech).is_ok()
    }
}

fn set_types(decoder: &IMediaObject) -> windows::core::Result<()> {
    let mut mp3 = MPEGLAYER3WAVEFORMAT {
        wfx: WAVEFORMATEX {
            wFormatTag: tag_of(WAVE_FORMAT_MPEGLAYER3),
            nChannels: CHANNEL_COUNT,
            nSamplesPerSec: SAMPLES_PER_SECOND,
            nAvgBytesPerSec: MP3_BYTES_PER_SECOND,
            nBlockAlign: 1,
            wBitsPerSample: 0,
            cbSize: tag_of(MPEGLAYER3_WFX_EXTRA_BYTES),
        },
        wID: tag_of(MPEGLAYER3_ID_MPEG),
        fdwFlags: MPEGLAYER3_FLAG_PADDING_ISO,
        nBlockSize: MP3_FRAME_BYTES,
        nFramesPerBlock: 1,
        nCodecDelay: 0,
    };
    let mut samples = WAVEFORMATEX {
        wFormatTag: tag_of(WAVE_FORMAT_PCM),
        nChannels: CHANNEL_COUNT,
        nSamplesPerSec: SAMPLES_PER_SECOND,
        nAvgBytesPerSec: SAMPLES_PER_SECOND * 2,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let input = type_of(&mut mp3, WAVE_FORMAT_MPEGLAYER3);
    let output = type_of(&mut samples, WAVE_FORMAT_PCM);
    // SAFETY: the type and the format it points to live until the end of this function, and the
    // decoder copies what it keeps.
    unsafe { decoder.SetInputType(0, Some(&raw const input), 0) }?;
    // SAFETY: as above.
    unsafe { decoder.SetOutputType(0, Some(&raw const output), 0) }
}

/// The names of formats, which are small numbers, in the 16 bits their fields have.
const fn tag_of(number: u32) -> u16 {
    let [low, high, ..] = number.to_le_bytes();
    u16::from_le_bytes([low, high])
}

/// Describes `format`, and points to it.
fn type_of<T>(format: &mut T, wave_format: u32) -> DMO_MEDIA_TYPE {
    DMO_MEDIA_TYPE {
        majortype: KSDATAFORMAT_TYPE_AUDIO,
        // Every wave format's id is its number in front of the same tail.
        subtype: GUID {
            data1: wave_format,
            ..KSDATAFORMAT_TYPE_AUDIO
        },
        bFixedSizeSamples: true.into(),
        bTemporalCompression: false.into(),
        lSampleSize: 1,
        formattype: KSDATAFORMAT_SPECIFIER_WAVEFORMATEX,
        pUnk: ManuallyDrop::new(None),
        cbFormat: u32::try_from(size_of::<T>()).unwrap_or(0),
        pbFormat: ptr::from_mut(format).cast(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::test_recording::{DELAY_SAMPLES, FRAME_SAMPLES, silent_mp3};

    #[test]
    fn decodes_pieces_of_any_size_to_the_same_length() {
        const FRAMES: usize = 50;
        const LENGTH: usize = FRAMES * FRAME_SAMPLES - DELAY_SAMPLES;
        let mp3 = silent_mp3(FRAMES);
        for piece in [1, 100, 192, 1000, mp3.len()] {
            let mut decoder = Mp3Decoder::create().unwrap();
            let mut speech = Vec::new();
            for part in mp3.chunks(piece) {
                assert!(decoder.decode(part, &mut speech));
            }
            assert!(decoder.finish(&mut speech));
            assert_eq!(speech.len(), LENGTH, "pieces of {piece}");
            assert!(speech.iter().all(|sample| sample.abs() < 1e-3));
        }
    }

    #[test]
    fn what_is_no_mp3_gives_no_speech() {
        let mut decoder = Mp3Decoder::create().unwrap();
        let mut speech = Vec::new();
        assert!(decoder.decode(&[], &mut speech));
        decoder.decode(&vec![0x41; 20_000], &mut speech);
        decoder.finish(&mut speech);
        assert_eq!(speech, Vec::<f32>::new());
    }
}
