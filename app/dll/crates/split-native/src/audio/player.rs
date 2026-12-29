//! Plays one recording while it is still arriving, from inside Edge's browser process, on a thread
//! of its own.

use std::sync::Arc;
use std::thread::{Builder, JoinHandle};

use split_core::audio::sound_format::SoundFormat;
use split_core::speech::SpeechSeconds;
use split_core::speech::backend::SpeechPlayer;
use split_core::speech::utterance::PlaybackSettings;
use split_core::stop::StopToken;

use super::audio_outputs::AudioOutputs;
use super::player_state::PlayerState;
use super::playing_thread::play;

const SLOWEST: f64 = 0.5;
const FASTEST: f64 = 3.0;

#[derive(Debug)]
pub(super) struct PlayerSettings {
    /// How the recording comes.
    pub(super) format: SoundFormat,
    /// Speed, 1 being normal; the pitch stays.
    pub(super) rate: f64,
    /// From 0 to 1, on top of the volume Windows gives Edge.
    pub(super) volume: f32,
    pub(super) outputs: Arc<AudioOutputs>,
}

/// Plays a recording of one [`SoundFormat`].
#[derive(Debug)]
pub struct Player {
    state: Arc<PlayerState>,
    /// None only while it is being dropped.
    thread: Option<JoinHandle<()>>,
}

impl Player {
    /// Plays to what is chosen of `outputs`, now and later. The rate is kept from 0.5 to 3, the volume
    /// from 0 to 1. None when this computer can't play: no playback device, no decoder, or no thread to
    /// be had.
    pub fn create(
        settings: &PlaybackSettings,
        format: SoundFormat,
        outputs: Arc<AudioOutputs>,
    ) -> Option<Self> {
        let rate = settings.rate.clamp(SLOWEST, FASTEST);
        let settings = PlayerSettings {
            format,
            rate,
            volume: to_single(settings.volume.clamp(0.0, 1.0)),
            outputs,
        };
        let state = Arc::new(PlayerState::new(rate)?);
        let thread = Builder::new()
            .spawn({
                let state = Arc::clone(&state);
                move || play(&state, settings)
            })
            .ok()?;
        let player = Self {
            state,
            thread: Some(thread),
        };
        player.state.wait_until_prepared().then_some(player)
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "std has no conversion, and a volume needs no more digits"
)]
const fn to_single(volume: f64) -> f32 {
    volume as f32
}

impl SpeechPlayer for Player {
    fn append(&self, sound: &[u8]) {
        self.state.append(sound);
    }

    fn finish_appending(&self) {
        self.state
            .order(|orders| orders.is_recording_complete = true);
    }

    fn pause(&self) {
        self.state.order(|orders| orders.is_paused = true);
    }

    fn resume(&self) {
        self.state.order(|orders| orders.is_paused = false);
    }

    fn position(&self) -> SpeechSeconds {
        self.state.position()
    }

    fn wait_for_end(&self, stop: &StopToken) -> bool {
        self.state.wait_for_end(stop)
    }
}

impl Drop for Player {
    /// Silences the player and waits for its thread.
    fn drop(&mut self) {
        self.state.order(|orders| orders.is_stopping = true);
        if let Some(thread) = self.thread.take() {
            // A panic there was reported as a failure already.
            let _ended = thread.join();
        }
    }
}

/// They play silence, so nobody hears them. On a computer without a playback device they pass.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::test_recording::silent_mp3;
    use split_core::stop::StopSource;
    use std::path::Path;
    use std::thread;
    use std::time::{Duration, Instant};

    const FRAMES: usize = 25;

    fn silent_player(rate: f64) -> Option<Player> {
        let settings = PlaybackSettings { rate, volume: 0.0 };
        let outputs = Arc::new(AudioOutputs::kept_in(Path::new("")));
        Player::create(&settings, SoundFormat::Mp3, outputs)
    }
    /// 25 frames of 576 samples without the 528 the decoder leaves out.
    const SPEECH_SECONDS: f64 = 0.578;

    #[test]
    fn hears_all_at_every_speed() {
        for rate in [0.5, 1.0, 3.0] {
            let Some(player) = silent_player(rate) else {
                return;
            };
            let begun = Instant::now();
            player.append(&silent_mp3(FRAMES));
            player.finish_appending();
            assert!(player.wait_for_end(&StopSource::new().token()));
            let took = begun.elapsed().as_secs_f64();
            assert!(took >= SPEECH_SECONDS / rate - 0.02, "{took} s at {rate}");
            let SpeechSeconds(position) = player.position();
            assert!((position - SPEECH_SECONDS).abs() < 0.005, "{position}");
        }
    }

    #[test]
    fn a_pause_keeps_the_place() {
        let Some(player) = silent_player(1.0) else {
            return;
        };
        player.append(&silent_mp3(FRAMES));
        player.finish_appending();
        thread::sleep(Duration::from_millis(200));
        player.pause();
        thread::sleep(Duration::from_millis(50));
        let SpeechSeconds(paused_at) = player.position();
        thread::sleep(Duration::from_millis(700));
        assert!((player.position().0 - paused_at).abs() < 1e-9);
        player.resume();
        assert!(player.wait_for_end(&StopSource::new().token()));
    }

    #[test]
    fn a_stop_and_a_drop_wait_for_no_sound() {
        let Some(player) = silent_player(1.0) else {
            return;
        };
        player.append(&silent_mp3(1000));
        let source = StopSource::new();
        let token = source.token();
        thread::scope(|scope| {
            let waiting = scope.spawn(|| player.wait_for_end(&token));
            thread::sleep(Duration::from_millis(100));
            source.stop();
            assert!(!waiting.join().unwrap());
        });
        let begun = Instant::now();
        drop(player);
        assert!(begun.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn nothing_is_heard_at_once_and_what_is_no_mp3_never() {
        for (recording, want) in [(vec![], true), (vec![0x41; 20_000], false)] {
            let Some(player) = silent_player(1.0) else {
                return;
            };
            player.append(&recording);
            player.finish_appending();
            assert_eq!(player.wait_for_end(&StopSource::new().token()), want);
        }
    }
}
