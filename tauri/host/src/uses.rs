use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::{fs, io};

use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, watch};

use crate::hands::{Moving, Outcome};
use crate::kept::{self, Look};
use crate::link::ToBridge;
use crate::order::Action;
use crate::peers::MachineId;

#[cfg(test)]
mod tests;
mod told;

pub use told::lines;

pub const FOLDER: &str = "uses";
const DAY: u64 = 24 * 60 * 60;
const KEPT_FOR: u64 = 90 * DAY;
const MOST_LINES: usize = 400;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum What {
    Opened,
    Stopped,
    Wrote,
    Took,
    Brought,
    SawCode,
}

impl What {
    pub fn of(action: Action, data: &str) -> Option<Self> {
        match action {
            Action::Open => Some(Self::Opened),
            Action::Stop => Some(Self::Stopped),
            Action::Message => Some(Self::Wrote),
            Action::Code => Some(Self::SawCode),
            Action::Move => Some(match serde_json::from_str(data) {
                Ok(Moving::Take(_)) => Self::Brought,
                _ => Self::Took,
            }),
            Action::See | Action::Agents | Action::Follow => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Road {
    Direct,
    Internet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Went {
    Unknown,
    Done,
    NotDone,
    Refused,
}

impl Went {
    pub const fn of(outcome: &Outcome) -> Self {
        match outcome {
            Outcome::NotDone(_) => Self::NotDone,
            _ => Self::Done,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Times {
    pub what: What,
    pub road: Road,
    pub went: Went,
    pub first: u64,
    pub last: u64,
    pub count: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Kept {
    name: Option<String>,
    times: Vec<Times>,
    cut: Option<u64>,
    lost: Option<u64>,
    unread: Option<u64>,
    told: Option<u64>,
}

impl Kept {
    fn adds(&mut self, one: Times) {
        let is_same = |it: &&mut Times| {
            (it.what, it.road, it.went) == (one.what, one.road, one.went)
                && it.first / DAY == one.first / DAY
        };
        if let Some(line) = self.times.iter_mut().find(is_same) {
            line.first = line.first.min(one.first);
            line.last = line.last.max(one.last);
            line.count = line.count.saturating_add(one.count);
        } else {
            self.times.push(one);
        }
    }

    fn takes_back(&mut self, one: Times) {
        let is_same = |it: &&mut Times| {
            (it.what, it.road, it.went) == (one.what, one.road, one.went)
                && it.first / DAY == one.first / DAY
        };
        if let Some(line) = self.times.iter_mut().find(is_same) {
            line.count = line.count.saturating_sub(one.count);
        }
        self.times.retain(|it| it.count > 0);
    }

    fn tidies(&mut self, now: u64) {
        let is_recent = |at: u64| at.saturating_add(KEPT_FOR) > now;
        self.times.retain(|it| is_recent(it.last));
        for hole in [&mut self.cut, &mut self.lost, &mut self.unread] {
            *hole = hole.filter(|at| is_recent(*at));
        }
        self.times.sort_by_key(|it| (it.last, it.first));
        let over = self.times.len().saturating_sub(MOST_LINES);
        if let Some(last) = self.times.drain(..over).next_back() {
            self.cut = self.cut.max(Some(last.last));
        }
    }

    fn joins(now: Option<Self>, older: Self) -> Self {
        let Some(mut all) = now else { return older };
        for line in older.times {
            all.adds(line);
        }
        all.name = all.name.or(older.name);
        all.cut = all.cut.max(older.cut);
        all.lost = all.lost.max(older.lost);
        all.unread = all.unread.max(older.unread);
        all.told = all.told.max(older.told);
        all
    }

    fn owes_notice(&self, now: u64) -> bool {
        let done = self.times.iter();
        let done = done.filter(|it| it.went == Went::Done && it.what != What::SawCode);
        let Some(last) = done.map(|it| it.last).max() else {
            return false;
        };
        self.told
            .is_none_or(|told| last > told && now.abs_diff(told) >= DAY)
    }

    const fn is_empty(&self) -> bool {
        self.times.is_empty() && self.cut.is_none() && self.lost.is_none() && self.unread.is_none()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Used {
    pub machine: MachineId,
    pub name: Option<String>,
    pub times: Vec<Times>,
    pub cut: Option<u64>,
    pub lost: Option<u64>,
    pub unread: Option<u64>,
    pub owes_notice: bool,
}

#[derive(Default)]
struct Book {
    kept: Kept,
    is_locked: bool,
}

#[derive(Clone, Copy)]
pub struct Begun {
    machine: MachineId,
    line: Times,
}

pub struct Uses {
    folder: PathBuf,
    books: Mutex<BTreeMap<MachineId, Book>>,
    changed: watch::Sender<()>,
    clock: Box<dyn Fn() -> u64 + Send + Sync>,
}

fn file_of(machine: MachineId) -> String {
    format!("{machine}.json")
}

fn open(folder: &Path, machine: MachineId, now: u64) -> Book {
    let file = file_of(machine);
    let (is_unread, is_locked) = match kept::look::<Kept>(folder, &file) {
        Look::Unknown => (true, false),
        Look::Disk => (false, true),
        Look::Missing | Look::Read(_) => (false, false),
    };
    let known = kept::with_what_waited(folder, &file, |now, older| Some(Kept::joins(now, older)));
    let mut kept = known.what.unwrap_or_default();
    if is_unread {
        kept.unread = Some(now);
    }
    if is_locked {
        kept.lost = Some(now);
    }
    Book {
        kept,
        is_locked: !known.may_write,
    }
}

impl Uses {
    pub fn at(folder: &Path, clock: Box<dyn Fn() -> u64 + Send + Sync>) -> Arc<Self> {
        let folder = folder.join(FOLDER);
        let now = clock();
        let mut books = BTreeMap::new();
        for machine in machines_in(&folder) {
            let mut book = open(&folder, machine, now);
            let before = book.kept.clone();
            book.kept.tidies(now);
            if book.kept != before || book.kept.unread == Some(now) {
                write(&folder, machine, &mut book, now);
            }
            if !book.kept.is_empty() {
                books.insert(machine, book);
            }
        }
        Arc::new(Self {
            folder,
            books: Mutex::new(books),
            changed: watch::Sender::default(),
            clock,
        })
    }

    pub fn begins(
        &self,
        machine: MachineId,
        name: Option<String>,
        what: What,
        road: Road,
    ) -> Begun {
        let at = (self.clock)();
        let line = Times {
            what,
            road,
            went: Went::Unknown,
            first: at,
            last: at,
            count: 1,
        };
        self.change(machine, |kept| {
            kept.name = name.or(kept.name.take());
            kept.adds(line);
        });
        Begun { machine, line }
    }

    pub fn ends(&self, begun: Begun, went: Went) {
        let Begun { machine, line } = begun;
        self.change(machine, |kept| {
            kept.takes_back(line);
            kept.adds(Times { went, ..line });
        });
    }

    pub fn refused(&self, machine: MachineId, name: Option<String>, what: What, road: Road) {
        let at = (self.clock)();
        self.change(machine, |kept| {
            kept.name = name.or(kept.name.take());
            kept.adds(Times {
                what,
                road,
                went: Went::Refused,
                first: at,
                last: at,
                count: 1,
            });
        });
    }

    pub fn told(&self, machine: MachineId) {
        let at = (self.clock)();
        let is_known = self.held().contains_key(&machine);
        if is_known {
            self.change(machine, |kept| kept.told = Some(at));
        }
    }

    pub fn all(&self) -> Vec<Used> {
        let now = (self.clock)();
        let books = self.held();
        let all = books.iter();
        let all = all.map(|(machine, book)| used(*machine, book.kept.clone(), now));
        let mut all: Vec<Used> = all.collect();
        drop(books);
        latest_first(&mut all);
        all
    }

    pub fn seen(&self) -> watch::Receiver<()> {
        self.changed.subscribe()
    }

    pub async fn keep_telling(
        self: Arc<Self>,
        tells: impl Fn(ToBridge),
        mut heard: mpsc::UnboundedReceiver<MachineId>,
    ) {
        let mut seen = self.seen();
        let mut last: BTreeMap<MachineId, Used> = BTreeMap::new();
        loop {
            seen.mark_unchanged();
            for used in self.all() {
                if last.get(&used.machine) != Some(&used) {
                    last.insert(used.machine, used.clone());
                    tells(ToBridge::Used(used));
                }
            }
            tokio::select! {
                changed = seen.changed() => {
                    if changed.is_err() {
                        return;
                    }
                }
                Some(machine) = heard.recv() => {
                    let uses = Arc::clone(&self);
                    drop(tokio::task::spawn_blocking(move || uses.told(machine)).await);
                }
            }
        }
    }

    fn change(&self, machine: MachineId, change: impl FnOnce(&mut Kept)) {
        let now = (self.clock)();
        let mut books = self.held();
        let book = books.entry(machine).or_default();
        change(&mut book.kept);
        book.kept.tidies(now);
        write(&self.folder, machine, book, now);
        drop(books);
        self.changed.send_replace(());
    }

    fn held(&self) -> MutexGuard<'_, BTreeMap<MachineId, Book>> {
        self.books.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn used(machine: MachineId, mut kept: Kept, now: u64) -> Used {
    kept.tidies(now);
    kept.times.reverse();
    Used {
        machine,
        owes_notice: kept.owes_notice(now),
        name: kept.name,
        times: kept.times,
        cut: kept.cut,
        lost: kept.lost,
        unread: kept.unread,
    }
}

fn latest_first(all: &mut [Used]) {
    all.sort_by_key(|it| std::cmp::Reverse(it.times.first().map(|it| it.last)));
}

pub fn read(folder: &Path, now: u64) -> Vec<Used> {
    let folder = folder.join(FOLDER);
    let all = machines_in(&folder).into_iter().filter_map(|machine| {
        let kept = match kept::look::<Kept>(&folder, &file_of(machine)) {
            Look::Read(kept) => kept,
            Look::Missing => return None,
            Look::Unknown | Look::Disk => Kept {
                unread: Some(now),
                ..Kept::default()
            },
        };
        Some(used(machine, kept, now))
    });
    let mut all: Vec<Used> = all.collect();
    latest_first(&mut all);
    all
}

fn machines_in(folder: &Path) -> Vec<MachineId> {
    let inside = fs::read_dir(folder).into_iter().flatten().flatten();
    let names = inside.filter_map(|it| it.file_name().into_string().ok());
    let mut machines: Vec<MachineId> = names
        .filter_map(|name| {
            let (machine, _) = name.split_once(".json")?;
            serde_json::from_value(machine.into()).ok()
        })
        .collect();
    machines.sort_unstable();
    machines.dedup();
    machines
}

fn write(folder: &Path, machine: MachineId, book: &mut Book, now: u64) {
    let file = file_of(machine);
    let written = if book.is_locked {
        Err(io::ErrorKind::InvalidData.into())
    } else if book.kept.is_empty() {
        match fs::remove_file(folder.join(&file)) {
            Err(why) if why.kind() != io::ErrorKind::NotFound => Err(why),
            _ => Ok(()),
        }
    } else {
        serde_json::to_vec(&book.kept)
            .map_err(io::Error::from)
            .and_then(|bytes| {
                fs::create_dir_all(folder)?;
                kept::write(folder, &file, &bytes)
            })
    };
    if written.is_err() {
        book.kept.lost = Some(now);
    }
}
