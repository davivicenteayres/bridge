use std::collections::BTreeSet;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, mpsc};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
pub use serde_json::Value;
use serde_json::json;

use crate::host_page::Accounts;
use crate::tunnel::{GOODBYE, Hears, PROGRAM, listen, start};

const VERSION: u32 = 1;
const LONGEST_LINE: usize = 256 * 1024;
const LONGEST_REQUEST: usize = 32 * 1024;
const PHOTO_LETTERS: usize = 64 * 1024;
const LIST: &str = "computers.json";
const ABOUT_YOU: &str = "you.json";

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Told {
    Ready,
    News { errand: u64, what: Value },
    Opens { errand: u64, url: String },
    PageRefused { errand: u64 },
    Crosses { errand: u64, crossing: String },
    Confirming { errand: u64, is_open: bool },
    Settled { crossing: String, how: Value },
    Computers(Vec<Value>),
    ToldNames(Vec<Value>),
    Forgotten(Vec<Value>),
    ForgotYou(Vec<Value>),
    Gone(Vec<Value>),
    Path(Value),
    Reach(Value),
    Standing(Value),
    VouchAsked(Value),
    Guests(usize),
    Used(Value),
    ShowsUse { machine: String },
    You(Value),
    AccountPhoto(Value),
    Closed { how: Closing, left: BTreeSet<u64> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Closing {
    HostGone,
    NothingToDo,
    NotUnderstood,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Unasked {
    NotOpen,
    NothingKept,
    TooLong,
    AlreadyAsked,
}

#[derive(Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum Line {
    Ready {
        version: u32,
    },
    Asks {
        number: u64,
        #[serde(default, rename = "errand")]
        _errand: Option<u64>,
        #[serde(rename = "what")]
        _what: Value,
    },
    NeverMind {
        #[serde(rename = "number")]
        _number: u64,
    },
    News {
        errand: u64,
        what: Value,
    },
    Settled {
        crossing: String,
        how: Value,
    },
    Crosses {
        errand: u64,
        crossing: String,
    },
    Confirming {
        errand: u64,
        is_open: bool,
    },
    Computers(Vec<Value>),
    ToldNames(Vec<Value>),
    Forgotten(Vec<Value>),
    ForgotYou(Vec<Value>),
    Gone(Vec<Value>),
    Path(Value),
    Reach(Value),
    Standing(Value),
    VouchAsked(Value),
    Guests(usize),
    Used(Value),
    You(Value),
    AccountPhoto(Value),
}

#[derive(Clone, Copy, Debug)]
pub struct Pace {
    pub first: Duration,
    pub longest: Duration,
    pub long_enough: Duration,
    pub resting: Duration,
    pub patience: Duration,
}

fn fits(what: &Value) -> bool {
    let Some(photo) = what.get("choosePhoto") else {
        return what.to_string().len() <= LONGEST_REQUEST;
    };
    let pixels = photo["pixels"].as_str();
    pixels.is_some_and(|it| it.len() == PHOTO_LETTERS)
        && *what == json!({"choosePhoto": {"pixels": pixels}})
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            first: Duration::from_secs(2),
            longest: Duration::from_mins(5),
            long_enough: Duration::from_mins(1),
            resting: Duration::from_secs(30),
            patience: Duration::from_secs(10),
        }
    }
}

pub struct Opened {
    pub says: Box<dyn Read + Send>,
    pub hears: Box<dyn Write + Send>,
    pub leaves: Box<dyn FnOnce() -> bool + Send>,
    pub kills: Kill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opening {
    Serving,
    Joining,
}

impl Opening {
    const fn arguments(self) -> &'static [&'static str] {
        match self {
            Self::Serving => &[],
            Self::Joining => &["--join"],
        }
    }
}

type Kill = Box<dyn FnOnce() + Send>;

