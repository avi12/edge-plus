//! A stream of sound to the default playback device (WASAPI, shared with every other program).

use std::sync::Arc;
use std::time::{Duration, Instant};

use split_core::audio::playback::{SoundDevices, SoundOutput, StreamPosition};
use split_core::audio::sound_format::{CHANNEL_COUNT, SAMPLES_PER_SECOND};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Media::Audio::{
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioClient,
    IAudioClock, IAudioRenderClient, IMMDevice, IMMDeviceEnumerator, WAVEFORMATEX, eConsole,
    eRender,
};
use windows::Win32::Media::Multimedia::WAVE_FORMAT_IEEE_FLOAT;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoTaskMemFree};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::core::Result;

use crate::event::Event;

/// 200 ms in units of 100 ns: enough to ride out a busy computer; stopping doesn't wait for it.
const BUFFER_LENGTH: i64 = 2_000_000;
const TICKS_PER_SECOND: i128 = 10_000_000;
const NANOSECONDS_PER_TICK: u64 = 100;
const NANOSECONDS_PER_SECOND: u128 = 1_000_000_000;
const SAMPLE_BYTES: u16 = 4;
const SAMPLE_LENGTH: usize = size_of::<f32>();
const SAMPLE_BITS: u16 = 8 * SAMPLE_BYTES;

/// The computer's playback devices, and how to play to them.
#[derive(Debug)]
pub(super) struct WindowsDevices {
    pub(super) devices: IMMDeviceEnumerator,
    /// Signalled each time a playing stream has taken more sound.
    pub(super) period: Arc<Event>,
    /// From 0 to 1.
    pub(super) volume: f32,
}

impl WindowsDevices {
    fn default_device(&self) -> Result<IMMDevice> {
        // SAFETY: takes no pointers.
        unsafe { self.devices.GetDefaultAudioEndpoint(eRender, eConsole) }
    }
}

impl SoundDevices for WindowsDevices {
    type Output = WindowsOutput;

    fn open_default(&self) -> Option<WindowsOutput> {
        let device = self.default_device().ok()?;
        WindowsOutput::open(&device, Arc::clone(&self.period), self.volume).ok()
    }

    fn is_default(&self, output: &WindowsOutput) -> bool {
        let default_id = self.default_device().ok().and_then(|device| id_of(&device));
        output.device_id == default_id
    }
}

/// An open stream to one device.
#[derive(Debug)]
pub(super) struct WindowsOutput {
    device_id: Option<Vec<u16>>,
    client: IAudioClient,
    renderer: IAudioRenderClient,
    clock: IAudioClock,
    /// Never 0.
    clock_frequency: u64,
    capacity: u32,
    volume: f32,
    is_playing: bool,
    /// The stream signals it, so it is closed after the stream.
    _period: Arc<Event>,
}

impl WindowsOutput {
    fn open(device: &IMMDevice, period: Arc<Event>, volume: f32) -> Result<Self> {
        let format = WAVEFORMATEX {
            wFormatTag: u16::try_from(WAVE_FORMAT_IEEE_FLOAT)?,
            nChannels: CHANNEL_COUNT,
            nSamplesPerSec: SAMPLES_PER_SECOND,
            nAvgBytesPerSec: SAMPLES_PER_SECOND * u32::from(SAMPLE_BYTES),
            nBlockAlign: SAMPLE_BYTES,
            wBitsPerSample: SAMPLE_BITS,
            cbSize: 0,
        };
        let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK
            | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        // SAFETY: the parameters are left out, as the interface allows.
        let client: IAudioClient = unsafe { device.Activate(CLSCTX_INPROC_SERVER, None) }?;
        // SAFETY: the format lives until the call returns, and is copied.
        unsafe {
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                flags,
                BUFFER_LENGTH,
                0,
                &raw const format,
                None,
            )
        }?;
        // SAFETY: the event is kept for longer than the client.
        unsafe { client.SetEventHandle(HANDLE(period.handle())) }?;
        // SAFETY: takes no pointers.
        let capacity = unsafe { client.GetBufferSize() }?;
        // SAFETY: an initialized client has both services.
        let renderer = unsafe { client.GetService::<IAudioRenderClient>() }?;
        // SAFETY: as above.
        let clock = unsafe { client.GetService::<IAudioClock>() }?;
        // SAFETY: takes no pointers.
        let clock_frequency = unsafe { clock.GetFrequency() }?.max(1);
        Ok(Self {
            device_id: id_of(device),
            client,
            renderer,
            clock,
            clock_frequency,
            capacity,
            volume,
            is_playing: false,
            _period: period,
        })
    }
}

