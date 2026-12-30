use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant, SystemTime};

use crate::confirm::{Allows, Need, Pass, Role};
use crate::order::{Action, Base64Bytes, Nonce, Order};
use crate::peers::{MachineId, OrderKey, Peer, Peers};

pub const NONCE_LIFE: Duration = Duration::from_secs(60);
pub const CONFIRMED_LIFE: Duration = Duration::from_mins(3);
pub const PASS_LIFE: Duration = Duration::from_hours(24);
pub const NONCES_PER_PEER: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NotAPeer,
    NeverOrders,
    OtherComputer,
    NonceNotOurs,
    Expired,
    BadSignature,
    NeedsPass,
    NeedsConfirmation,
    BadConfirmation,
    WrongPass,
    NoRandom,
}

#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub awake: Instant,
    pub wall: SystemTime,
}

impl Moment {
    pub fn now() -> Self {
        Self {
            awake: Instant::now(),
            wall: SystemTime::now(),
        }
    }

    fn is_within(&self, life: Duration, since: &Self) -> bool {
        let awake = self.awake.saturating_duration_since(since.awake);
        let wall = self.wall.duration_since(since.wall);
        awake < life && wall.is_ok_and(|wall| wall < life)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    pub peer: MachineId,
    pub number: u64,
}

struct Given {
    nonce: Nonce,
    to: Line,
    at: Moment,
}

pub struct Desk {
    here: MachineId,
    role: Role,
    peers: Peers,
    given: VecDeque<Given>,
    passes: BTreeMap<MachineId, (Allows, Moment)>,
    changes: BTreeMap<MachineId, u64>,
    roles: u64,
}

impl Desk {
    pub const fn new(here: MachineId, role: Role, peers: Peers) -> Self {
        Self {
            here,
            role,
            peers,
            given: VecDeque::new(),
            passes: BTreeMap::new(),
            changes: BTreeMap::new(),
            roles: 0,
        }
    }

    pub const fn here(&self) -> MachineId {
        self.here
    }

    pub const fn peers(&self) -> &Peers {
        &self.peers
    }

    pub fn nonce_for(&mut self, line: Line, now: Moment) -> Result<Nonce, Refusal> {
        self.orders_of(line.peer)?;
        let mut bytes = [0; 32];
        aws_lc_rs::rand::fill(&mut bytes).map_err(|_| Refusal::NoRandom)?;
        let nonce = Base64Bytes(bytes);
        let is_theirs = |given: &Given| given.to.peer == line.peer;
        if self.given.iter().filter(|given| is_theirs(given)).count() >= NONCES_PER_PEER
            && let Some(oldest) = self.given.iter().position(is_theirs)
        {
            self.given.remove(oldest);
        }
        self.given.push_back(Given {
            nonce,
            to: line,
            at: now,
        });
        Ok(nonce)
    }

    pub fn accept(&mut self, line: Line, order: &Order, now: Moment) -> Result<Action, Refusal> {
        let given = self.spend(line, &order.nonce)?;
        let need = self.role.needs(order.action);
        let life = match need {
            Need::EachTime => CONFIRMED_LIFE,
            Need::Nothing | Need::DayPass => NONCE_LIFE,
        };
        if !now.is_within(life, &given.at) {
            return Err(Refusal::Expired);
        }
        if order.to != self.here {
            return Err(Refusal::OtherComputer);
        }
        let peer = self.peers.get(line.peer).ok_or(Refusal::NotAPeer)?;
        if !order.is_signed_by(line.peer, self.orders_of(line.peer)?) {
            return Err(Refusal::BadSignature);
        }
        match need {
            Need::Nothing => {}
            Need::DayPass => self.has_pass(line.peer, now)?,
            Need::EachTime => confirmed(peer, line.peer, order)?,
        }
        Ok(order.action)
    }

    pub fn take_pass(&mut self, line: Line, pass: &Pass, now: Moment) -> Result<(), Refusal> {
        let given = self.spend(line, &pass.nonce)?;
        if !now.is_within(CONFIRMED_LIFE, &given.at) {
            return Err(Refusal::Expired);
        }
        if pass.to != self.here {
            return Err(Refusal::OtherComputer);
        }
        let peer = self.peers.get(line.peer).ok_or(Refusal::NotAPeer)?;
        self.orders_of(line.peer)?;
        let key = peer.confirms.as_ref().ok_or(Refusal::BadConfirmation)?;
        if !key.grants(line.peer, pass) {
            return Err(Refusal::BadConfirmation);
        }
        if pass.allows != self.role.pass() {
            return Err(Refusal::WrongPass);
        }
        self.passes.insert(line.peer, (pass.allows, now));
        Ok(())
    }

    fn orders_of(&self, peer: MachineId) -> Result<&OrderKey, Refusal> {
        let peer = self.peers.get(peer).ok_or(Refusal::NotAPeer)?;
        peer.orders.as_ref().ok_or(Refusal::NeverOrders)
    }

    fn spend(&mut self, line: Line, nonce: &Nonce) -> Result<Given, Refusal> {
        if self.peers.get(line.peer).is_none() {
            return Err(Refusal::NotAPeer);
        }
        self.given
            .iter()
            .position(|given| given.to == line && given.nonce == *nonce)
            .and_then(|at| self.given.remove(at))
            .ok_or(Refusal::NonceNotOurs)
    }

    fn has_pass(&self, peer: MachineId, now: Moment) -> Result<(), Refusal> {
        self.passes
            .get(&peer)
            .filter(|(allows, since)| {
                *allows == self.role.pass() && now.is_within(PASS_LIFE, since)
            })
            .map(|_| ())
            .ok_or(Refusal::NeedsPass)
    }

    pub fn standing(&self, peer: MachineId) -> (u64, u64) {
        (self.roles, self.changes.get(&peer).copied().unwrap_or(0))
    }

    pub fn set_role(&mut self, role: Role) {
        if self.role != role {
            self.role = role;
            self.passes.clear();
            self.roles += 1;
        }
    }

    pub fn change_peer(&mut self, machine: MachineId, peer: Peer) {
        self.forget(machine);
        self.peers.add(machine, peer);
    }

    pub fn forget(&mut self, peer: MachineId) {
        self.peers.forget(peer);
        self.passes.remove(&peer);
        *self.changes.entry(peer).or_default() += 1;
        self.given.retain(|given| given.to.peer != peer);
    }

    pub fn hang_up(&mut self, line: Line) {
        self.given.retain(|given| given.to != line);
    }
}

fn confirmed(peer: &Peer, from: MachineId, order: &Order) -> Result<(), Refusal> {
    let key = peer.confirms.as_ref().ok_or(Refusal::NeedsConfirmation)?;
    if order.confirmation.is_none() {
        return Err(Refusal::NeedsConfirmation);
    }
    if key.confirms(from, order) {
        Ok(())
    } else {
        Err(Refusal::BadConfirmation)
    }
}

#[cfg(test)]
mod tests;
