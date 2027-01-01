use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;

use iroh::{EndpointAddr, PublicKey, RelayUrl, TransportAddr};
use serde::{Deserialize, Serialize};

use crate::client::{Bytes, Line, Nothing, Server, ServerError};
use crate::forgetting::{Mail, mailed};
use crate::inside::Word;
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
    pub mail: Vec<(MachineId, Vec<u8>)>,
    pub may_relay: Option<bool>,
    pub failed: Option<ServerError>,
    pub word: Option<Word>,
    pub account: Option<String>,
    pub has_news: bool,
}

pub struct Post<L, S> {
    server: Server<L, S>,
    letters: LetterBox,
    key_sent: Option<u64>,
    sent: BTreeMap<MachineId, Sent>,
    opened: BTreeMap<MachineId, Vec<u8>>,
    said: BTreeMap<MachineId, u64>,
    left: BTreeMap<MachineId, Left>,
}

struct Left {
    text: Vec<u8>,
    at: u64,
    is_there: bool,
}

pub struct With<'a> {
    pub bridges: &'a BTreeSet<MachineId>,
    pub who_controls: &'a BTreeMap<MachineId, bool>,
    pub out: &'a BTreeSet<MachineId>,
    pub mail: &'a BTreeMap<MachineId, Mail>,
}

impl With<'_> {
    fn has(&self, machine: MachineId) -> bool {
        self.bridges.contains(&machine) || self.out.contains(&machine)
    }
}

#[derive(Serialize)]
struct Leave {
    machine: MachineId,
    notice: Bytes,
}

#[derive(Deserialize)]
struct Notices {
    notices: Vec<OneNotice>,
}

