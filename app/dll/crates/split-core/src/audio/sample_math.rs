//! Places in a sound, in samples: going to and from the fractions of them that speeds and clocks
//! give, and samples of which only those from some place on are kept.

/// Samples are dropped in lumps this long, so that dropping them stays cheap.
pub(super) const FORGET_LENGTH: usize = 24_000;

/// `count` as a number to calculate with.
#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "std has no conversion, and it is exact for the first 11,000 years of sound"
)]
pub(super) const fn to_real(count: i64) -> f64 {
    count as f64
}

/// The whole samples in `samples`.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "std has no conversion; dropping the fraction is what it is for, and it saturates"
)]
pub(super) const fn to_whole(samples: f64) -> i64 {
    samples as i64
}

/// The end of a sound that starts at `start` and has `length` samples.
pub(super) fn end_of(start: i64, length: usize) -> i64 {
    start.saturating_add_unsigned(u64::try_from(length).unwrap_or(u64::MAX))
}

/// How far `to` lies behind `from`; nothing when it lies before it.
pub(super) fn distance(from: i64, to: i64) -> usize {
    usize::try_from(to.saturating_sub(from)).unwrap_or(0)
}

/// Drops what lies before `sample`, once there is enough of it. `forgotten` is the place in the
/// sound where `samples` starts, and moves along.
pub(super) fn forget_before(samples: &mut Vec<f32>, forgotten: &mut i64, sample: i64) {
    let count = distance(*forgotten, sample).min(samples.len());
    if count >= FORGET_LENGTH {
        samples.drain(..count);
        *forgotten = end_of(*forgotten, count);
    }
}
