use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED, ED25519, UnparsedPublicKey};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::called::Called;
use crate::client::System;
use crate::computers::{ForgotYou, Listed};
use crate::confirm::{ConfirmKey, Confirmation, Role};
use crate::crossing::bundle::{new_file, new_folder};
use crate::crossing::ledger::sync_folder;
use crate::disk::lock_soon;
use crate::forgetting::{Mail, Notice, Stand, Standing, ToDeliver, notice_text};
use crate::join::{Asks, Card, Failure, LASTS_SECONDS, Opening, Proof, Session, Side};
use crate::order::{Base64Bytes, LIST_HEADER, OrderSignature, encoded};
use crate::peers::{MachineId, OrderKey, Peers};
use crate::roads::Bridged;

#[cfg(test)]
pub(crate) mod tests;

pub const TRIES_A_DAY: usize = 10;
const MOST_STRANGERS: usize = 200;
const MOST_TO_DELIVER: usize = 64;
const LONGEST_SIGNATURE: usize = 1024;
const DAY_SECONDS: u64 = 24 * 60 * 60;
pub(crate) const LIST: &str = "computers.json";
const TRIES: &str = "tries.json";
pub(crate) const NAMES: &str = "key-names.json";
const FIRST_FORMAT: u32 = 1;
const FORMAT: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RosterError {
    Disk,
    AlreadyOpen,
    Tampered,
    Newer,
    CouldNotAsk,
    CouldNotSign,
    NeedsAPerson,
    NoRandom,
    AlreadyThere,
    AlreadyJoining,
    Moving,
    Forgotten,
    NeedsAVouch,
    NotThere,
    NotTheSame,
    TooManyTries,
    TooMany,
}

pub(crate) const fn is_of_the_disk(why: RosterError) -> bool {
    matches!(
        why,
        RosterError::Disk | RosterError::CouldNotAsk | RosterError::CouldNotSign
    )
}

