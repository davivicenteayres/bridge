use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use crate::account::Seen;
use crate::client::ServerError;
use crate::kept;
use crate::link::ToBridge;
use crate::net::Host;
use crate::peers::MachineId;
use crate::roads::Bridges;

const FILE: &str = "account.json";
const STAYS_FOR: u64 = 7 * 24 * 60 * 60;
const COUNTS_EVERY: u64 = 60 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    Known,
    Unknown,
    Left,
    Ended,
}

impl Word {
    pub fn of<T>(said: &Result<T, ServerError>) -> Option<Self> {
        match said {
            Ok(_) => Some(Self::Known),
            Err(ServerError::Refused(why)) => match why.as_str() {
                "notInAnAccount" => Some(Self::Unknown),
                "leftTheAccount" => Some(Self::Left),
                "accountEnded" => Some(Self::Ended),
                _ => None,
            },
            Err(_) => None,
        }
    }

    pub fn is_out(why: &ServerError) -> bool {
        let said: Result<(), _> = Err(why.clone());
        Self::of(&said).is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Closed {
    Left,
    Ended,
    NotKnown,
    OtherAccount,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NotKnown {
    seconds: u64,
    last: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Kept {
    owner: MachineId,
    account: Option<String>,
    #[serde(default)]
    entered: Option<String>,
    closed: Option<Closed>,
    not_known: Option<NotKnown>,
}

impl Kept {
    const fn new(owner: MachineId) -> Self {
        Self {
            owner,
            account: None,
            entered: None,
            closed: None,
            not_known: None,
        }
    }

    fn standing(&self) -> Standing {
        match (self.closed, self.not_known) {
            (Some(Closed::OtherAccount), _) => Standing::AnotherAccount,
            (Some(_), _) => Standing::Cut,
            (None, Some(NotKnown { seconds, last })) => {
                Standing::LoosensAt(last.saturating_add(STAYS_FOR.saturating_sub(seconds)))
            }
            (None, None) => Standing::Fine,
        }
    }
}

struct State {
    kept: Kept,
    login: u64,
    is_written: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Standing {
    Fine,
    LoosensAt(u64),
    Cut,
    AnotherAccount,
}

type Clock = Box<dyn Fn() -> u64 + Send + Sync>;

pub struct Inside {
    folder: PathBuf,
    clock: Clock,
    host: Arc<Host>,
    bridges: Bridges,
    state: Mutex<State>,
    standing: watch::Sender<Standing>,
}

impl Inside {
    pub fn at(
        folder: &Path,
        owner: MachineId,
        clock: Clock,
        host: Arc<Host>,
        bridges: Bridges,
    ) -> Arc<Self> {
        let kept = match kept::read::<Kept>(folder, FILE) {
            Some(kept) if kept.owner == owner => kept,
            None if folder.join(FILE).try_exists().unwrap_or(true) => Kept {
                closed: Some(Closed::NotKnown),
                ..Kept::new(owner)
            },
            _ => Kept::new(owner),
        };
        let inside = Self {
            folder: folder.to_owned(),
            clock,
            host,
            bridges,
            standing: watch::Sender::new(kept.standing()),
            state: Mutex::new(State {
                kept,
                login: 0,
                is_written: true,
            }),
        };
        inside.obeys(&inside.held());
        Arc::new(inside)
    }

    pub async fn keep_telling(self: Arc<Self>, tells: impl Fn(ToBridge)) {
        let mut standing = self.standing.subscribe();
        loop {
            let now = *standing.borrow_and_update();
            tells(ToBridge::Standing(now));
            if standing.changed().await.is_err() {
                return;
            }
        }
    }

    pub fn standing(&self) -> Standing {
        *self.standing.borrow()
    }

    pub fn login(&self) -> u64 {
        self.held().login
    }

    pub fn asks_the_server(&self) -> bool {
        matches!(self.held().kept.closed, None | Some(Closed::NotKnown))
    }

    pub fn is_of_another_account(&self) -> bool {
        self.held().kept.closed == Some(Closed::OtherAccount)
    }

    pub fn names_go_by(&self, seen: Option<&Seen>) {
        let names = self.host.told_names();
        match seen {
            Some(seen) if self.standing() != Standing::AnotherAccount => names.account_is(seen),
            _ => names.account_is_gone(),
        }
    }

    pub async fn heard(&self, login: u64, word: Word, account: Option<String>) {
        if word == Word::Known && account.is_some() && self.is_not_of(login, account.as_ref()) {
            let has_computers = self.host.has_computers().await;
            return self.change(|state| {
                if state.login == login {
                    enter(state, account, has_computers);
                }
            });
        }
        let now = (self.clock)();
        self.change(|state| {
            let kept = &mut state.kept;
            if state.login != login || !matches!(kept.closed, None | Some(Closed::NotKnown)) {
                return;
            }
            match word {
                Word::Known => {
                    (kept.closed, kept.not_known) = (None, None);
                    if account.is_some() {
                        kept.account = account;
                    }
                }
                Word::Left => kept.closed = Some(Closed::Left),
                Word::Ended => kept.closed = Some(Closed::Ended),
                Word::Unknown => {
                    let counted = kept.not_known.unwrap_or(NotKnown {
                        seconds: 0,
                        last: now,
                    });
                    let since = now.saturating_sub(counted.last);
                    let seconds = counted.seconds.saturating_add(since);
                    if seconds >= STAYS_FOR {
                        kept.closed = Some(Closed::NotKnown);
                    }
                    let is_worth_it = since >= COUNTS_EVERY || now < counted.last;
                    if is_worth_it || kept.not_known.is_none() {
                        kept.not_known = Some(NotKnown { seconds, last: now });
                    }
                }
            }
        });
    }

    pub fn left(&self) {
        self.closes(Closed::Left);
    }

    pub fn ended(&self) {
        self.closes(Closed::Ended);
    }

    fn is_not_of(&self, login: u64, account: Option<&String>) -> bool {
        let state = self.held();
        let is_asked = matches!(state.kept.closed, None | Some(Closed::NotKnown));
        let before = state.kept.account.as_ref();
        is_asked && state.login == login && before.is_some_and(|it| Some(it) != account)
    }

    pub async fn entered(&self, account: Option<String>) {
        let has_computers = self.host.has_computers().await;
        self.change(|state| enter(state, account, has_computers));
    }

    pub fn is_over(&self) {
        let mut state = self.held();
        state.login += 1;
        state.kept = Kept::new(state.kept.owner);
        state.is_written = true;
        let _ = fs::remove_file(self.folder.join(FILE));
        self.obeys(&state);
    }

    pub async fn keeps(&self) {
        if self.is_of_another_account() && !self.host.has_computers().await {
            self.change(|State { kept, .. }| {
                if kept.closed == Some(Closed::OtherAccount) {
                    (kept.account, kept.closed) = (kept.entered.take(), None);
                }
            });
        }
        let mut state = self.held();
        if !state.is_written {
            self.write(&mut state);
        }
    }

    fn closes(&self, why: Closed) {
        self.change(|state| {
            state.login += 1;
            (state.kept.entered, state.kept.closed) = (None, Some(why));
        });
    }

    fn change(&self, change: impl FnOnce(&mut State)) {
        let mut state = self.held();
        let before = state.kept.clone();
        change(&mut state);
        if state.kept != before {
            self.write(&mut state);
            self.obeys(&state);
        }
    }

    fn write(&self, state: &mut State) {
        let bytes = serde_json::to_vec(&state.kept);
        let written = bytes.map(|bytes| kept::write(&self.folder, FILE, &bytes));
        state.is_written = matches!(written, Ok(Ok(())));
    }

    fn obeys(&self, state: &State) {
        let is_closed = state.kept.closed.is_some();
        self.host.closes(is_closed);
        self.bridges.close(is_closed);
        let standing = state.kept.standing();
        self.standing
            .send_if_modified(|told| std::mem::replace(told, standing) != standing);
    }

    fn held(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn enter(state: &mut State, account: Option<String>, has_computers: bool) {
    state.login += 1;
    let kept = &mut state.kept;
    kept.not_known = None;
    let is_new = kept.account.is_none() && kept.closed.is_none();
    let is_the_same = kept.account.is_some() && kept.account == account;
    if is_new || is_the_same || !has_computers {
        (kept.account, kept.entered, kept.closed) = (account, None, None);
    } else {
        (kept.entered, kept.closed) = (account, Some(Closed::OtherAccount));
    }
}

#[cfg(test)]
mod kept_by_earlier {
    use super::*;
    use crate::frozen;

    #[test]
    fn the_account_kept_by_every_earlier_bridge_still_reads() {
        let now = Kept {
            owner: MachineId::new([1; 32]),
            account: Some("a1".repeat(16)),
            entered: Some("b2".repeat(16)),
            closed: Some(Closed::NotKnown),
            not_known: Some(NotKnown {
                seconds: 60,
                last: 1_000_000,
            }),
        };
        frozen::still_reads("account", &now);
        frozen::still_says("account-words", &[("closed", frozen::words::<Closed>())]);
    }
}