type Open = Box<dyn Fn(Opening) -> io::Result<Opened> + Send + Sync>;
type Tell = Box<dyn Fn(Told) + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Facts(Option<SystemTime>, u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ListSeen {
    list: Option<Facts>,
    about_you: Option<Facts>,
}

struct Talk {
    writes: mpsc::Sender<String>,
    is_ready: bool,
    is_leaving: bool,
    going: BTreeSet<u64>,
    may_open: BTreeSet<u64>,
}

impl Talk {
    const fn takes_requests(&self) -> bool {
        self.is_ready && !self.is_leaving
    }
}

#[derive(Default)]
struct State {
    talk: Option<Talk>,
    kills: Option<Kill>,
    is_wanted: bool,
    joins_next: bool,
    is_opening: bool,
    times_joined: u64,
    is_keeping: bool,
    is_stopped: bool,
    is_watched: bool,
    is_in_sight: bool,
    times_idle: u64,
    last: u64,
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    folder: PathBuf,
    pace: Pace,
    open: Open,
    accounts: Option<Accounts>,
    tell: Tell,
}

pub struct HostKeeper(Arc<Shared>);

pub fn beside(folder: PathBuf, hears: Hears) -> Open {
    Box::new(move |how| opened(&folder.join(PROGRAM), how.arguments(), &hears))
}

fn opened(program: &Path, arguments: &[&str], hears: &Hears) -> io::Result<Opened> {
    let mut child = start(program, arguments)?;
    let (Some(says), Some(write)) = (child.stdout.take(), child.stdin.take()) else {
        return Err(io::Error::other("no pipes"));
    };
    if let Some(said) = child.stderr.take() {
        listen(said, Arc::clone(hears));
    }
    let child = Arc::new(Mutex::new(child));
    let killed = Arc::clone(&child);
    Ok(Opened {
        kills: Box::new(move || drop(held(&killed).kill())),
        says: Box::new(says),
        hears: Box::new(write),
        leaves: Box::new(move || {
            let started = Instant::now();
            while started.elapsed() < GOODBYE {
                let seen = held(&child).try_wait();
                if let Ok(Some(status)) = seen {
                    return status.success();
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            let mut child = held(&child);
            drop(child.kill());
            drop(child.wait());
            false
        }),
    })
}

fn watch(is_watched: bool) -> String {
    json!({"watch": is_watched}).to_string()
}

fn in_sight(is_in_sight: bool) -> String {
    json!({"inSight": is_in_sight}).to_string()
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl HostKeeper {
    pub fn new(
        folder: PathBuf,
        pace: Pace,
        open: Open,
        accounts: Option<Accounts>,
        tell: impl Fn(Told) + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(Shared {
            state: Mutex::default(),
            changed: Condvar::new(),
            folder,
            pace,
            open,
            accounts,
            tell: Box::new(tell),
        }))
    }

    pub fn wake(&self) {
        self.0.wake(&mut self.0.held());
    }

    pub fn number(&self) -> u64 {
        let mut state = self.0.held();
        state.last += 1;
        state.last
    }

    pub fn ask(&self, errand: u64, what: &Value) -> Result<(), Unasked> {
        self.sends(errand, what).map_err(|why| {
            let is_kept = self.0.joins(what) || self.0.list().is_some();
            if why == Unasked::NotOpen && !is_kept {
                Unasked::NothingKept
            } else {
                why
            }
        })
    }

    fn sends(&self, errand: u64, what: &Value) -> Result<(), Unasked> {
        let line = json!({"wants": {"errand": errand, "what": what}}).to_string();
        if !fits(what) || line.len() >= LONGEST_LINE {
            return Err(Unasked::TooLong);
        }
        let shared = &self.0;
        let asked = Instant::now();
        let mut state = shared.held();
        let joins = shared.joins(what);
        let (idle_before, joined_before) = (state.times_idle, state.times_joined);
        if !joins && state.talk.is_none() {
            shared.wake(&mut state);
        }
        loop {
            let State {
                talk, joins_next, ..
            } = &mut *state;
            if let Some(talk) = talk.as_mut().filter(|talk| talk.takes_requests()) {
                *joins_next &= !joins;
                if !talk.going.insert(errand) {
                    return Err(Unasked::AlreadyAsked);
                }
                if opens_a_page(what) {
                    talk.may_open.insert(errand);
                }
                return talk.writes.send(line).map_err(|_| {
                    talk.going.remove(&errand);
                    talk.may_open.remove(&errand);
                    Unasked::NotOpen
                });
            }
            let has_joined = state.times_joined != joined_before;
            if joins && !has_joined {
                shared.open_to_join(&mut state);
            }
            let gave_up = if joins {
                has_joined && state.talk.is_none() && !state.is_opening
            } else {
                state.times_idle != idle_before
            };
            let left = shared.pace.patience.saturating_sub(asked.elapsed());
            if left.is_zero() || !state.is_keeping || gave_up {
                state.joins_next &= !joins;
                return Err(Unasked::NotOpen);
            }
            state = shared.wait(state, left);
        }
    }

    pub fn cancel(&self, errand: u64) {
        if let Some(talk) = &mut self.0.held().talk {
            talk.gives_up(errand);
        }
    }

    pub fn typed(&self, errand: u64, number: &str) -> Result<(), Unasked> {
        let is_number = number.len() == 6 && number.bytes().all(|it| it.is_ascii_digit());
        let mut state = self.0.held();
        let talk = state.talk.as_mut();
        let talk = talk.filter(|talk| is_number && talk.going.contains(&errand));
        let line = json!({"typed": {"errand": errand, "number": number}}).to_string();
        talk.and_then(|talk| talk.writes.send(line).ok())
            .ok_or(Unasked::NotOpen)
    }

    pub fn goes_on(&self, errand: u64) {
        let mut state = self.0.held();
        let talk = state.talk.as_mut();
        if let Some(talk) = talk.filter(|talk| talk.going.contains(&errand)) {
            let line = json!({"goesOn": {"errand": errand}}).to_string();
            drop(talk.writes.send(line));
        }
    }

    pub fn opened_photo(&self, number: u64, pixels: Option<&str>) -> Result<(), Unasked> {
        if pixels.is_some_and(|it| it.len() != PHOTO_LETTERS) {
            return Err(Unasked::TooLong);
        }
        let line = json!({"openedPhoto": {"number": number, "pixels": pixels}}).to_string();
        let state = self.0.held();
        let talk = state.talk.as_ref().filter(|talk| talk.is_ready);
        talk.and_then(|talk| talk.writes.send(line).ok())
            .ok_or(Unasked::NotOpen)
    }

    pub fn told_of_use(&self, machine: &str) {
        let state = self.0.held();
        if let Some(talk) = state.talk.as_ref().filter(|talk| talk.is_ready) {
            let line = json!({"toldOfUse": machine}).to_string();
            drop(talk.writes.send(line));
        }
    }

    pub fn watch(&self, is_watched: bool) {
        let mut state = self.0.held();
        if state.is_watched == is_watched {
            return;
        }
        state.is_watched = is_watched;
        if let Some(talk) = state.talk.as_ref().filter(|talk| talk.is_ready) {
            drop(talk.writes.send(watch(is_watched)));
        }
    }

    pub fn in_sight(&self, is_in_sight: bool) {
        let mut state = self.0.held();
        if state.is_in_sight == is_in_sight {
            return;
        }
        state.is_in_sight = is_in_sight;
        if let Some(talk) = state.talk.as_ref().filter(|talk| talk.is_ready) {
            drop(talk.writes.send(in_sight(is_in_sight)));
        }
    }

    pub fn stop(&self) {
        let shared = &*self.0;
        let mut state = shared.held();
        state.is_stopped = true;
        state.talk = None;
        shared.changed.notify_all();
        state = shared.until_it_leaves(state);
        if state.is_keeping
            && let Some(kills) = state.kills.take()
        {
            kills();
            drop(shared.until_it_leaves(state));
        }
    }

    pub fn resume(&self) {
        let mut state = self.0.held();
        state.is_stopped = false;
        self.0.wake(&mut state);
    }
}

impl Talk {
    fn gives_up(&mut self, errand: u64) {
        self.may_open.remove(&errand);
        if self.going.contains(&errand) {
            let line = json!({"givesUp": {"errand": errand}}).to_string();
            drop(self.writes.send(line));
        }
    }

    fn opens(&mut self, errand: u64, page: &Value, accounts: Option<&Accounts>) -> Told {
        let page = page.get("url").and_then(Value::as_str);
        let ours = page.filter(|page| accounts.is_some_and(|ours| ours.is_ours(page)));
        match ours {
            Some(url) if self.may_open.remove(&errand) => Told::Opens {
                errand,
                url: url.to_owned(),
            },
            _ => {
                self.gives_up(errand);
                Told::PageRefused { errand }
            }
        }
    }
}

fn opens_a_page(what: &Value) -> bool {
    what.get("login").is_some() || what.get("deleteAccount").is_some()
}

impl Drop for HostKeeper {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Shared {
    fn held(&self) -> MutexGuard<'_, State> {
        held(&self.state)
    }

    fn wait<'a>(&self, state: MutexGuard<'a, State>, most: Duration) -> MutexGuard<'a, State> {
        let waited = self.changed.wait_timeout(state, most);
        waited.unwrap_or_else(PoisonError::into_inner).0
    }

    fn until_it_leaves<'a>(&self, mut state: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        let asked = Instant::now();
        while state.is_keeping && asked.elapsed() < GOODBYE {
            state = self.wait(state, GOODBYE.saturating_sub(asked.elapsed()));
        }
        state
    }

    fn list(&self) -> Option<ListSeen> {
        let facts = |name| match std::fs::symlink_metadata(self.folder.join(name)) {
            Ok(facts) => Some(Facts(facts.modified().ok(), facts.len())),
            Err(why) if why.kind() == io::ErrorKind::NotFound => None,
            Err(_) => Some(Facts(None, 0)),
        };
        let (list, about_you) = (facts(LIST), facts(ABOUT_YOU));
        (list.is_some() || about_you.is_some()).then_some(ListSeen { list, about_you })
    }

    fn joins(&self, what: &Value) -> bool {
        let first = what.as_object().and_then(|what| what.keys().next());
        match what.as_str().or(first.map(String::as_str)) {
            Some("login" | "join") => true,
            Some(
                "account" | "logout" | "wasNotMe" | "deleteAccount" | "cancelDeletion"
                | "startAgain" | "switchAccount",
            ) => self.list().is_some(),
            _ => false,
        }
    }

    fn open_to_join(self: &Arc<Self>, state: &mut State) {
        if state.is_stopped || state.joins_next {
            return;
        }
        state.joins_next = true;
        state.is_wanted = true;
        self.changed.notify_all();
        self.start_keeping(state);
    }

    fn wake(self: &Arc<Self>, state: &mut State) {
        if state.is_stopped || state.talk.is_some() {
            return;
        }
        state.is_wanted = true;
        self.changed.notify_all();
        if self.list().is_some() {
            self.start_keeping(state);
        }
    }

    fn start_keeping(self: &Arc<Self>, state: &mut State) {
        if state.is_keeping {
            return;
        }
        let shared = Arc::clone(self);
        let keeping = std::thread::Builder::new().name("bridge-host".to_owned());
        state.is_keeping = keeping.spawn(move || shared.keep()).is_ok();
    }

    fn keep(self: Arc<Self>) {
        let mut delay = self.pace.first;
        loop {
            let opening = {
                let mut state = self.held();
                if state.is_stopped || self.list().is_none() && !state.joins_next {
                    state.is_keeping = false;
                    self.changed.notify_all();
                    return;
                }
                state.is_wanted = false;
                state.is_opening = true;
                if std::mem::take(&mut state.joins_next) {
                    state.times_joined += 1;
                    Opening::Joining
                } else {
                    Opening::Serving
                }
            };
            let seen = self.list();
            let opened = Instant::now();
            let how = self.listen(opening);
            if opened.elapsed() >= self.pace.long_enough {
                delay = self.pace.first;
            }
            if how == Some(Closing::NothingToDo) && self.list() == seen {
                self.rest(self.pace.resting, || self.list() == seen);
                delay = self.pace.first;
            } else {
                self.rest(delay, || false);
                delay = (delay * 2).min(self.pace.longest);
            }
        }
    }

    fn rest(&self, pause: Duration, goes_on: impl Fn() -> bool) {
        let mut state = self.held();
        loop {
            let started = Instant::now();
            while started.elapsed() < pause {
                if state.is_wanted || state.is_stopped {
                    return;
                }
                state = self.wait(state, pause.saturating_sub(started.elapsed()));
            }
            if !goes_on() {
                return;
            }
        }
    }

    fn listen(&self, how: Opening) -> Option<Closing> {
        let Ok(opened) = (self.open)(how) else {
            self.held().is_opening = false;
            self.changed.notify_all();
            return None;
        };
        let (writes, lines) = mpsc::channel::<String>();
        let mut hears = opened.hears;
        std::thread::spawn(move || {
            for line in lines {
                let sent = hears.write_all(format!("{line}\n").as_bytes());
                if sent.and_then(|()| hears.flush()).is_err() {
                    return;
                }
            }
        });
        {
            let mut state = self.held();
            state.kills = Some(opened.kills);
            state.is_opening = false;
            if !state.is_stopped {
                state.talk = Some(Talk {
                    writes,
                    is_ready: false,
                    is_leaving: false,
                    going: BTreeSet::new(),
                    may_open: BTreeSet::new(),
                });
            }
        }
        let was_understood = self.read(BufReader::new(opened.says));
        let talk = self.held().talk.take();
        let left = talk.map(|talk| talk.going).unwrap_or_default();
        let left_well = (opened.leaves)();
        let how = match (was_understood, left_well) {
            (false, _) => Closing::NotUnderstood,
            (true, true) => Closing::NothingToDo,
            (true, false) => Closing::HostGone,
        };
        let mut state = self.held();
        state.kills = None;
        if how == Closing::NothingToDo {
            state.times_idle += 1;
        }
        self.changed.notify_all();
        drop(state);
        (self.tell)(Told::Closed { how, left });
        Some(how)
    }

    fn read(&self, mut says: impl BufRead) -> bool {
        loop {
            let mut line = Vec::new();
            let most = LONGEST_LINE as u64 + 1;
            if !matches!(
                says.by_ref().take(most).read_until(b'\n', &mut line),
                Ok(1..)
            ) {
                return true;
            }
            if line.pop() != Some(b'\n') {
                return line.len() < LONGEST_LINE;
            }
            let Some(told) = self.hear(&line) else {
                return false;
            };
            if let Some(told) = told {
                (self.tell)(told);
            }
        }
    }

    fn hear(&self, line: &[u8]) -> Option<Option<Told>> {
        let line: Line = serde_json::from_slice(line).ok()?;
        let mut state = self.held();
        let (is_watched, is_in_sight) = (state.is_watched, state.is_in_sight);
        let Some(talk) = state.talk.as_mut() else {
            return Some(None);
        };
        if let Line::Ready { version } = line {
            if talk.is_ready || version != VERSION {
                return None;
            }
            talk.is_ready = true;
            if is_watched {
                drop(talk.writes.send(watch(true)));
            }
            if is_in_sight {
                drop(talk.writes.send(in_sight(true)));
            }
            self.changed.notify_all();
            return Some(Some(Told::Ready));
        }
        if !talk.is_ready {
            return None;
        }
        Some(match line {
            Line::Ready { .. } => return None,
            Line::NeverMind { .. } => None,
            Line::Asks { number, .. } => {
                let failed = json!({"answers": {"number": number, "answer": "failed"}});
                drop(talk.writes.send(failed.to_string()));
                None
            }
            Line::News { errand, what } => {
                let ended = &what["ended"];
                talk.is_leaving |= ended == "startAgain" || ended.get("switchedAccount").is_some();
                let is_known = if what.get("ended").is_some() {
                    talk.may_open.remove(&errand);
                    talk.going.remove(&errand)
                } else {
                    talk.going.contains(&errand)
                };
                if !is_known {
                    return None;
                }
                Some(match what.get("openPage") {
                    Some(page) => talk.opens(errand, page, self.accounts.as_ref()),
                    None => Told::News { errand, what },
                })
            }
            Line::Crosses { errand, crossing } => talk
                .going
                .contains(&errand)
                .then_some(Told::Crosses { errand, crossing }),
            Line::Confirming { errand, is_open } => talk
                .going
                .contains(&errand)
                .then_some(Told::Confirming { errand, is_open }),
            Line::Computers(all) => Some(Told::Computers(all)),
            Line::ToldNames(all) => Some(Told::ToldNames(all)),
            Line::Forgotten(all) => Some(Told::Forgotten(all)),
            Line::ForgotYou(by) => Some(Told::ForgotYou(by)),
            Line::Gone(all) => Some(Told::Gone(all)),
            Line::Path(path) => Some(Told::Path(path)),
            Line::Reach(reach) => Some(Told::Reach(reach)),
            Line::Standing(standing) => Some(Told::Standing(standing)),
            Line::VouchAsked(asked) => Some(Told::VouchAsked(asked)),
            Line::Guests(count) => Some(Told::Guests(count)),
            Line::Used(used) => Some(Told::Used(used)),
            Line::You(you) => Some(Told::You(you)),
            Line::AccountPhoto(photo) => Some(Told::AccountPhoto(photo)),
            Line::Settled { crossing, how } => Some(Told::Settled { crossing, how }),
        })
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests;
