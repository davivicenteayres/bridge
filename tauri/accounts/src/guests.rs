use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::book::AccountId;
use crate::shelf::words;

pub const OPEN_FOR: Duration = Duration::from_secs(10 * 60);
pub const UNDONE_WITHIN: u64 = 60 * 60;

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct List {
    #[serde(with = "words")]
    accounts: BTreeSet<AccountId>,
    #[serde(with = "words")]
    last: BTreeSet<AccountId>,
    entered_at: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Undo {
    Closed,
    Nobody,
    Entered { at: u64, seconds: u64 },
    Undone,
}

impl List {
    pub fn has(&self, account: AccountId) -> bool {
        self.accounts.contains(&account)
    }

    pub fn with(&self, account: AccountId, now: u64) -> Self {
        let mut list = self.clone();
        list.accounts.insert(account);
        list.last = BTreeSet::from([account]);
        list.entered_at = now;
        list
    }

    pub fn last(&self, now: u64) -> Option<(AccountId, u64)> {
        let seconds = now.checked_sub(self.entered_at)?;
        let last = self.last.first().filter(|_| seconds < UNDONE_WITHIN);
        last.map(|&last| (last, seconds))
    }

    pub const fn entered_at(&self) -> u64 {
        self.entered_at
    }

    pub fn keeping_the_last(&self) -> Self {
        Self {
            accounts: self.accounts.clone(),
            last: BTreeSet::new(),
            entered_at: 0,
        }
    }

    pub fn without_the_last(&self) -> Self {
        let accounts = &self.accounts - &self.last;
        Self {
            accounts,
            last: BTreeSet::new(),
            entered_at: 0,
        }
    }
}

pub struct Guests {
    pub list: Option<List>,
    pub since: Option<Instant>,
}

impl Guests {
    pub fn is_open(&self, now: Instant) -> bool {
        self.since
            .is_some_and(|it| now.saturating_duration_since(it) < OPEN_FOR)
    }
}
