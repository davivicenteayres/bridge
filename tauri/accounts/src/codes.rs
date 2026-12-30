use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::login::Provider;
use crate::request::{Identity, Site};

#[cfg(test)]
mod tests;

pub const LONGEST_LIFE: Duration = Duration::from_mins(15);
const SHORTEST_WAIT: Duration = Duration::from_secs(5);
const SLOWER_BY: Duration = Duration::from_secs(5);
const MOST_OPEN: usize = 10_000;
const MOST_BY_SITE: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Busy,
    Unknown,
    Expired,
    TooSoon,
}

#[derive(Clone)]
pub struct Opened {
    pub provider: Provider,
    pub device_code: String,
    pub life: Duration,
    pub wait: Duration,
}

shows_only_its_name!(Opened);

struct Waiting {
    opened: Opened,
    site: Site,
    since: Instant,
    next: Instant,
}

#[derive(Default)]
pub struct Codes(BTreeMap<Identity, Waiting>);

impl Codes {
    pub fn has_room(&mut self, site: Site, now: Instant) -> Result<(), Refused> {
        self.0.retain(|_, it| !it.is_over(now));
        let here = self.0.values().filter(|it| it.site == site).count();
        let is_full = self.0.len() >= MOST_OPEN || here >= MOST_BY_SITE;
        if is_full { Err(Refused::Busy) } else { Ok(()) }
    }

    pub fn keep(
        &mut self,
        from: Identity,
        site: Site,
        mut opened: Opened,
        now: Instant,
    ) -> Result<(), Refused> {
        self.0.remove(&from);
        self.has_room(site, now)?;
        opened.life = opened.life.min(LONGEST_LIFE);
        opened.wait = opened.wait.max(SHORTEST_WAIT);
        let next = now + opened.wait;
        let waiting = Waiting {
            opened,
            site,
            since: now,
            next,
        };
        self.0.insert(from, waiting);
        Ok(())
    }

    pub fn ask(&mut self, from: Identity, now: Instant) -> Result<Opened, Refused> {
        let waiting = self.0.get_mut(&from).ok_or(Refused::Unknown)?;
        if waiting.is_over(now) {
            self.0.remove(&from);
            return Err(Refused::Expired);
        }
        if now < waiting.next {
            return Err(Refused::TooSoon);
        }
        waiting.next = now + waiting.opened.wait;
        Ok(waiting.opened.clone())
    }

    pub fn slow_down(&mut self, from: Identity, now: Instant) {
        if let Some(waiting) = self.0.get_mut(&from) {
            waiting.opened.wait += SLOWER_BY;
            waiting.next = now + waiting.opened.wait;
        }
    }

    pub fn finish(&mut self, from: Identity, opened: &Opened) -> Result<(), Refused> {
        let is_the_same = self
            .0
            .get(&from)
            .is_some_and(|it| it.opened.device_code == opened.device_code);
        if !is_the_same {
            return Err(Refused::Unknown);
        }
        self.0.remove(&from);
        Ok(())
    }

    pub fn give_up(&mut self, from: Identity) {
        self.0.remove(&from);
    }
}

impl Waiting {
    fn is_over(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) >= self.opened.life
    }
}
