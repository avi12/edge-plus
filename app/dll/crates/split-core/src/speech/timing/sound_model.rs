//! What each sound looks like in a [`Frame`](crate::speech::spectrum::Frame) and how long it lasts, learned
//! from 52 recordings of 16 languages whose word times are known. Generated numbers: a new training
//! replaces all of them.

use super::sound::Sound;
use crate::speech::spectrum::FEATURE_COUNT;

/// A normal distribution of features and a log-normal one of lengths.
pub(super) struct SoundModel {
    pub(super) sound: Sound,
    /// The mean of each feature.
    pub(super) mean: [f32; FEATURE_COUNT],
    /// One over the variance of each feature.
    pub(super) precision: [f32; FEATURE_COUNT],
    /// How often the letter isn't heard at all.
    pub(super) silent_share: f32,
    /// The mean of the logarithm of its length in frames.
    pub(super) frames_ln: f32,
    /// The variance of that logarithm.
    pub(super) frames_ln_variance: f32,
}

/// What is known of every sound.
pub(super) static SOUND_MODELS: [SoundModel; 27] = [
    SoundModel {
        sound: Sound::Aah,
        mean: [
            0.3, 0.7, 1.6, 1.5, 0.9, 0.3, 0.0, -0.5, -1.1, -1.7, -2.0, -1.9, -1.7, -1.5, -1.2, -0.7,
        ],
        precision: [
            0.16, 0.11, 0.09, 0.10, 0.11, 0.14, 0.18, 0.20, 0.17, 0.12, 0.11, 0.12, 0.12, 0.15,
            0.17, 0.19,
        ],
        silent_share: 0.00,
        frames_ln: 1.99,
        frames_ln_variance: 0.13,
    },
    SoundModel {
        sound: Sound::Ehh,
        mean: [
            -0.3, -0.4, -0.8, -0.9, -0.2, -0.4, -0.8, -0.9, -1.3, -1.7, -1.4, -1.3, -1.6, -1.6,
            -1.2, -0.7,
        ],
        precision: [
            0.10, 0.08, 0.09, 0.11, 0.10, 0.10, 0.13, 0.13, 0.14, 0.10, 0.12, 0.13, 0.11, 0.12,
            0.14, 0.14,
        ],
        silent_share: 0.00,
        frames_ln: 1.76,
        frames_ln_variance: 0.22,
    },
    SoundModel {
        sound: Sound::Eee,
        mean: [
            0.3, -0.4, -1.5, -1.8, -0.8, 0.0, -0.6, -0.9, -1.0, -1.2, -0.8, -0.7, -1.1, -1.4, -1.1,
            -0.7,
        ],
        precision: [
            0.11, 0.09, 0.11, 0.12, 0.10, 0.10, 0.12, 0.14, 0.13, 0.11, 0.15, 0.15, 0.12, 0.12,
            0.14, 0.16,
        ],
        silent_share: 0.00,
        frames_ln: 2.00,
        frames_ln_variance: 0.24,
    },
    SoundModel {
        sound: Sound::Ohh,
        mean: [
            0.9, 1.4, 1.5, 0.9, -1.0, -0.9, -0.9, -1.3, -0.9, -1.6, -1.5, -1.5, -1.0, -1.0, -0.9,
            -0.7,
        ],
        precision: [
            0.21, 0.12, 0.11, 0.11, 0.13, 0.16, 0.18, 0.23, 0.16, 0.10, 0.10, 0.10, 0.14, 0.15,
            0.17, 0.18,
        ],
        silent_share: 0.00,
        frames_ln: 2.15,
        frames_ln_variance: 0.08,
    },
    SoundModel {
        sound: Sound::Ooh,
        mean: [
            0.4, 0.1, -0.2, -0.4, -1.1, -1.1, -1.2, -1.4, -0.6, -0.9, -0.9, -0.8, -0.9, -1.0, -0.9,
            -0.8,
        ],
        precision: [
            0.10, 0.08, 0.09, 0.08, 0.09, 0.11, 0.14, 0.17, 0.15, 0.10, 0.12, 0.12, 0.14, 0.16,
            0.18, 0.18,
        ],
        silent_share: 0.00,
        frames_ln: 1.86,
        frames_ln_variance: 0.28,
    },
    SoundModel {
        sound: Sound::Emm,
        mean: [
            1.2, 0.0, 0.1, 0.0, -0.7, -1.0, -1.4, -1.9, -0.2, 0.8, 1.2, 1.0, 1.4, 1.6, 1.8, 1.5,
        ],
        precision: [
            0.18, 0.13, 0.11, 0.12, 0.13, 0.13, 0.15, 0.23, 0.14, 0.12, 0.12, 0.12, 0.14, 0.14,
            0.16, 0.22,
        ],
        silent_share: 0.00,
        frames_ln: 1.76,
        frames_ln_variance: 0.08,
    },
    SoundModel {
        sound: Sound::Enn,
        mean: [
            0.4, -0.9, -1.2, -1.6, -1.6, -1.8, -1.9, -2.0, -1.0, -0.2, 0.2, 0.4, 0.7, 0.8, 1.3, 1.2,
        ],
        precision: [
            0.11, 0.11, 0.12, 0.13, 0.12, 0.12, 0.12, 0.15, 0.13, 0.11, 0.12, 0.14, 0.12, 0.12,
            0.12, 0.14,
        ],
        silent_share: 0.00,
        frames_ln: 1.82,
        frames_ln_variance: 0.08,
    },
    SoundModel {
        sound: Sound::Ell,
        mean: [
            0.7, 1.0, 0.6, 0.6, -0.2, 0.0, 0.1, -0.6, 0.2, 0.5, 0.7, 0.6, 1.2, 0.9, 0.6, 0.6,
        ],
        precision: [
            0.15, 0.11, 0.10, 0.11, 0.11, 0.14, 0.19, 0.23, 0.12, 0.09, 0.10, 0.12, 0.12, 0.15,
            0.18, 0.24,
        ],
        silent_share: 0.00,
        frames_ln: 1.74,
        frames_ln_variance: 0.10,
    },
    SoundModel {
        sound: Sound::Arr,
        mean: [
            0.4, 0.7, 0.6, 0.8, 0.4, -0.5, -1.0, -1.3, -0.5, -0.8, -0.9, -1.0, -0.5, 0.0, 0.0, 0.1,
        ],
        precision: [
            0.14, 0.10, 0.10, 0.10, 0.10, 0.13, 0.16, 0.18, 0.16, 0.11, 0.12, 0.12, 0.11, 0.13,
            0.16, 0.17,
        ],
        silent_share: 0.00,
        frames_ln: 1.77,
        frames_ln_variance: 0.08,
    },
    SoundModel {
        sound: Sound::Bee,
        mean: [
            0.3, 0.0, -0.3, -0.4, -1.3, -1.3, -1.4, -1.8, 2.2, 3.8, 3.6, 3.8, 3.5, 3.8, 3.3, 2.5,
        ],
        precision: [
            0.16, 0.08, 0.08, 0.07, 0.09, 0.09, 0.12, 0.19, 0.11, 0.07, 0.08, 0.07, 0.09, 0.09,
            0.12, 0.18,
        ],
        silent_share: 0.00,
        frames_ln: 1.59,
        frames_ln_variance: 0.08,
    },
    SoundModel {
        sound: Sound::Dee,
        mean: [
            -0.9, -1.1, -1.7, -1.4, -0.7, -0.7, -0.5, -0.4, 0.8, 1.9, 1.8, 1.9, 2.2, 2.2, 1.9, 1.4,
        ],
        precision: [
            0.08, 0.07, 0.11, 0.11, 0.10, 0.10, 0.11, 0.12, 0.11, 0.07, 0.10, 0.10, 0.08, 0.08,
            0.07, 0.07,
        ],
        silent_share: 0.00,
        frames_ln: 1.71,
        frames_ln_variance: 0.08,
    },
    SoundModel {
        sound: Sound::Gee,
        mean: [
            -0.8, -0.8, -1.0, -0.8, -0.7, -0.7, -0.7, -0.8, 1.4, 2.1, 1.9, 1.9, 2.1, 2.1, 1.8, 1.4,
        ],
        precision: [
            0.10, 0.08, 0.09, 0.09, 0.08, 0.09, 0.11, 0.12, 0.08, 0.07, 0.11, 0.10, 0.10, 0.10,
            0.10, 0.09,
        ],
        silent_share: 0.00,
        frames_ln: 1.83,
        frames_ln_variance: 0.08,
    },
    SoundModel {
        sound: Sound::Pea,
        mean: [
            -2.7, -2.4, -1.8, -1.4, -1.8, -2.1, -1.9, -1.7, 4.0, 4.5, 4.3, 4.1, 3.6, 3.6, 3.1, 2.4,
        ],
        precision: [
            0.08, 0.08, 0.07, 0.08, 0.10, 0.10, 0.13, 0.15, 0.07, 0.07, 0.07, 0.08, 0.09, 0.10,
            0.11, 0.11,
        ],
        silent_share: 0.00,
        frames_ln: 1.61,
        frames_ln_variance: 0.08,
    },
    SoundModel {
        sound: Sound::Tea,
        mean: [
            -3.7, -3.3, -2.9, -2.5, -2.0, -1.9, -1.2, -0.3, 2.2, 2.6, 2.4, 2.4, 2.4, 2.3, 1.9, 1.5,
        ],
        precision: [
            0.09, 0.09, 0.11, 0.11, 0.09, 0.09, 0.09, 0.08, 0.06, 0.07, 0.09, 0.09, 0.08, 0.08,
            0.07, 0.06,
        ],
        silent_share: 0.00,
        frames_ln: 1.81,
        frames_ln_variance: 0.11,
    },
    SoundModel {
        sound: Sound::Kay,
        mean: [
            -3.6, -2.9, -2.2, -1.8, -1.7, -1.9, -1.2, -0.7, 2.6, 2.9, 2.7, 2.5, 2.5, 2.6, 2.2, 1.9,
        ],
        precision: [
            0.10, 0.09, 0.09, 0.09, 0.09, 0.09, 0.10, 0.09, 0.07, 0.09, 0.10, 0.10, 0.11, 0.12,
            0.10, 0.08,
        ],
        silent_share: 0.00,
        frames_ln: 1.87,
        frames_ln_variance: 0.08,
    },
    SoundModel {
        sound: Sound::Ess,
        mean: [
            -5.0, -4.9, -3.9, -2.9, -2.1, -1.8, 0.2, 2.9, 0.2, 0.4, 0.2, 0.1, -0.1, -0.2, -0.6,
            -1.3,
        ],
        precision: [
            0.15, 0.19, 0.22, 0.21, 0.18, 0.14, 0.10, 0.08, 0.07, 0.08, 0.12, 0.13, 0.13, 0.14,
            0.13, 0.09,
        ],
        silent_share: 0.00,
        frames_ln: 2.08,
        frames_ln_variance: 0.25,
    },
    SoundModel {
        sound: Sound::Shh,
        mean: [
            -3.1, -2.9, -2.4, -1.4, 0.4, 1.5, 2.6, 3.1, 1.4, 1.6, 1.1, 0.8, 0.5, 0.1, -0.4, -0.7,
        ],
        precision: [
            0.08, 0.10, 0.17, 0.21, 0.18, 0.17, 0.16, 0.13, 0.06, 0.08, 0.14, 0.16, 0.14, 0.11,
            0.08, 0.07,
        ],
        silent_share: 0.00,
        frames_ln: 2.24,
        frames_ln_variance: 0.10,
    },
    SoundModel {
        sound: Sound::Zed,
        mean: [
            -2.7, -3.1, -2.7, -1.9, -1.2, -1.0, 0.6, 3.0, 1.2, 1.7, 1.1, 0.8, 0.8, 0.5, -0.3, -1.1,
        ],
        precision: [
            0.08, 0.10, 0.16, 0.18, 0.16, 0.14, 0.14, 0.13, 0.09, 0.08, 0.14, 0.16, 0.17, 0.17,
            0.14, 0.09,
        ],
        silent_share: 0.01,
        frames_ln: 1.91,
        frames_ln_variance: 0.19,
    },
    SoundModel {
        sound: Sound::Eff,
        mean: [
            -3.8, -3.2, -2.1, -1.1, -0.9, -0.9, -0.5, 0.3, 2.5, 2.7, 2.1, 1.5, 0.9, 0.7, 0.3, -0.5,
        ],
        precision: [
            0.09, 0.09, 0.11, 0.15, 0.20, 0.22, 0.26, 0.21, 0.05, 0.06, 0.07, 0.11, 0.13, 0.15,
            0.20, 0.21,
        ],
        silent_share: 0.00,
        frames_ln: 1.93,
        frames_ln_variance: 0.09,
    },
    SoundModel {
        sound: Sound::Vee,
        mean: [
            1.0, 1.0, 1.1, 0.7, 0.0, 0.0, -0.4, -0.7, 1.1, 1.9, 1.6, 1.5, 1.5, 1.4, 1.1, 0.3,
        ],
        precision: [
            0.28, 0.13, 0.11, 0.13, 0.15, 0.17, 0.24, 0.30, 0.19, 0.10, 0.12, 0.13, 0.14, 0.15,
            0.18, 0.23,
        ],
        silent_share: 0.00,
        frames_ln: 1.74,
        frames_ln_variance: 0.08,
    },
    SoundModel {
        sound: Sound::The,
        mean: [
            0.1, 0.4, 0.0, 0.3, 0.6, 0.3, -0.2, -0.2, 2.5, 2.9, 2.4, 2.1, 1.9, 1.9, 1.3, 0.6,
        ],
        precision: [
            0.10, 0.08, 0.11, 0.13, 0.14, 0.15, 0.22, 0.28, 0.08, 0.06, 0.09, 0.09, 0.07, 0.09,
            0.12, 0.13,
        ],
        silent_share: 0.00,
        frames_ln: 1.53,
        frames_ln_variance: 0.08,
    },
    SoundModel {
        sound: Sound::Hah,
        mean: [
            0.3, 0.3, 1.5, 1.4, 1.0, 0.8, 0.5, -0.1, 0.9, 1.2, 1.0, 0.9, 0.9, 0.7, 0.4, 0.3,
        ],
        precision: [
            0.13, 0.11, 0.11, 0.10, 0.13, 0.18, 0.23, 0.32, 0.15, 0.13, 0.18, 0.18, 0.21, 0.27,
            0.33, 0.42,
        ],
        silent_share: 0.00,
        frames_ln: 1.55,
        frames_ln_variance: 0.91,
    },
    SoundModel {
        sound: Sound::Way,
        mean: [
            0.7, 0.8, 0.7, 0.1, -1.2, -1.3, -1.3, -1.6, 2.0, 2.7, 2.4, 2.4, 2.5, 2.4, 2.0, 1.3,
        ],
        precision: [
            0.11, 0.08, 0.08, 0.07, 0.09, 0.09, 0.12, 0.16, 0.10, 0.09, 0.10, 0.10, 0.14, 0.16,
            0.19, 0.24,
        ],
        silent_share: 0.00,
        frames_ln: 1.52,
        frames_ln_variance: 0.19,
    },
    SoundModel {
        sound: Sound::Yeh,
        mean: [
            0.6, 0.4, 0.0, -0.3, 0.2, 0.3, 0.2, -0.2, -0.5, -0.7, 0.0, -0.2, -0.7, -1.0, -0.8, -0.5,
        ],
        precision: [
            0.23, 0.11, 0.10, 0.09, 0.10, 0.11, 0.14, 0.21, 0.16, 0.10, 0.11, 0.10, 0.09, 0.09,
            0.12, 0.15,
        ],
        silent_share: 0.02,
        frames_ln: 1.93,
        frames_ln_variance: 0.09,
    },
    SoundModel {
        sound: Sound::Ach,
        mean: [
            -2.7, -1.6, -0.2, 0.2, -0.8, -0.8, 0.3, 1.3, 1.3, 1.3, 0.7, -0.1, -0.1, 0.1, -0.4, -0.7,
        ],
        precision: [
            0.13, 0.15, 0.17, 0.16, 0.14, 0.20, 0.29, 0.25, 0.09, 0.12, 0.17, 0.20, 0.22, 0.28,
            0.30, 0.21,
        ],
        silent_share: 0.01,
        frames_ln: 2.11,
        frames_ln_variance: 0.10,
    },
    SoundModel {
        sound: Sound::Unknown,
        mean: [
            -0.2, -0.2, -0.2, -0.3, -0.2, -0.1, -0.2, -0.2, 0.1, 0.1, 0.1, 0.1, 0.1, 0.0, 0.0, 0.0,
        ],
        precision: [
            0.08, 0.08, 0.09, 0.10, 0.11, 0.13, 0.16, 0.15, 0.08, 0.07, 0.09, 0.11, 0.11, 0.12,
            0.13, 0.14,
        ],
        silent_share: 0.00,
        frames_ln: 2.07,
        frames_ln_variance: 0.10,
    },
    SoundModel {
        sound: Sound::Unwritten,
        mean: [
            0.1, 0.2, 0.3, 0.3, -0.1, -0.3, -0.3, -0.4, -1.1, -1.8, -1.9, -1.7, -1.6, -1.6, -1.3,
            -0.8,
        ],
        precision: [
            0.15, 0.11, 0.10, 0.11, 0.12, 0.14, 0.16, 0.16, 0.21, 0.14, 0.14, 0.14, 0.15, 0.15,
            0.16, 0.17,
        ],
        silent_share: 0.00,
        frames_ln: 1.70,
        frames_ln_variance: 0.08,
    },
];

/// The mean of the features of a pause.
pub(super) static PAUSE_MEAN: [f32; FEATURE_COUNT] = [
    -7.0, -7.0, -6.9, -6.6, -6.4, -6.6, -6.0, -5.4, 0.1, 0.1, 0.0, 0.0, 0.0, 0.1, 0.1, 0.1,
];
/// One over the variance of the features of a pause.
pub(super) static PAUSE_PRECISION: [f32; FEATURE_COUNT] = [
    4.48, 6.89, 4.66, 3.21, 2.60, 3.26, 2.43, 1.53, 1.11, 1.42, 1.24, 1.27, 1.28, 1.27, 1.38, 1.52,
];
