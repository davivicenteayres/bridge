use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::book::Book;
use crate::request::Identity;

#[cfg(test)]
mod tests;

pub const LETTER_LIFE: Duration = Duration::from_hours(24);
pub const LONGEST_LETTER: usize = 2048;
pub const LONGEST_KEY: usize = 512;
const SWEEP_EVERY: Duration = Duration::from_mins(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    TooLong,
    NotInAnAccount,
    NoBridge,
}

#[derive(PartialEq, Eq)]
pub struct Letter {
    pub machine: Identity,
    pub key: Option<Vec<u8>>,
    pub letter: Option<Vec<u8>>,
    pub has_yours: bool,
}

struct Kept {
    bytes: Vec<u8>,
    since: Instant,
}

shows_only_its_name!(Letter, Kept);

#[derive(Default)]
pub struct Letters {
    keys: BTreeMap<Identity, Kept>,
    letters: BTreeMap<(Identity, Identity), Kept>,
    swept: Option<Instant>,
}

impl Letters {
    pub fn keep_key(
        &mut self,
        book: &Book,
        from: Identity,
        key: Vec<u8>,
        now: Instant,
    ) -> Result<(), Refused> {
        self.sweep(book, now);
        if key.len() > LONGEST_KEY {
            return Err(Refused::TooLong);
        }
        if !may_post(book, from) {
            return Err(Refused::NotInAnAccount);
        }
        let key = Kept {
            bytes: key,
            since: now,
        };
        self.keys.insert(from, key);
        Ok(())
    }

    pub fn put(
        &mut self,
        book: &Book,
        from: Identity,
        to: Identity,
        letter: Vec<u8>,
        now: Instant,
    ) -> Result<(), Refused> {
        self.sweep(book, now);
        if letter.len() > LONGEST_LETTER {
            return Err(Refused::TooLong);
        }
        if !have_a_bridge(book, from, to) {
            return Err(Refused::NoBridge);
        }
        let letter = Kept {
            bytes: letter,
            since: now,
        };
        self.letters.insert((from, to), letter);
        Ok(())
    }

    pub fn with(
        &mut self,
        book: &Book,
        to: Identity,
        now: Instant,
    ) -> Result<Vec<Letter>, Refused> {
        self.sweep(book, now);
        let account = book.account_of(to).filter(|_| book.is_in(to));
        let account = account.ok_or(Refused::NotInAnAccount)?;
        let others = account.machines();
        let others = others.filter(|it| have_a_bridge(book, *it, to));
        let fresh = |kept: &Kept| kept.is_fresh(now).then(|| kept.bytes.clone());
        let letters = others.map(|machine| Letter {
            machine,
            key: self.keys.get(&machine).and_then(fresh),
            letter: self.letters.get(&(machine, to)).and_then(fresh),
            has_yours: self.letters.contains_key(&(to, machine)),
        });
        Ok(letters.collect())
    }

    pub fn has_key_of(&self, machine: Identity) -> bool {
        self.keys.contains_key(&machine)
    }

    pub fn forget_the_cut(&mut self, book: &Book) {
        self.keys.retain(|from, _| may_post(book, *from));
        self.letters
            .retain(|(from, to), _| have_a_bridge(book, *from, *to));
    }

    fn sweep(&mut self, book: &Book, now: Instant) {
        let swept = *self.swept.get_or_insert(now);
        if now.saturating_duration_since(swept) < SWEEP_EVERY {
            return;
        }
        self.swept = Some(now);
        self.keys.retain(|_, kept| kept.is_fresh(now));
        self.letters.retain(|_, kept| kept.is_fresh(now));
        self.forget_the_cut(book);
    }
}

impl Kept {
    fn is_fresh(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) < LETTER_LIFE
    }
}

fn may_post(book: &Book, machine: Identity) -> bool {
    let account = book.account_of(machine).filter(|_| book.is_in(machine));
    account.is_some_and(|account| !account.is_forgotten(machine))
}

pub fn has_any_bridge(book: &Book, machine: Identity) -> bool {
    let account = book.account_of(machine);
    account.is_some_and(|account| {
        let mut others = account.machines();
        others.any(|other| have_a_bridge(book, machine, other))
    })
}

fn have_a_bridge(book: &Book, one: Identity, other: Identity) -> bool {
    let account = book.account_of(one);
    may_post(book, one)
        && may_post(book, other)
        && account.is_some_and(|account| account.has_bridge(one, other))
}
