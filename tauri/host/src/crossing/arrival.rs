use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::bundle::{BundleError, unpack};
use super::home::{Home, HomeError, Talk, TalkId};
use super::ledger::{Crossing, CrossingId, Fate, Ledger, LedgerError, Phase};
use super::parcel::{Incoming, PieceError};
use crate::peers::MachineId;

const LEAVING: &str = "leaving";
const CODE: &str = "code";
const UNPACKED: &str = "unpacked";
const UNPACKING: &str = "unpacking";
const TALKS_KEPT: &str = "conversas-guardadas";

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Landed {
    Wake(Talk, Option<PathBuf>),
    StaysAsleep,
}

pub struct Arrivals {
    ledger: Ledger,
    home: Home,
    preparing: Mutex<()>,
    turn: Mutex<()>,
    keeping: Mutex<()>,
}

impl Arrivals {
    pub fn open(folder: &Path, home: Home, now: u64) -> Result<Self, ArrivalError> {
        let arrivals = Self {
            ledger: Ledger::at(folder, now)?,
            home,
            preparing: Mutex::default(),
            turn: Mutex::default(),
            keeping: Mutex::default(),
        };
        for known in arrivals.ledger.readable()? {
            if arrivals.tidy(&known).is_err() {
                arrivals.ledger.is_stuck(&known.id)?;
            }
        }
        Ok(arrivals)
    }

    pub const fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    pub const fn home(&self) -> &Home {
        &self.home
    }

    pub fn leaving_of(&self, id: &CrossingId) -> PathBuf {
        self.ledger.folder_of(id).join(LEAVING)
    }

    pub fn drop_leaving(&self, id: &CrossingId) {
        drop(fs::remove_file(self.leaving_of(id)));
        drop(fs::remove_dir_all(self.code_of(id)));
    }

    pub fn code_of(&self, id: &CrossingId) -> PathBuf {
        self.ledger.folder_of(id).join(CODE)
    }

    pub fn unpacked_of(&self, id: &CrossingId) -> PathBuf {
        self.ledger.folder_of(id).join(UNPACKED)
    }

    pub fn keep(
        &self,
        id: &CrossingId,
        with: MachineId,
        at: u64,
        piece: &[u8],
    ) -> Result<u64, ArrivalError> {
        let _keeping = held(&self.keeping);
        let known = self.receiving(id, with)?;
        let total = known.total.ok_or(ArrivalError::NotReady)?;
        let parts = Incoming::at(&self.ledger.parts_of(id), total).map_err(ArrivalError::Piece)?;
        match parts.add(at, piece) {
            Err(PieceError::WrongPlace(have)) => Ok(have),
            kept => kept.map_err(ArrivalError::Piece),
        }
    }

    pub fn prepare(&self, id: &CrossingId, with: MachineId) -> Result<(), ArrivalError> {
        let _preparing = held(&self.preparing);
        let known = self.receiving(id, with)?;
        let folder = self.ledger.folder_of(id);
        let unpacking = folder.join(UNPACKING);
        let total = known.total.ok_or(ArrivalError::NotReady)?;
        Incoming::at(&self.ledger.parts_of(id), total)
            .and_then(|parts| parts.check())
            .map_err(ArrivalError::Piece)?;
        clear(&unpacking)?;
        unpack(&self.ledger.parts_of(id), &unpacking).map_err(ArrivalError::Bundle)?;
        let _turn = held(&self.turn);
        if let Err(why) = self.receiving(id, with) {
            clear(&unpacking)?;
            return Err(why);
        }
        clear(&folder.join(UNPACKED))?;
        Ok(fs::rename(&unpacking, folder.join(UNPACKED))?)
    }

    pub fn fits(
        &self,
        id: &CrossingId,
        with: MachineId,
        project: &Path,
    ) -> Result<(), ArrivalError> {
        let known = self.receiving(id, with)?;
        let talk = TalkId::new(&known.agent).ok_or(ArrivalError::NotReady)?;
        let unpacked = self.ledger.folder_of(id).join(UNPACKED);
        let aside = self.aside_of(&known)?;
        self.home
            .fits(&talk, project, &unpacked, aside.as_deref())?;
        Ok(())
    }

