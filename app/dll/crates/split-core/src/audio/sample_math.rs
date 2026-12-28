//! Going between counts of samples and the fractions of them that speeds and clocks give.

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
