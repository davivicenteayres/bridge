use std::collections::BTreeMap;
use std::fmt;
use std::time::{Duration, Instant};

use aws_lc_rs::constant_time::verify_slices_are_equal;
use aws_lc_rs::digest::{SHA256, digest};

use crate::request::{Identity, Site};

#[cfg(test)]
mod tests;

pub const LOGIN_LIFE: Duration = Duration::from_mins(5);
pub const PASS_LIFE: Duration = Duration::from_mins(1);
const MOST_OPEN: usize = 10_000;
const MOST_BY_SITE: usize = 100;

pub type Secret = [u8; 32];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Provider {
    GitHub,
    Google,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Account {
    pub provider: Provider,
    pub number: String,
}

macro_rules! shows_only_its_name {
    ($($name:ident),+) => {$(
        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(stringify!($name))
            }
        }
    )+};
}

shows_only_its_name!(Account, Leaving, Returned, Home);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Busy,
    NoRandom,
    BadPort,
    Unknown,
    Expired,
    AnotherBrowser,
    NotTheOneThatAsked,
}

#[derive(Clone, Copy, Debug)]
pub struct Wish {
    pub from: Identity,
    pub provider: Provider,
    pub secret_hash: Secret,
    pub port: u16,
    pub site: Site,
}

pub struct Leaving {
    pub provider: Provider,
    pub state: Secret,
    pub cookie: Secret,
    pub verifier: Secret,
}

pub struct Returned {
    wish: Wish,
    since: Instant,
    pub verifier: Secret,
}

impl Returned {
    pub const fn provider(&self) -> Provider {
        self.wish.provider
    }
}

#[derive(PartialEq, Eq)]
pub struct Home {
    pub port: u16,
    pub pass: Secret,
}

struct Asked {
    wish: Wish,
    since: Instant,
}

struct Away {
    wish: Wish,
    since: Instant,
    cookie_hash: Secret,
    verifier: Secret,
}

struct Known {
    wish: Wish,
    since: Instant,
    account: Account,
}

#[derive(Default)]
pub struct Logins {
    asked: BTreeMap<Secret, Asked>,
    away: BTreeMap<Secret, Away>,
    known: BTreeMap<Secret, Known>,
}

impl Logins {
    pub fn ask(&mut self, wish: Wish, now: Instant) -> Result<Secret, Refused> {
        if wish.port < 1024 {
            return Err(Refused::BadPort);
        }
        self.drop_the_old(now);
        self.give_up(wish.from);
        if self.asked.len() + self.away.len() + self.known.len() >= MOST_OPEN {
            return Err(Refused::Busy);
        }
        let asked = self.asked.values().map(|it| it.wish.site);
        let away = self.away.values().map(|it| it.wish.site);
        let known = self.known.values().map(|it| it.wish.site);
        let open = asked.chain(away).chain(known);
        if open.filter(|site| *site == wish.site).count() >= MOST_BY_SITE {
            return Err(Refused::Busy);
        }
        let ticket = random()?;
        self.asked.insert(hash(&ticket), Asked { wish, since: now });
        Ok(ticket)
    }

    pub fn leave(&mut self, ticket: &Secret, now: Instant) -> Result<Leaving, Refused> {
        let Asked { wish, since } = self.asked.remove(&hash(ticket)).ok_or(Refused::Unknown)?;
        is_alive(since, LOGIN_LIFE, now)?;
        let (state, cookie, verifier) = (random()?, random()?, random()?);
        let away = Away {
            wish,
            since,
            cookie_hash: hash(&cookie),
            verifier,
        };
        self.away.insert(hash(&state), away);
        Ok(Leaving {
            provider: wish.provider,
            state,
            cookie,
            verifier,
        })
    }

    pub fn come_back(
        &mut self,
        state: &Secret,
        cookie: Option<&Secret>,
        now: Instant,
    ) -> Result<Returned, Refused> {
        let away = self.away.remove(&hash(state)).ok_or(Refused::Unknown)?;
        is_alive(away.since, LOGIN_LIFE, now)?;
        let is_same = cookie.is_some_and(|cookie| same(&hash(cookie), &away.cookie_hash));
        if !is_same {
            return Err(Refused::AnotherBrowser);
        }
        Ok(Returned {
            wish: away.wish,
            since: away.since,
            verifier: away.verifier,
        })
    }

    pub fn send_home(
        &mut self,
        returned: &Returned,
        number: String,
        now: Instant,
    ) -> Result<Home, Refused> {
        is_alive(returned.since, LOGIN_LIFE, now)?;
        let (wish, pass) = (returned.wish, random()?);
        let account = Account {
            provider: wish.provider,
            number,
        };
        let known = Known {
            wish,
            since: now,
            account,
        };
        self.known.insert(hash(&pass), known);
        Ok(Home {
            port: wish.port,
            pass,
        })
    }

    pub fn finish(
        &mut self,
        from: Identity,
        pass: &Secret,
        secret: &Secret,
        now: Instant,
    ) -> Result<Account, Refused> {
        let known = self.known.remove(&hash(pass)).ok_or(Refused::Unknown)?;
        is_alive(known.since, PASS_LIFE, now)?;
        let asked = &known.wish;
        if asked.from != from || !same(&hash(secret), &asked.secret_hash) {
            return Err(Refused::NotTheOneThatAsked);
        }
        Ok(known.account)
    }

    pub fn give_up(&mut self, from: Identity) {
        self.asked.retain(|_, it| it.wish.from != from);
        self.away.retain(|_, it| it.wish.from != from);
        self.known.retain(|_, it| it.wish.from != from);
    }

    fn drop_the_old(&mut self, now: Instant) {
        let lives = |since, life| is_alive(since, life, now).is_ok();
        self.asked.retain(|_, it| lives(it.since, LOGIN_LIFE));
        self.away.retain(|_, it| lives(it.since, LOGIN_LIFE));
        self.known.retain(|_, it| lives(it.since, PASS_LIFE));
    }
}

pub fn hash(bytes: &[u8]) -> Secret {
    let mut hash = [0; 32];
    hash.copy_from_slice(digest(&SHA256, bytes).as_ref());
    hash
}

fn random() -> Result<Secret, Refused> {
    let mut bytes = [0; 32];
    aws_lc_rs::rand::fill(&mut bytes).map_err(|_| Refused::NoRandom)?;
    Ok(bytes)
}

fn same(one: &Secret, other: &Secret) -> bool {
    verify_slices_are_equal(one, other).is_ok()
}

fn is_alive(since: Instant, life: Duration, now: Instant) -> Result<(), Refused> {
    let age = now.saturating_duration_since(since);
    (age < life).then_some(()).ok_or(Refused::Expired)
}
