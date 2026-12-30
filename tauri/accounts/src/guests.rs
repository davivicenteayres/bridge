use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::book::AccountId;
use crate::shelf::words;

pub const OPEN_FOR: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct List {
    #[serde(with = "words")]
    accounts: BTreeSet<AccountId>,
    #[serde(with = "words")]
    last: BTreeSet<AccountId>,
}

impl List {
    pub fn has(&self, account: AccountId) -> bool {
        self.accounts.contains(&account)
    }

    pub fn with(&self, account: AccountId) -> Self {
        let mut list = self.clone();
        list.accounts.insert(account);
        list.last = BTreeSet::from([account]);
        list
    }

    pub fn last(&self) -> Option<AccountId> {
        self.last.first().copied()
    }

    pub fn without_the_last(&self) -> Self {
        let accounts = &self.accounts - &self.last;
        Self {
            accounts,
            last: BTreeSet::new(),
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
