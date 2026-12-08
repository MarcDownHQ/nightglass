use std::collections::VecDeque;

const SAMPLES: usize = 8;

/// The host's clock seen from a follower, from ping round trips: the offset of the quickest of the
/// last few, whose answer was least delayed one way or the other.
#[derive(Debug, Default)]
pub struct ClockSync {
    samples: VecDeque<(i64, i64)>,
}

impl ClockSync {
    /// A pong: `sent` and `received` on the follower's clock, `host` on the host's.
    pub fn record(&mut self, sent: i64, host: i64, received: i64) {
        let (Some(rtt), Some(middle)) = (received.checked_sub(sent), sent.checked_add(received).map(|sum| sum / 2)) else { return };
        let Some(offset) = host.checked_sub(middle) else { return };
        if rtt < 0 {
            return;
        }
        if self.samples.len() == SAMPLES {
            self.samples.pop_front();
        }
        self.samples.push_back((rtt, offset));
    }

    /// What to add to the follower's clock to read the host's.
    #[must_use]
    pub fn offset(&self) -> Option<i64> {
        self.samples.iter().min_by_key(|(rtt, _)| *rtt).map(|(_, offset)| *offset)
    }

    #[must_use]
    pub fn host_now(&self, local_now: i64) -> Option<i64> {
        local_now.checked_add(self.offset()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quickest_round_trip_sets_the_offset() {
        let mut clock = ClockSync::default();
        assert_eq!(clock.host_now(0), None);
        clock.record(1_000, 50_400, 1_200);
        assert_eq!(clock.offset(), Some(49_300));
        clock.record(2_000, 51_020, 2_040);
        assert_eq!(clock.offset(), Some(49_000));
        clock.record(3_000, 52_900, 3_600);
        assert_eq!(clock.host_now(10_000), Some(59_000));
    }

    #[test]
    fn old_samples_age_out() {
        let mut clock = ClockSync::default();
        clock.record(0, 100, 10);
        for i in 1..=SAMPLES as i64 {
            clock.record(i * 1_000, i * 1_000 + 700, i * 1_000 + 100);
        }
        assert_eq!(clock.offset(), Some(650));
    }

    #[test]
    fn an_answer_out_of_range_is_ignored() {
        let mut clock = ClockSync::default();
        clock.record(i64::MIN, 0, i64::MAX);
        clock.record(i64::MAX, 0, i64::MAX);
        clock.record(0, i64::MIN, 10);
        assert_eq!(clock.offset(), None);
        clock.record(0, i64::MAX, 10);
        assert_eq!(clock.host_now(10), None);
    }

    #[test]
    fn an_answer_before_its_question_is_ignored() {
        let mut clock = ClockSync::default();
        clock.record(500, 1_000, 400);
        assert_eq!(clock.offset(), None);
    }
}
