use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

use crate::peers::{MachineId, OrderKey};

pub const HEADER: &str = "kiwibridge-host-order-v1";
pub const MAX_ORDER_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
}

impl Action {
    const fn word(self) -> &'static str {
        match self {
            Self::See => "see",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Order {
    pub to: MachineId,
    pub action: Action,
    pub nonce: Nonce,
    pub signature: OrderSignature,
}

impl Order {
    pub fn read(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > MAX_ORDER_BYTES {
            return None;
        }
        serde_json::from_slice(bytes).ok()
    }

    pub fn is_signed_by(&self, from: MachineId, key: &OrderKey) -> bool {
        let text = signed_text(from, self.to, self.action, &self.nonce);
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, key.bytes())
            .verify(text.as_bytes(), &self.signature.0)
            .is_ok()
    }
}

pub fn is_order_text(text: &str) -> bool {
    text.len() <= MAX_ORDER_BYTES
        && text
            .strip_prefix(HEADER)
            .is_some_and(|rest| rest.starts_with('\n'))
}

pub fn signed_text(from: MachineId, to: MachineId, action: Action, nonce: &Nonce) -> String {
    format!(
        "{HEADER}\nfrom:{from}\nto:{to}\naction:{}\nnonce:{}\n",
        action.word(),
        STANDARD.encode(nonce.0)
    )
}
