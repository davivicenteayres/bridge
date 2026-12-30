use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;

use aws_lc_rs::hmac::{self, HMAC_SHA256, Key};
use serde::{Deserialize, Serialize};

use crate::groups::Account;
use crate::login::{Account as Login, Provider};
use crate::request::Identity;
use crate::shelf::{Found, Shelf, pairs};

#[cfg(test)]
pub mod tests;

pub const MOST_MACHINES: usize = 50;
pub const MOST_FORGOTTEN: usize = 500;
pub const ENTRIES_A_DAY: usize = 10;
pub const CHANGES_A_MINUTE: usize = 30;
const MARK_TEXT: &[u8] = b"kiwibridge-accounts-v1 key mark";
const DAY_SECONDS: u64 = 24 * 60 * 60;

pub type AccountId = [u8; 32];

pub struct AccountKey(Key);

impl AccountKey {
    pub fn new(secret: &[u8; 32]) -> Self {
        Self(Key::new(HMAC_SHA256, secret))
    }

    pub fn id_of(&self, login: &Login) -> AccountId {
        let provider = match login.provider {
            Provider::GitHub => "github",
            Provider::Google => "google",
        };
        let text = format!("account\n{provider}\n{}", login.number);
        let mut id = [0; 32];
        id.copy_from_slice(hmac::sign(&self.0, text.as_bytes()).as_ref());
        id
    }

    fn mark(&self) -> Vec<u8> {
        hmac::sign(&self.0, MARK_TEXT).as_ref().to_vec()
    }

