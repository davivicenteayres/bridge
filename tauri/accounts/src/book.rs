use std::collections::{BTreeMap, BTreeSet};

use crate::groups::Account;
use crate::request::Identity;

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
}

#[derive(Default)]
struct Kept {
    account: Account,
    out: BTreeSet<Identity>,
    entries: Vec<u64>,
}

#[derive(Default)]
pub struct Book {
    accounts: BTreeMap<AccountId, Kept>,
    home: BTreeMap<Identity, AccountId>,
}

impl Book {
    pub fn enter(&mut self, into: AccountId, machine: Identity, now: u64) -> Result<(), Refused> {
        if let Some(home) = self.home.get(&machine) {
            if *home != into {
                return Err(Refused::InAnotherAccount);
            }
            if let Some(kept) = self.accounts.get_mut(&into) {
                kept.out.remove(&machine);
            }
            return Ok(());
        }
        let kept = self.accounts.entry(into).or_default();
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
        self.home.insert(machine, into);
        Ok(())
    }

    pub fn is_in(&self, machine: Identity) -> bool {
        let kept = self.kept_of(machine);
        kept.is_some_and(|kept| !kept.out.contains(&machine))
    }

    pub fn leave(&mut self, machine: Identity) {
        if let Some(kept) = self
            .home
            .get(&machine)
            .and_then(|home| self.accounts.get_mut(home))
        {
            kept.out.insert(machine);
        }
    }

    pub fn account_of(&self, machine: Identity) -> Option<&Account> {
        self.kept_of(machine).map(|kept| &kept.account)
    }

    pub fn change<T>(&mut self, by: Identity, act: impl FnOnce(&mut Account) -> T) -> Option<T> {
        if !self.is_in(by) {
            return None;
        }
        let home = *self.home.get(&by)?;
        let kept = self.accounts.get_mut(&home)?;
        let done = act(&mut kept.account);
        self.home
            .retain(|machine, at| *at != home || kept.account.has(*machine));
        kept.out.retain(|machine| kept.account.has(*machine));
        Some(done)
    }

    pub fn delete(&mut self, account: AccountId) {
        self.accounts.remove(&account);
        self.home.retain(|_, home| *home != account);
    }

    fn kept_of(&self, machine: Identity) -> Option<&Kept> {
        self.accounts.get(self.home.get(&machine)?)
    }
}
