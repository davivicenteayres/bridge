use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED, ED25519, UnparsedPublicKey};
use serde::{Deserialize, Serialize};

use crate::join::Card;
use crate::order::{FORGET_HEADER, OrderSignature};
use crate::peers::MachineId;

pub const MOST_AT_ONCE: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Notice {
    pub gone: MachineId,
    pub signature: OrderSignature,
}

impl Notice {
    pub fn is_by(&self, card: &Card) -> bool {
        let text = notice_text(card.identity, self.gone);
        let checked = match &card.orders {
            Some(key) => UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, key.bytes())
                .verify(text.as_bytes(), &self.signature.0),
            None => UnparsedPublicKey::new(&ED25519, card.identity.bytes())
                .verify(text.as_bytes(), &self.signature.0),
        };
        checked.is_ok()
    }
}

pub fn notice_text(by: MachineId, gone: MachineId) -> String {
    format!("{FORGET_HEADER}\nby:{by}\ngone:{gone}\n")
}
