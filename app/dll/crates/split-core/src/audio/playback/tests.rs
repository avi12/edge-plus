//! Playing to made-up devices, whose listener writes down every sample that is heard.

use super::*;
use crate::audio::sound_format::SoundFormat;
use std::cell::RefCell;
use std::rc::Rc;

const CAPACITY: u32 = 4_800;
/// What a device takes between two times it wakes the player: 10 ms.
const PERIOD: usize = 240;
const PERIOD_TIME: Duration = Duration::from_millis(10);
const SAMPLES_PER_BYTE: usize = 3;

struct Stream {
    device: u32,
    waiting: Vec<f32>,
    heard: u32,
    is_playing: bool,
    is_open: bool,
}

/// The computer: its devices, and who listens.
struct Computer {
    now: Instant,
    default_device: Option<u32>,
    streams: Vec<Stream>,
    is_clock_stuck: bool,
    listener: Vec<f32>,
}

type SharedComputer = Rc<RefCell<Computer>>;

struct FakeOutput {
    computer: SharedComputer,
    index: usize,
}

impl FakeOutput {
    /// None once the device is gone.
    fn with<T>(&self, act: impl FnOnce(&mut Stream) -> T) -> Option<T> {
        let stream = &mut self.computer.borrow_mut().streams[self.index];
        stream.is_open.then(|| act(stream))
    }
}

impl SoundOutput for FakeOutput {
    fn capacity(&self) -> u32 {
        CAPACITY
    }
    fn room(&self) -> Option<u32> {
        self.with(|stream| CAPACITY - u32::try_from(stream.waiting.len()).unwrap())
    }
    fn write(&mut self, samples: &[f32]) -> bool {
        assert!(samples.len() <= usize::try_from(self.room().unwrap()).unwrap());
        self.with(|stream| stream.waiting.extend_from_slice(samples))
            .is_some()
    }
    fn start(&mut self) -> bool {
        self.with(|stream| stream.is_playing = true).is_some()
    }
    fn stop(&mut self) {
        self.with(|stream| stream.is_playing = false);
    }
    fn is_playing(&self) -> bool {
        self.with(|stream| stream.is_playing).unwrap_or(false)
    }
    fn position(&self) -> Option<StreamPosition> {
        let heard = self.with(|stream| stream.heard)?;
        let computer = self.computer.borrow();
        Some(StreamPosition {
            samples: if computer.is_clock_stuck {
                0.0
            } else {
                heard.into()
            },
            time: computer.now,
        })
    }
}

impl Drop for FakeOutput {
    fn drop(&mut self) {
        self.with(|stream| stream.is_open = false);
    }
}

struct FakeDevices(SharedComputer);

impl SoundDevices for FakeDevices {
    type Output = FakeOutput;

    fn open_default(&self) -> Option<FakeOutput> {
        let mut computer = self.0.borrow_mut();
        let device = computer.default_device?;
        computer.streams.push(Stream {
            device,
            waiting: Vec::new(),
            heard: 0,
            is_playing: false,
            is_open: true,
        });
        Some(FakeOutput {
            computer: Rc::clone(&self.0),
            index: computer.streams.len() - 1,
        })
    }
    fn is_default(&self, output: &FakeOutput) -> bool {
        let computer = self.0.borrow();
        computer.default_device == Some(computer.streams[output.index].device)
    }
}

/// Each byte is three samples as loud as its value, and zeros are no MP3.
struct FakeDecoder;

impl SpeechDecoder for FakeDecoder {
    fn decode(&mut self, mp3: &[u8], speech: &mut Vec<f32>) -> bool {
        let spoken = mp3.iter().filter(|&&byte| byte != 0);
        speech.extend(spoken.flat_map(|&byte| [f32::from(byte) / 256.0; SAMPLES_PER_BYTE]));
        true
    }
    fn finish(&mut self, _speech: &mut Vec<f32>) -> bool {
        true
    }
}

struct Scene {
    computer: SharedComputer,
    playback: Playback<FakeDevices, FakeDecoder>,
    orders: PlayerOrders,
}

