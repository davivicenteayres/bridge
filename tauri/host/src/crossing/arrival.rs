use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::bundle::{BundleError, unpack};
use super::home::{Home, HomeError, Talk, TalkId};
use super::ledger::{Crossing, CrossingId, Ledger, LedgerError, Phase};
use super::parcel::{Incoming, PieceError};
use crate::peers::MachineId;

const UNPACKED: &str = "unpacked";

#[derive(Debug)]
pub enum ArrivalError {
    Ledger(LedgerError),
    Home(HomeError),
    Bundle(BundleError),
    Piece(PieceError),
    NotReady,
}

impl From<LedgerError> for ArrivalError {
    fn from(why: LedgerError) -> Self {
        Self::Ledger(why)
    }
}

impl From<HomeError> for ArrivalError {
    fn from(why: HomeError) -> Self {
        Self::Home(why)
    }
}

impl From<io::Error> for ArrivalError {
    fn from(why: io::Error) -> Self {
        Self::Home(HomeError::Disk(why))
    }
}

pub struct Arrivals {
    ledger: Ledger,
    home: Home,
}

impl Arrivals {
    pub fn open(folder: &Path, home: Home, now: u64) -> Result<Self, ArrivalError> {
        let arrivals = Self {
            ledger: Ledger::at(folder, now)?,
            home,
        };
        for known in arrivals.ledger.readable()? {
            arrivals.tidy(&known)?;
        }
        Ok(arrivals)
    }

    pub const fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    pub const fn home(&self) -> &Home {
        &self.home
    }

    pub fn prepare(&self, id: &CrossingId, with: MachineId) -> Result<(), ArrivalError> {
        let known = self.receiving(id, with)?;
        let folder = self.ledger.folder_of(id);
        let total = known.total.ok_or(ArrivalError::NotReady)?;
        Incoming::at(&self.ledger.parts_of(id), total)
            .and_then(|parts| parts.check())
            .map_err(ArrivalError::Piece)?;
        clear(&folder.join(UNPACKED))?;
        unpack(&self.ledger.parts_of(id), &folder.join(UNPACKED)).map_err(ArrivalError::Bundle)
    }

    pub fn land(
        &self,
        id: &CrossingId,
        with: MachineId,
        project: &Path,
        now: u64,
    ) -> Result<Talk, ArrivalError> {
        let known = self.receiving(id, with)?;
        let talk = TalkId::new(&known.agent).ok_or(ArrivalError::NotReady)?;
        let folder = self.ledger.folder_of(id);
        let unpacked = folder.join(UNPACKED);
        if !unpacked.is_dir() {
            return Err(ArrivalError::NotReady);
        }
        let placed = self.home.place(&talk, project, &unpacked, &folder)?;
        if let Err(why) = self.ledger.waking(id, with, now) {
            if let Ok(Some(known)) = self.ledger.get(id) {
                self.tidy(&known)?;
            }
            return Err(why.into());
        }
        Ok(placed)
    }

    pub fn landed(
        &self,
        id: &CrossingId,
        with: MachineId,
        is_asleep: bool,
        now: u64,
    ) -> Result<(), ArrivalError> {
        self.ledger.arrived(id, with, is_asleep, now)?;
        let known = self.ledger.get(id)?.ok_or(LedgerError::Unknown)?;
        self.tidy(&known)
    }

    fn receiving(&self, id: &CrossingId, with: MachineId) -> Result<Crossing, ArrivalError> {
        self.ledger
            .get(id)?
            .filter(|known| known.with == with && known.phase == Phase::Receiving)
            .ok_or(ArrivalError::NotReady)
    }

    fn tidy(&self, known: &Crossing) -> Result<(), ArrivalError> {
        let folder: PathBuf = self.ledger.folder_of(&known.id);
        match known.phase {
            Phase::Receiving | Phase::Dead => self.home.put_back(&folder)?,
            Phase::Arrived => self.home.settle(&folder)?,
            Phase::Waking | Phase::Paused | Phase::Sent | Phase::Released | Phase::Back => {
                return Ok(());
            }
        }
        Ok(clear(&folder.join(UNPACKED))?)
    }
}

fn clear(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(why) if why.kind() != io::ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests;