    fn made(&self, mark: &[u8]) -> bool {
        hmac::verify(&self.0, MARK_TEXT, mark).is_ok()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Browser,
    Code,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum System {
    Mac,
    Windows,
    Linux,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct About {
    pub since: u64,
    pub system: System,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Controls,
    Receives,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    OnlyReceives,
    InAnotherAccount,
    TooManyMachines,
    TooManyToday,
    TooManyNow,
    NotThere,
    Unreadable,
    Disk,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Kept {
    account: Account,
    out: BTreeSet<Identity>,
    by_code: BTreeSet<Identity>,
    #[serde(with = "pairs")]
    about: BTreeMap<Identity, About>,
    entries: Vec<u64>,
}

pub struct Book {
    shelf: Shelf,
    key: AccountKey,
    unsure: BTreeSet<AccountId>,
    minute: u64,
    changes: BTreeMap<Identity, usize>,
    unreadable: BTreeSet<AccountId>,
    accounts: BTreeMap<AccountId, Kept>,
    home: BTreeMap<Identity, AccountId>,
}

impl Kept {
    fn is_complete(&self) -> bool {
        self.account.machines().eq(self.about.keys().copied())
    }
}

impl Book {
    pub fn open(folder: &Path, key: AccountKey) -> io::Result<Self> {
        let shelf = Shelf::open(folder)?;
        let ids = shelf.all()?;
        match shelf.mark()? {
            Some(mark) if key.made(&mark) => {}
            None if ids.is_empty() => shelf.leave_mark(&key.mark())?,
            _ => return Err(io::Error::other("not the key of these accounts")),
        }
        let mut book = Self {
            shelf,
            key,
            unsure: BTreeSet::new(),
            minute: 0,
            changes: BTreeMap::new(),
            unreadable: BTreeSet::new(),
            accounts: BTreeMap::new(),
            home: BTreeMap::new(),
        };
        let mut homes: BTreeMap<Identity, Vec<AccountId>> = BTreeMap::new();
        let mut read = Vec::new();
        for id in ids {
            if let Found::This(kept) = book.shelf.read::<Kept>(id)
                && kept.is_complete()
            {
                for machine in kept.account.machines() {
                    homes.entry(machine).or_default().push(id);
                }
                read.push((id, kept));
            } else {
                book.unreadable.insert(id);
            }
        }
        let shared = homes.into_values().filter(|ids| ids.len() > 1);
        book.unreadable.extend(shared.flatten());
        for (id, kept) in read {
            if !book.unreadable.contains(&id) {
                book.put(id, kept);
            }
        }
        Ok(book)
    }

    pub fn id_of(&self, login: &Login) -> AccountId {
        self.key.id_of(login)
    }

    pub fn unreadable(&self) -> usize {
        self.unreadable.len()
    }

    pub fn enter(
        &mut self,
        into: AccountId,
        machine: Identity,
        way: Way,
        system: System,
        now: u64,
    ) -> Result<(), Refused> {
        self.settle()?;
        if self.unreadable.contains(&into) {
            return Err(Refused::Unreadable);
        }
        if self.home.get(&machine).is_some_and(|home| *home != into) {
            return Err(Refused::InAnotherAccount);
        }
        let mut kept = self.accounts.get(&into).cloned().unwrap_or_default();
        if kept.account.has(machine) {
            let was_out = kept.out.remove(&machine);
            let was_by_code = way == Way::Browser && kept.by_code.remove(&machine);
            if !was_out && !was_by_code {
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
        kept.about.insert(machine, About { since: now, system });
        if way == Way::Code {
            kept.by_code.insert(machine);
        }
        self.write(into, kept)
    }

    pub fn is_in(&self, machine: Identity) -> bool {
        let kept = self.kept_of(machine);
        kept.is_some_and(|(home, kept)| {
            !self.unsure.contains(&home) && !kept.out.contains(&machine)
        })
    }

    pub fn leave(&mut self, machine: Identity, now: u64) -> Result<(), Refused> {
        self.settle()?;
        let (home, kept) = self.kept_of(machine).ok_or(Refused::NotThere)?;
        let mut kept = kept.clone();
        kept.out.insert(machine);
        self.write_if_new(machine, home, kept, now)
    }

    pub fn entered_by_code(&self, machine: Identity) -> bool {
        let kept = self.kept_of(machine);
        kept.is_some_and(|(_, kept)| kept.by_code.contains(&machine))
    }

    pub fn home_of(&self, machine: Identity) -> Option<AccountId> {
        self.home.get(&machine).copied()
    }

    pub fn about(&self, machine: Identity) -> Option<About> {
        self.kept_of(machine)?.1.about.get(&machine).copied()
    }

    pub fn may_join_as(&self, machine: Identity, role: Role) -> Result<(), Refused> {
        let account = self.account_of(machine).filter(|_| self.is_in(machine));
        if !account.is_some_and(|account| account.may_join(machine)) {
            return Err(Refused::NotThere);
        }
        if role == Role::Controls && self.entered_by_code(machine) {
            return Err(Refused::OnlyReceives);
        }
        Ok(())
    }

    pub fn account_of(&self, machine: Identity) -> Option<&Account> {
        self.kept_of(machine).map(|(_, kept)| &kept.account)
    }

    pub fn change<T, E>(
        &mut self,
        by: Identity,
        now: u64,
        act: impl FnOnce(&mut Account) -> Result<T, E>,
    ) -> Result<Result<T, E>, Refused> {
        self.settle()?;
        if !self.is_in(by) {
            return Err(Refused::NotThere);
        }
        let (home, kept) = self.kept_of(by).ok_or(Refused::NotThere)?;
        let mut kept = kept.clone();
        let done = act(&mut kept.account);
        if done.is_ok() {
            kept.out.retain(|machine| kept.account.has(*machine));
            kept.by_code.retain(|machine| kept.account.has(*machine));
            kept.about.retain(|machine, _| kept.account.has(*machine));
            self.write_if_new(by, home, kept, now)?;
        }
        Ok(done)
    }

    pub fn delete(&mut self, account: AccountId) -> Result<(), Refused> {
        self.settle()?;
        if self.shelf.remove(account).is_err() {
            self.unsure.insert(account);
            self.settle()?;
            let is_there =
                self.accounts.contains_key(&account) || self.unreadable.contains(&account);
            return if is_there { Err(Refused::Disk) } else { Ok(()) };
        }
        self.take_away(account);
        Ok(())
    }

    fn write_if_new(
        &mut self,
        by: Identity,
        id: AccountId,
        kept: Kept,
        now: u64,
    ) -> Result<(), Refused> {
        if self.accounts.get(&id) == Some(&kept) {
            return Ok(());
        }
        if self.minute != now / 60 {
            self.minute = now / 60;
            self.changes.clear();
        }
        let changes = self.changes.entry(by).or_default();
        if *changes >= CHANGES_A_MINUTE {
            return Err(Refused::TooManyNow);
        }
        *changes += 1;
        self.write(id, kept)
    }

    fn write(&mut self, id: AccountId, kept: Kept) -> Result<(), Refused> {
        if self.shelf.write(id, &kept).is_err() {
            self.unsure.insert(id);
            self.settle()?;
            return Err(Refused::Disk);
        }
        self.put(id, kept);
        Ok(())
    }

    fn settle(&mut self) -> Result<(), Refused> {
        if self.unsure.is_empty() {
            return Ok(());
        }
        self.shelf.sync().map_err(|_| Refused::Disk)?;
        for id in std::mem::take(&mut self.unsure) {
            self.take_away(id);
            match self.shelf.read::<Kept>(id) {
                Found::This(kept) if kept.is_complete() => self.put(id, kept),
                Found::Nothing => {}
                Found::This(_) | Found::Unreadable => {
                    self.unreadable.insert(id);
                }
            }
        }
        Ok(())
    }

    fn take_away(&mut self, id: AccountId) {
        self.unreadable.remove(&id);
        self.accounts.remove(&id);
        self.home.retain(|_, home| *home != id);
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
