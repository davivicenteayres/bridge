use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use std::{fs, io};

use aws_lc_rs::rand;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex as Gate, OwnedMutexGuard};
use tokio::time::Instant;

use crate::kept;
use crate::members::Transcript;
use crate::net::{CallError, Caller};
use crate::order::Base64Bytes;
use crate::peers::MachineId;

pub const CHANGES_AFTER: Duration = Duration::from_mins(1);
const GIVEN: &str = "mark-given-";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Mark {
    pub number: u64,
    pub secret: Base64Bytes<32>,
}

impl Mark {
    fn after(last: Option<Self>) -> Option<Self> {
        let mut secret = [0; 32];
        rand::fill(&mut secret).ok()?;
        Some(Self {
            number: last.map_or(0, |it| it.number).checked_add(1)?,
            secret: Base64Bytes(secret),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NextMark {
    pub was: Option<Mark>,
    pub next: Mark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Holds {
    Mark(Mark),
    Nothing,
    Unreadable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Took {
    Kept,
    NoDisk,
    NotAfterMine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Stopped {
    TwoOfIt,
    OneWentBack,
    Unreadable,
    OlderThere,
    NoDiskThere,
    NoDiskHere,
}

impl Stopped {
    const fn is_until_forgotten(self) -> bool {
        matches!(self, Self::TwoOfIt | Self::OneWentBack | Self::Unreadable)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Given {
    exchange: Base64Bytes<32>,
    now: Option<Mark>,
    next: Option<Mark>,
    stopped: Option<Stopped>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Mine {
    exchange: Base64Bytes<32>,
    mark: Mark,
}

impl Given {
    const fn new(exchange: Transcript) -> Self {
        Self {
            exchange: Base64Bytes(exchange),
            now: None,
            next: None,
            stopped: None,
        }
    }

    const fn is_new(&self) -> bool {
        self.now.is_none() && self.next.is_none()
    }

    fn judge(&self, shown: Option<Mark>) -> Result<(), Stopped> {
        let is_mine = shown == self.now || (shown.is_some() && shown == self.next);
        if self.is_new() || is_mine {
            return Ok(());
        }
        let newest = self.next.or(self.now).map_or(0, |it| it.number);
        Err(if shown.is_some_and(|it| it.number > newest) {
            Stopped::OneWentBack
        } else {
            Stopped::TwoOfIt
        })
    }
}

enum OnDisk<T> {
    Nothing,
    Unreadable,
    There(T),
}

fn read<T: DeserializeOwned>(folder: &Path, name: &str) -> OnDisk<T> {
    match fs::symlink_metadata(folder.join(name)) {
        Err(why) if why.kind() == io::ErrorKind::NotFound => OnDisk::Nothing,
        _ => kept::read(folder, name).map_or(OnDisk::Unreadable, OnDisk::There),
    }
}

fn write(folder: &Path, name: &str, what: &impl Serialize) -> io::Result<()> {
    kept::write(folder, name, &serde_json::to_vec(what)?)
}

fn given_to(machine: MachineId) -> String {
    format!("{GIVEN}{machine}")
}

fn mine_for(machine: MachineId) -> String {
    format!("mark-mine-{machine}")
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Default)]
struct Inner {
    folder: Option<PathBuf>,
    gates: Mutex<BTreeMap<MachineId, Arc<Gate<()>>>>,
    takes: Mutex<()>,
    changed: Mutex<BTreeMap<MachineId, Instant>>,
    stopped: Mutex<BTreeMap<MachineId, Stopped>>,
    to_ask: Mutex<BTreeSet<MachineId>>,
}

#[derive(Clone, Default)]
pub struct Marks(Arc<Inner>);

struct Turn {
    folder: PathBuf,
    machine: MachineId,
    gate: Arc<OwnedMutexGuard<()>>,
}

impl Turn {
    async fn read(&self, exchange: Transcript) -> Result<Given, Stopped> {
        let (folder, machine) = (self.folder.clone(), self.machine);
        let gate = Arc::clone(&self.gate);
        let read = tokio::task::spawn_blocking(move || {
            let given = given_on_disk(&folder, machine, exchange);
            drop(gate);
            given
        });
        read.await.unwrap_or(Err(Stopped::Unreadable))
    }

    async fn write(&self, given: Given) -> Result<(), Stopped> {
        let (folder, machine) = (self.folder.clone(), self.machine);
        let gate = Arc::clone(&self.gate);
        let written = tokio::task::spawn_blocking(move || {
            let written = write(&folder, &given_to(machine), &given);
            drop(gate);
            written
        });
        match written.await {
            Ok(Ok(())) => Ok(()),
            _ => Err(Stopped::NoDiskHere),
        }
    }
}

fn given_on_disk(
    folder: &Path,
    machine: MachineId,
    exchange: Transcript,
) -> Result<Given, Stopped> {
    match read::<Given>(folder, &given_to(machine)) {
        OnDisk::Unreadable => Err(Stopped::Unreadable),
        OnDisk::There(given) if given.exchange.0 == exchange => Ok(given),
        _ => Ok(Given::new(exchange)),
    }
}

impl Marks {
    pub fn at(folder: &Path) -> Self {
        Self(Arc::new(Inner {
            folder: Some(folder.to_owned()),
            ..Inner::default()
        }))
    }

    pub fn why_stopped(&self, machine: MachineId) -> Option<Stopped> {
        held(&self.0.stopped).get(&machine).copied()
    }

    pub fn is_stopped(&self, machine: MachineId) -> bool {
        let why = self.why_stopped(machine);
        why.is_some_and(Stopped::is_until_forgotten)
    }

    pub fn starts(&self, machine: MachineId, exchange: Transcript) {
        held(&self.0.stopped).remove(&machine);
        held(&self.0.changed).remove(&machine);
        let Some(folder) = &self.0.folder else {
            return;
        };
        let why = match given_on_disk(folder, machine, exchange) {
            Ok(given) => given.stopped,
            Err(why) => Some(why),
        };
        if let Some(why) = why {
            held(&self.0.stopped).insert(machine, why);
        }
    }

    pub fn sweep(&self, still: &BTreeSet<MachineId>) {
        let Some(Ok(files)) = self.0.folder.as_ref().map(fs::read_dir) else {
            return;
        };
        let still: BTreeSet<_> = still.iter().map(|it| given_to(*it)).collect();
        for file in files.flatten() {
            let name = file.file_name();
            let name = name.to_string_lossy();
            if name.starts_with(GIVEN) && !still.contains(&*name) {
                let _ = fs::remove_file(file.path());
            }
        }
    }

    pub fn is_due(&self, machine: MachineId) -> bool {
        let changed = held(&self.0.changed);
        let last = changed.get(&machine);
        last.is_none_or(|last| last.elapsed() >= CHANGES_AFTER)
    }

    pub fn has_to_ask(&self, machine: MachineId) -> bool {
        held(&self.0.to_ask).contains(&machine)
    }

    pub fn lets_in(
        &self,
        machine: MachineId,
        exchange: Transcript,
        shown: Option<Mark>,
        knows_marks: bool,
    ) -> bool {
        let Some(folder) = &self.0.folder else {
            return true;
        };
        if self.is_stopped(machine) {
            return false;
        }
        let is_right = match given_on_disk(folder, machine, exchange) {
            Ok(given) if given.is_new() => true,
            Ok(given) => knows_marks && given.next.is_none() && given.now == shown,
            Err(_) => false,
        };
        if !is_right {
            held(&self.0.to_ask).insert(machine);
        }
        is_right
    }

    pub async fn check(
        &self,
        line: &Caller,
        machine: MachineId,
        exchange: Transcript,
    ) -> Result<(), CallError> {
        let Some(folder) = self.0.folder.clone() else {
            return Ok(());
        };
        let gate = Arc::clone(held(&self.0.gates).entry(machine).or_default());
        let turn = Turn {
            folder,
            machine,
            gate: Arc::new(gate.lock_owned().await),
        };
        if self.is_stopped(machine) {
            return Err(CallError::Stopped);
        }
        let checked = self.take_turn(&turn, line, exchange).await;
        let why = match checked {
            Ok(why) => why,
            Err(why) => return Err(why),
        };
        held(&self.0.to_ask).remove(&machine);
        let Some(why) = why else {
            held(&self.0.stopped).remove(&machine);
            return Ok(());
        };
        held(&self.0.stopped).insert(machine, why);
        if why.is_until_forgotten() {
            eprintln!("bridge-host: parei de falar com um computador: {why:?}.");
        }
        Err(CallError::Stopped)
    }

    async fn take_turn(
        &self,
        turn: &Turn,
        line: &Caller,
        exchange: Transcript,
    ) -> Result<Option<Stopped>, CallError> {
        let given = match turn.read(exchange).await {
            Ok(given) => given,
            Err(why) => return Ok(Some(why)),
        };
        if !line.knows_marks() {
            return Ok((!given.is_new()).then_some(Stopped::OlderThere));
        }
        let shown = match line.mark().await? {
            Holds::Mark(mark) => Some(mark),
            Holds::Nothing => None,
            Holds::Unreadable => return Ok(Some(Stopped::Unreadable)),
        };
        if let Err(why) = given.judge(shown) {
            let stopped = Some(why);
            let _ = turn.write(Given { stopped, ..given }).await;
            return Ok(stopped);
        }
        let has_landed = shown.is_some() && shown == given.next;
        if has_landed {
            return Ok(self.lands(turn, given, shown).await);
        }
        if given.next.is_none() && given.now.is_some() && !self.is_due(turn.machine) {
            return Ok(None);
        }
        if given.is_new() && shown.is_some() {
            eprintln!(
                "bridge-host: não tinha a marca de um computador, e parti da que ele mostra."
            );
        }
        let next = given.next.or_else(|| Mark::after(shown));
        let next = next.ok_or(CallError::NotUnderstood)?;
        let pending = Given {
            now: shown,
            next: Some(next),
            ..given
        };
        if let Err(why) = turn.write(pending).await {
            return Ok(Some(why));
        }
        match line.give_mark(NextMark { was: shown, next }).await? {
            Took::Kept => Ok(self.lands(turn, given, Some(next)).await),
            Took::NoDisk => Ok(Some(Stopped::NoDiskThere)),
            Took::NotAfterMine => Err(CallError::NotUnderstood),
        }
    }

    async fn lands(&self, turn: &Turn, given: Given, now: Option<Mark>) -> Option<Stopped> {
        let next = None;
        let landed = turn.write(Given { now, next, ..given }).await;
        if landed.is_ok() {
            held(&self.0.changed).insert(turn.machine, Instant::now());
        }
        landed.err()
    }

    pub fn holds(&self, from: MachineId, exchange: Transcript) -> Holds {
        let Some(folder) = &self.0.folder else {
            return Holds::Nothing;
        };
        let _one_at_a_time = held(&self.0.takes);
        match read::<Mine>(folder, &mine_for(from)) {
            OnDisk::Unreadable => Holds::Unreadable,
            OnDisk::There(mine) if mine.exchange.0 == exchange => Holds::Mark(mine.mark),
            _ => Holds::Nothing,
        }
    }

    pub fn takes(&self, from: MachineId, exchange: Transcript, given: NextMark) -> Took {
        let Some(folder) = &self.0.folder else {
            return Took::NoDisk;
        };
        let _one_at_a_time = held(&self.0.takes);
        let mine = match read::<Mine>(folder, &mine_for(from)) {
            OnDisk::Unreadable => return Took::NotAfterMine,
            OnDisk::There(mine) if mine.exchange.0 == exchange => Some(mine.mark),
            _ => None,
        };
        if mine == Some(given.next) {
            return Took::Kept;
        }
        if mine != given.was {
            return Took::NotAfterMine;
        }
        let mine = Mine {
            exchange: Base64Bytes(exchange),
            mark: given.next,
        };
        match write(folder, &mine_for(from), &mine) {
            Ok(()) => Took::Kept,
            Err(_) => Took::NoDisk,
        }
    }
}

#[cfg(test)]
impl Marks {
    pub(crate) fn stops(&self, machine: MachineId, why: Stopped) {
        held(&self.0.stopped).insert(machine, why);
    }

    pub(crate) fn grows_old(&self) {
        held(&self.0.changed).clear();
    }

    pub(crate) fn was_cut_while_giving(
        &self,
        machine: MachineId,
        exchange: Transcript,
    ) -> NextMark {
        let folder = self.0.folder.as_ref().unwrap();
        let given = given_on_disk(folder, machine, exchange).unwrap();
        let next = Mark::after(given.now).unwrap();
        let pending = Given {
            next: Some(next),
            ..given
        };
        write(folder, &given_to(machine), &pending).unwrap();
        self.grows_old();
        NextMark {
            was: given.now,
            next,
        }
    }
}

#[cfg(test)]
mod tests;