impl Scene {
    fn new() -> Self {
        let computer = Rc::new(RefCell::new(Computer {
            now: Instant::now(),
            default_device: Some(1),
            streams: Vec::new(),
            is_clock_stuck: false,
            listener: Vec::new(),
        }));
        let now = computer.borrow().now;
        let speech = StretchedSpeech::new(FakeDecoder, SoundFormat::Mp3, 1.0);
        let playback = Playback::open(FakeDevices(Rc::clone(&computer)), speech, now).unwrap();
        Self {
            computer,
            playback,
            orders: PlayerOrders::default(),
        }
    }

    /// A player that has its whole recording.
    fn with_recording(recording: &[u8]) -> Self {
        let mut scene = Self::new();
        scene.playback.recording_mut().extend_from_slice(recording);
        scene.orders.is_recording_complete = true;
        scene
    }

    fn go_on(&mut self) -> PlayerOutcome {
        let now = self.computer.borrow().now;
        self.playback.go_on(self.orders, now)
    }

    /// The devices play for one period, then the player wakes.
    fn period(&mut self) -> PlayerOutcome {
        {
            let mut computer = self.computer.borrow_mut();
            let computer = &mut *computer;
            computer.now += PERIOD_TIME;
            for stream in &mut computer.streams {
                if stream.is_open && stream.is_playing {
                    let count = PERIOD.min(stream.waiting.len());
                    computer.listener.extend(stream.waiting.drain(..count));
                    stream.heard += u32::try_from(count).unwrap();
                }
            }
        }
        self.go_on()
    }

    fn periods(&mut self, count: u32) -> PlayerOutcome {
        (0..count)
            .map(|_| self.period())
            .find(|outcome| *outcome != PlayerOutcome::Playing)
            .unwrap_or(PlayerOutcome::Playing)
    }

    fn lose_device(&mut self, next_default: Option<u32>) {
        let mut computer = self.computer.borrow_mut();
        computer.default_device = next_default;
        for stream in &mut computer.streams {
            stream.is_open = false;
        }
    }

    fn opened(&self) -> usize {
        self.computer.borrow().streams.len()
    }

    fn heard(&self) -> Vec<f32> {
        self.computer.borrow().listener.clone()
    }
}

/// One second and a half of sound that keeps changing.
fn recording() -> Vec<u8> {
    (1..=250_u8).cycle().take(12_000).collect()
}

fn check_heard_in_full(scene: &Scene, recording: &[u8]) {
    let heard = scene.heard();
    assert_eq!(heard.len(), recording.len() * SAMPLES_PER_BYTE);
    let is_same = heard
        .iter()
        .zip(recording.iter().flat_map(|byte| [byte; SAMPLES_PER_BYTE]))
        .all(|(got, &byte)| (got - f32::from(byte) / 256.0).abs() < 1e-6);
    assert!(is_same, "every sound once, in order");
}

#[test]
fn all_of_it_is_heard_once() {
    let mut scene = Scene::with_recording(&recording());
    assert_eq!(scene.go_on(), PlayerOutcome::Playing);
    assert_eq!(scene.playback.patience(), None, "the device wakes it");
    assert_eq!(scene.periods(400), PlayerOutcome::Heard);
    check_heard_in_full(&scene, &recording());
}

#[test]
fn a_lost_device_costs_no_sound() {
    let mut scene = Scene::with_recording(&recording());
    scene.go_on();
    scene.periods(30);
    scene.lose_device(Some(2));
    assert_eq!(scene.go_on(), PlayerOutcome::Playing);
    let stopped = scene.playback.heard_sound();
    assert!(!stopped.is_moving);
    assert!((stopped.given_samples - stopped.heard_samples).abs() < 1e-9);
    assert_eq!(scene.periods(400), PlayerOutcome::Heard);
    assert_eq!(scene.opened(), 2);
    check_heard_in_full(&scene, &recording());
}

#[test]
fn a_new_default_device_goes_on_where_the_former_was() {
    let mut scene = Scene::with_recording(&recording());
    scene.go_on();
    scene.periods(30);
    scene.playback.leave_former_default_device();
    assert_eq!(scene.opened(), 1, "still the default one");
    scene.computer.borrow_mut().default_device = Some(2);
    scene.playback.leave_former_default_device();
    assert_eq!(scene.periods(400), PlayerOutcome::Heard);
    assert_eq!(scene.opened(), 2);
    check_heard_in_full(&scene, &recording());
}