impl From<io::Error> for RosterError {
    fn from(_: io::Error) -> Self {
        Self::Disk
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CouldNotAsk;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vouch {
    pub by: MachineId,
    pub signature: Vec<u8>,
}

pub trait Keys {
    fn asks(&self) -> Asks;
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
pub(crate) struct KeptCard {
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
    vouched: Option<KeptVouch>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stands: Option<KeptStand>,
    waiting_since: Option<u64>,
    called: Option<Called>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct KeptVouch {
    by: MachineId,
    signature: Key,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct KeptStand {
    gone: MachineId,
    signature: Confirmation,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Body {
    #[serde(skip_serializing_if = "Option::is_none")]
    format: Option<u32>,
    role: KeptRole,
    bridges: Vec<Bridge>,
    forgotten: BTreeMap<MachineId, Gone>,
    forgotten_by: BTreeMap<MachineId, KeptCard>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    to_deliver: Vec<ToDeliver>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    ordered_out_by: BTreeMap<MachineId, MachineId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Gone {
    signed: OrderSignature,
    told: BTreeMap<MachineId, OrderSignature>,
    card: Option<KeptCard>,
    taken_by: BTreeSet<MachineId>,
    by_a_person: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Sealed {
    counter: u64,
    body: String,
    signature: Key,
}

#[derive(Deserialize)]
struct Written {
    #[serde(default = "first_format")]
    format: u32,
}

fn is_newer_than(reads: u32, body: &str) -> bool {
    serde_json::from_str::<Written>(body).is_ok_and(|it| it.format > reads)
}

const fn first_format() -> u32 {
    FIRST_FORMAT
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
    pub(crate) fn keep(opening: &Opening) -> Self {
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

    pub(crate) fn read(&self) -> Option<Opening> {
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeptProof {
    session: Key,
    is_side_a: bool,
    ours: KeptCard,
    theirs: KeptCard,
    signed_here: Key,
    signed_there: Key,
}

impl KeptProof {
    pub fn keep(proof: &Proof) -> Self {
        Self {
            session: Key(proof.session.0.to_vec()),
            is_side_a: proof.side == Side::A,
            ours: KeptCard::keep(&proof.ours),
            theirs: KeptCard::keep(&proof.theirs),
            signed_here: Key(proof.signed_here.clone()),
            signed_there: Key(proof.signed_there.clone()),
        }
    }

    pub fn read(&self) -> Option<Proof> {
        Some(Proof {
            session: Session(self.session.0.as_slice().try_into().ok()?),
            side: if self.is_side_a { Side::A } else { Side::B },
            ours: self.ours.read()?,
            theirs: self.theirs.read()?,
            signed_here: self.signed_here.0.clone(),
            signed_there: self.signed_there.0.clone(),
        })
    }
}

impl Body {
    fn has_to_deliver(&mut self, order: ToDeliver) {
        let about = |it: &ToDeliver| (it.at, it.stand.by, it.stand.gone);
        self.to_deliver.retain(|it| about(it) != about(&order));
        self.to_deliver.push(order);
    }

    fn needs_format(&self) -> Option<u32> {
        let is_new = |it: &Bridge| {
            let system = it.called.as_ref().map(|called| called.system);
            it.stands.is_some() || system == Some(System::Unknown)
        };
        let has_new = self.bridges.iter().any(is_new)
            || !self.to_deliver.is_empty()
            || !self.ordered_out_by.is_empty();
        has_new.then_some(FORMAT)
    }
}

impl Bridge {
    fn keep(name: &str, proof: &Proof, vouch: Option<Vouch>, now: u64) -> Self {
        Self {
            name: name.to_owned(),
            session: Key(proof.session.0.to_vec()),
            is_side_a: proof.side == Side::A,
            ours: KeptCard::keep(&proof.ours),
            theirs: KeptCard::keep(&proof.theirs),
            signed_here: Key(proof.signed_here.clone()),
            signed_there: Key(proof.signed_there.clone()),
            vouched: vouch.map(|Vouch { by, signature }| KeptVouch {
                by,
                signature: Key(signature),
            }),
            stands: None,
            waiting_since: Some(now),
            called: None,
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

pub(crate) fn lock_of(folder: &Path) -> Result<File, RosterError> {
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(folder.join("lock"))?;
    match lock_soon(&lock) {
        Ok(()) => Ok(lock),
        Err(TryLockError::WouldBlock) => Err(RosterError::AlreadyOpen),
        Err(TryLockError::Error(why)) => Err(why.into()),
    }
}

pub fn has_a_list(folder: &Path) -> bool {
    !matches!(fs::symlink_metadata(folder.join(LIST)), Err(why) if why.kind() == io::ErrorKind::NotFound)
}

pub struct Roster<K> {
    folder: PathBuf,
    _lock: File,
    keys: K,
    counter: u64,
    body: Body,
    joining: BTreeSet<String>,
    is_unsure: bool,
    is_replaced: bool,
}

impl<K: Keys> Roster<K> {
    pub fn open(folder: &Path, role: Role, keys: K) -> Result<Self, RosterError> {
        if !folder.is_dir() {
            if let Some(parent) = folder.parent() {
                fs::create_dir_all(parent)?;
            }
            new_folder(folder)?;
        }
        let lock = lock_of(folder)?;
        let empty = Body {
            format: None,
            role: role.into(),
            bridges: Vec::new(),
            forgotten: BTreeMap::new(),
            forgotten_by: BTreeMap::new(),
            to_deliver: Vec::new(),
            ordered_out_by: BTreeMap::new(),
        };
        let mut roster = Self {
            folder: folder.to_owned(),
            _lock: lock,
            keys,
            counter: 0,
            body: empty,
            joining: BTreeSet::new(),
            is_unsure: false,
            is_replaced: false,
        };
        roster.reread()?;
        Ok(roster)
    }

    pub fn settle(&mut self) -> Result<(), RosterError> {
        if self.is_unsure {
            self.reread()
        } else {
            Ok(())
        }
    }

    pub fn machines(&self) -> BTreeSet<MachineId> {
        self.body.bridges.iter().map(Bridge::machine).collect()
    }

    pub fn has_bridges(&self) -> bool {
        !self.body.bridges.is_empty()
    }

    fn reread(&mut self) -> Result<(), RosterError> {
        let bytes = match fs::read(self.folder.join(LIST)) {
            Ok(bytes) => bytes,
            Err(why) if why.kind() == io::ErrorKind::NotFound => {
                self.is_unsure = false;
                return Ok(());
            }
            Err(_) => return Err(RosterError::Disk),
        };
        let sealed: Sealed = serde_json::from_slice(&bytes).map_err(|_| RosterError::Tampered)?;
        self.check_seal(&sealed)?;
        if is_newer_than(FORMAT, &sealed.body) {
            return Err(RosterError::Newer);
        }
        let body = serde_json::from_str(&sealed.body).map_err(|_| RosterError::Tampered)?;
        self.check_body(&body)?;
        self.body = body;
        self.counter = sealed.counter;
        self.is_unsure = false;
        Ok(())
    }

    pub fn role(&self) -> Role {
        self.body.role.into()
    }

    pub const fn keys(&self) -> &K {
        &self.keys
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

    pub fn controllers(&self) -> BTreeSet<MachineId> {
        let met = self.body.bridges.iter().filter(|bridge| {
            bridge.waiting_since.is_none() && bridge.theirs.role == KeptRole::Controls
        });
        met.map(Bridge::machine).collect()
    }

    pub fn who_controls(&self) -> BTreeMap<MachineId, bool> {
        let bridges = self.body.bridges.iter();
        let controls = |bridge: &Bridge| bridge.theirs.role == KeptRole::Controls;
        bridges.map(|it| (it.machine(), controls(it))).collect()
    }

    pub fn waiting(&self, now: u64) -> impl Iterator<Item = MachineId> {
        let waiting = self
            .body
            .bridges
            .iter()
            .filter(move |bridge| bridge.waiting_since.is_some() && !bridge.is_over(now));
        waiting.map(Bridge::machine)
    }

    pub fn listed(&self, now: u64) -> impl Iterator<Item = Listed> {
        let still = self.body.bridges.iter();
        let still = still.filter(move |bridge| !bridge.is_over(now));
        still.map(|bridge| Listed {
            machine: bridge.machine(),
            name: bridge.called.as_ref().and_then(|it| it.name.clone()),
            system: bridge.called.as_ref().map(|it| it.system),
            controls: Role::from(bridge.theirs.role) == Role::Controls,
            waiting: bridge.waiting_since.is_some(),
            vouched: BTreeSet::new(),
            stopped: None,
        })
    }

    pub fn bridge_names(&self) -> impl Iterator<Item = &str> {
        self.body.bridges.iter().map(|bridge| bridge.name.as_str())
    }

    pub fn transcript_of(&self, machine: MachineId) -> Option<[u8; 32]> {
        let bridge = self.body.bridges.get(self.find(machine)?)?;
        bridge.proof()?.transcript().ok()
    }

    pub fn bridged(&self) -> BTreeMap<MachineId, Bridged> {
        let met = self.body.bridges.iter();
        met.filter(|bridge| bridge.waiting_since.is_none())
            .filter_map(|bridge| {
                let bridged = Bridged {
                    there: bridge.theirs.role.into(),
                    exchange: bridge.proof()?.transcript().ok()?,
                    name: bridge.name.clone(),
                    is_marked: self.role() == Role::Controls && bridge.theirs.orders.is_none(),
                };
                Some((bridge.machine(), bridged))
            })
            .collect()
    }

    pub fn has_forgotten(&self, machine: MachineId) -> bool {
        self.body.forgotten.contains_key(&machine)
    }

    pub fn vouched_by(&self, machine: MachineId) -> impl Iterator<Item = MachineId> {
        let vouched = self.body.bridges.iter().filter(move |bridge| {
            let vouch = bridge.vouched.as_ref();
            vouch.is_some_and(|vouch| vouch.by == machine)
        });
        vouched.map(Bridge::machine)
    }

    pub fn add(
        &mut self,
        name: &str,
        proof: &Proof,
        vouch: Option<Vouch>,
        now: u64,
    ) -> Result<Vec<String>, RosterError> {
        self.settle()?;
        let machine = proof.machine();
        self.may_add(machine, proof.role(), now)?;
        let (late, kept) = self.split(|bridge| bridge.is_over(now) || bridge.machine() == machine);
        if self.bridge_names().any(|known| known == name) {
            return Err(RosterError::AlreadyThere);
        }
        let mut bridge = Bridge::keep(name, proof, vouch, now);
        let old = self.find(machine).and_then(|at| self.body.bridges.get(at));
        bridge.called = old.and_then(|old| old.called.clone());
        if !self.keys.asks().allows(&proof.ours.card) {
            return Err(RosterError::NeedsAPerson);
        }
        if !has_its_vouch(self.role(), &bridge, &kept) {
            return Err(RosterError::NeedsAVouch);
        }
        self.check_bridge(self.role(), &bridge)?;
        let mut next = self.body.clone();
        next.bridges = kept;
        next.bridges.push(bridge);
        self.write(next)?;
        self.joining.remove(name);
        Ok(names(late))
    }

    pub fn met(
        &mut self,
        machine: MachineId,
        said: &[u8; 32],
        now: u64,
    ) -> Result<(), RosterError> {
        self.settle()?;
        let at = self.find(machine).ok_or(RosterError::NotThere)?;
        let mut next = self.body.clone();
        let bridge = next.bridges.get_mut(at).ok_or(RosterError::NotThere)?;
        if bridge.is_over(now) {
            return Err(RosterError::NotThere);
        }
        let ours = bridge.proof().and_then(|proof| proof.transcript().ok());
        if ours.as_ref() != Some(said) {
            return Err(RosterError::NotTheSame);
        }
        if bridge.waiting_since.take().is_none() {
            return Ok(());
        }
        self.write(next)
    }

    pub fn is_called(&mut self, machine: MachineId, called: Called) -> Result<bool, RosterError> {
        self.settle()?;
        let at = self.find(machine).ok_or(RosterError::NotThere)?;
        let mut next = self.body.clone();
        let bridge = next.bridges.get_mut(at).ok_or(RosterError::NotThere)?;
        let named = bridge.called.as_ref().filter(|it| it.name.is_some());
        let called = match named {
            Some(kept) if kept.system == System::Unknown => Called {
                name: kept.name.clone(),
                ..called
            },
            Some(_) => return Ok(false),
            None => called,
        };
        if bridge.called.as_ref() == Some(&called) {
            return Ok(false);
        }
        bridge.called = Some(called);
        self.write(next)?;
        Ok(true)
    }

    pub fn drop_the_late(&mut self, now: u64) -> Result<Vec<String>, RosterError> {
        self.settle()?;
        let (late, kept) = self.split(|bridge| bridge.is_over(now));
        if !late.is_empty() {
            let mut next = self.body.clone();
            next.bridges = kept;
            self.write(next)?;
        }
        Ok(names(late))
    }

    pub fn forget(&mut self, machine: MachineId) -> Result<Vec<String>, RosterError> {
        self.forget_with(machine, &[])
    }

    pub fn forget_with(
        &mut self,
        machine: MachineId,
        orders: &[ToDeliver],
    ) -> Result<Vec<String>, RosterError> {
        self.settle()?;
        if !orders.iter().all(|order| self.is_our_order(machine, order)) {
            return Err(RosterError::Tampered);
        }
        let turned_us_out = self.body.forgotten_by.contains_key(&machine);
        let is_here = self.find(machine).is_some() || turned_us_out;
        let (mut next, gone) = if is_here {
            self.without(machine)?
        } else {
            (self.body.clone(), Vec::new())
        };
        let kept = next.forgotten.get_mut(&machine);
        kept.ok_or(RosterError::NotThere)?.by_a_person = true;
        for order in orders {
            next.has_to_deliver(order.clone());
        }
        if next == self.body {
            return Ok(Vec::new());
        }
        if let Err(why) = self.write(next) {
            self.settle()?;
            if !self.has_forgotten(machine) {
                return Err(why);
            }
        }
        Ok(names(gone))
    }

    pub fn hear(
        &mut self,
        from: MachineId,
        notice: &Notice,
    ) -> Result<(Notice, Vec<String>), RosterError> {
        let gone = notice.gone;
        let theirs = self.card_of(from).ok_or(RosterError::NotThere)?;
        let is_one_of_us = gone == from || gone == self.keys.identity();
        if !notice.is_by(&theirs) || theirs.orders.is_none() || is_one_of_us {
            return Err(RosterError::Tampered);
        }
        let out = self.body.forgotten.get(&from);
        if out.is_some_and(|it| it.by_a_person || !it.taken_by.contains(&gone)) {
            return Err(RosterError::Forgotten);
        }
        self.settle()?;
        let (mut next, mut dropped) = (self.body.clone(), Vec::new());
        if !self.has_forgotten(gone) {
            if self.card_of(gone).is_none() && self.strangers_by(from) >= MOST_STRANGERS {
                return Err(RosterError::TooMany);
            }
            (next, dropped) = self.without(gone)?;
        }
        let kept = next.forgotten.get_mut(&gone);
        let kept = kept.ok_or(RosterError::NotThere)?;
        kept.taken_by.insert(from);
        kept.told.insert(from, notice.signature);
        let signature = kept.signed;
        if next != self.body {
            self.write(next)?;
        }
        Ok((Notice { gone, signature }, names(dropped)))
    }

    pub fn obey(&mut self, order: &Stand) -> Result<Vec<String>, RosterError> {
        self.settle()?;
        let Stand { by, gone, .. } = *order;
        let at = self.find(by).ok_or(RosterError::NotThere)?;
        let bridge = self.body.bridges.get(at).ok_or(RosterError::NotThere)?;
        if bridge.waiting_since.is_some() {
            return Err(RosterError::NotThere);
        }
        let is_one_of_us = gone == by || gone == self.keys.identity();
        let is_signed = self.is_ordered(bridge, gone, &order.signature);
        if self.role() != Role::Receives || is_one_of_us || !is_signed {
            return Err(RosterError::Tampered);
        }
        let (mut next, mut dropped) = (self.body.clone(), Vec::new());
        if !self.has_forgotten(gone) {
            if self.card_of(gone).is_none() && self.strangers_by(by) >= MOST_STRANGERS {
                return Err(RosterError::TooMany);
            }
            let would_leave = self.leaving_with(gone).contains(&by);
            let leaving = self.leaving_but(gone, Some(by));
            (next, dropped) = self.without_these(gone, &leaving)?;
            if would_leave {
                let kept = next.bridges.iter_mut().find(|it| it.machine() == by);
                let kept = kept.ok_or(RosterError::NotThere)?;
                kept.vouched = None;
                kept.stands = Some(KeptStand {
                    gone,
                    signature: order.signature.clone(),
                });
            }
        }
        let kept = next.forgotten.get_mut(&gone);
        let kept = kept.ok_or(RosterError::NotThere)?;
        kept.taken_by.insert(by);
        kept.by_a_person = true;
        next.format = next.needs_format();
        self.check_body(&next)?;
        if next != self.body {
            self.write(next)?;
        }
        Ok(names(dropped))
    }

    fn is_ordered(&self, bridge: &Bridge, gone: MachineId, signature: &Confirmation) -> bool {
        let Some(proof) = bridge.proof() else {
            return false;
        };
        let Ok(exchange) = proof.transcript() else {
            return false;
        };
        let standing = Standing {
            at: self.keys.identity(),
            by: bridge.machine(),
            gone,
            bridge: exchange,
        };
        standing.is_by(&proof.theirs.card, signature)
    }

    pub fn to_sign(&self, gone: MachineId) -> Vec<(String, Standing)> {
        let about = self.kept_card(gone);
        if about.is_some_and(|it| it.role == KeptRole::Receives) {
            return Vec::new();
        }
        let by = self.keys.identity();
        let bridges = self.body.bridges.iter();
        let all = bridges.filter_map(|bridge| {
            let at = bridge.machine();
            let bridge = self.receiver(at)?;
            let standing = Standing {
                at,
                by,
                gone,
                bridge: bridge.proof()?.transcript().ok()?,
            };
            Some((bridge.name.clone(), standing))
        });
        all.collect()
    }

    fn is_our_order(&self, gone: MachineId, order: &ToDeliver) -> bool {
        let Stand { by, signature, .. } = &order.stand;
        let bridge = self.receiver(order.at).and_then(Bridge::proof);
        let is_about_it = order.stand.gone == gone && order.at != gone;
        bridge.is_some_and(|proof| {
            let exchange = proof.transcript();
            is_about_it
                && exchange.is_ok_and(|bridge| {
                    let (at, by) = (order.at, *by);
                    let standing = Standing {
                        at,
                        by,
                        gone,
                        bridge,
                    };
                    standing.is_by(&proof.ours.card, signature)
                })
        })
    }

    fn receiver(&self, machine: MachineId) -> Option<&Bridge> {
        let bridge = self.body.bridges.get(self.find(machine)?)?;
        let is_one = bridge.waiting_since.is_none() && bridge.theirs.role == KeptRole::Receives;
        (is_one && self.role() == Role::Controls).then_some(bridge)
    }

    pub fn keep_to_deliver(
        &mut self,
        from: MachineId,
        order: &ToDeliver,
    ) -> Result<(), RosterError> {
        self.settle()?;
        let Stand { by, gone, .. } = order.stand;
        let is_theirs = by == from && gone != from && gone != order.at;
        let fits = order.stand.signature.0.len() <= LONGEST_SIGNATURE;
        if !is_theirs || !fits || !self.controllers().contains(&from) {
            return Err(RosterError::Tampered);
        }
        self.receiver(order.at).ok_or(RosterError::NotThere)?;
        let mut next = self.body.clone();
        next.has_to_deliver(order.clone());
        let theirs = next.to_deliver.iter().filter(|it| it.stand.by == from);
        if theirs.count() > MOST_TO_DELIVER {
            return Err(RosterError::TooMany);
        }
        if next == self.body {
            return Ok(());
        }
        self.write(next)
    }

    pub fn to_deliver(&self, machine: MachineId) -> Vec<ToDeliver> {
        let ours = self.keys.identity();
        let is_carrier = self.controllers().contains(&machine);
        let all = self.body.to_deliver.iter().filter(|it| {
            let by_us = it.stand.by == ours && it.stand.gone != machine;
            it.at == machine || (is_carrier && by_us)
        });
        all.cloned().collect()
    }

    pub fn was_delivered(&mut self, order: &ToDeliver) -> Result<(), RosterError> {
        self.settle()?;
        let mut next = self.body.clone();
        next.to_deliver.retain(|it| it != order);
        if next == self.body {
            return Ok(());
        }
        self.write(next)
    }

    pub fn heard(&mut self, from: MachineId, said: &[Notice]) -> Result<(), RosterError> {
        self.settle()?;
        let theirs = self.card_of(from).ok_or(RosterError::NotThere)?;
        let mut next = self.body.clone();
        for notice in said {
            let ours = next.forgotten.get_mut(&notice.gone);
            let ours = ours.ok_or(RosterError::NotThere)?;
            if !notice.is_by(&theirs) {
                return Err(RosterError::Tampered);
            }
            ours.told.insert(from, notice.signature);
        }
        if next == self.body {
            return Ok(());
        }
        self.write(next)
    }

    pub fn was_forgotten_by(
        &mut self,
        by: MachineId,
        signature: OrderSignature,
        ordered_by: Option<MachineId>,
    ) -> Result<Vec<String>, RosterError> {
        if self.body.forgotten_by.contains_key(&by) || self.has_forgotten(by) {
            return Ok(Vec::new());
        }
        let bridge = self.find(by).and_then(|at| self.body.bridges.get(at));
        let card = bridge.ok_or(RosterError::NotThere)?.theirs.clone();
        let theirs = card.read().ok_or(RosterError::Tampered)?.card;
        let gone = self.keys.identity();
        if !(Notice { gone, signature }).is_by(&theirs) {
            return Err(RosterError::Tampered);
        }
        self.settle()?;
        let leaving = self.leaving_with(by);
        let (left, kept) = self.split(|bridge| leaving.contains(&bridge.machine()));
        let mut next = self.body.clone();
        next.bridges = kept;
        let is_told = card.role == KeptRole::Receives;
        next.forgotten_by.insert(by, card);
        if let Some(who) = ordered_by.filter(|who| is_told && *who != by && *who != gone) {
            next.ordered_out_by.insert(by, who);
        }
        self.write(next)?;
        Ok(names(left))
    }

    pub fn forgotten_by(&self) -> impl Iterator<Item = MachineId> {
        self.body.forgotten_by.keys().copied()
    }

    pub fn who_forgot_us(&self) -> impl Iterator<Item = ForgotYou> {
        let by = self.body.forgotten_by.iter();
        by.map(|(&machine, card)| ForgotYou {
            machine,
            controls: card.role == KeptRole::Controls,
            by: self.body.ordered_out_by.get(&machine).copied(),
        })
    }

    pub fn was_shown_out(&self) -> bool {
        self.who_forgot_us().any(|it| it.controls)
    }

    pub fn gone(&self) -> BTreeMap<MachineId, bool> {
        let gone = self.body.forgotten.iter();
        gone.map(|(&machine, it)| (machine, it.by_a_person))
            .collect()
    }

    pub fn shown_out(&self) -> impl Iterator<Item = MachineId> {
        let known = self.body.forgotten.iter();
        let known = known.filter(|(_, gone)| gone.card.is_some());
        known.map(|(&machine, _)| machine)
    }

    pub fn who_ordered(&self, gone: MachineId) -> Option<MachineId> {
        let out = self.body.forgotten.get(&gone)?;
        let mut by = out.taken_by.iter().copied();
        let first = by.next().filter(|_| out.by_a_person)?;
        by.next().is_none().then_some(first)
    }

    pub fn notice_of(&self, gone: MachineId) -> Option<Notice> {
        let signature = self.body.forgotten.get(&gone)?.signed;
        Some(Notice { gone, signature })
    }

    pub fn to_tell(&self, machine: MachineId) -> Vec<Notice> {
        if self.role() == Role::Receives {
            return Vec::new();
        }
        let untold = self.body.forgotten.iter();
        let untold = untold.filter(|(_, gone)| !gone.told.contains_key(&machine));
        let untold = untold.map(|(&gone, kept)| Notice {
            gone,
            signature: kept.signed,
        });
        untold.collect()
    }

    pub fn not_told(&self) -> BTreeMap<MachineId, BTreeSet<MachineId>> {
        let met = self.body.bridges.iter();
        let met = met.filter(|bridge| bridge.waiting_since.is_none());
        let mut met: BTreeSet<_> = met.map(Bridge::machine).collect();
        met.extend(self.forgotten_by());
        let mut missing = BTreeMap::new();
        if self.role() == Role::Receives {
            return missing;
        }
        for (&gone, kept) in &self.body.forgotten {
            let still = met.iter().filter(|it| !kept.told.contains_key(it));
            let still: BTreeSet<_> = still.copied().collect();
            if !still.is_empty() {
                missing.insert(gone, still);
            }
        }
        missing
    }

    pub fn mail(&self) -> BTreeMap<MachineId, Mail> {
        let mut mail = BTreeMap::new();
        for gone in self.shown_out() {
            let mut notices: Vec<_> = self.notice_of(gone).into_iter().collect();
            let mut answers: Vec<_> = self.answers_to(gone).collect();
            answers.sort_by_key(|it| self.is_stranger(it.gone));
            notices.extend(answers);
            let forgets = true;
            mail.insert(gone, Mail { notices, forgets });
        }
        for by in self.forgotten_by() {
            let mut notices = self.to_tell(by);
            notices.sort_by_key(|it| self.is_stranger(it.gone));
            let forgets = false;
            if !notices.is_empty() {
                mail.insert(by, Mail { notices, forgets });
            }
        }
        mail
    }

    fn is_stranger(&self, gone: MachineId) -> bool {
        let gone = self.body.forgotten.get(&gone);
        gone.is_none_or(|gone| gone.card.is_none())
    }

    fn answers_to(&self, machine: MachineId) -> impl Iterator<Item = Notice> {
        let said = self.body.forgotten.iter();
        let said = said.filter(move |(_, gone)| gone.told.contains_key(&machine));
        said.map(|(&gone, kept)| Notice {
            gone,
            signature: kept.signed,
        })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub const fn was_replaced(&mut self) {
        self.is_replaced = true;
    }

    pub fn carry_to(&self, next: &mut Self) -> Result<(), RosterError> {
        let mut body = next.body.clone();
        let ours = next.keys.identity();
        for (&gone, kept) in &self.body.forgotten {
            let signed = next.keys.sign_list(&notice_text(ours, gone));
            let signed = signed.and_then(|it| it.try_into().ok());
            let again = Gone {
                signed: Base64Bytes(signed.ok_or(RosterError::CouldNotSign)?),
                told: BTreeMap::new(),
                ..kept.clone()
            };
            body.forgotten.insert(gone, again);
        }
        next.write(body)
    }

    fn strangers_by(&self, from: MachineId) -> usize {
        let forgotten = self.body.forgotten.values();
        let strangers = forgotten.filter(|it| it.card.is_none() && it.taken_by.contains(&from));
        strangers.count()
    }

    fn kept_card(&self, machine: MachineId) -> Option<&KeptCard> {
        let at = self.find(machine);
        let bridge = at.and_then(|at| self.body.bridges.get(at));
        let out = self.body.forgotten.get(&machine);
        let out = out.and_then(|it| it.card.as_ref());
        let card = bridge.map(|bridge| &bridge.theirs).or(out);
        card.or_else(|| self.body.forgotten_by.get(&machine))
    }

    fn card_of(&self, machine: MachineId) -> Option<Card> {
        Some(self.kept_card(machine)?.read()?.card)
    }

    fn without(&self, machine: MachineId) -> Result<(Body, Vec<Bridge>), RosterError> {
        self.without_these(machine, &self.leaving_with(machine))
    }

    fn without_these(
        &self,
        machine: MachineId,
        leaving: &BTreeSet<MachineId>,
    ) -> Result<(Body, Vec<Bridge>), RosterError> {
        let (left, kept) = self.split(|bridge| leaving.contains(&bridge.machine()));
        let signed = self
            .keys
            .sign_list(&notice_text(self.keys.identity(), machine));
        let signed = signed.and_then(|it| it.try_into().ok());
        let gone = Gone {
            signed: Base64Bytes(signed.ok_or(RosterError::CouldNotSign)?),
            told: BTreeMap::new(),
            card: self.kept_card(machine).cloned(),
            taken_by: BTreeSet::new(),
            by_a_person: false,
        };
        let mut next = self.body.clone();
        next.bridges = kept;
        next.forgotten.insert(machine, gone);
        next.forgotten_by.remove(&machine);
        next.ordered_out_by.remove(&machine);
        Ok((next, left))
    }

    pub fn is_vouched(&self, proof: &Proof, vouch: &Vouch) -> bool {
        let bridge = Bridge::keep("", proof, Some(vouch.clone()), 0);
        has_its_vouch(self.role(), &bridge, &self.body.bridges)
    }

    pub fn leaving_with(&self, machine: MachineId) -> BTreeSet<MachineId> {
        self.leaving_but(machine, None)
    }

    fn leaving_but(&self, machine: MachineId, stays: Option<MachineId>) -> BTreeSet<MachineId> {
        let mut leaving = BTreeSet::from([machine]);
        for bridge in &self.body.bridges {
            if let Some(vouch) = &bridge.vouched
                && leaving.contains(&vouch.by)
                && stays != Some(bridge.machine())
            {
                leaving.insert(bridge.machine());
            }
        }
        leaving
    }

    pub fn can_join(&self) -> Result<(), RosterError> {
        let is_free = self.joining.is_empty() && !self.is_replaced;
        is_free.then_some(()).ok_or(RosterError::AlreadyJoining)
    }

    pub fn may_add(&self, machine: MachineId, role: Role, now: u64) -> Result<(), RosterError> {
        if self.has_forgotten(machine) {
            return Err(RosterError::Forgotten);
        }
        let has_met = |bridge: &Bridge| bridge.waiting_since.is_none();
        let old = self.body.bridges.iter();
        let mut old = old.filter(|bridge| bridge.machine() == machine && !bridge.is_over(now));
        if old.any(|bridge| Role::from(bridge.theirs.role) != role) {
            return Err(RosterError::NotTheSame);
        }
        if self.vouched_by(machine).next().is_some() {
            return Err(RosterError::NeedsAVouch);
        }
        if self.needs_a_vouch(machine, now) && !self.body.bridges.iter().any(has_met) {
            return Err(RosterError::NeedsAVouch);
        }
        Ok(())
    }

    pub fn needs_a_vouch(&self, machine: MachineId, now: u64) -> bool {
        let mut others = self.body.bridges.iter();
        self.role() == Role::Receives
            && others.any(|bridge| bridge.machine() != machine && !bridge.is_over(now))
    }

    pub fn vouch_text(
        &self,
        proof: &Proof,
        from: MachineId,
        typed: &str,
    ) -> Result<String, Failure> {
        let met = self
            .body
            .bridges
            .iter()
            .find(|bridge| bridge.machine() == from && bridge.waiting_since.is_none());
        let asker = met.and_then(|bridge| bridge.theirs.read());
        let asker = asker.ok_or(Failure::BadCard)?.card;
        proof.vouch_text(self.keys.identity(), &asker, typed)
    }

    pub fn draw_a_name(&mut self) -> Result<String, RosterError> {
        let mut bytes = [0; 16];
        aws_lc_rs::rand::fill(&mut bytes).map_err(|_| RosterError::NoRandom)?;
        let name: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        let mut drawn = self.drawn()?;
        drawn.insert(name.clone());
        replace(&self.folder, NAMES, &drawn)?;
        self.joining.insert(name.clone());
        Ok(name)
    }

    pub fn gave_up(&mut self, name: &str) {
        self.joining.remove(name);
    }

    pub fn keys_to_delete(&self) -> Result<Vec<String>, RosterError> {
        if self.is_unsure {
            return Err(RosterError::Disk);
        }
        let in_use: BTreeSet<_> = self.bridge_names().collect();
        let mut drawn = self.drawn()?;
        drawn.retain(|name| !in_use.contains(name.as_str()) && !self.joining.contains(name));
        Ok(drawn.into_iter().collect())
    }

    pub fn key_is_gone(&self, name: &str) -> Result<(), RosterError> {
        let mut drawn = self.drawn()?;
        if drawn.remove(name) {
            replace(&self.folder, NAMES, &drawn)?;
        }
        Ok(())
    }

    fn drawn(&self) -> Result<BTreeSet<String>, RosterError> {
        let drawn: BTreeSet<String> = read_or_empty(&self.folder, NAMES)?;
        let are_names = drawn.iter().all(|name| is_key_name(name));
        are_names.then_some(drawn).ok_or(RosterError::Tampered)
    }

    pub fn count_a_try(&self, now: u64) -> Result<(), RosterError> {
        let known: Vec<u64> = read_or_empty(&self.folder, TRIES)?;
        let mut tries: Vec<u64> = known.iter().map(|at| (*at).min(now)).collect();
        tries.retain(|at| now - at < DAY_SECONDS);
        let is_allowed = tries.len() < TRIES_A_DAY;
        if is_allowed {
            tries.push(now);
        }
        if tries != known {
            replace(&self.folder, TRIES, &tries)?;
        }
        is_allowed.then_some(()).ok_or(RosterError::TooManyTries)
    }

    pub fn set_unreadable_aside(&self) -> Result<Vec<&'static str>, RosterError> {
        let mut aside = Vec::new();
        if read_or_empty::<Vec<u64>>(&self.folder, TRIES) == Err(RosterError::Tampered) {
            aside.push(TRIES);
        }
        if self.drawn() == Err(RosterError::Tampered) {
            aside.push(NAMES);
        }
        for name in &aside {
            let kept = self.folder.join(format!("{name}.unreadable"));
            fs::rename(self.folder.join(name), kept)?;
        }
        sync_folder(&self.folder)?;
        Ok(aside)
    }

    fn split(&self, leaves: impl Fn(&Bridge) -> bool) -> (Vec<Bridge>, Vec<Bridge>) {
        let bridges = self.body.bridges.iter().cloned();
        bridges.partition(|bridge| leaves(bridge))
    }

    pub fn take_out(&mut self, machine: MachineId) -> Result<Vec<String>, RosterError> {
        self.settle()?;
        self.find(machine).ok_or(RosterError::NotThere)?;
        let leaving = self.leaving_with(machine);
        let (gone, kept) = self.split(|bridge| leaving.contains(&bridge.machine()));
        let mut next = self.body.clone();
        next.bridges = kept;
        self.write(next)?;
        Ok(names(gone))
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

    fn check_body(&self, body: &Body) -> Result<(), RosterError> {
        let bridges = &body.bridges;
        let machines: BTreeSet<_> = bridges.iter().map(Bridge::machine).collect();
        let names: BTreeSet<_> = bridges.iter().map(|bridge| &bridge.name).collect();
        let is_single = machines.len() == bridges.len() && names.len() == bridges.len();
        if !is_single
            || body.format != body.needs_format()
            || (body.role == KeptRole::Receives && !body.to_deliver.is_empty())
            || body
                .ordered_out_by
                .keys()
                .any(|it| !body.forgotten_by.contains_key(it))
            || machines
                .iter()
                .any(|it| body.forgotten.contains_key(it) || body.forgotten_by.contains_key(it))
        {
            return Err(RosterError::Tampered);
        }
        bridges.iter().enumerate().try_for_each(|(at, bridge)| {
            let earlier = bridges.get(..at).unwrap_or_default();
            let is_let_in = match &bridge.stands {
                Some(stand) => {
                    body.role == KeptRole::Receives
                        && bridge.vouched.is_none()
                        && body.forgotten.contains_key(&stand.gone)
                        && self.is_ordered(bridge, stand.gone, &stand.signature)
                }
                None => has_its_vouch(body.role.into(), bridge, earlier),
            };
            if !is_let_in {
                return Err(RosterError::Tampered);
            }
            self.check_bridge(body.role.into(), bridge)
        })
    }

    fn check_bridge(&self, role: Role, bridge: &Bridge) -> Result<(), RosterError> {
        let ask = |_| RosterError::CouldNotAsk;
        let proof = bridge.proof().ok_or(RosterError::Tampered)?;
        let ours = &proof.ours.card;
        let is_ours = self.keys.asks().allows(ours)
            && ours.identity == self.keys.identity()
            && ours.role == role
            && ours.orders == self.keys.orders().map_err(ask)?
            && ours.confirms == self.keys.confirms(&bridge.name).map_err(ask)?;
        if !is_ours {
            return Err(RosterError::Tampered);
        }
        proof.check().map_err(|_| RosterError::Tampered)
    }

    fn write(&mut self, mut next: Body) -> Result<(), RosterError> {
        if self.is_unsure || self.is_replaced {
            return Err(RosterError::Disk);
        }
        let still: BTreeSet<_> = next.bridges.iter().map(Bridge::machine).collect();
        next.to_deliver.retain(|it| still.contains(&it.at));
        next.format = next.needs_format();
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
        self.is_unsure = true;
        replace(&self.folder, LIST, &sealed)?;
        self.is_unsure = false;
        self.counter = counter;
        self.body = next;
        Ok(())
    }
}

fn has_its_vouch(role: Role, bridge: &Bridge, earlier: &[Bridge]) -> bool {
    let needs_one = role == Role::Receives && !earlier.is_empty();
    let Some(vouch) = &bridge.vouched else {
        return !needs_one;
    };
    let voucher = earlier
        .iter()
        .find(|known| known.machine() == vouch.by && known.waiting_since.is_none())
        .and_then(|known| known.theirs.read());
    needs_one
        && voucher.is_some_and(|voucher| {
            let proof = bridge.proof();
            proof.is_some_and(|proof| proof.is_vouched(&voucher.card, &vouch.signature.0))
        })
}

pub(crate) fn is_key_name(name: &str) -> bool {
    let is_hex = |digit| matches!(digit, b'0'..=b'9' | b'a'..=b'f');
    name.len() == 32 && name.bytes().all(is_hex)
}

fn names(bridges: Vec<Bridge>) -> Vec<String> {
    bridges.into_iter().map(|bridge| bridge.name).collect()
}

fn read_or_empty<T: Default + DeserializeOwned>(
    folder: &Path,
    name: &str,
) -> Result<T, RosterError> {
    match fs::read(folder.join(name)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| RosterError::Tampered),
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(_) => Err(RosterError::Disk),
    }
}

pub(crate) fn replace(
    folder: &Path,
    name: &str,
    value: &impl Serialize,
) -> Result<(), RosterError> {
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
