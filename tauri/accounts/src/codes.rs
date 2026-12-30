use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

use crate::login::Provider;
use crate::request::{Identity, Site};

#[cfg(test)]
mod tests;

pub const LONGEST_LIFE: Duration = Duration::from_mins(15);
const SHORTEST_WAIT: Duration = Duration::from_secs(5);
const SLOWER_BY: Duration = Duration::from_secs(5);
const ANSWER_LIFE: Duration = Duration::from_secs(10);
const MOST_LATELY: usize = 10_000;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place(u64);

struct Waiting {
    place: Place,
    since: Instant,
    given: Option<Given>,
}

struct Given {
    opened: Opened,
    next: Instant,
}

#[derive(Default)]
pub struct Codes {
    waiting: BTreeMap<Identity, Waiting>,
    lately: VecDeque<(Instant, Site)>,
    last: u64,
}

impl Codes {
    pub fn open(&mut self, from: Identity, site: Site, now: Instant) -> Result<Place, Refused> {
        self.waiting.retain(|_, it| !it.is_over(now));
        let is_old = |at: Instant| now.saturating_duration_since(at) >= LONGEST_LIFE;
        while self.lately.front().is_some_and(|(at, _)| is_old(*at)) {
            self.lately.pop_front();
        }
        let here = self.lately.iter().filter(|(_, it)| *it == site).count();
        if self.lately.len() >= MOST_LATELY || here >= MOST_BY_SITE {
            return Err(Refused::Busy);
        }
        self.lately.push_back((now, site));
        self.last += 1;
        let place = Place(self.last);
        let waiting = Waiting {
            place,
            since: now,
            given: None,
        };
        self.waiting.insert(from, waiting);
        Ok(place)
    }

    pub fn keep(
        &mut self,
        from: Identity,
        place: Place,
        mut opened: Opened,
        now: Instant,
    ) -> Result<(Duration, Duration), Refused> {
        let waiting = self.at(from, place, now)?;
        opened.life = opened.life.min(LONGEST_LIFE);
        opened.wait = opened.wait.clamp(SHORTEST_WAIT, LONGEST_LIFE);
        let (life, wait) = (opened.life, opened.wait);
        let next = now + wait;
        waiting.given = Some(Given { opened, next });
        Ok((life, wait))
    }

    pub fn ask(&mut self, from: Identity, now: Instant) -> Result<(Place, Opened), Refused> {
        let place = self.waiting.get(&from).ok_or(Refused::Unknown)?.place;
        let waiting = self.at(from, place, now)?;
        let given = waiting.given.as_mut().ok_or(Refused::TooSoon)?;
        if now < given.next {
            return Err(Refused::TooSoon);
        }
        given.next = now + given.opened.wait;
        Ok((place, given.opened.clone()))
    }

    pub fn slow_down(&mut self, from: Identity, place: Place, now: Instant) {
        let waiting = self.at(from, place, now).ok();
        if let Some(given) = waiting.and_then(|it| it.given.as_mut()) {
            given.opened.wait = (given.opened.wait + SLOWER_BY).min(LONGEST_LIFE);
            given.next = now + given.opened.wait;
        }
    }

    pub fn finish(&mut self, from: Identity, place: Place, now: Instant) -> Result<(), Refused> {
        self.at(from, place, now)?;
        self.waiting.remove(&from);
        Ok(())
    }

    pub fn give_up(&mut self, from: Identity) {
        self.waiting.remove(&from);
    }

    fn at(&mut self, from: Identity, place: Place, now: Instant) -> Result<&mut Waiting, Refused> {
        let is_over = match self.waiting.get(&from) {
            Some(waiting) if waiting.place == place => waiting.is_over(now),
            _ => return Err(Refused::Unknown),
        };
        if is_over {
            self.waiting.remove(&from);
            return Err(Refused::Expired);
        }
        self.waiting.get_mut(&from).ok_or(Refused::Unknown)
    }
}

impl Waiting {
    fn is_over(&self, now: Instant) -> bool {
        let life = self.given.as_ref().map_or(ANSWER_LIFE, |it| it.opened.life);
        now.saturating_duration_since(self.since) >= life
    }
}
