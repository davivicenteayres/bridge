use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::bundle::{Total, new_file, new_folder};
use super::parcel::{Incoming, PieceError};
use crate::peers::MachineId;

pub const PARTS_LIFE_SECONDS: u64 = 24 * 60 * 60;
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
    Receiving,
    Waking,
    Arrived,
    Dead,
    Paused,
    Released,
    Back,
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    Arrived,
    NeverArrives,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LedgerError {
    Dead,
    Finished,
    NotTheSame,
    OneAtATime,
    Unknown,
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
}

impl Ledger {
    pub fn at(folder: &Path) -> io::Result<Self> {
        if !folder.is_dir() {
            if let Some(parent) = folder.parent() {
                fs::create_dir_all(parent)?;
            }
            new_folder(folder)?;
        }
        Ok(Self {
            folder: folder.to_owned(),
        })
    }

    pub fn folder_of(&self, id: &CrossingId) -> PathBuf {
        self.folder.join(&id.0)
    }

    pub fn get(&self, id: &CrossingId) -> Result<Option<Crossing>, LedgerError> {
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

    pub fn all(&self) -> Result<Vec<Crossing>, LedgerError> {
        let mut all = Vec::new();
        for entry in fs::read_dir(&self.folder)? {
            let name = entry?.file_name();
            let Some(id) = name.to_str().and_then(CrossingId::new) else {
                continue;
            };
            all.extend(self.get(&id)?);
        }
        Ok(all)
    }

    pub fn receive(
        &self,
        id: &CrossingId,
        with: MachineId,
        agent: &str,
        total: Total,
        now: u64,
    ) -> Result<Incoming, LedgerError> {
        if let Some(known) = self.known(id, with)? {
            match known.phase {
                Phase::Receiving => {}
                Phase::Dead => return Err(LedgerError::Dead),
                _ => return Err(LedgerError::Finished),
            }
            if known.agent != agent || known.total != Some(total) {
                return Err(LedgerError::NotTheSame);
            }
        } else {
            let is_busy = self
                .all()?
                .iter()
                .any(|other| matches!(other.phase, Phase::Receiving | Phase::Waking));
            if is_busy {
                return Err(LedgerError::OneAtATime);
            }
            self.write(&Crossing {
                id: id.clone(),
                with,
                agent: agent.to_owned(),
                total: Some(total),
                phase: Phase::Receiving,
                since: now,
            })?;
        }
        Incoming::at(&self.folder_of(id).join(PARTS), total).map_err(LedgerError::Piece)
    }

    pub fn waking(&self, id: &CrossingId, with: MachineId, now: u64) -> Result<(), LedgerError> {
        self.step(id, with, &[Phase::Receiving], Phase::Waking, now)
    }

    pub fn arrived(&self, id: &CrossingId, with: MachineId, now: u64) -> Result<(), LedgerError> {
        self.step(id, with, &[Phase::Waking], Phase::Arrived, now)?;
        self.drop_parts(id)
    }

    pub fn fate(
        &self,
        id: &CrossingId,
        with: MachineId,
        agent: &str,
        now: u64,
    ) -> Result<Fate, LedgerError> {
        let Some(known) = self.known(id, with)? else {
            self.write(&Crossing {
                id: id.clone(),
                with,
                agent: agent.to_owned(),
                total: None,
                phase: Phase::Dead,
                since: now,
            })?;
            return Ok(Fate::NeverArrives);
        };
        match known.phase {
            Phase::Waking | Phase::Arrived => Ok(Fate::Arrived),
            Phase::Dead => Ok(Fate::NeverArrives),
            Phase::Receiving => {
                self.kill(known, now)?;
                Ok(Fate::NeverArrives)
            }
            Phase::Paused | Phase::Released | Phase::Back => Err(LedgerError::NotTheSame),
        }
    }

    pub fn paused(
        &self,
        id: &CrossingId,
        with: MachineId,
        agent: &str,
        now: u64,
    ) -> Result<(), LedgerError> {
        if self.known(id, with)?.is_some() {
            return Err(LedgerError::Finished);
        }
        if self
            .all()?
            .iter()
            .any(|other| other.phase == Phase::Paused && other.agent.eq_ignore_ascii_case(agent))
        {
            return Err(LedgerError::OneAtATime);
        }
        self.write(&Crossing {
            id: id.clone(),
            with,
            agent: agent.to_owned(),
            total: None,
            phase: Phase::Paused,
            since: now,
        })
    }

    pub fn weighed(
        &self,
        id: &CrossingId,
        with: MachineId,
        total: Total,
    ) -> Result<(), LedgerError> {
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
        let known = self.known(id, with)?.ok_or(LedgerError::Unknown)?;
        if known.total != Some(total) {
            return Err(LedgerError::NotTheSame);
        }
        self.step(id, with, &[Phase::Paused], Phase::Released, now)
    }

    pub fn back(&self, id: &CrossingId, with: MachineId, now: u64) -> Result<(), LedgerError> {
        self.step(id, with, &[Phase::Paused], Phase::Back, now)
    }

    pub fn sweep(&self, now: u64) -> Result<(), LedgerError> {
        for known in self.all()? {
            let is_old = now.saturating_sub(known.since) >= PARTS_LIFE_SECONDS;
            if known.phase == Phase::Receiving && is_old {
                self.kill(known, now)?;
            } else if matches!(known.phase, Phase::Dead | Phase::Arrived) {
                self.drop_parts(&known.id)?;
            }
        }
        Ok(())
    }

    pub fn forget(&self, with: MachineId, now: u64) -> Result<(), LedgerError> {
        for known in self.all()? {
            if known.with == with && known.phase == Phase::Receiving {
                self.kill(known, now)?;
            }
        }
        Ok(())
    }

    fn known(&self, id: &CrossingId, with: MachineId) -> Result<Option<Crossing>, LedgerError> {
        match self.get(id)? {
            Some(known) if known.with != with => Err(LedgerError::NotTheSame),
            known => Ok(known),
        }
    }

    fn step(
        &self,
        id: &CrossingId,
        with: MachineId,
        from: &[Phase],
        to: Phase,
        now: u64,
    ) -> Result<(), LedgerError> {
        let mut known = self.known(id, with)?.ok_or(LedgerError::Unknown)?;
        if known.phase == to {
            return Ok(());
        }
        if known.phase == Phase::Dead {
            return Err(LedgerError::Dead);
        }
        if !from.contains(&known.phase) {
            return Err(LedgerError::Finished);
        }
        known.phase = to;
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
        #[cfg(unix)]
        fs::File::open(&folder)?.sync_all()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
