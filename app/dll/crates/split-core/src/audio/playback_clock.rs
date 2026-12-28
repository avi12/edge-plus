//! How far into the speech the listener is, between two reports of the sound device: it runs on
//! from the last one while the sound moves, never past what the device was given and never
//! backwards.

use std::time::Instant;

use super::sound_format::SAMPLES_PER_SECOND;
use crate::speech::SpeechSeconds;

/// What the device last said, in samples of stretched sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeardSound {
    /// How many samples reached the listener.
    pub heard_samples: f64,
    /// How many samples devices were given.
    pub given_samples: f64,
    /// When that was true.
    pub time: Instant,
    /// Whether more is being heard.
    pub is_moving: bool,
}

/// Tells the listener's place at any time.
#[derive(Debug)]
pub struct PlaybackClock {
    rate: f64,
    heard: Option<HeardSound>,
    furthest_samples: f64,
}

impl PlaybackClock {
    /// A clock at the start of speech said `rate` times as fast as normal.
    pub const fn new(rate: f64) -> Self {
        Self {
            rate,
            heard: None,
            furthest_samples: 0.0,
        }
    }

    /// Goes on from what the device says.
    pub const fn report(&mut self, heard: HeardSound) {
        self.heard = Some(heard);
    }

    /// How much of the speech was heard.
    pub fn heard_speech(&mut self, now: Instant) -> SpeechSeconds {
        if let Some(heard) = &self.heard {
            let mut samples = heard.heard_samples;
            if heard.is_moving {
                let since_report = now.saturating_duration_since(heard.time);
                samples += since_report.as_secs_f64() * f64::from(SAMPLES_PER_SECOND);
            }
            self.furthest_samples = self.furthest_samples.max(samples.min(heard.given_samples));
        }
        SpeechSeconds(self.furthest_samples * self.rate / f64::from(SAMPLES_PER_SECOND))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const ONE_SECOND: f64 = 24_000.0;

    /// A clock, and the moment its device reports at.
    struct Scene {
        clock: PlaybackClock,
        start: Instant,
    }

    impl Scene {
        fn new(rate: f64) -> Self {
            Self {
                clock: PlaybackClock::new(rate),
                start: Instant::now(),
            }
        }

        fn report(&mut self, after_ms: u64, heard_seconds: f64, given_seconds: f64) {
            self.clock.report(HeardSound {
                heard_samples: heard_seconds * ONE_SECOND,
                given_samples: given_seconds * ONE_SECOND,
                time: self.start + Duration::from_millis(after_ms),
                is_moving: true,
            });
        }

        fn check(&mut self, after_ms: u64, want: f64, what: &str) {
            let now = self.start + Duration::from_millis(after_ms);
            let got = self.clock.heard_speech(now).0;
            assert!((got - want).abs() < 1e-9, "{what}: {got}");
        }
    }

    #[test]
    fn nothing_heard_yet() {
        Scene::new(1.0).check(0, 0.0, "starts at zero");
    }

    #[test]
    fn runs_on_between_reports() {
        let mut scene = Scene::new(2.0);
        scene.report(0, 1.0, 2.0);
        scene.check(0, 2.0, "counts speech, not time");
        scene.check(10, 2.02, "runs on at the speed of the speech");
        scene.check(5000, 4.0, "never passes what the device was given");
    }

    #[test]
    fn stands_still_when_paused() {
        let mut scene = Scene::new(0.5);
        scene.clock.report(HeardSound {
            heard_samples: ONE_SECOND,
            given_samples: 2.0 * ONE_SECOND,
            time: scene.start,
            is_moving: false,
        });
        scene.check(500, 0.5, "a paused sound stands still");
    }

    #[test]
    fn never_goes_back() {
        let mut scene = Scene::new(1.0);
        scene.report(0, 0.0, 1.0);
        scene.check(100, 0.1, "runs ahead of a late device");
        scene.report(100, 0.05, 1.0);
        scene.check(110, 0.1, "waits for the device to catch up");
        scene.check(200, 0.15, "then goes on");
    }

    #[test]
    fn report_from_the_future() {
        let mut scene = Scene::new(1.0);
        scene.report(5, 1.0, 2.0);
        scene.check(0, 1.0, "never subtracts time");
    }
}
