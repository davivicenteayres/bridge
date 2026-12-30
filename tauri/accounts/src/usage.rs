use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::book::AccountId;
use crate::shelf::table;

#[cfg(test)]
mod tests;

const DAY: u64 = 24 * 60 * 60;
const WARNS_AT: u64 = 80;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caps {
    pub account: u64,
    pub month: u64,
}

impl Default for Caps {
    fn default() -> Self {
        Self {
            account: 200_000_000_000,
            month: 20_000_000_000_000,
        }
    }
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Usage {
    month: u64,
    #[serde(with = "table")]
    accounts: BTreeMap<AccountId, u64>,
    total: u64,
    has_warned: bool,
    heard: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Month {
    pub percent: u64,
    pub slow: usize,
}

const fn start_of(year: u64, month: u64) -> u64 {
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = 365 * year + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5;
    (days - 719_468) * DAY
}

const fn start_of_month(at: u64) -> u64 {
    start_of(1970 + at / 12, at % 12 + 1)
}

fn month_of(now: u64) -> u64 {
    let near = now / (DAY * 31);
    let later = (near..).take_while(|it| start_of_month(*it) <= now);
    later.last().unwrap_or(near)
}

pub fn ends_at(now: u64) -> u64 {
    start_of_month(month_of(now) + 1)
}

impl Usage {
    const fn is_of(&self, month: u64) -> bool {
        self.month == month || self.month == month + 1
    }

    fn at(&self, now: u64) -> Self {
        let month = month_of(now);
        if self.is_of(month) {
            return self.clone();
        }
        Self {
            month,
            heard: self.heard.clone(),
            ..Self::default()
        }
    }

    pub fn with(&self, batch: &str, passed: &BTreeMap<AccountId, u64>, now: u64) -> Self {
        let mut usage = self.at(now);
        if usage.heard.as_deref() == Some(batch) {
            return usage;
        }
        usage.heard = Some(batch.to_owned());
        for (account, bytes) in passed.iter().filter(|(_, bytes)| **bytes > 0) {
            let sum = usage.accounts.entry(*account).or_default();
            *sum = sum.saturating_add(*bytes);
            usage.total = usage.total.saturating_add(*bytes);
        }
        usage
    }

    pub fn without(&self, account: AccountId) -> Self {
        let mut usage = self.clone();
        usage.accounts.remove(&account);
        usage
    }

    pub fn is_over(&self, account: AccountId, caps: Caps, now: u64) -> bool {
        let sum = self.accounts.get(&account).copied().unwrap_or_default();
        self.is_of(month_of(now)) && sum >= caps.account
    }

    pub fn slow(&self, caps: Caps, now: u64) -> BTreeSet<AccountId> {
        let all = self.accounts.keys().copied();
        all.filter(|it| self.is_over(*it, caps, now)).collect()
    }

    pub fn month(&self, caps: Caps, now: u64) -> Month {
        let usage = self.at(now);
        Month {
            percent: usage.total.saturating_mul(100) / caps.month.max(1),
            slow: usage.slow(caps, now).len(),
        }
    }

    pub fn warns(&mut self, caps: Caps, now: u64) -> Option<u64> {
        let percent = self.month(caps, now).percent;
        let is_new = percent >= WARNS_AT && !self.has_warned;
        self.has_warned |= is_new;
        is_new.then_some(percent)
    }
}
