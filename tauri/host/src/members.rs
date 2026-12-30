use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::joining::{JoinKeys, delete_left_keys};
use crate::peers::{MachineId, Peer};
use crate::roster::{Roster, RosterError};

pub type Transcript = [u8; 32];
pub type TellControllers = Box<dyn Fn(BTreeSet<MachineId>) + Send + Sync>;

pub trait Members: Send + Sync {
    fn waiting(&self, now: u64) -> Vec<MachineId>;
    fn transcript_of(&self, machine: MachineId) -> Option<Transcript>;
    fn met(&self, machine: MachineId, said: &Transcript, now: u64) -> Result<Peer, RosterError>;
    fn leave(&self, machine: MachineId, how: Leaving) -> Result<Vec<MachineId>, RosterError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaving {
    Forgotten,
    TakenOut,
}

pub struct Book<K> {
    list: Arc<Mutex<Roster<K>>>,
    tell: TellControllers,
}

impl<K: JoinKeys + Send> Book<K> {
    pub fn new(list: Arc<Mutex<Roster<K>>>, tell: TellControllers) -> Self {
        let book = Self { list, tell };
        (book.tell)(book.list().controllers());
        book
    }

    fn list(&self) -> MutexGuard<'_, Roster<K>> {
        self.list.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<K: JoinKeys + Send> Members for Book<K> {
    fn waiting(&self, now: u64) -> Vec<MachineId> {
        self.list().waiting(now).collect()
    }

    fn transcript_of(&self, machine: MachineId) -> Option<Transcript> {
        self.list().transcript_of(machine)
    }

    fn met(&self, machine: MachineId, said: &Transcript, now: u64) -> Result<Peer, RosterError> {
        let mut list = self.list();
        list.met(machine, said, now)?;
        let peer = list.peers().get(machine).cloned();
        (self.tell)(list.controllers());
        peer.ok_or(RosterError::NotThere)
    }

    fn leave(&self, machine: MachineId, how: Leaving) -> Result<Vec<MachineId>, RosterError> {
        let mut list = self.list();
        let before = list.machines();
        match how {
            Leaving::Forgotten => list.forget(machine)?,
            Leaving::TakenOut => list.take_out(machine)?,
        };
        let after = list.machines();
        (self.tell)(list.controllers());
        let _ = delete_left_keys(&mut list);
        Ok(before.difference(&after).copied().collect())
    }
}