    pub fn land(
        &self,
        id: &CrossingId,
        with: MachineId,
        project: &Path,
        now: u64,
    ) -> Result<Landed, ArrivalError> {
        let _turn = held(&self.turn);
        let known = self.receiving(id, with)?;
        let talk = TalkId::new(&known.agent).ok_or(ArrivalError::NotReady)?;
        let folder = self.ledger.folder_of(id);
        let unpacked = folder.join(UNPACKED);
        if !unpacked.is_dir() {
            return Err(ArrivalError::NotReady);
        }
        let aside = self.aside_of(&known)?;
        let placed = self
            .home
            .place(&talk, project, &unpacked, &folder, aside.as_deref())?;
        match self.ledger.waking(id, with, now) {
            Ok(()) => Ok(Landed::Wake(placed.new, placed.aside)),
            Err(why) => self.not_woken(id, with, why, now),
        }
    }

    fn aside_of(&self, coming: &Crossing) -> Result<Option<PathBuf>, ArrivalError> {
        let (Some(data), true) = (
            self.ledger.folder().parent(),
            self.ledger.lost_one_of_two(&coming.agent)?,
        ) else {
            return Ok(None);
        };
        Ok(Some(data.join(TALKS_KEPT).join(coming.id.as_str())))
    }

    pub fn landed(
        &self,
        id: &CrossingId,
        with: MachineId,
        is_asleep: bool,
        now: u64,
    ) -> Result<(), ArrivalError> {
        let _turn = held(&self.turn);
        self.close(id, with, is_asleep, now)
    }

    pub fn fate(
        &self,
        id: &CrossingId,
        with: MachineId,
        agent: &str,
        now: u64,
    ) -> Result<Fate, ArrivalError> {
        let _turn = held(&self.turn);
        let fate = self.ledger.fate(id, with, agent, now)?;
        if fate == Fate::NeverArrives {
            drop(self.tidy_all());
        }
        Ok(fate)
    }

    pub fn sweep(&self, now: u64) -> Result<(), ArrivalError> {
        let _turn = held(&self.turn);
        let swept = self.ledger.sweep(now);
        self.tidy_all()?;
        Ok(swept?)
    }

    pub fn stop_receiving(&self, with: MachineId, now: u64) -> Result<(), ArrivalError> {
        let _turn = held(&self.turn);
        let stopped = self.ledger.stop_receiving(with, now);
        self.tidy_all()?;
        Ok(stopped?)
    }

    pub fn forget(&self, with: MachineId, now: u64) -> Result<(), ArrivalError> {
        let _turn = held(&self.turn);
        let forgotten = self.ledger.forget(with, now);
        for known in self.ledger.readable()? {
            if known.with == with {
                self.drop_leaving(&known.id);
            }
        }
        self.tidy_all()?;
        Ok(forgotten?)
    }

    fn not_woken(
        &self,
        id: &CrossingId,
        with: MachineId,
        why: LedgerError,
        now: u64,
    ) -> Result<Landed, ArrivalError> {
        let known = self.ledger.get(id)?.ok_or(LedgerError::Unknown)?;
        if known.phase == Phase::Waking {
            self.close(id, with, true, now)?;
            return Ok(Landed::StaysAsleep);
        }
        self.tidy(&known)?;
        Err(why.into())
    }

    fn close(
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

    fn tidy_all(&self) -> Result<(), ArrivalError> {
        let mut worst = Ok(());
        for known in self.ledger.readable()? {
            if !matches!(known.phase, Phase::Asked | Phase::Receiving) {
                worst = worst.and(self.tidy(&known));
            }
        }
        worst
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
            Phase::Asked | Phase::Receiving | Phase::Dead => self.home.put_back(&folder)?,
            Phase::Arrived | Phase::GaveWay => self.home.settle(&folder)?,
            Phase::Waking | Phase::Paused | Phase::Sent | Phase::Released | Phase::Back => {
                return Ok(());
            }
        }
        clear(&folder.join(UNPACKED))?;
        if let Ok(_idle) = self.preparing.try_lock() {
            clear(&folder.join(UNPACKING))?;
        }
        Ok(())
    }
}

fn held(lock: &Mutex<()>) -> MutexGuard<'_, ()> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

fn clear(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(why) if why.kind() != io::ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests;