#[test]
fn gives_up_when_no_device_comes_back() {
    let mut scene = Scene::with_recording(&recording());
    scene.go_on();
    scene.periods(30);
    scene.lose_device(None);
    assert_eq!(scene.periods(200), PlayerOutcome::Playing);
    assert_eq!(scene.playback.patience(), Some(DEVICE_RETRY));
    assert_eq!(scene.periods(5), PlayerOutcome::Failed);
}

#[test]
fn a_device_may_take_a_while_to_come_back() {
    let mut scene = Scene::with_recording(&recording());
    scene.go_on();
    scene.periods(30);
    scene.lose_device(None);
    scene.periods(150);
    scene.computer.borrow_mut().default_device = Some(1);
    assert_eq!(scene.periods(5), PlayerOutcome::Playing);
    assert_eq!(scene.playback.patience(), None, "forgets the loss");
    assert_eq!(scene.periods(400), PlayerOutcome::Heard);
    check_heard_in_full(&scene, &recording());
}

#[test]
fn a_pause_is_silent_and_keeps_the_place() {
    let mut scene = Scene::with_recording(&recording());
    scene.go_on();
    scene.periods(30);
    scene.orders.is_paused = true;
    scene.go_on();
    let paused_at = scene.heard().len();
    assert_eq!(scene.periods(1000), PlayerOutcome::Playing);
    assert_eq!(scene.heard().len(), paused_at);
    assert!(!scene.playback.heard_sound().is_moving);
    scene.orders.is_paused = false;
    assert_eq!(scene.periods(400), PlayerOutcome::Heard);
    check_heard_in_full(&scene, &recording());
}

#[test]
fn a_pause_without_a_device_looks_for_none() {
    let mut scene = Scene::with_recording(&recording());
    scene.go_on();
    scene.periods(30);
    scene.lose_device(None);
    scene.periods(10);
    scene.orders.is_paused = true;
    assert_eq!(scene.periods(1000), PlayerOutcome::Playing);
    assert_eq!(scene.playback.patience(), None, "sleeps until resumed");
    scene.computer.borrow_mut().default_device = Some(1);
    scene.orders.is_paused = false;
    assert_eq!(scene.periods(400), PlayerOutcome::Heard);
    check_heard_in_full(&scene, &recording());
}

#[test]
fn a_slow_network_makes_it_wait_for_a_refill() {
    let recording = recording();
    let mut scene = Scene::new();
    let (first, rest) = recording.split_at(3_000);
    scene.playback.recording_mut().extend_from_slice(first);
    scene.go_on();
    assert_eq!(scene.periods(100), PlayerOutcome::Playing);
    let is_playing = |scene: &Scene| scene.computer.borrow().streams[0].is_playing;
    assert!(!is_playing(&scene), "stands still once all is heard");
    let (few, rest) = rest.split_at(800);
    scene.playback.recording_mut().extend_from_slice(few);
    scene.go_on();
    assert!(!is_playing(&scene), "doesn't start for a little");
    scene.playback.recording_mut().extend_from_slice(rest);
    scene.go_on();
    assert!(is_playing(&scene));
    scene.orders.is_recording_complete = true;
    assert_eq!(scene.periods(400), PlayerOutcome::Heard);
    check_heard_in_full(&scene, &recording);
}

#[test]
fn a_clock_that_stands_still_does_not_keep_it_forever() {
    let mut scene = Scene::with_recording(&recording());
    scene.computer.borrow_mut().is_clock_stuck = true;
    scene.go_on();
    assert_eq!(scene.periods(400), PlayerOutcome::Heard);
    check_heard_in_full(&scene, &recording());
}

#[test]
fn what_is_no_mp3_fails_and_nothing_is_heard_at_once() {
    assert_eq!(
        Scene::with_recording(&[0; 5_000]).go_on(),
        PlayerOutcome::Failed
    );
    assert_eq!(Scene::with_recording(&[]).go_on(), PlayerOutcome::Heard);
}
