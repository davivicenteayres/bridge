use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;

use iroh::{EndpointAddr, PublicKey, RelayUrl, TransportAddr};
use serde::{Deserialize, Serialize};

use crate::client::{Bytes, Line, Nothing, Server, ServerError};
use crate::letter::{LIFE_MILLIS, LONGEST_ADDRESS, LetterBox, LetterError, TheirKey};
use crate::peers::MachineId;

#[cfg(test)]
mod tests;

const AGAIN_AFTER: u64 = LIFE_MILLIS / 2;
const SAY_AGAIN_AFTER: u64 = 10 * 60 * 1000;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Round {
    pub arrived: Vec<(MachineId, EndpointAddr)>,
    pub wrong_clocks: BTreeSet<MachineId>,
    pub failed: Option<ServerError>,
}

pub struct Post<L, S> {
    server: Server<L, S>,
    letters: LetterBox,
    key_sent: Option<u64>,
    sent: BTreeMap<MachineId, Sent>,
    opened: BTreeMap<MachineId, Vec<u8>>,
    said: BTreeMap<MachineId, u64>,
}

struct Sent {
    key: TheirKey,
    address: Vec<u8>,
    at: u64,
}

#[derive(Serialize)]
struct AddressKey {
    key: Bytes,
}

#[derive(Serialize)]
struct AddressPut {
    machine: MachineId,
    letter: Bytes,
}

#[derive(Serialize)]
struct Other {
    machine: MachineId,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Addresses {
    has_your_key: bool,
    with: Vec<One>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct One {
    machine: MachineId,
    key: Option<Bytes>,
    letter: Option<Bytes>,
    has_yours: bool,
}

impl<L: Line, S: Fn(&str) -> Vec<u8>> Post<L, S> {
    pub fn new(server: Server<L, S>) -> Result<Self, LetterError> {
        let letters = LetterBox::new(server.ours())?;
        Ok(Self {
            server,
            letters,
            key_sent: None,
            sent: BTreeMap::new(),
            opened: BTreeMap::new(),
            said: BTreeMap::new(),
        })
    }

    pub async fn round(
        &mut self,
        bridges: &BTreeSet<MachineId>,
        ours: &EndpointAddr,
        now: u64,
    ) -> Round {
        self.sent.retain(|machine, _| bridges.contains(machine));
        self.opened.retain(|machine, _| bridges.contains(machine));
        self.said.retain(|machine, _| bridges.contains(machine));
        let mut round = Round::default();
        let done = self.exchange(bridges, ours, now, &mut round).await;
        round.failed = done.err();
        round
    }

    async fn exchange(
        &mut self,
        bridges: &BTreeSet<MachineId>,
        ours: &EndpointAddr,
        now: u64,
        round: &mut Round,
    ) -> Result<(), ServerError> {
        let Addresses { has_your_key, with } = self.server.ask("addresses", &Nothing {}).await?;
        let with = with.into_iter().filter(|it| bridges.contains(&it.machine));
        let with: Vec<One> = with.collect();
        for one in &with {
            if let Some(Bytes(letter)) = &one.letter {
                self.read(one.machine, letter, now, round);
            }
        }
        if !has_your_key || is_due(self.key_sent, AGAIN_AFTER, now) {
            self.send_key(now).await?;
        }
        for machine in bridges {
            if with.iter().all(|it| it.machine != *machine) {
                self.say_bridge(*machine, now).await?;
            }
        }
        let address = packed(ours);
        for one in with {
            let Some(Bytes(key)) = &one.key else {
                continue;
            };
            match TheirKey::read(key, one.machine, now) {
                Ok(key) => {
                    let write = self.write(one.machine, key, &address, one.has_yours, now);
                    write.await?;
                }
                Err(LetterError::OutOfTime) => {
                    round.wrong_clocks.insert(one.machine);
                }
                Err(_) => {}
            }
        }
        Ok(())
    }

    fn read(&mut self, from: MachineId, letter: &[u8], now: u64, round: &mut Round) {
        if self.opened.get(&from).is_some_and(|last| last == letter) {
            return;
        }
        match self.letters.open(letter, from, now) {
            Ok(address) => {
                self.opened.insert(from, letter.to_vec());
                round
                    .arrived
                    .extend(unpacked(from, &address).map(|it| (from, it)));
            }
            Err(LetterError::OutOfTime) => {
                round.wrong_clocks.insert(from);
            }
            Err(_) => {}
        }
    }

    async fn write(
        &mut self,
        to: MachineId,
        key: TheirKey,
        address: &[u8],
        is_there: bool,
        now: u64,
    ) -> Result<(), ServerError> {
        let is_the_same = self.sent.get(&to).is_some_and(|last| {
            last.key == key && last.address == address && !is_due(Some(last.at), AGAIN_AFTER, now)
        });
        if is_there && is_the_same {
            return Ok(());
        }
        let server = &self.server;
        let letter = self
            .letters
            .seal(address, &key, now, |text| server.sign(text));
        let put = AddressPut {
            machine: to,
            letter: Bytes(letter.map_err(|_| ServerError::Strange)?),
        };
        if is_done(self.server.ask("address-put", &put).await)? {
            let address = address.to_vec();
            self.sent.insert(
                to,
                Sent {
                    key,
                    address,
                    at: now,
                },
            );
        }
        Ok(())
    }

    async fn send_key(&mut self, now: u64) -> Result<(), ServerError> {
        let key = self.letters.key(now, |text| self.server.sign(text));
        let key = AddressKey {
            key: Bytes(key.map_err(|_| ServerError::Strange)?),
        };
        let Nothing {} = self.server.ask("address-key", &key).await?;
        self.key_sent = Some(now);
        Ok(())
    }

    async fn say_bridge(&mut self, machine: MachineId, now: u64) -> Result<(), ServerError> {
        if !is_due(self.said.get(&machine).copied(), SAY_AGAIN_AFTER, now) {
            return Ok(());
        }
        is_done(self.server.ask("say-bridge", &Other { machine }).await)?;
        self.said.insert(machine, now);
        Ok(())
    }
}

fn is_done(said: Result<Nothing, ServerError>) -> Result<bool, ServerError> {
    match said {
        Ok(Nothing {}) => Ok(true),
        Err(ServerError::Refused(_)) => Ok(false),
        Err(why) => Err(why),
    }
}

fn is_due(last: Option<u64>, after: u64, now: u64) -> bool {
    last.is_none_or(|last| now.abs_diff(last) >= after)
}

fn packed(address: &EndpointAddr) -> Vec<u8> {
    let relays = address.relay_urls().map(ToString::to_string);
    let direct = address.ip_addrs().map(ToString::to_string);
    let mut kept: Vec<String> = Vec::new();
    let mut length = 2;
    for one in relays.chain(direct) {
        let more = one.len() + 3;
        if length + more <= LONGEST_ADDRESS {
            length += more;
            kept.push(one);
        }
    }
    serde_json::to_vec(&kept).unwrap_or_default()
}

fn unpacked(of: MachineId, address: &[u8]) -> Option<EndpointAddr> {
    let all: Vec<String> = serde_json::from_slice(address).ok()?;
    let id = PublicKey::from_bytes(of.bytes()).ok()?;
    let read = |one: &String| {
        let direct = one.parse::<SocketAddr>().map(TransportAddr::Ip);
        let relay = || one.parse::<RelayUrl>().map(TransportAddr::Relay);
        direct.ok().or_else(|| relay().ok())
    };
    let address = EndpointAddr::from_parts(id, all.iter().filter_map(read));
    (!address.is_empty()).then_some(address)
}
