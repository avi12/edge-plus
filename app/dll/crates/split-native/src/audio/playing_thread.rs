//! What a player's thread does. It sleeps until the device, the recording or a caller wakes it.

use std::sync::Arc;
use std::time::Instant;

use split_core::audio::audio_output::AudioOutput;
use split_core::audio::playback::{Playback, PlayerOutcome};
use split_core::audio::stretched_speech::StretchedSpeech;
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};

use super::audio_outputs::{AudioOutputs, windows_devices};
use super::com_apartment::ComApartment;
use super::decoding::sound_decoder::SoundDecoder;
use super::device_watch::DeviceWatch;
use super::player::PlayerSettings;
use super::player_state::PlayerState;
use super::sound_output::WindowsDevices;
use crate::event::{Event, EventReset, wait_for_any};

/// Reports how it ended even when it ends in a panic, so that nobody waits for it forever.
struct OutcomeReport<'state> {
    state: &'state PlayerState,
    outcome: PlayerOutcome,
}

impl Drop for OutcomeReport<'_> {
    fn drop(&mut self) {
        self.state.report_outcome(self.outcome);
    }
}

/// Returns once all is heard, a caller stops it, or it can't go on.
pub(super) fn play(state: &PlayerState, settings: PlayerSettings) {
    let mut report = OutcomeReport {
        state,
        outcome: PlayerOutcome::Failed,
    };
    // SAFETY: the handle stands for this thread, and needs no closing.
    // Without the priority it plays all the same.
    let _raised = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
    // Declared first, for what follows must be gone before COM is.
    let _apartment = ComApartment::join();
    if let Some(player) = PreparedPlayer::prepare(settings) {
        state.report_outcome(PlayerOutcome::Playing);
        report.outcome = player.run(state);
    }
}

struct PreparedPlayer {
    playback: Playback<WindowsDevices, SoundDecoder>,
    period: Arc<Event>,
    devices_changed: Arc<Event>,
    _device_watch: Option<DeviceWatch>,
    outputs: Arc<AudioOutputs>,
    /// The choice as of the last look at the devices.
    chosen: AudioOutput,
}

impl PreparedPlayer {
    fn prepare(settings: PlayerSettings) -> Option<Self> {
        let period = Arc::new(Event::new(EventReset::Automatic).ok()?);
        let devices_changed = Arc::new(Event::new(EventReset::Automatic).ok()?);
        let devices = windows_devices().ok()?;
        let decoder = SoundDecoder::create(settings.format)?;
        let speech = StretchedSpeech::new(decoder, settings.format, settings.rate);
        let device_watch = DeviceWatch::start(devices.clone(), {
            let devices_changed = Arc::clone(&devices_changed);
            move || devices_changed.signal()
        });
        let outputs = settings.outputs;
        let chosen = outputs.chosen();
        let devices = WindowsDevices {
            devices,
            outputs: Arc::clone(&outputs),
            period: Arc::clone(&period),
            volume: settings.volume,
        };
        Some(Self {
            playback: Playback::open(devices, speech, Instant::now())?,
            period,
            devices_changed,
            _device_watch: device_watch,
            outputs,
            chosen,
        })
    }

    fn run(mut self, state: &PlayerState) -> PlayerOutcome {
        loop {
            // The first one signalled wins, so the device's steady beat comes last.
            let events = [&*self.devices_changed, state.wake(), &*self.period];
            let have_devices_changed = wait_for_any(events, self.playback.patience());
            let orders = state.take(self.playback.recording_mut());
            if orders.is_stopping {
                return PlayerOutcome::Failed;
            }
            // Nothing tells of another choice, but the beat of a playing device comes soon.
            if have_devices_changed || !self.outputs.is_chosen(&self.chosen) {
                self.chosen = self.outputs.chosen();
                self.playback.leave_unwanted_device();
            }
            let outcome = self.playback.go_on(orders, Instant::now());
            state.report_heard(self.playback.heard_sound());
            if outcome != PlayerOutcome::Playing {
                return outcome;
            }
        }
    }
}
