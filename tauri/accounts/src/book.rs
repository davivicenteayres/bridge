use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::groups::Account;
use crate::request::Identity;
use crate::shelf::Shelf;

#[cfg(test)]
mod tests;

pub const MOST_MACHINES: usize = 50;
pub const MOST_FORGOTTEN: usize = 500;
pub const ENTRIES_A_DAY: usize = 10;
const DAY_SECONDS: u64 = 24 * 60 * 60;

pub type AccountId = [u8; 32];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    InAnotherAccount,
    TooManyMachines,
    TooManyToday,
    NotThere,
    Unreadable,
    Disk,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Kept {
    account: Account,
    out: BTreeSet<Identity>,
    entries: Vec<u64>,
}

pub struct Book {
    shelf: Shelf,
    unreadable: BTreeSet<AccountId>,
    accounts: BTreeMap<AccountId, Kept>,
    home: BTreeMap<Identity, AccountId>,
}

impl Book {
    pub fn open(folder: &Path) -> io::Result<Self> {
        let shelf = Shelf::open(folder)?;
        let mut book = Self {
            shelf,
            unreadable: BTreeSet::new(),
            accounts: BTreeMap::new(),
            home: BTreeMap::new(),
        };
        for id in book.shelf.all()? {
            match book.shelf.read::<Kept>(id) {
                Some(kept) => book.put(id, kept),
                None => {
                    book.unreadable.insert(id);
                }
            }
        }
        Ok(book)
    }

    pub fn unreadable(&self) -> usize {
        self.unreadable.len()
    }

    pub fn enter(&mut self, into: AccountId, machine: Identity, now: u64) -> Result<(), Refused> {
        if self.unreadable.contains(&into) {
            return Err(Refused::Unreadable);
        }
        if self.home.get(&machine).is_some_and(|home| *home != into) {
            return Err(Refused::InAnotherAccount);
        }
        let mut kept = self.accounts.get(&into).cloned().unwrap_or_default();
        if kept.account.has(machine) {
            if !kept.out.remove(&machine) {
                return Ok(());
            }
            return self.write(into, kept);
        }
        kept.entries
            .retain(|at| now.saturating_sub(*at) < DAY_SECONDS);
        let (standing, forgotten) = kept.account.count();
        if standing >= MOST_MACHINES || forgotten >= MOST_FORGOTTEN {
            return Err(Refused::TooManyMachines);
        }
        if kept.entries.len() >= ENTRIES_A_DAY {
            return Err(Refused::TooManyToday);
        }
        kept.entries.push(now);
        kept.account.enter(machine);
        self.write(into, kept)
    }

    pub fn is_in(&self, machine: Identity) -> bool {
        let kept = self.kept_of(machine);
        kept.is_some_and(|(_, kept)| !kept.out.contains(&machine))
    }

    pub fn leave(&mut self, machine: Identity) -> Result<(), Refused> {
        let (home, kept) = self.kept_of(machine).ok_or(Refused::NotThere)?;
        let mut kept = kept.clone();
        kept.out.insert(machine);
        self.write(home, kept)
    }

    pub fn account_of(&self, machine: Identity) -> Option<&Account> {
        self.kept_of(machine).map(|(_, kept)| &kept.account)
    }

    pub fn change<T, E>(
        &mut self,
        by: Identity,
        act: impl FnOnce(&mut Account) -> Result<T, E>,
    ) -> Result<Result<T, E>, Refused> {
        if !self.is_in(by) {
            return Err(Refused::NotThere);
        }
        let (home, kept) = self.kept_of(by).ok_or(Refused::NotThere)?;
        let mut kept = kept.clone();
        let done = act(&mut kept.account);
        if done.is_ok() {
            kept.out.retain(|machine| kept.account.has(*machine));
            self.write(home, kept)?;
        }
        Ok(done)
    }

    pub fn delete(&mut self, account: AccountId) -> Result<(), Refused> {
        self.shelf.remove(account).map_err(|_| Refused::Disk)?;
        self.unreadable.remove(&account);
        self.accounts.remove(&account);
        self.home.retain(|_, home| *home != account);
        Ok(())
    }

    fn write(&mut self, id: AccountId, kept: Kept) -> Result<(), Refused> {
        self.shelf.write(id, &kept).map_err(|_| Refused::Disk)?;
        self.put(id, kept);
        Ok(())
    }

    fn put(&mut self, id: AccountId, kept: Kept) {
        self.home.retain(|_, home| *home != id);
        for machine in kept.account.machines() {
            self.home.insert(machine, id);
        }
        self.accounts.insert(id, kept);
    }

    fn kept_of(&self, machine: Identity) -> Option<(AccountId, &Kept)> {
        let home = *self.home.get(&machine)?;
        Some((home, self.accounts.get(&home)?))
    }
}