impl SoundOutput for WindowsOutput {
    fn capacity(&self) -> u32 {
        self.capacity
    }

    fn room(&self) -> Option<u32> {
        // SAFETY: takes no pointers.
        let waiting = unsafe { self.client.GetCurrentPadding() }.ok()?;
        Some(self.capacity.saturating_sub(waiting))
    }

    fn write(&mut self, samples: &[f32]) -> bool {
        let Ok(count) = u32::try_from(samples.len()) else {
            return false;
        };
        // SAFETY: takes no pointers.
        let Ok(bytes) = (unsafe { self.renderer.GetBuffer(count) }) else {
            return false;
        };
        for (i, sample) in samples.iter().enumerate() {
            let scaled = (sample * self.volume).to_le_bytes();
            // SAFETY: Windows lent room for `count` samples until `ReleaseBuffer`, and bytes need no
            // alignment.
            unsafe { bytes.cast::<[u8; SAMPLE_LENGTH]>().add(i).write(scaled) };
        }
        // SAFETY: gives back what was lent, all of it written.
        unsafe { self.renderer.ReleaseBuffer(count, 0) }.is_ok()
    }

    fn start(&mut self) -> bool {
        if !self.is_playing {
            // SAFETY: takes no pointers.
            self.is_playing = unsafe { self.client.Start() }.is_ok();
        }
        self.is_playing
    }

    fn stop(&mut self) {
        if self.is_playing {
            // A device that is gone is silent too.
            // SAFETY: takes no pointers.
            let _stopped = unsafe { self.client.Stop() };
            self.is_playing = false;
        }
    }

    fn is_playing(&self) -> bool {
        self.is_playing
    }

    /// The device's clock counts sound only: it stands still while none is left.
    fn position(&self) -> Option<StreamPosition> {
        let mut position = 0;
        let mut counted_at = 0;
        // SAFETY: both live until the call returns.
        unsafe {
            self.clock
                .GetPosition(&raw mut position, Some(&raw mut counted_at))
        }
        .ok()?;
        let nanoseconds =
            u128::from(position) * NANOSECONDS_PER_SECOND / u128::from(self.clock_frequency);
        let heard = Duration::from_nanos(u64::try_from(nanoseconds).ok()?);
        Some(StreamPosition {
            samples: heard.as_secs_f64() * f64::from(SAMPLES_PER_SECOND),
            time: instant_of(counted_at),
        })
    }
}

impl Drop for WindowsOutput {
    fn drop(&mut self) {
        self.stop();
    }
}

fn id_of(device: &IMMDevice) -> Option<Vec<u16>> {
    // SAFETY: takes no pointers.
    let text = unsafe { device.GetId() }.ok()?;
    // SAFETY: Windows gave a text that ends with a zero.
    let device_id = unsafe { text.as_wide() }.to_vec();
    // SAFETY: the text is ours to free, once, and was copied.
    unsafe { CoTaskMemFree(Some(text.0.cast_const().cast())) };
    Some(device_id)
}

/// When the performance counter was at `counted_at`, in units of 100 ns.
fn instant_of(counted_at: u64) -> Instant {
    let mut frequency = 0;
    let mut counter = 0;
    // SAFETY: both numbers live until the calls return, which can't fail since Windows XP.
    let is_counted = unsafe { QueryPerformanceFrequency(&raw mut frequency) }.is_ok()
        && unsafe { QueryPerformanceCounter(&raw mut counter) }.is_ok();
    let now = Instant::now();
    if !is_counted {
        return now;
    }
    let ticks_now = i128::from(counter) * TICKS_PER_SECOND / i128::from(frequency.max(1));
    let age = ticks_now - i128::from(counted_at);
    let distance = Duration::from_nanos(
        u64::try_from(age.unsigned_abs())
            .unwrap_or(u64::MAX)
            .saturating_mul(NANOSECONDS_PER_TICK),
    );
    let time = if age < 0 {
        now.checked_add(distance)
    } else {
        now.checked_sub(distance)
    };
    time.unwrap_or(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_becomes_the_instant_it_was_made() {
        let (mut frequency, mut counter) = (0, 0);
        // SAFETY: both numbers live until the calls return.
        unsafe {
            QueryPerformanceFrequency(&raw mut frequency).unwrap();
            QueryPerformanceCounter(&raw mut counter).unwrap();
        }
        let now = Instant::now();
        let ticks = i128::from(counter) * TICKS_PER_SECOND / i128::from(frequency);
        let second_ago = u64::try_from(ticks - TICKS_PER_SECOND).unwrap();
        let ago = now.duration_since(instant_of(second_ago)).as_secs_f64();
        assert!((ago - 1.0).abs() < 0.005, "{ago}");
    }
}
