use serde::{Deserialize, Serialize};

use crate::book::DELETED_AFTER;

const JUMP: u64 = 24 * 60 * 60;
const KEPT_EVERY: u64 = 60 * 60;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Clock {
    seen: u64,
    held_until: Option<u64>,
}

impl Clock {
    pub const fn new(now: u64) -> Self {
        Self {
            seen: now,
            held_until: None,
        }
    }

    pub fn at(self, now: u64) -> Self {
        let has_jumped = now.saturating_sub(self.seen) > JUMP;
        let last = now.saturating_add(DELETED_AFTER);
        let held_until = if has_jumped {
            Some(last)
        } else {
            self.held_until
                .map(|until| until.min(last))
                .filter(|until| *until > now)
        };
        Self {
            seen: now,
            held_until,
        }
    }

    pub const fn is_held(&self) -> bool {
        self.held_until.is_some()
    }

    pub fn is_worth_keeping_after(&self, kept: &Self) -> bool {
        self.held_until != kept.held_until || self.seen.abs_diff(kept.seen) >= KEPT_EVERY
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: u64 = 60 * 60;
    const DAY: u64 = 24 * HOUR;

    #[test]
    fn a_jump_holds_for_seven_days_of_steady_time() {
        let mut clock = Clock::new(0).at(DAY);
        assert!(!clock.is_held(), "a day off is no jump");
        clock = clock.at(400 * DAY);
        for hour in 1..7 * 24 {
            clock = clock.at(400 * DAY + hour * HOUR);
            assert!(clock.is_held(), "{hour}");
        }
        assert!(!clock.at(407 * DAY).is_held());
    }

    #[test]
    fn a_clock_put_right_still_waits_seven_days_and_no_more() {
        let wrong = Clock::new(0).at(400 * DAY);
        let mut right = wrong.at(2 * DAY);
        for day in 3..9 {
            right = right.at(day * DAY);
            assert!(right.is_held(), "{day}");
        }
        assert!(!right.at(9 * DAY).is_held());
    }
}
