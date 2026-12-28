//! Where the listener is, and how long to sleep until the next place that matters.
//!
//! A player says where the listener is but not when its sound will move, so an awaited place is
//! computed, and looked for again ever more rarely while the sound stands still.

use std::time::Duration;

use super::SpeechSeconds;
use super::speaker_state::SpeechNews;

const FIRST_STANDSTILL: Duration = Duration::from_millis(10);
const LONGEST_SLEEP: Duration = Duration::from_mins(1);

pub(super) struct Listening {
    rate: f64,
    is_started: bool,
    last_position: SpeechSeconds,
    standstill: Duration,
}

impl Listening {
    pub(super) fn new(rate: f64) -> Self {
        Self {
            rate,
            is_started: false,
            last_position: SpeechSeconds::default(),
            standstill: FIRST_STANDSTILL,
        }
    }

    /// After news of any kind the sound may be about to move again.
    pub(super) fn expect_movement(&mut self) {
        self.standstill = FIRST_STANDSTILL;
    }

    /// True once, when the sound has begun.
    pub(super) fn take_start(&mut self, position: SpeechSeconds) -> bool {
        let is_starting = !self.is_started && position > SpeechSeconds::default();
        self.is_started |= is_starting;
        is_starting
    }

    pub(super) fn is_started(&self) -> bool {
        self.is_started
    }

    /// How long until the listener gets to the next place that matters: the sound's start, then
    /// the next word, `until_word` away, or where more has to be asked for. None when only news
    /// can tell.
    pub(super) fn until_next(
        &mut self,
        position: SpeechSeconds,
        news: &SpeechNews,
        until_word: Option<Duration>,
    ) -> Option<Duration> {
        let mut sleep = self.until_place(position, news, until_word)?;
        let is_standing_still = position <= self.last_position;
        self.last_position = position;
        if is_standing_still {
            sleep = sleep.max(self.standstill);
            self.standstill = self.standstill.saturating_mul(2);
        } else {
            self.standstill = FIRST_STANDSTILL;
        }
        Some(sleep.min(LONGEST_SLEEP))
    }

    fn until_place(
        &self,
        position: SpeechSeconds,
        news: &SpeechNews,
        until_word: Option<Duration>,
    ) -> Option<Duration> {
        // The sound of a place that hasn't arrived is news when it comes.
        let is_in_reach = |place: SpeechSeconds| news.is_over || place < news.arrived_seconds;
        if !self.is_started {
            return is_in_reach(position).then_some(Duration::ZERO);
        }
        let until_word = until_word.filter(|until| is_in_reach(position.after(*until, self.rate)));
        let until_refill = news
            .refill_at
            .filter(|refill_at| *refill_at > position)
            .map(|refill_at| {
                refill_at
                    .listening_time_from(position, self.rate)
                    .unwrap_or(LONGEST_SLEEP)
            });
        until_word.into_iter().chain(until_refill).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::recording::ArrivedSpeech;
    use crate::speech::speech_queue::PlaybackEnd;

    fn arrived(arrived_seconds: f64) -> SpeechNews {
        SpeechNews {
            number: 0,
            arrived: ArrivedSpeech::default(),
            arrived_seconds: SpeechSeconds(arrived_seconds),
            is_over: false,
            refill_at: None,
            has_failed: false,
            is_paused: false,
            end: PlaybackEnd::NotYet,
        }
    }

    fn all_arrived(arrived_seconds: f64) -> SpeechNews {
        SpeechNews {
            is_over: true,
            ..arrived(arrived_seconds)
        }
    }

    fn started(rate: f64) -> Listening {
        let mut listening = Listening::new(rate);
        assert!(listening.take_start(SpeechSeconds(0.01)));
        listening
    }

    fn millis(count: u64) -> Duration {
        Duration::from_millis(count)
    }

    #[test]
    fn starts_once_when_the_sound_moves() {
        let mut listening = Listening::new(1.0);
        assert!(!listening.take_start(SpeechSeconds(0.0)) && !listening.is_started());
        assert!(listening.take_start(SpeechSeconds(0.1)) && listening.is_started());
        assert!(!listening.take_start(SpeechSeconds(0.2)));
    }

    #[test]
    fn waits_for_news_before_anything_arrived() {
        let mut listening = Listening::new(1.0);
        assert_eq!(
            listening.until_next(SpeechSeconds(0.0), &arrived(0.0), None),
            None
        );
        assert_eq!(
            listening.until_next(SpeechSeconds(0.0), &arrived(1.0), None),
            Some(millis(10))
        );
    }

    #[test]
    fn looks_ever_more_rarely_while_the_sound_stands_still() {
        let mut listening = Listening::new(1.0);
        let news = arrived(1.0);
        assert_eq!(
            listening.until_next(SpeechSeconds(0.0), &news, None),
            Some(millis(10))
        );
        assert_eq!(
            listening.until_next(SpeechSeconds(0.0), &news, None),
            Some(millis(20))
        );
        assert_eq!(
            listening.until_next(SpeechSeconds(0.0), &news, None),
            Some(millis(40))
        );
        listening.expect_movement();
        assert_eq!(
            listening.until_next(SpeechSeconds(0.0), &news, None),
            Some(millis(10))
        );
        for _ in 0..100 {
            listening.until_next(SpeechSeconds(0.0), &news, None);
        }
        assert_eq!(
            listening.until_next(SpeechSeconds(0.0), &news, None),
            Some(LONGEST_SLEEP)
        );
    }

    #[test]
    fn a_word_due_while_the_sound_stands_still_is_no_busy_wait() {
        let mut listening = started(1.0);
        let news = all_arrived(1.0);
        assert_eq!(
            listening.until_next(SpeechSeconds(0.5), &news, Some(millis(100))),
            Some(millis(100))
        );
        assert_eq!(
            listening.until_next(SpeechSeconds(0.5), &news, Some(millis(0))),
            Some(millis(10))
        );
        assert_eq!(
            listening.until_next(SpeechSeconds(0.5), &news, Some(millis(0))),
            Some(millis(20))
        );
        assert_eq!(
            listening.until_next(SpeechSeconds(0.6), &news, Some(millis(0))),
            Some(millis(0))
        );
    }

    #[test]
    fn a_word_that_has_not_arrived_is_news() {
        // At this rate 300 ms are 0.6 seconds of speech.
        let mut listening = started(2.0);
        let word = Some(millis(300));
        assert_eq!(
            listening.until_next(SpeechSeconds(0.5), &arrived(1.0), word),
            None
        );
        assert_eq!(
            listening.until_next(SpeechSeconds(0.5), &arrived(1.2), word),
            word
        );
        assert_eq!(
            listening.until_next(SpeechSeconds(0.6), &all_arrived(0.7), word),
            word
        );
    }

    #[test]
    fn wakes_where_more_has_to_be_asked_for() {
        let mut listening = started(2.0);
        let news = SpeechNews {
            refill_at: Some(SpeechSeconds(3.0)),
            ..arrived(43.0)
        };
        assert_eq!(
            listening.until_next(SpeechSeconds(1.0), &news, None),
            Some(millis(1000))
        );
        assert_eq!(
            listening.until_next(SpeechSeconds(1.5), &news, Some(millis(100))),
            Some(millis(100))
        );
        assert_eq!(
            listening.until_next(SpeechSeconds(2.0), &news, Some(millis(900))),
            Some(millis(500))
        );
        assert_eq!(
            listening.until_next(SpeechSeconds(3.0), &news, None),
            None,
            "asked for"
        );
    }
}
