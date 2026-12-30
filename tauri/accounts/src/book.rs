use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;
use std::time::Instant;

use aws_lc_rs::hmac::{self, HMAC_SHA256, Key};
use serde::{Deserialize, Serialize};

use crate::clock::Clock;
use crate::groups::{Account, Deletion};
use crate::guests::{Guests, List, Undo};
use crate::login::{Account as Login, Provider};
use crate::request::Identity;
use crate::shelf::{Found, Shelf, encoded, table, words};
use crate::usage::{Caps, Month, Usage, ends_at};

#[cfg(test)]
pub mod tests;

pub const MOST_MACHINES: usize = 50;
pub const MOST_FORGOTTEN: usize = 500;
pub const ENTRIES_A_DAY: usize = 10;
pub const CHANGES_A_MINUTE: usize = 30;
pub const DELETED_AFTER: u64 = 7 * DAY_SECONDS;
pub const ENDED_FOR: u64 = 30 * DAY_SECONDS;
pub const LONGEST_NOTICE: usize = 1024;
pub const MOST_NOTICES: usize = 5;
const MARK_TEXT: &[u8] = b"kiwibridge-accounts-v1 key mark";
const ADMIN_TEXT: &[u8] = b"kiwibridge-accounts-v1 who runs the server";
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

    pub fn admin(&self) -> [u8; 32] {
        let mut admin = [0; 32];
        admin.copy_from_slice(hmac::sign(&self.0, ADMIN_TEXT).as_ref());
        admin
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
    Ended,
    Left,
    AnotherAccount,
    MayNotCancel,
    TooLong,
    TooManyNotices,
    NotOpenYet,
    Unreadable,
    Disk,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Kept {
    account: Account,
    #[serde(with = "words")]
    out: BTreeSet<Identity>,
    #[serde(with = "words")]
    by_code: BTreeSet<Identity>,
    #[serde(with = "table")]
    about: BTreeMap<Identity, About>,
    entries: Vec<u64>,
    deletion: Option<Waiting>,
    #[serde(with = "table")]
    notices: BTreeMap<(Identity, Identity), Notice>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Waiting {
    pub at: u64,
    pub asked_by: u64,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Notice {
    #[serde(with = "encoded")]
    text: Vec<u8>,
    delivered: bool,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
struct Ended(#[serde(with = "table")] BTreeMap<Identity, u64>);

pub struct Book {
    shelf: Shelf,
    key: AccountKey,
    unsure: BTreeSet<AccountId>,
    clock: Option<Clock>,
    kept_clock: Clock,
    minute: u64,
    changes: BTreeMap<Identity, usize>,
    to_delete: BTreeSet<(u64, AccountId)>,
    unreadable: BTreeSet<AccountId>,
    accounts: BTreeMap<AccountId, Kept>,
    home: BTreeMap<Identity, AccountId>,
    guests: Guests,
    ended: Ended,
    usage: Usage,
    caps: Caps,
}

pub struct Passed {
    pub slow: BTreeSet<Identity>,
    pub warns: Option<u64>,
}

impl Kept {
    fn is_complete(&self) -> bool {
        self.account.machines().eq(self.about.keys().copied())
    }

    fn asker(&self) -> Option<Identity> {
        self.account.with_number(self.deletion?.asked_by).ok()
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
        let clock = shelf.clock().or((!ids.is_empty()).then(Clock::default));
        let list = match shelf.guests() {
            Found::Nothing => Some(List::default()),
            Found::This(list) => Some(list),
            Found::Unreadable => None,
        };
        let ended = match shelf.ended() {
            Found::This(ended) => ended,
            Found::Nothing | Found::Unreadable => Ended::default(),
        };
        let usage = match shelf.usage() {
            Found::This(usage) => usage,
            Found::Nothing | Found::Unreadable => Usage::default(),
        };
        let mut book = Self {
            usage,
            caps: Caps::default(),
            ended,
            guests: Guests { list, since: None },
            clock,
            kept_clock: clock.unwrap_or_default(),
            shelf,
            key,
            unsure: BTreeSet::new(),
            minute: 0,
            changes: BTreeMap::new(),
            to_delete: BTreeSet::new(),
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

    #[must_use]
    pub const fn with_caps(mut self, caps: Caps) -> Self {
        self.caps = caps;
        self
    }

    pub fn passed(
        &mut self,
        batch: &str,
        passed: &BTreeMap<Identity, u64>,
        now: u64,
    ) -> Result<Passed, Refused> {
        let mut sums: BTreeMap<AccountId, u64> = BTreeMap::new();
        for (machine, bytes) in passed.iter().filter(|(_, bytes)| **bytes > 0) {
            if let Some(home) = self.home.get(machine) {
                let sum = sums.entry(*home).or_default();
                *sum = sum.saturating_add(*bytes);
            }
        }
        let mut warns = None;
        if !sums.is_empty() {
            let mut usage = self.usage.with(batch, &sums, now);
            warns = usage.warns(self.caps, now);
            self.keep_usage(usage)?;
        }
        let slow = self.usage.slow(self.caps, now);
        let is_slow =
            |machine: &Identity| self.home.get(machine).is_some_and(|it| slow.contains(it));
        Ok(Passed {
            slow: passed.keys().copied().filter(is_slow).collect(),
            warns,
        })
    }

    fn keep_usage(&mut self, usage: Usage) -> Result<(), Refused> {
        if self.usage != usage {
            self.shelf.keep_usage(&usage).map_err(|_| Refused::Disk)?;
            self.usage = usage;
        }
        Ok(())
    }

    pub fn month(&self, now: u64) -> Month {
        self.usage.month(self.caps, now)
    }

    pub fn slow_until(&self, machine: Identity, now: u64) -> Option<u64> {
        let home = self.home_of(machine)?;
        let is_over = self.usage.is_over(home, self.caps, now);
        is_over.then(|| ends_at(now))
    }

    pub fn accounts(&self) -> usize {
        self.accounts.len()
    }

    pub fn unreadable(&self) -> usize {
        self.unreadable.len()
    }

    pub fn admin(&self) -> [u8; 32] {
        self.key.admin()
    }

    #[cfg(test)]
    pub fn put_on_the_list(&mut self, account: AccountId) {
        let list = self.guests.list.clone().unwrap().with(account, 0);
        self.keep_guests(list).unwrap();
    }

    pub fn allow_next(&mut self, at: Instant) -> Result<(), Refused> {
        let list = self.guests.list.as_ref().ok_or(Refused::Unreadable)?;
        let kept = list.keeping_the_last();
        if *list != kept {
            self.keep_guests(kept)?;
        }
        self.guests.since = Some(at);
        Ok(())
    }

    pub fn undo_the_last(
        &mut self,
        agreed: Option<u64>,
        (now, at): (u64, Instant),
    ) -> Result<Undo, Refused> {
        let was_open = self.guests.is_open(at);
        self.guests.since = None;
        if was_open {
            return Ok(Undo::Closed);
        }
        let list = self.guests.list.as_ref().ok_or(Refused::Unreadable)?;
        let Some((last, seconds)) = list.last(now) else {
            return Ok(Undo::Nobody);
        };
        let entered_at = list.entered_at();
        if agreed != Some(entered_at) {
            return Ok(Undo::Entered {
                at: entered_at,
                seconds,
            });
        }
        let list = list.without_the_last();
        self.delete(last, now)?;
        self.keep_guests(list)?;
        Ok(Undo::Undone)
    }

    fn keep_guests(&mut self, list: List) -> Result<(), Refused> {
        self.shelf.keep_guests(&list).map_err(|_| Refused::Disk)?;
        self.guests.list = Some(list);
        Ok(())
    }

    pub fn enter_if_allowed(
        &mut self,
        into: AccountId,
        machine: Identity,
        way: Way,
        system: System,
        (now, at): (u64, Instant),
    ) -> Result<(), Refused> {
        let list = self.guests.list.clone().ok_or(Refused::NotOpenYet)?;
        if list.has(into) {
            return self.enter(into, machine, way, system, now);
        }
        if !self.guests.is_open(at) {
            return Err(Refused::NotOpenYet);
        }
        self.keep_guests(list.with(into, now))?;
        let entered = self.enter(into, machine, way, system, now);
        if entered.is_ok() {
            self.guests.since = None;
        } else {
            self.keep_guests(list)?;
        }
        entered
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
        let mut ended = self.ended.clone();
        ended.0.remove(&machine);
        self.keep_ended(ended)?;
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

    pub fn why_not_in(&self, machine: Identity) -> Option<Refused> {
        if self.is_in(machine) {
            return None;
        }
        Some(match self.home.get(&machine) {
            Some(home) if self.unsure.contains(home) => Refused::Disk,
            Some(_) => Refused::Left,
            None if self.ended.0.contains_key(&machine) => Refused::Ended,
            None => Refused::NotThere,
        })
    }

    fn keep_ended(&mut self, ended: Ended) -> Result<(), Refused> {
        if self.ended != ended {
            self.shelf.keep_ended(&ended).map_err(|_| Refused::Disk)?;
            self.ended = ended;
        }
        Ok(())
    }

    fn end(
        &mut self,
        machines: impl IntoIterator<Item = Identity>,
        now: u64,
    ) -> Result<(), Refused> {
        let mut ended = self.ended.clone();
        ended.0.extend(machines.into_iter().map(|it| (it, now)));
        self.keep_ended(ended)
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
        let asked_by = kept.asker().filter(|asker| {
            kept.account.may_cancel_a_deletion(by) && !kept.account.forgot(by, *asker)
        });
        let done = act(&mut kept.account);
        if done.is_ok() {
            let before = self.account_of(by).into_iter().flat_map(Account::machines);
            let gone: Vec<Identity> = before.filter(|it| !kept.account.has(*it)).collect();
            self.end(gone, now)?;
            let account = &kept.account;
            if asked_by.is_some_and(|it| !account.has(it) || account.forgot(by, it)) {
                kept.deletion = None;
            }
            kept.notices
                .retain(|(by, gone), _| account.has_a_mailbox(*by, *gone));
            kept.out.retain(|machine| kept.account.has(*machine));
            kept.by_code.retain(|machine| kept.account.has(*machine));
            kept.about.retain(|machine, _| kept.account.has(*machine));
            self.write_if_new(by, home, kept, now)?;
        }
        Ok(done)
    }

    pub fn ask_to_delete(
        &mut self,
        by: Identity,
        proved: AccountId,
        way: Way,
        now: u64,
    ) -> Result<Option<u64>, Refused> {
        self.settle()?;
        let (home, kept) = self.kept_of(by).ok_or(Refused::NotThere)?;
        if kept.out.contains(&by) {
            return Err(Refused::NotThere);
        }
        if home != proved {
            return Err(Refused::AnotherAccount);
        }
        let power = kept.account.deletion_by(by);
        let power = power.map_err(|_| Refused::NotThere)?;
        let is_alone = kept.account.is_alone(by);
        if is_alone || (power == Deletion::Now && way == Way::Browser) {
            self.delete(home, now)?;
            return Ok(None);
        }
        if let Some(waiting) = kept.deletion {
            return Ok(Some(waiting.at));
        }
        let mut kept = kept.clone();
        let at = now.saturating_add(DELETED_AFTER);
        let asked_by = kept.account.number_of(by).ok_or(Refused::NotThere)?;
        kept.deletion = Some(Waiting { at, asked_by });
        self.write(home, kept)?;
        Ok(Some(at))
    }

    pub fn cancel_the_deletion(&mut self, by: Identity, now: u64) -> Result<(), Refused> {
        self.settle()?;
        let (home, kept) = self.kept_of(by).ok_or(Refused::NotThere)?;
        if kept.out.contains(&by) {
            return Err(Refused::NotThere);
        }
        if !kept.account.may_cancel_a_deletion(by) {
            return Err(Refused::MayNotCancel);
        }
        let mut kept = kept.clone();
        kept.deletion = None;
        self.write_if_new(by, home, kept, now)
    }

    pub fn deletion(&self, machine: Identity) -> Option<Waiting> {
        self.kept_of(machine)?.1.deletion
    }

    pub fn delete_the_due(&mut self, now: u64) -> Result<usize, Refused> {
        let clock = self.clock.map_or_else(|| Clock::new(now), |it| it.at(now));
        if self.clock.is_none() || clock.is_worth_keeping_after(&self.kept_clock) {
            self.shelf.keep_clock(&clock).map_err(|_| Refused::Disk)?;
            self.kept_clock = clock;
        }
        self.clock = Some(clock);
        if clock.is_held() {
            return Ok(0);
        }
        let due = self.to_delete.iter().take_while(|(at, _)| *at <= now);
        let due: Vec<AccountId> = due.map(|(_, id)| *id).collect();
        let mut ended = self.ended.clone();
        ended.0.retain(|_, at| now.saturating_sub(*at) < ENDED_FOR);
        let mut failed = self.keep_ended(ended);
        for id in &due {
            failed = failed.and(self.delete(*id, now));
        }
        failed.map(|()| due.len())
    }

    pub fn leave_a_notice(
        &mut self,
        by: Identity,
        gone: Identity,
        text: Vec<u8>,
        now: u64,
    ) -> Result<(), Refused> {
        if text.len() > LONGEST_NOTICE {
            return Err(Refused::TooLong);
        }
        self.settle()?;
        let (home, kept) = self.kept_of(by).ok_or(Refused::NotThere)?;
        if kept.out.contains(&by) || !kept.account.has_a_mailbox(by, gone) {
            return Err(Refused::NotThere);
        }
        if kept
            .notices
            .get(&(by, gone))
            .is_some_and(|it| it.text == text)
        {
            return Ok(());
        }
        let mut kept = kept.clone();
        let others = kept.notices.iter();
        let others = others.filter(|((from, to), _)| *to == gone && *from != by);
        if others.clone().count() >= MOST_NOTICES {
            let mut read = others.filter(|(_, it)| it.delivered);
            let read = read.next().map(|(&whose, _)| whose);
            kept.notices.remove(&read.ok_or(Refused::TooManyNotices)?);
        }
        let notice = Notice {
            text,
            delivered: false,
        };
        kept.notices.insert((by, gone), notice);
        self.write_if_new(by, home, kept, now)
    }

    pub fn notices_for(&self, gone: Identity) -> Vec<(Identity, Vec<u8>)> {
        let kept = self.kept_of(gone).map(|(_, kept)| &kept.notices);
        let notices = kept.into_iter().flatten();
        let ours = notices.filter(|((_, to), _)| *to == gone);
        ours.map(|((by, _), it)| (*by, it.text.clone())).collect()
    }

    pub fn has_unread(&self, gone: Identity) -> bool {
        let notices = self.kept_of(gone).map(|(_, kept)| &kept.notices);
        let mut notices = notices.into_iter().flatten();
        notices.any(|((_, to), it)| *to == gone && !it.delivered)
    }

    pub fn a_notice_was_read(
        &mut self,
        gone: Identity,
        by: Identity,
        text: &[u8],
        now: u64,
    ) -> Result<(), Refused> {
        self.settle()?;
        let (home, kept) = self.kept_of(gone).ok_or(Refused::NotThere)?;
        let mut kept = kept.clone();
        if let Some(notice) = kept.notices.get_mut(&(by, gone)) {
            notice.delivered |= notice.text == text;
        }
        self.write_if_new(gone, home, kept, now)
    }

    pub fn not_delivered(&self, asks: Identity) -> Vec<Identity> {
        let Some((_, kept)) = self.kept_of(asks) else {
            return Vec::new();
        };
        let notices = kept.notices.iter().filter(|(_, it)| !it.delivered);
        let to: BTreeSet<Identity> = notices.map(|((_, to), _)| *to).collect();
        let account = &kept.account;
        to.into_iter()
            .filter(|it| account.sees(asks, *it))
            .collect()
    }

    pub fn delete(&mut self, account: AccountId, now: u64) -> Result<(), Refused> {
        self.settle()?;
        let kept = self.accounts.get(&account).into_iter();
        let machines: Vec<Identity> = kept.flat_map(|it| it.account.machines()).collect();
        self.end(machines, now)?;
        self.keep_usage(self.usage.without(account))?;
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
        self.to_delete.retain(|(_, account)| *account != id);
    }

    fn put(&mut self, id: AccountId, kept: Kept) {
        self.home.retain(|_, home| *home != id);
        for machine in kept.account.machines() {
            self.home.insert(machine, id);
        }
        self.to_delete.retain(|(_, account)| *account != id);
        if let Some(Waiting { at, .. }) = kept.deletion {
            self.to_delete.insert((at, id));
        }
        self.accounts.insert(id, kept);
    }

    fn kept_of(&self, machine: Identity) -> Option<(AccountId, &Kept)> {
        let home = *self.home.get(&machine)?;
        Some((home, self.accounts.get(&home)?))
    }
}
