use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime};

use crate::order::{Action, Base64Bytes, Nonce, Order};
use crate::peers::{MachineId, Peers};

pub const NONCE_LIFE: Duration = Duration::from_secs(60);
pub const NONCES_PER_PEER: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NotAPeer,
    OtherComputer,
    NonceNotOurs,
    Expired,
    BadSignature,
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

struct Given {
    nonce: Nonce,
    to: MachineId,
    at: Moment,
}

pub struct Desk {
    here: MachineId,
    peers: Peers,
    given: VecDeque<Given>,
}

impl Desk {
    pub fn new(here: MachineId, peers: Peers) -> Self {
        Self {
            here,
            peers,
            given: VecDeque::new(),
        }
    }

    pub fn nonce_for(&mut self, peer: MachineId, now: Moment) -> Result<Nonce, Refusal> {
        if self.peers.key_of(peer).is_none() {
            return Err(Refusal::NotAPeer);
        }
        let mut bytes = [0; 32];
        aws_lc_rs::rand::fill(&mut bytes).map_err(|_| Refusal::NoRandom)?;
        let nonce = Base64Bytes(bytes);
        if self.given.iter().filter(|given| given.to == peer).count() >= NONCES_PER_PEER
            && let Some(oldest) = self.given.iter().position(|given| given.to == peer)
        {
            self.given.remove(oldest);
        }
        self.given.push_back(Given {
            nonce,
            to: peer,
            at: now,
        });
        Ok(nonce)
    }

    pub fn accept(
        &mut self,
        from: MachineId,
        order: &Order,
        now: Moment,
    ) -> Result<Action, Refusal> {
        let Some(key) = self.peers.key_of(from) else {
            return Err(Refusal::NotAPeer);
        };
        let given = self
            .given
            .iter()
            .position(|given| given.to == from && given.nonce == order.nonce)
            .and_then(|at| self.given.remove(at))
            .ok_or(Refusal::NonceNotOurs)?;
        if !now.is_within(NONCE_LIFE, &given.at) {
            return Err(Refusal::Expired);
        }
        if order.to != self.here {
            return Err(Refusal::OtherComputer);
        }
        if !order.is_signed_by(from, key) {
            return Err(Refusal::BadSignature);
        }
        Ok(order.action)
    }

    pub fn forget(&mut self, peer: MachineId) {
        self.peers.forget(peer);
        self.given.retain(|given| given.to != peer);
    }
}

#[cfg(test)]
mod tests;
