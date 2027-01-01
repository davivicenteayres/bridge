use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::bundle::{MAX_TOTAL, Total, new_file, new_folder};
use super::parcel::{Incoming, PieceError};
use crate::code::repo::Sha;
use crate::disk::lock_soon;
use crate::hands::AgentKind;
use crate::hands::stuck::MAY_STILL_GO;
use crate::peers::MachineId;

pub const PARTS_LIFE_SECONDS: u64 = 24 * 60 * 60;
const MOST_UNKNOWN: usize = 200;
const STUCK: &str = "stuck";
const PARTED: &str = "parted";
const STATE: &str = "state.json";
const PARTS: &str = "parts";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct CrossingId(String);

impl CrossingId {
    pub fn new(text: &str) -> Option<Self> {
        let is_one = text.len() == 32
            && text
                .bytes()
                .all(|digit| matches!(digit, b'0'..=b'9' | b'a'..=b'f'));
        is_one.then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for CrossingId {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::new(&text).ok_or_else(|| serde::de::Error::custom("not a crossing"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Asked,
    Receiving,
    Waking,
    Arrived,
    Dead,
    Paused,
    Sent,
    Released,
    Back,
    GaveWay,
}

impl Phase {
    fn holds_as(self, hold: Hold) -> bool {
        match hold {
            Hold::Free => false,
            Hold::Leaving => matches!(self, Self::Paused | Self::Sent),
            Hold::Left => matches!(self, Self::Released | Self::GaveWay),
        }
    }
    const fn is_coming(self) -> bool {
        matches!(self, Self::Asked | Self::Receiving | Self::Waking)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Proof {
    NeverArrives,
    NeverSent,
    ThePerson,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Crossing {
    pub id: CrossingId,
    pub with: MachineId,
    pub agent: String,
    pub total: Option<Total>,
    pub phase: Phase,
    pub since: u64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_asleep: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_woken: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back_by: Option<Proof>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub process: Option<Process>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<Code>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub landing: Option<Landing>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_brought: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_told: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stood: Option<Stood>,
    #[serde(default)]
    pub left_out: LeftOut,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_aside: Option<KeptAside>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_code: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub two: Option<Stands>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_talk: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stands {
    pub is_awake: bool,
    #[serde(default)]
    pub changed: Option<u64>,
    #[serde(default)]
    pub messages: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeptAside {
    pub folder: String,
    pub commit: Sha,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeftOut {
    #[serde(default)]
    pub why: Option<WhyLeftOut>,
    pub skips_permissions: bool,
    pub reads_outside: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WhyLeftOut {
    NotOpenFromOutside,
    ClaudeCodeWontRead,
    Through(MachineId),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Stood {
    pub folder: String,
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<String>>,
}

pub struct Stopped {
    pub process: Option<Process>,
    pub code: Code,
    pub stood: Option<Stood>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Process {
    pub pid: i64,
    pub started: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Code {
    Goes,
    AllSent,
    NotChecked,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Landing {
    pub kind: AgentKind,
    pub name: String,
    pub preset: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub creates: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub through: Option<MachineId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Free,
    Leaving,
    Left,
}

#[derive(Debug, Default)]
pub struct Holds(BTreeMap<String, Hold>);

impl Holds {
    fn in_order(all: &[Crossing]) -> Self {
        let mut holds = Holds::default();
        for known in all {
            let hold = holds.0.entry(known.agent.to_ascii_lowercase());
            let hold = hold.or_insert(Hold::Free);
            *hold = match known.phase {
                Phase::Paused | Phase::Sent => Hold::Leaving,
                _ if *hold == Hold::Leaving => Hold::Leaving,
                Phase::Released | Phase::GaveWay => Hold::Left,
                Phase::Arrived | Phase::Back => Hold::Free,
                Phase::Asked | Phase::Receiving | Phase::Waking | Phase::Dead => *hold,
            };
        }
        holds
    }

    pub fn of(&self, agent: &str) -> Hold {
        let hold = self.0.get(&agent.to_ascii_lowercase());
        hold.copied().unwrap_or(Hold::Free)
    }
}

impl Hold {
    pub fn keeps(self, is_alive: bool) -> bool {
        self == Self::Leaving || (self == Self::Left && !is_alive)
    }
}

impl Crossing {
    fn stayed_asleep_here(&self) -> bool {
        match self.phase {
            Phase::Back => !self.has_woken,
            Phase::Arrived => self.is_asleep && !self.has_woken,
            _ => false,
        }
    }

    pub fn were_two(&self) -> bool {
        let is_sure = match self.phase {
            Phase::GaveWay => true,
            Phase::Released => self.back_by == Some(Proof::ThePerson),
            _ => false,
        };
        is_sure || (self.two.is_some() && self.may_be_one_of_two())
    }

    fn may_be_one_of_two(&self) -> bool {
        match self.phase {
            Phase::Arrived | Phase::GaveWay => true,
            Phase::Back | Phase::Released => self.back_by == Some(Proof::ThePerson),
            _ => false,
        }
    }

    fn is_unknown(&self) -> bool {
        self.phase == Phase::Dead && self.total.is_none() && self.landing.is_none()
    }

    pub fn is_open(&self) -> bool {
        match self.phase {
            Phase::Sent => true,
            Phase::Asked | Phase::Receiving | Phase::Waking | Phase::Arrived | Phase::Dead => {
                self.is_brought && !self.is_told
            }
            Phase::Back => self.back_by == Some(Proof::ThePerson) && !self.is_told,
            Phase::Paused | Phase::Released | Phase::GaveWay => false,
        }
    }

    pub const fn is_leaving(&self) -> bool {
        matches!(self.phase, Phase::Paused | Phase::Sent | Phase::Back)
    }

    pub fn name(&self) -> Option<&str> {
        let landing = self.landing.as_ref().map(|it| it.name.as_str());
        landing.or_else(|| self.stood.as_ref()?.name.as_deref())
    }

    pub fn is_unfinished(&self) -> bool {
        self.is_open() || self.phase.is_coming() || self.phase == Phase::Paused
    }

    fn last_written(&self, folder: &Path) -> u64 {
        let written = fs::metadata(folder.join(PARTS)).and_then(|it| it.modified());
        let written = written.ok().filter(|_| self.phase.is_coming());
        let written = written.and_then(|it| it.duration_since(UNIX_EPOCH).ok());
        written.map_or(self.since, |it| self.since.max(it.as_secs()))
    }

    fn still_moves(&self, folder: &Path, advanced: u64, now: u64) -> bool {
        if !self.is_unfinished() || self.phase == Phase::Paused {
            return self.is_unfinished();
        }
        let last = self.last_written(folder).max(advanced);
        now.saturating_sub(last) < MAY_STILL_GO
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    Arrived,
    GaveWay,
    NeverArrives,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LedgerError {
    Dead,
    Finished,
    NotTheSame,
    OneAtATime,
    Unknown,
    NotProven,
    Full,
    AlreadyOpen,
    Piece(PieceError),
    Disk,
}

impl From<io::Error> for LedgerError {
    fn from(_: io::Error) -> Self {
        Self::Disk
    }
}

pub struct Ledger {
    folder: PathBuf,
    turn: Mutex<File>,
    closed_until: Mutex<Option<Instant>>,
}

impl Ledger {
    pub fn at(folder: &Path, now: u64) -> Result<Self, LedgerError> {
        if !folder.is_dir() {
            if let Some(parent) = folder.parent() {
                fs::create_dir_all(parent)?;
            }
            new_folder(folder)?;
        }
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(folder.join("lock"))?;
        match lock_soon(&lock) {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(LedgerError::AlreadyOpen),
            Err(TryLockError::Error(why)) => return Err(why.into()),
        }
        let ledger = Self {
            folder: folder.to_owned(),
            turn: Mutex::new(lock),
            closed_until: Mutex::default(),
        };
        for id in ledger.ids()? {
            match fs::remove_file(ledger.folder_of(&id).join(STUCK)) {
                Err(why) if why.kind() != io::ErrorKind::NotFound => return Err(why.into()),
                _ => {}
            }
        }
        for mut known in ledger.readable()? {
            if known.phase == Phase::Waking {
                known.phase = Phase::Arrived;
                known.is_asleep = true;
                known.since = now;
                ledger.write(&known)?;
            }
        }
        Ok(ledger)
    }

    fn is_closed(&self) -> bool {
        let until = self.closed_until.lock();
        let until = until.unwrap_or_else(PoisonError::into_inner);
        until.is_some_and(|it| Instant::now() < it)
    }

    pub fn closes_for(
        &self,
        time: Duration,
        now: u64,
        advanced: impl Fn(&Crossing) -> u64,
    ) -> Result<(), LedgerError> {
        let _turn = self.turn();
        let all = self.readable()?;
        if all
            .iter()
            .any(|it| it.still_moves(&self.folder_of(&it.id), advanced(it), now))
        {
            return Err(LedgerError::OneAtATime);
        }
        let until = self.closed_until.lock();
        *until.unwrap_or_else(PoisonError::into_inner) = Instant::now().checked_add(time);
        Ok(())
    }

    fn kept_at(folder: &Path) -> Option<Vec<(PathBuf, Crossing)>> {
        let Ok(inside) = fs::read_dir(folder) else {
            return (!folder.exists()).then(Vec::new);
        };
        let mut kept = Vec::new();
        for one in inside {
            let one = one.ok()?;
            let Some(id) = one.file_name().to_str().and_then(CrossingId::new) else {
                continue;
            };
            match fs::read(one.path().join(STATE)) {
                Ok(text) => {
                    let known = serde_json::from_slice::<Crossing>(&text).ok();
                    kept.push((one.path(), known.filter(|it| it.id == id)?));
                }
                Err(why) if why.kind() == io::ErrorKind::NotFound => {}
                Err(_) => return None,
            }
        }
        Some(kept)
    }

    pub fn unfinished_at(folder: &Path) -> Option<Vec<Crossing>> {
        let kept = Self::kept_at(folder)?.into_iter().map(|(_, known)| known);
        Some(kept.filter(Crossing::is_unfinished).collect())
    }

    pub fn in_the_way_at(
        folder: &Path,
        listed: &BTreeSet<MachineId>,
        now: u64,
    ) -> Option<Vec<Crossing>> {
        let kept = Self::kept_at(folder)?.into_iter();
        let stays = |(place, known): (PathBuf, Crossing)| {
            let may_be_told = listed.contains(&known.with);
            let holds = match known.phase {
                Phase::Paused | Phase::Sent => true,
                _ if !known.is_unfinished() => false,
                Phase::Dead | Phase::Arrived | Phase::Back => may_be_told,
                _ => known.still_moves(&place, known.since, now) || may_be_told && known.is_open(),
            };
            holds.then_some(known)
        };
        Some(kept.filter_map(stays).collect())
    }

    pub fn has_none_open_at(folder: &Path, now: u64) -> bool {
        Self::kept_at(folder).is_some_and(|all| {
            !all.iter()
                .any(|(place, known)| known.still_moves(place, known.since, now))
        })
    }

    pub fn is_all_read_at(folder: &Path) -> Result<bool, LedgerError> {
        let lock = match File::open(folder.join("lock")) {
            Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(!folder.exists()),
            lock => lock?,
        };
        match lock_soon(&lock) {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(LedgerError::AlreadyOpen),
            Err(TryLockError::Error(why)) => return Err(why.into()),
        }
        Ok(Self::kept_at(folder).is_some())
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn folder_of(&self, id: &CrossingId) -> PathBuf {
        self.folder.join(&id.0)
    }

    fn turn(&self) -> MutexGuard<'_, File> {
        self.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn parts_of(&self, id: &CrossingId) -> PathBuf {
        self.folder_of(id).join(PARTS)
    }

    pub fn get(&self, id: &CrossingId) -> Result<Option<Crossing>, LedgerError> {
        let _turn = self.turn();
        self.read(id)
    }

    pub fn all(&self) -> Result<Vec<Crossing>, LedgerError> {
        let _turn = self.turn();
        self.read_all()
    }

    pub fn set_unreadable_aside(&self) -> Result<usize, LedgerError> {
        let _turn = self.turn();
        let mut aside = 0;
        for id in self.ids()? {
            if self.read(&id).is_err() {
                fs::rename(self.folder_of(&id), self.aside(&id))?;
                sync_folder(&self.folder)?;
                aside += 1;
            }
        }
        Ok(aside)
    }

    pub(super) fn is_stuck(&self, id: &CrossingId) -> Result<(), LedgerError> {
        let _turn = self.turn();
        let folder = self.folder_of(id);
        new_file(&folder.join(STUCK))?.sync_all()?;
        Ok(sync_folder(&folder)?)
    }

    pub fn unreadable(&self) -> Result<usize, LedgerError> {
        let _turn = self.turn();
        let ids = self.ids()?;
        Ok(ids.iter().filter(|id| self.read(id).is_err()).count())
    }

    fn aside(&self, id: &CrossingId) -> PathBuf {
        self.folder.join(format!("unreadable-{}", id.0))
    }

    fn read(&self, id: &CrossingId) -> Result<Option<Crossing>, LedgerError> {
        if self.aside(id).exists() || self.folder_of(id).join(STUCK).exists() {
            return Err(LedgerError::Disk);
        }
        match fs::read(self.folder_of(id).join(STATE)) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .ok()
                .filter(|known: &Crossing| known.id == *id)
                .map(Some)
                .ok_or(LedgerError::Disk),
            Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(LedgerError::Disk),
        }
    }

    fn ids(&self) -> Result<Vec<CrossingId>, LedgerError> {
        let mut ids = Vec::new();
        for entry in fs::read_dir(&self.folder)? {
            let name = entry?.file_name();
            ids.extend(name.to_str().and_then(CrossingId::new));
        }
        Ok(ids)
    }

    fn read_all(&self) -> Result<Vec<Crossing>, LedgerError> {
        let ids = self.ids()?;
        let all: Result<Vec<_>, _> = ids.iter().map(|id| self.read(id)).collect();
        Ok(all?.into_iter().flatten().collect())
    }

    pub(super) fn readable(&self) -> Result<Vec<Crossing>, LedgerError> {
        let ids = self.ids()?;
        Ok(ids
            .iter()
            .filter_map(|id| self.read(id).ok().flatten())
            .collect())
    }

    pub fn receive(
        &self,
        id: &CrossingId,
        with: MachineId,
        agent: &str,
        total: Total,
        landing: Option<Landing>,
        now: u64,
    ) -> Result<Incoming, LedgerError> {
        if total.bytes == 0 || total.bytes > MAX_TOTAL {
            return Err(LedgerError::Piece(PieceError::TooMuch));
        }
        let _turn = self.turn();
        if let Some(known) = self.known(id, with)? {
            match known.phase {
                Phase::Receiving if !known.is_brought => {}
                Phase::Dead => return Err(LedgerError::Dead),
                _ => return Err(LedgerError::Finished),
            }
            if known.agent != agent || known.total != Some(total) || known.landing != landing {
                return Err(LedgerError::NotTheSame);
            }
        } else {
            let is_busy = self.read_all()?.iter().any(|other| other.phase.is_coming());
            if is_busy || self.is_closed() {
                return Err(LedgerError::OneAtATime);
            }
            self.write(&Crossing {
                id: id.clone(),
                with,
                agent: agent.to_owned(),
                total: Some(total),
                phase: Phase::Receiving,
                since: now,
                is_asleep: false,
                has_woken: false,
                back_by: None,
                process: None,
                code: None,
                landing,
                is_brought: false,
                is_told: false,
                stood: None,
                left_out: LeftOut::default(),
                kept_aside: None,
                has_code: false,
                two: None,
                kept_talk: None,
            })?;
        }
        Incoming::at(&self.folder_of(id).join(PARTS), total).map_err(LedgerError::Piece)
    }

    pub fn asking(
        &self,
        id: &CrossingId,
        with: MachineId,
        agent: &str,
        landing: Landing,
        now: u64,
    ) -> Result<(), LedgerError> {
        let _turn = self.turn();
        if self.known(id, with)?.is_some() {
            return Err(LedgerError::Finished);
        }
        if self.is_closed() || self.read_all()?.iter().any(|other| other.phase.is_coming()) {
            return Err(LedgerError::OneAtATime);
        }
        self.write(&Crossing {
            id: id.clone(),
            with,
            agent: agent.to_owned(),
            total: None,
            phase: Phase::Asked,
            since: now,
            is_asleep: false,
            has_woken: false,
            back_by: None,
            process: None,
            code: None,
            landing: Some(landing),
            is_brought: true,
            is_told: false,
            stood: None,
            left_out: LeftOut::default(),
            kept_aside: None,
            has_code: false,
            two: None,
            kept_talk: None,
        })
    }

    pub fn asked(
        &self,
        id: &CrossingId,
        with: MachineId,
        total: Total,
        through: Option<MachineId>,
        now: u64,
    ) -> Result<Incoming, LedgerError> {
        if total.bytes == 0 || total.bytes > MAX_TOTAL {
            return Err(LedgerError::Piece(PieceError::TooMuch));
        }
        let _turn = self.turn();
        self.step(id, with, &[Phase::Asked], now, |known| {
            known.phase = Phase::Receiving;
            known.total = Some(total);
            if let Some(landing) = &mut known.landing {
                landing.through = through;
            }
        })?;
        Incoming::at(&self.folder_of(id).join(PARTS), total).map_err(LedgerError::Piece)
    }

    pub fn opens_without(&self, id: &CrossingId, left_out: LeftOut) -> Result<(), LedgerError> {
        let _turn = self.turn();
        let mut known = self.read(id)?.ok_or(LedgerError::Unknown)?;
        known.left_out = left_out;
        self.write(&known)
    }

    fn note(&self, id: &CrossingId, change: impl FnOnce(&mut Crossing)) -> Result<(), LedgerError> {
        let _turn = self.turn();
        let mut known = self.read(id)?.ok_or(LedgerError::Unknown)?;
        change(&mut known);
        self.write(&known)
    }

    pub fn kept_aside(&self, id: &CrossingId, kept: Option<KeptAside>) -> Result<(), LedgerError> {
        let _turn = self.turn();
        let mut known = self.read(id)?.ok_or(LedgerError::Unknown)?;
        known.kept_aside = kept;
        self.write(&known)
    }

    pub fn has_code(&self, id: &CrossingId) -> Result<(), LedgerError> {
        let _turn = self.turn();
        let mut known = self.read(id)?.ok_or(LedgerError::Unknown)?;
        known.has_code = true;
        self.write(&known)
    }

    pub fn told(&self, id: &CrossingId) -> Result<(), LedgerError> {
        let _turn = self.turn();
        let mut known = self.read(id)?.ok_or(LedgerError::Unknown)?;
        known.is_told = true;
        self.write(&known)
    }

    pub fn all_readable(&self) -> Result<Vec<Crossing>, LedgerError> {
        let _turn = self.turn();
        self.readable()
    }

    pub(super) fn waking(
        &self,
        id: &CrossingId,
        with: MachineId,
        now: u64,
    ) -> Result<(), LedgerError> {
        let _turn = self.turn();
        self.step(id, with, &[Phase::Receiving], now, |known| {
            known.phase = Phase::Waking;
        })
    }

    pub(super) fn arrived(
        &self,
        id: &CrossingId,
        with: MachineId,
        is_asleep: bool,
        now: u64,
    ) -> Result<(), LedgerError> {
        let _turn = self.turn();
        self.step(id, with, &[Phase::Waking], now, |known| {
            known.phase = Phase::Arrived;
            known.is_asleep = is_asleep;
        })?;
        self.drop_parts(id)
    }

    pub(super) fn fate(
        &self,
        id: &CrossingId,
        with: MachineId,
        agent: &str,
        now: u64,
    ) -> Result<Fate, LedgerError> {
        let _turn = self.turn();
        let Some(known) = self.known(id, with)? else {
            let all = self.read_all()?;
            let unknown = all
                .iter()
                .filter(|other| other.with == with && other.is_unknown());
            if unknown.count() >= MOST_UNKNOWN {
                return Err(LedgerError::Full);
            }
            self.write(&Crossing {
                id: id.clone(),
                with,
                agent: agent.to_owned(),
                total: None,
                phase: Phase::Dead,
                since: now,
                is_asleep: false,
                has_woken: false,
                back_by: None,
                process: None,
                code: None,
                landing: None,
                is_brought: false,
                is_told: false,
                stood: None,
                left_out: LeftOut::default(),
                kept_aside: None,
                has_code: false,
                two: None,
                kept_talk: None,
            })?;
            return Ok(Fate::NeverArrives);
        };
        match known.phase {
            Phase::Waking | Phase::Arrived => Ok(Fate::Arrived),
            Phase::GaveWay => Ok(Fate::GaveWay),
            Phase::Dead => Ok(Fate::NeverArrives),
            Phase::Asked | Phase::Receiving => {
                self.kill(known, now)?;
                Ok(Fate::NeverArrives)
            }
            Phase::Paused | Phase::Sent | Phase::Released | Phase::Back => {
                Err(LedgerError::NotTheSame)
            }
        }
    }

    pub fn holds(&self) -> Result<Holds, LedgerError> {
        let mut all = self.all()?;
        all.sort_by_key(|known| known.since);
        Ok(Holds::in_order(&all))
    }

    pub fn shown(&self, most: usize) -> Result<Vec<Crossing>, LedgerError> {
        let mut all = self.all_readable()?;
        all.sort_by_key(|known| known.since);
        let holds = Holds::in_order(&all);
        let mut seen = BTreeSet::new();
        let (mut wants_the_person, mut past) = (Vec::new(), Vec::new());
        for known in all.into_iter().rev() {
            let agent = known.agent.to_ascii_lowercase();
            let hold = holds.of(&agent);
            let is_the_one = !seen.contains(&agent)
                && if hold == Hold::Free {
                    !known.phase.is_coming() && known.phase != Phase::Dead
                } else {
                    known.phase.holds_as(hold)
                };
            if is_the_one {
                seen.insert(agent);
            }
            let is_stuck = is_the_one && (hold != Hold::Free || known.stayed_asleep_here());
            if known.is_open() || known.phase.is_coming() || is_stuck {
                wants_the_person.push(known);
            } else if known.phase != Phase::Dead {
                past.push(known);
            }
        }
        wants_the_person.append(&mut past);
        wants_the_person.truncate(most);
        Ok(wants_the_person)
    }

    pub fn paused(
        &self,
        id: &CrossingId,
        with: MachineId,
        agent: &str,
        stopped: Stopped,
        now: u64,
    ) -> Result<(), LedgerError> {
        let _turn = self.turn();
        if self.known(id, with)?.is_some() {
            return Err(LedgerError::Finished);
        }
        let is_busy = self.read_all()?.iter().any(|other| {
            matches!(other.phase, Phase::Paused | Phase::Sent)
                && other.agent.eq_ignore_ascii_case(agent)
        });
        if is_busy || self.is_closed() {
            return Err(LedgerError::OneAtATime);
        }
        self.write(&Crossing {
            id: id.clone(),
            with,
            agent: agent.to_owned(),
            total: None,
            phase: Phase::Paused,
            since: now,
            is_asleep: false,
            has_woken: false,
            back_by: None,
            process: stopped.process,
            code: Some(stopped.code),
            landing: None,
            is_brought: false,
            is_told: false,
            stood: stopped.stood,
            left_out: LeftOut::default(),
            kept_aside: None,
            has_code: false,
            two: None,
            kept_talk: None,
        })
    }

    pub fn weighed(
        &self,
        id: &CrossingId,
        with: MachineId,
        total: Total,
    ) -> Result<(), LedgerError> {
        let _turn = self.turn();
        let mut known = self.known(id, with)?.ok_or(LedgerError::Unknown)?;
        if known.phase != Phase::Paused || known.total.is_some_and(|before| before != total) {
            return Err(LedgerError::NotTheSame);
        }
        known.total = Some(total);
        self.write(&known)
    }

    pub fn release(
        &self,
        id: &CrossingId,
        with: MachineId,
        total: Total,
        now: u64,
    ) -> Result<(), LedgerError> {
        let _turn = self.turn();
        let known = self.known(id, with)?.ok_or(LedgerError::Unknown)?;
        if known.total != Some(total) {
            return Err(LedgerError::NotTheSame);
        }
        if known.phase == Phase::Released {
            return Ok(());
        }
        self.step(id, with, &[Phase::Sent], now, |known| {
            known.phase = Phase::Released;
        })
    }

    pub fn stopped_after_coming_back(
        &self,
        id: &CrossingId,
        with: MachineId,
        total: Total,
        now: u64,
    ) -> Result<(), LedgerError> {
        let _turn = self.turn();
        let known = self.known(id, with)?.ok_or(LedgerError::Unknown)?;
        if known.back_by != Some(Proof::ThePerson) || known.total != Some(total) {
            return Err(LedgerError::NotTheSame);
        }
        if known.phase == Phase::Released {
            return Ok(());
        }
        let now = self.keeps_its_place(&known, now)?;
        self.step(id, with, &[Phase::Back], now, |known| {
            known.phase = Phase::Released;
        })
    }

    pub fn holding(&self, agent: &str) -> Result<Option<Crossing>, LedgerError> {
        let hold = self.holds()?.of(agent);
        let mut all = self.of(agent)?;
        if hold != Hold::Free {
            all.retain(|known| known.phase.holds_as(hold));
            return Ok(all.pop());
        }
        all.retain(|known| {
            !matches!(
                known.phase,
                Phase::Asked | Phase::Receiving | Phase::Waking | Phase::Dead
            )
        });
        Ok(all.pop().filter(Crossing::stayed_asleep_here))
    }

    pub fn all_through(&self, agent: &str) -> Result<Vec<MachineId>, LedgerError> {
        let mut seen = Vec::new();
        for known in self.of(agent)?.into_iter().rev() {
            let through = known.landing.and_then(|it| it.through);
            seen.extend(through.filter(|it| !seen.contains(it)));
        }
        Ok(seen)
    }

    pub fn through_other_than(
        &self,
        agent: &str,
        machine: Option<MachineId>,
    ) -> Result<Option<MachineId>, LedgerError> {
        let all = self.all_through(agent)?;
        Ok(all.into_iter().find(|it| Some(*it) != machine))
    }

    fn of(&self, agent: &str) -> Result<Vec<Crossing>, LedgerError> {
        let mut all = self.all()?;
        all.retain(|known| known.agent.eq_ignore_ascii_case(agent));
        all.sort_by_key(|known| known.since);
        Ok(all)
    }

    pub fn woke(&self, id: &CrossingId, with: MachineId) -> Result<(), LedgerError> {
        let _turn = self.turn();
        let mut known = self.known(id, with)?.ok_or(LedgerError::Unknown)?;
        if known.has_woken {
            return Ok(());
        }
        known.has_woken = true;
        self.write(&known)
    }

    pub fn the_person_wants_it_here(
        &self,
        id: &CrossingId,
        with: MachineId,
        now: u64,
    ) -> Result<(), LedgerError> {
        let _turn = self.turn();
        let from = [
            Phase::Sent,
            Phase::Released,
            Phase::GaveWay,
            Phase::Back,
            Phase::Arrived,
        ];
        self.step(id, with, &from, now, |known| {
            known.is_told = false;
            known.has_woken = false;
            if matches!(known.phase, Phase::GaveWay | Phase::Arrived) {
                known.phase = Phase::Arrived;
                known.is_asleep = true;
            } else {
                known.phase = Phase::Back;
                known.back_by = Some(Proof::ThePerson);
            }
        })
    }

    pub fn last_written(&self, known: &Crossing) -> u64 {
        known.last_written(&self.folder_of(&known.id))
    }

    pub fn lets_go(&self, id: &CrossingId, now: u64) -> Result<bool, LedgerError> {
        let _turn = self.turn();
        let Some(mut known) = self.read(id)?.filter(|it| it.phase == Phase::Sent) else {
            return Ok(false);
        };
        known.phase = Phase::Back;
        known.back_by = Some(Proof::ThePerson);
        known.has_woken = false;
        known.is_told = true;
        known.since = now;
        self.write(&known)?;
        Ok(true)
    }

    pub fn gave_way(&self, id: &CrossingId, with: MachineId, now: u64) -> Result<(), LedgerError> {
        let _turn = self.turn();
        let known = self.known(id, with)?.ok_or(LedgerError::Unknown)?;
        if known.phase == Phase::GaveWay {
            return Ok(());
        }
        let now = self.keeps_its_place(&known, now)?;
        self.step(id, with, &[Phase::Arrived], now, |known| {
            known.phase = Phase::GaveWay;
        })
    }

    pub fn gave_up(&self, id: &CrossingId, with: MachineId, now: u64) -> Result<(), LedgerError> {
        let _turn = self.turn();
        let known = self.known(id, with)?.ok_or(LedgerError::Unknown)?;
        match known.phase {
            Phase::GaveWay | Phase::Released => Ok(()),
            _ => self.step(id, with, &[Phase::Arrived, Phase::Back], now, |known| {
                known.phase = if known.phase == Phase::Arrived {
                    Phase::GaveWay
                } else {
                    Phase::Released
                };
            }),
        }
    }

    fn keeps_its_place(&self, known: &Crossing, now: u64) -> Result<u64, LedgerError> {
        let is_latest = is_latest(known, &self.read_all()?);
        Ok(if is_latest { now } else { known.since })
    }

    pub fn is_the_latest(&self, known: &Crossing) -> Result<bool, LedgerError> {
        Ok(is_latest(known, &self.all()?))
    }

    pub fn lost_one_of_two(&self, agent: &str) -> Result<bool, LedgerError> {
        let all = self.all()?;
        Ok(all.iter().any(|known| {
            matches!(known.phase, Phase::GaveWay | Phase::Released)
                && known.agent.eq_ignore_ascii_case(agent)
                && known.were_two()
                && is_latest(known, &all)
        }))
    }

    pub fn kept_talk(&self, id: &CrossingId, folder: Option<String>) -> Result<(), LedgerError> {
        self.note(id, |known| known.kept_talk = folder)
    }

    pub fn there_are_two(
        &self,
        id: &CrossingId,
        with: MachineId,
        other: Stands,
    ) -> Result<(), LedgerError> {
        let _turn = self.turn();
        let mut known = self.known(id, with)?.ok_or(LedgerError::Unknown)?;
        if !known.may_be_one_of_two() {
            return Err(LedgerError::Finished);
        }
        if known.two == Some(other) {
            return Ok(());
        }
        known.two = Some(other);
        self.write(&known)
    }

    pub fn went_elsewhere(&self, id: &CrossingId) -> Result<(), LedgerError> {
        self.note(id, |known| known.two = None)
    }

    pub fn parted_at(&self, id: &CrossingId, bytes: u64) -> Result<(), LedgerError> {
        Ok(fs::write(
            self.folder_of(id).join(PARTED),
            bytes.to_string(),
        )?)
    }

    pub fn parted(&self, id: &CrossingId) -> Option<u64> {
        let text = fs::read_to_string(self.folder_of(id).join(PARTED)).ok()?;
        text.trim().parse().ok()
    }

    pub fn comes_back_with(&self, id: &CrossingId, options: &[String]) -> Result<(), LedgerError> {
        self.note(id, |known| {
            if let Some(stood) = &mut known.stood {
                stood.options = Some(options.to_vec());
            }
        })
    }

    pub fn sent(&self, id: &CrossingId, with: MachineId, now: u64) -> Result<(), LedgerError> {
        let _turn = self.turn();
        let known = self.known(id, with)?.ok_or(LedgerError::Unknown)?;
        if known.total.is_none() {
            return Err(LedgerError::NotTheSame);
        }
        if known.phase == Phase::Sent {
            return Ok(());
        }
        self.step(id, with, &[Phase::Paused], now, |known| {
            known.phase = Phase::Sent;
        })
    }

    pub fn back(
        &self,
        id: &CrossingId,
        with: MachineId,
        proof: Option<Proof>,
        now: u64,
    ) -> Result<(), LedgerError> {
        let _turn = self.turn();
        let known = self.known(id, with)?.ok_or(LedgerError::Unknown)?;
        match (known.phase, proof) {
            (Phase::Back, _) => return Ok(()),
            (Phase::Sent, None) => return Err(LedgerError::NotProven),
            _ => {}
        }
        self.step(id, with, &[Phase::Paused, Phase::Sent], now, |known| {
            known.phase = Phase::Back;
            known.back_by = proof;
        })
    }

    pub(super) fn sweep(&self, now: u64) -> Result<(), LedgerError> {
        let _turn = self.turn();
        self.for_each_readable(|known| {
            let is_old = now.saturating_sub(known.since) >= PARTS_LIFE_SECONDS;
            match known.phase {
                Phase::Asked | Phase::Receiving if is_old => self.kill(known, now),
                Phase::Dead | Phase::Arrived => self.drop_parts(&known.id),
                _ => Ok(()),
            }
        })
    }

    pub(super) fn stop_receiving(&self, with: MachineId, now: u64) -> Result<(), LedgerError> {
        self.drop_of(with, false, now)
    }

    pub(super) fn forget(&self, with: MachineId, now: u64) -> Result<(), LedgerError> {
        self.drop_of(with, true, now)
    }

    fn drop_of(&self, with: MachineId, for_good: bool, now: u64) -> Result<(), LedgerError> {
        let _turn = self.turn();
        self.for_each_readable(|known| {
            if known.with != with {
                return Ok(());
            }
            if for_good && known.is_unknown() {
                return Ok(fs::remove_dir_all(self.folder_of(&known.id))?);
            }
            if matches!(known.phase, Phase::Asked | Phase::Receiving) {
                return self.kill(known, now);
            }
            Ok(())
        })
    }

    fn for_each_readable(
        &self,
        mut act: impl FnMut(Crossing) -> Result<(), LedgerError>,
    ) -> Result<(), LedgerError> {
        let mut worst = Ok(());
        for id in self.ids()? {
            let done = self
                .read(&id)
                .and_then(|known| known.map_or(Ok(()), &mut act));
            worst = worst.and(done);
        }
        worst
    }

    fn known(&self, id: &CrossingId, with: MachineId) -> Result<Option<Crossing>, LedgerError> {
        match self.read(id)? {
            Some(known) if known.with != with => Err(LedgerError::NotTheSame),
            known => Ok(known),
        }
    }

    fn step(
        &self,
        id: &CrossingId,
        with: MachineId,
        from: &[Phase],
        now: u64,
        change: impl FnOnce(&mut Crossing),
    ) -> Result<(), LedgerError> {
        let mut known = self.known(id, with)?.ok_or(LedgerError::Unknown)?;
        if known.phase == Phase::Dead {
            return Err(LedgerError::Dead);
        }
        if !from.contains(&known.phase) {
            return Err(LedgerError::Finished);
        }
        change(&mut known);
        known.since = now;
        self.write(&known)
    }

    fn kill(&self, mut known: Crossing, now: u64) -> Result<(), LedgerError> {
        known.phase = Phase::Dead;
        known.since = now;
        self.write(&known)?;
        self.drop_parts(&known.id)
    }

    fn drop_parts(&self, id: &CrossingId) -> Result<(), LedgerError> {
        match fs::remove_file(self.folder_of(id).join(PARTS)) {
            Err(why) if why.kind() != io::ErrorKind::NotFound => Err(LedgerError::Disk),
            _ => Ok(()),
        }
    }

    fn write(&self, known: &Crossing) -> Result<(), LedgerError> {
        let folder = self.folder_of(&known.id);
        if !folder.is_dir() {
            new_folder(&folder)?;
            sync_folder(&self.folder)?;
        }
        let next = folder.join("state.next");
        if next.exists() {
            fs::remove_file(&next)?;
        }
        let bytes = serde_json::to_vec(known).map_err(|_| LedgerError::Disk)?;
        let mut file = new_file(&next)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&next, folder.join(STATE))?;
        Ok(sync_folder(&folder)?)
    }
}

fn is_latest(known: &Crossing, all: &[Crossing]) -> bool {
    !all.iter().any(|other| {
        let is_settled = !other.phase.is_coming() && other.phase != Phase::Dead;
        other.id != known.id
            && other.agent.eq_ignore_ascii_case(&known.agent)
            && is_settled
            && other.since >= known.since
    })
}

#[cfg(unix)]
pub fn sync_folder(folder: &Path) -> io::Result<()> {
    File::open(folder)?.sync_all()
}

#[cfg(not(unix))]
pub const fn sync_folder(_folder: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod kept_by_earlier {
    use super::*;
    use crate::frozen;
    use crate::order::Base64Bytes;

    #[test]
    fn a_move_left_halfway_by_every_earlier_bridge_still_reads() {
        let now = Crossing {
            id: CrossingId::new(&"a".repeat(32)).unwrap(),
            with: MachineId::new([2; 32]),
            agent: "4c86d518-b982-4015-a022-6f47f914e501".to_owned(),
            total: Some(Total {
                bytes: 10,
                sha256: Base64Bytes([3; 32]),
            }),
            phase: Phase::Paused,
            since: 1_000_000,
            is_asleep: true,
            has_woken: true,
            back_by: Some(Proof::ThePerson),
            process: Some(Process {
                pid: 4242,
                started: Some("7".to_owned()),
            }),
            code: Some(Code::Goes),
            landing: Some(Landing {
                kind: AgentKind::Claude,
                name: "docs-1".to_owned(),
                preset: "docs".to_owned(),
                project: Some("side-project".to_owned()),
                creates: true,
                through: Some(MachineId::new([5; 32])),
            }),
            is_brought: true,
            is_told: true,
            stood: Some(Stood {
                folder: "/Users/dev/code/side-project".to_owned(),
                name: Some("docs-1".to_owned()),
                options: Some(vec!["--model".to_owned(), "haiku".to_owned()]),
            }),
            left_out: LeftOut {
                why: Some(WhyLeftOut::Through(MachineId::new([5; 32]))),
                skips_permissions: true,
                reads_outside: true,
            },
            kept_aside: Some(KeptAside {
                folder: "/Users/dev/code/side-project".to_owned(),
                commit: Sha::new(&"ab".repeat(20)).unwrap(),
            }),
            has_code: true,
            two: Some(Stands {
                is_awake: true,
                changed: Some(1_000_000),
                messages: Some(3),
            }),
            kept_talk: Some("/Users/dev/conversas-guardadas/docs-1".to_owned()),
        };
        frozen::still_reads("crossing", &now);
        let words = [
            ("phase", frozen::words::<Phase>()),
            ("proof", frozen::words::<Proof>()),
            ("code", frozen::words::<Code>()),
            ("whyLeftOut", frozen::words::<WhyLeftOut>()),
            ("kind", frozen::words::<AgentKind>()),
        ];
        frozen::still_says("crossing-words", &words);
    }
}
