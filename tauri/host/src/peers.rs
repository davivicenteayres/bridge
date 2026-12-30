use std::collections::BTreeMap;
use std::fmt;

use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED, ParsedPublicKey};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

use crate::confirm::ConfirmKey;

pub const ORDER_KEY_BYTES: usize = 65;
const UNCOMPRESSED_POINT: u8 = 4;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MachineId([u8; 32]);

impl MachineId {
    pub const fn new(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub const fn bytes(&self) -> &[u8; 32] {
        &self.0
    }

    fn parse(text: &str) -> Option<Self> {
        let digits = text.as_bytes();
        if digits.len() != 64
            || !digits
                .iter()
                .all(|digit| matches!(digit, b'0'..=b'9' | b'a'..=b'f'))
        {
            return None;
        }
        let mut bytes = [0; 32];
        for (byte, pair) in bytes.iter_mut().zip(digits.as_chunks::<2>().0) {
            *byte = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
        }
        Some(Self(bytes))
    }
}

impl fmt::Display for MachineId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

impl fmt::Debug for MachineId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl Serialize for MachineId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for MachineId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).ok_or_else(|| D::Error::custom("not a machine id"))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderKey([u8; ORDER_KEY_BYTES]);

impl OrderKey {
    pub fn new(point: [u8; ORDER_KEY_BYTES]) -> Option<Self> {
        let is_on_the_curve = ParsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, point).is_ok();
        (point[0] == UNCOMPRESSED_POINT && is_on_the_curve).then_some(Self(point))
    }

    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Peer {
    pub orders: Option<OrderKey>,
    pub confirms: Option<ConfirmKey>,
}

#[derive(Clone, Debug, Default)]
pub struct Peers(BTreeMap<MachineId, Peer>);

impl Peers {
    pub fn add(&mut self, machine: MachineId, peer: Peer) {
        self.0.insert(machine, peer);
    }

    pub fn forget(&mut self, machine: MachineId) {
        self.0.remove(&machine);
    }

    pub fn machines(&self) -> impl Iterator<Item = MachineId> {
        self.0.keys().copied()
    }

    pub fn get(&self, machine: MachineId) -> Option<&Peer> {
        self.0.get(&machine)
    }
}
