use std::fmt;

use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

use crate::confirm::Confirmation;
use crate::peers::{MachineId, OrderKey};

pub const HEADER: &str = "kiwibridge-host-order-v1";
pub const FORGET_HEADER: &str = "kiwibridge-host-forget-v1";
pub const STAND_HEADER: &str = "kiwibridge-host-stand-v1";
pub const LIST_HEADER: &str = "kiwibridge-host-list-v1";
pub const MAX_ORDER_BYTES: usize = 32 * 1024;
pub const MAX_SIGNED_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Base64Bytes<const N: usize>(pub [u8; N]);

pub type Nonce = Base64Bytes<32>;
pub type OrderSignature = Base64Bytes<64>;

impl<const N: usize> Serialize for Base64Bytes<N> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&STANDARD.encode(self.0))
    }
}

impl<'de, const N: usize> Deserialize<'de> for Base64Bytes<N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let bytes = STANDARD.decode(text).map_err(D::Error::custom)?;
        bytes
            .try_into()
            .map(Self)
            .map_err(|_| D::Error::custom("wrong length"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    See,
    Agents,
    Stop,
    Open,
    Message,
    Move,
    Follow,
    Code,
}

impl Action {
    const fn word(self) -> &'static str {
        match self {
            Self::See => "see",
            Self::Agents => "agents",
            Self::Stop => "stop",
            Self::Open => "open",
            Self::Message => "message",
            Self::Move => "move",
            Self::Follow => "follow",
            Self::Code => "code",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Order {
    pub to: MachineId,
    pub action: Action,
    #[serde(default)]
    pub data: String,
    pub nonce: Nonce,
    pub signature: OrderSignature,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirmation: Option<Confirmation>,
}

impl fmt::Debug for Order {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Order")
            .field("to", &self.to)
            .field("action", &self.action)
            .field("bytes", &self.data.len())
            .finish_non_exhaustive()
    }
}

impl Order {
    pub fn is_signed_by(&self, from: MachineId, key: &OrderKey) -> bool {
        let text = signed_text(from, self.to, self.action, &self.data, &self.nonce);
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, key.bytes())
            .verify(text.as_bytes(), &self.signature.0)
            .is_ok()
    }
}

pub fn is_order_text(text: &str) -> bool {
    text.len() <= MAX_SIGNED_BYTES && (starts_with(text, HEADER) || is_list_text(text))
}

pub fn is_list_text(text: &str) -> bool {
    starts_with(text, LIST_HEADER) || starts_with(text, FORGET_HEADER)
}

fn starts_with(text: &str, header: &str) -> bool {
    let rest = text.strip_prefix(header);
    rest.is_some_and(|rest| rest.starts_with('\n'))
}

pub fn signed_text(
    from: MachineId,
    to: MachineId,
    action: Action,
    data: &str,
    nonce: &Nonce,
) -> String {
    body(HEADER, from, to, action, data, nonce)
}

pub(crate) fn body(
    header: &str,
    from: MachineId,
    to: MachineId,
    action: Action,
    data: &str,
    nonce: &Nonce,
) -> String {
    format!(
        "{header}\nfrom:{from}\nto:{to}\naction:{}\ndata:{}\nnonce:{}\n",
        action.word(),
        encoded::text(digest(&SHA256, data.as_bytes()).as_ref()),
        encoded::text(&nonce.0)
    )
}

pub(crate) mod encoded {
    use super::{Deserialize, Deserializer, Engine, Error, STANDARD, Serializer};

    pub(crate) fn text(bytes: &[u8]) -> String {
        STANDARD.encode(bytes)
    }

    pub(crate) fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&text(bytes))
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(deserializer)?;
        STANDARD.decode(text).map_err(D::Error::custom)
    }
}
