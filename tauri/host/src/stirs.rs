use std::time::{Duration, SystemTime};

use iroh::{Endpoint, Watcher};
use tokio::sync::watch;
use tokio::time::{Instant, sleep_until};

const LOOKS_EVERY: Duration = Duration::from_secs(10);
const SLEPT: Duration = Duration::from_secs(20);
const APART: Duration = Duration::from_secs(10);

struct Clocks {
    steady: Instant,
    wall: SystemTime,
}

impl Clocks {
    fn now() -> Self {
        Self {
            steady: Instant::now(),
            wall: SystemTime::now(),
        }
    }

    fn slept_until(&self, now: &Self) -> bool {
        let ran = now.steady.duration_since(self.steady);
        let passed = now.wall.duration_since(self.wall).unwrap_or_default();
        passed > ran + SLEPT || ran > LOOKS_EVERY + SLEPT
    }
}

#[derive(Default)]
struct Owed {
    is_owed: bool,
    sent: Option<Instant>,
}

impl Owed {
    fn may_send(&self, now: Instant) -> Option<Instant> {
        self.is_owed
            .then(|| self.sent.map_or(now, |sent| sent + APART))
    }

    fn sends(&mut self, now: Instant) -> bool {
        let sends = self.may_send(now).is_some_and(|may| now >= may);
        if sends {
            (self.is_owed, self.sent) = (false, Some(now));
        }
        sends
    }
}

pub fn stir(stirred: &watch::Sender<u64>) {
    stirred.send_modify(|times| *times = times.wrapping_add(1));
}

pub async fn keep(endpoint: Endpoint, stirred: watch::Sender<u64>) {
    let mut address = endpoint.watch_addr();
    let _ = address.get();
    let (mut before, mut owed) = (Clocks::now(), Owed::default());
    loop {
        let looks = Instant::now() + LOOKS_EVERY;
        let wakes = owed
            .may_send(Instant::now())
            .map_or(looks, |may| may.min(looks));
        tokio::select! {
            changed = address.updated() => match changed {
                Ok(_) => owed.is_owed = true,
                Err(_) => return,
            },
            () = sleep_until(wakes) => {}
        }
        let now = Clocks::now();
        owed.is_owed |= before.slept_until(&now);
        before = now;
        if owed.sends(Instant::now()) {
            stir(&stirred);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_computer_that_slept_has_clocks_that_disagree() {
        let before = Clocks::now();
        let after = |ran: u64, passed: u64| Clocks {
            steady: before.steady + Duration::from_secs(ran),
            wall: before.wall + Duration::from_secs(passed),
        };
        assert!(!before.slept_until(&after(10, 10)));
        assert!(!before.slept_until(&after(10, 25)), "a clock set right");
        assert!(before.slept_until(&after(10, 3600)), "a Mac stops one");
        assert!(before.slept_until(&after(3600, 3600)), "Windows stops none");
        let back = Clocks {
            steady: before.steady + Duration::from_secs(10),
            wall: before.wall - Duration::from_secs(3600),
        };
        assert!(!before.slept_until(&back));
    }

    #[test]
    fn the_first_change_is_told_at_once_and_a_burst_only_once_more_at_its_end() {
        let (mut owed, start) = (Owed::default(), Instant::now());
        let mut told = Vec::new();
        for second in 0..30 {
            owed.is_owed |= second < 9;
            if owed.sends(start + Duration::from_secs(second)) {
                told.push(second);
            }
        }
        assert_eq!(told, [0, 10]);
    }
}
