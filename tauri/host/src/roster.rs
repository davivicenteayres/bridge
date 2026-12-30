use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED, ED25519, UnparsedPublicKey};
use serde::{Deserialize, Serialize};

use crate::confirm::{ConfirmKey, Role};
use crate::crossing::bundle::{new_file, new_folder};
use crate::crossing::ledger::sync_folder;
use crate::join::{Card, LASTS_SECONDS, Opening, Proof, Session, Side};
use crate::order::encoded;
use crate::peers::{MachineId, OrderKey, Peers};

#[cfg(test)]
mod tests;

pub const LIST_HEADER: &str = "kiwibridge-host-list-v1";
pub const TRIES_A_DAY: usize = 10;
const DAY_SECONDS: u64 = 24 * 60 * 60;
const LIST: &str = "computers.json";
const TRIES: &str = "tries.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RosterError {
    Disk,
    Tampered,
    CouldNotAsk,
    CouldNotSign,
    AlreadyThere,
    Forgotten,
    NeedsAVouch,
    NotThere,
    TooManyTries,
}

impl From<io::Error> for RosterError {
    fn from(_: io::Error) -> Self {
        Self::Disk
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CouldNotAsk;

pub trait Keys {
    fn identity(&self) -> MachineId;
    fn orders(&self) -> Result<Option<OrderKey>, CouldNotAsk>;
    fn confirms(&self, bridge: &str) -> Result<Option<ConfirmKey>, CouldNotAsk>;
    fn sign_list(&self, text: &str) -> Option<Vec<u8>>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum KeptRole {
    Controls,
    Receives,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Key(#[serde(with = "encoded")] Vec<u8>);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum KeptConfirm {
    Enclave(Key),
    Hello(Key),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct KeptCard {
    identity: MachineId,
    orders: Option<Key>,
    confirms: Option<KeptConfirm>,
    role: KeptRole,
    salt: Key,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Bridge {
    name: String,
    session: Key,
    is_side_a: bool,
    ours: KeptCard,
    theirs: KeptCard,
    signed_here: Key,
    signed_there: Key,
    waiting_since: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Body {
    role: KeptRole,
    bridges: Vec<Bridge>,
    forgotten: BTreeSet<MachineId>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Sealed {
    counter: u64,
    body: String,
    signature: Key,
}

impl From<Role> for KeptRole {
    fn from(role: Role) -> Self {
        match role {
            Role::Controls => Self::Controls,
            Role::Receives => Self::Receives,
        }
    }
}

impl From<KeptRole> for Role {
    fn from(role: KeptRole) -> Self {
        match role {
            KeptRole::Controls => Self::Controls,
            KeptRole::Receives => Self::Receives,
        }
    }
}

impl KeptCard {
    fn keep(opening: &Opening) -> Self {
        let card = &opening.card;
        Self {
            identity: card.identity,
            orders: card.orders.as_ref().map(|key| Key(key.bytes().to_vec())),
            confirms: card.confirms.as_ref().map(|key| match key {
                ConfirmKey::Enclave(key) => KeptConfirm::Enclave(Key(key.bytes().to_vec())),
                ConfirmKey::Hello(spki) => KeptConfirm::Hello(Key(spki.clone())),
            }),
            role: card.role.into(),
            salt: Key(opening.salt.to_vec()),
        }
    }

    fn read(&self) -> Option<Opening> {
        let point = |key: &Key| OrderKey::new(key.0.as_slice().try_into().ok()?);
        let orders = match &self.orders {
            None => None,
            Some(key) => Some(point(key)?),
        };
        let confirms = match &self.confirms {
            None => None,
            Some(KeptConfirm::Enclave(key)) => Some(ConfirmKey::Enclave(point(key)?)),
            Some(KeptConfirm::Hello(key)) => Some(ConfirmKey::hello(key.0.clone())?),
        };
        Some(Opening {
            card: Card {
                identity: self.identity,
                orders,
                confirms,
                role: self.role.into(),
            },
            salt: self.salt.0.as_slice().try_into().ok()?,
        })
    }
}

impl Bridge {
    fn keep(name: &str, proof: &Proof, now: u64) -> Self {
        Self {
            name: name.to_owned(),
            session: Key(proof.session.0.to_vec()),
            is_side_a: proof.side == Side::A,
            ours: KeptCard::keep(&proof.ours),
            theirs: KeptCard::keep(&proof.theirs),
            signed_here: Key(proof.signed_here.clone()),
            signed_there: Key(proof.signed_there.clone()),
            waiting_since: Some(now),
        }
    }

    fn proof(&self) -> Option<Proof> {
        Some(Proof {
            session: Session(self.session.0.as_slice().try_into().ok()?),
            side: if self.is_side_a { Side::A } else { Side::B },
            ours: self.ours.read()?,
            theirs: self.theirs.read()?,
            signed_here: self.signed_here.0.clone(),
            signed_there: self.signed_there.0.clone(),
        })
    }

    const fn machine(&self) -> MachineId {
        self.theirs.identity
    }

    fn is_over(&self, now: u64) -> bool {
        self.waiting_since.is_some_and(|since| {
            now.checked_sub(since)
                .is_none_or(|passed| passed >= LASTS_SECONDS)
        })
    }
}

pub struct Roster<K> {
    folder: PathBuf,
    keys: K,
    counter: u64,
    body: Body,
}

impl<K: Keys> Roster<K> {
    pub fn open(folder: &Path, role: Role, keys: K) -> Result<Self, RosterError> {
        if !folder.is_dir() {
            if let Some(parent) = folder.parent() {
                fs::create_dir_all(parent)?;
            }
            new_folder(folder)?;
        }
        let empty = Body {
            role: role.into(),
            bridges: Vec::new(),
            forgotten: BTreeSet::new(),
        };
        let mut roster = Self {
            folder: folder.to_owned(),
            keys,
            counter: 0,
            body: empty,
        };
        let bytes = match fs::read(folder.join(LIST)) {
            Ok(bytes) => bytes,
            Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(roster),
            Err(_) => return Err(RosterError::Disk),
        };
        let sealed: Sealed = serde_json::from_slice(&bytes).map_err(|_| RosterError::Tampered)?;
        roster.check_seal(&sealed)?;
        roster.body = serde_json::from_str(&sealed.body).map_err(|_| RosterError::Tampered)?;
        roster.counter = sealed.counter;
        roster.check_bridges()?;
        Ok(roster)
    }

    pub fn role(&self) -> Role {
        self.body.role.into()
    }

    pub const fn counter(&self) -> u64 {
        self.counter
    }

    pub fn peers(&self) -> Peers {
        let mut peers = Peers::default();
        for bridge in &self.body.bridges {
            if bridge.waiting_since.is_none()
                && let Some(proof) = bridge.proof()
            {
                peers.add(proof.machine(), proof.peer());
            }
        }
        peers
    }

    pub fn waiting(&self, now: u64) -> impl Iterator<Item = MachineId> {
        let waiting = self
            .body
            .bridges
            .iter()
            .filter(move |bridge| bridge.waiting_since.is_some() && !bridge.is_over(now));
        waiting.map(Bridge::machine)
    }

    pub fn bridge_names(&self) -> impl Iterator<Item = &str> {
        self.body.bridges.iter().map(|bridge| bridge.name.as_str())
    }

    pub fn has_forgotten(&self, machine: MachineId) -> bool {
        self.body.forgotten.contains(&machine)
    }

    pub fn add(&mut self, name: &str, proof: &Proof, now: u64) -> Result<(), RosterError> {
        let machine = proof.machine();
        if self.has_forgotten(machine) {
            return Err(RosterError::Forgotten);
        }
        if self.find(machine).is_some() || self.bridge_names().any(|known| known == name) {
            return Err(RosterError::AlreadyThere);
        }
        if self.role() == Role::Receives && !self.body.bridges.is_empty() {
            return Err(RosterError::NeedsAVouch);
        }
        let bridge = Bridge::keep(name, proof, now);
        self.check_bridge(&bridge)?;
        let mut next = self.body.clone();
        next.bridges.push(bridge);
        self.write(next)
    }

    pub fn met(&mut self, machine: MachineId, now: u64) -> Result<(), RosterError> {
        let at = self.find(machine).ok_or(RosterError::NotThere)?;
        let mut next = self.body.clone();
        let bridge = next.bridges.get_mut(at).ok_or(RosterError::NotThere)?;
        if bridge.is_over(now) {
            return Err(RosterError::NotThere);
        }
        if bridge.waiting_since.take().is_none() {
            return Ok(());
        }
        self.write(next)
    }

    pub fn drop_the_late(&mut self, now: u64) -> Result<Vec<String>, RosterError> {
        let (late, kept): (Vec<_>, Vec<_>) = self
            .body
            .bridges
            .iter()
            .cloned()
            .partition(|bridge| bridge.is_over(now));
        if !late.is_empty() {
            let mut next = self.body.clone();
            next.bridges = kept;
            self.write(next)?;
        }
        Ok(late.into_iter().map(|bridge| bridge.name).collect())
    }

    pub fn forget(&mut self, machine: MachineId) -> Result<Vec<String>, RosterError> {
        self.find(machine).ok_or(RosterError::NotThere)?;
        let forgets_all = self.role() == Role::Receives;
        let (gone, kept): (Vec<_>, Vec<_>) = self
            .body
            .bridges
            .iter()
            .cloned()
            .partition(|bridge| forgets_all || bridge.machine() == machine);
        let mut next = self.body.clone();
        next.bridges = kept;
        next.forgotten.extend(gone.iter().map(Bridge::machine));
        self.write(next)?;
        Ok(gone.into_iter().map(|bridge| bridge.name).collect())
    }

    fn find(&self, machine: MachineId) -> Option<usize> {
        let mut bridges = self.body.bridges.iter();
        bridges.position(|bridge| bridge.machine() == machine)
    }

    fn text(&self, counter: u64, body: &str) -> String {
        let list = encoded::text(digest(&SHA256, body.as_bytes()).as_ref());
        let of = self.keys.identity();
        format!("{LIST_HEADER}\nof:{of}\ncounter:{counter}\nlist:{list}\n")
    }

    fn is_sealed(&self, text: &str, signature: &[u8]) -> Result<bool, RosterError> {
        let orders = self.keys.orders().map_err(|_| RosterError::CouldNotAsk)?;
        let checked = match &orders {
            Some(key) => UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, key.bytes())
                .verify(text.as_bytes(), signature),
            None => UnparsedPublicKey::new(&ED25519, self.keys.identity().bytes())
                .verify(text.as_bytes(), signature),
        };
        Ok(checked.is_ok())
    }

    fn check_seal(&self, sealed: &Sealed) -> Result<(), RosterError> {
        let text = self.text(sealed.counter, &sealed.body);
        self.is_sealed(&text, &sealed.signature.0)?
            .then_some(())
            .ok_or(RosterError::Tampered)
    }

    fn check_bridges(&self) -> Result<(), RosterError> {
        let bridges = &self.body.bridges;
        let machines: BTreeSet<_> = bridges.iter().map(Bridge::machine).collect();
        let names: BTreeSet<_> = self.bridge_names().collect();
        let is_single = machines.len() == bridges.len() && names.len() == bridges.len();
        if !is_single || !machines.is_disjoint(&self.body.forgotten) {
            return Err(RosterError::Tampered);
        }
        bridges
            .iter()
            .try_for_each(|bridge| self.check_bridge(bridge))
    }

    fn check_bridge(&self, bridge: &Bridge) -> Result<(), RosterError> {
        let ask = |_| RosterError::CouldNotAsk;
        let proof = bridge.proof().ok_or(RosterError::Tampered)?;
        let ours = &proof.ours.card;
        let is_ours = ours.identity == self.keys.identity()
            && ours.role == self.role()
            && ours.orders == self.keys.orders().map_err(ask)?
            && ours.confirms == self.keys.confirms(&bridge.name).map_err(ask)?;
        if !is_ours {
            return Err(RosterError::Tampered);
        }
        proof.check().map_err(|_| RosterError::Tampered)
    }

    fn write(&mut self, next: Body) -> Result<(), RosterError> {
        let counter = self.counter.checked_add(1).ok_or(RosterError::Tampered)?;
        let body = serde_json::to_string(&next).map_err(|_| RosterError::Disk)?;
        let text = self.text(counter, &body);
        let signature = self
            .keys
            .sign_list(&text)
            .ok_or(RosterError::CouldNotSign)?;
        if !self.is_sealed(&text, &signature)? {
            return Err(RosterError::CouldNotSign);
        }
        let sealed = Sealed {
            counter,
            body,
            signature: Key(signature),
        };
        replace(&self.folder, LIST, &sealed)?;
        self.counter = counter;
        self.body = next;
        Ok(())
    }
}

pub fn count_a_try(folder: &Path, now: u64) -> Result<(), RosterError> {
    let mut tries: Vec<u64> = match fs::read(folder.join(TRIES)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| RosterError::Tampered)?,
        Err(why) if why.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(_) => return Err(RosterError::Disk),
    };
    tries.retain(|at| {
        now.checked_sub(*at)
            .is_none_or(|passed| passed < DAY_SECONDS)
    });
    if tries.len() >= TRIES_A_DAY {
        return Err(RosterError::TooManyTries);
    }
    tries.push(now);
    replace(folder, TRIES, &tries)
}

fn replace(folder: &Path, name: &str, value: &impl Serialize) -> Result<(), RosterError> {
    let bytes = serde_json::to_vec(value).map_err(|_| RosterError::Disk)?;
    let next = folder.join(format!("{name}.next"));
    match fs::remove_file(&next) {
        Err(why) if why.kind() != io::ErrorKind::NotFound => return Err(why.into()),
        _ => {}
    }
    let mut file = new_file(&next)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&next, folder.join(name))?;
    Ok(sync_folder(folder)?)
}