#[derive(Deserialize)]
struct OneNotice {
    machine: MachineId,
    notice: Bytes,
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bridged {
    machine: MachineId,
    other_controls: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Addresses {
    #[serde(default)]
    account: Option<String>,
    has_your_key: bool,
    has_notices: bool,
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
            left: BTreeMap::new(),
        })
    }

    pub async fn round(&mut self, with: &With<'_>, ours: &EndpointAddr, now: u64) -> Round {
        self.sent.retain(|machine, _| with.has(*machine));
        self.opened.retain(|machine, _| with.has(*machine));
        self.said
            .retain(|machine, _| with.bridges.contains(machine));
        let mut round = Round::default();
        self.left
            .retain(|machine, _| with.mail.contains_key(machine));
        let mut done = self.exchange(with, ours, now, &mut round).await;
        if done.is_ok() {
            done = self.leave(with.mail, now).await;
        }
        round.failed = done.err();
        round
    }

    async fn exchange(
        &mut self,
        wanted: &With<'_>,
        ours: &EndpointAddr,
        now: u64,
        round: &mut Round,
    ) -> Result<(), ServerError> {
        let said = self.server.ask("addresses", &Nothing {}).await;
        round.word = Word::of(&said);
        let Addresses {
            account,
            has_your_key,
            has_notices,
            with,
        } = said?;
        round.account = account;
        let with = with.into_iter().filter(|it| wanted.has(it.machine));
        let with: Vec<One> = with.collect();
        round.may_relay = Some(!with.is_empty());
        for one in &with {
            if let Some(Bytes(letter)) = &one.letter {
                self.read(one.machine, letter, now, round);
            }
        }
        if has_notices {
            let Notices { notices } = self.server.ask("notices", &Nothing {}).await?;
            let notices = notices.into_iter().map(|it| (it.machine, it.notice.0));
            round.mail = notices.collect();
        }
        if !has_your_key || is_due(self.key_sent, AGAIN_AFTER, now) {
            round.has_news |= self.key_sent.is_none();
            self.send_key(now).await?;
        }
        for &machine in wanted.bridges {
            let Some(&other_controls) = wanted.who_controls.get(&machine) else {
                continue;
            };
            if with.iter().all(|it| it.machine != machine) {
                round.has_news |= !self.said.contains_key(&machine);
                let bridged = Bridged {
                    machine,
                    other_controls,
                };
                self.say_bridge(bridged, now).await?;
            }
        }
        let address = serde_json::to_vec(&packed(ours)).unwrap_or_default();
        for one in with {
            let Some(Bytes(key)) = &one.key else {
                continue;
            };
            match TheirKey::read(key, one.machine, now) {
                Ok(key) => {
                    let write = self.write(one.machine, key, &address, one.has_yours, now);
                    round.has_news |= write.await?;
                }
                Err(LetterError::OutOfTime) => {
                    round.wrong_clocks.insert(one.machine);
                }
                Err(_) => {}
            }
        }
        Ok(())
    }

    async fn leave(
        &mut self,
        mail: &BTreeMap<MachineId, Mail>,
        now: u64,
    ) -> Result<(), ServerError> {
        for (&machine, Mail { notices, forgets }) in mail {
            let text = mailed(notices);
            let is_left = self.left.get(&machine).is_some_and(|left| {
                let after = if left.is_there {
                    AGAIN_AFTER
                } else {
                    SAY_AGAIN_AFTER
                };
                left.text == text && !is_due(Some(left.at), after, now)
            });
            if is_left {
                continue;
            }
            if *forgets {
                is_done(self.server.ask("forget", &Other { machine }).await)?;
            }
            let notice = Bytes(text.clone());
            let leave = Leave { machine, notice };
            let is_there = is_done(self.server.ask("notice", &leave).await)?;
            let at = now;
            self.left.insert(machine, Left { text, at, is_there });
        }
        Ok(())
    }

    pub fn starts_over(&mut self) {
        self.said.clear();
        self.left.clear();
        self.key_sent = None;
    }

    pub async fn was_read(&self, machine: MachineId, text: Vec<u8>) {
        let notice = Bytes(text);
        let read = Leave { machine, notice };
        drop(is_done(self.server.ask("notices-read", &read).await));
    }

    fn read(&mut self, from: MachineId, letter: &[u8], now: u64, round: &mut Round) {
        if self.opened.get(&from).is_some_and(|last| last == letter) {
            return;
        }
        match self.letters.open(letter, from, now) {
            Ok(address) => {
                self.opened.insert(from, letter.to_vec());
                let all: Vec<String> = serde_json::from_slice(&address).unwrap_or_default();
                round
                    .arrived
                    .extend(unpacked(from, &all).map(|it| (from, it)));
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
    ) -> Result<bool, ServerError> {
        let is_the_same = self.sent.get(&to).is_some_and(|last| {
            last.key == key && last.address == address && !is_due(Some(last.at), AGAIN_AFTER, now)
        });
        if is_there && is_the_same {
            return Ok(false);
        }
        let is_new = self.sent.get(&to).is_none_or(|last| last.key != key);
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
        Ok(is_new)
    }

    async fn send_key(&mut self, now: u64) -> Result<(), ServerError> {
        let key = self.letters.key(now, |text| self.server.sign(text));
        let key = AddressKey {
            key: Bytes(key.map_err(|_| ServerError::Strange)?),
        };
        if is_done(self.server.ask("address-key", &key).await)? {
            self.key_sent = Some(now);
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) async fn says_bridge_for_tests(&self, machine: MachineId) {
        let bridged = Bridged {
            machine,
            other_controls: true,
        };
        let said = self.server.ask("say-bridge", &bridged).await;
        assert_eq!(is_done(said), Ok(true));
    }

    async fn say_bridge(&mut self, bridged: Bridged, now: u64) -> Result<(), ServerError> {
        let machine = bridged.machine;
        if !is_due(self.said.get(&machine).copied(), SAY_AGAIN_AFTER, now) {
            return Ok(());
        }
        if is_done(self.server.ask("say-bridge", &bridged).await)? {
            self.said.insert(machine, now);
        }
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

pub(crate) fn packed(address: &EndpointAddr) -> Vec<String> {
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
    kept
}

pub(crate) fn unpacked(of: MachineId, all: &[String]) -> Option<EndpointAddr> {
    let id = PublicKey::from_bytes(of.bytes()).ok()?;
    let read = |one: &String| {
        let direct = one.parse::<SocketAddr>().map(TransportAddr::Ip);
        let relay = || one.parse::<RelayUrl>().map(TransportAddr::Relay);
        direct.ok().or_else(|| relay().ok())
    };
    let address = EndpointAddr::from_parts(id, all.iter().filter_map(read));
    (!address.is_empty()).then_some(address)
}
