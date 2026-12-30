use aws_lc_rs::signature::{
    ECDSA_P256_SHA256_FIXED, ParsedPublicKey, RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey,
};
use serde::{Deserialize, Serialize};

use crate::order::{Action, Base64Bytes, Nonce, Order, body, encoded};
use crate::peers::{MachineId, OrderKey};

pub const CONFIRM_HEADER: &str = "kiwibridge-host-confirm-v1";
pub const PASS_HEADER: &str = "kiwibridge-host-pass-v1";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    #[default]
    Controls,
    Receives,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Allows {
    LookAndStop,
    Everything,
}

impl Allows {
    const fn word(self) -> &'static str {
        match self {
            Self::LookAndStop => "look-and-stop",
            Self::Everything => "everything",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    Nothing,
    DayPass,
    EachTime,
}

impl Role {
    pub const fn pass(self) -> Allows {
        match self {
            Self::Controls => Allows::LookAndStop,
            Self::Receives => Allows::Everything,
        }
    }

    pub const fn needs(self, action: Action) -> Need {
        match (action, self) {
            (Action::See | Action::Follow, _) => Need::Nothing,
            (Action::Agents | Action::Stop | Action::Code, _) => Need::DayPass,
            (Action::Open | Action::Message | Action::Move, Self::Receives) => Need::DayPass,
            (Action::Open | Action::Message | Action::Move, Self::Controls) => Need::EachTime,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfirmKey {
    Enclave(OrderKey),
    Hello(Vec<u8>),
}

impl ConfirmKey {
    pub fn hello(spki: Vec<u8>) -> Option<Self> {
        ParsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, &spki)
            .is_ok()
            .then_some(Self::Hello(spki))
    }

    pub(crate) fn verifies(&self, text: &str, signature: &[u8]) -> bool {
        match self {
            Self::Enclave(key) => UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, key.bytes())
                .verify(text.as_bytes(), signature)
                .is_ok(),
            Self::Hello(spki) => UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, spki)
                .verify(text.as_bytes(), signature)
                .is_ok(),
        }
    }

    pub fn confirms(&self, from: MachineId, order: &Order) -> bool {
        order.confirmation.as_ref().is_some_and(|signature| {
            let text = confirm_text(from, order.to, order.action, &order.data, &order.nonce);
            self.verifies(&text, &signature.0)
        })
    }

    pub fn grants(&self, from: MachineId, pass: &Pass) -> bool {
        let text = pass_text(from, pass.to, pass.allows, &pass.nonce);
        self.verifies(&text, &pass.signature.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pass {
    pub to: MachineId,
    pub allows: Allows,
    pub nonce: Nonce,
    pub signature: Confirmation,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Confirmation(#[serde(with = "encoded")] pub Vec<u8>);

pub fn confirm_text(
    from: MachineId,
    to: MachineId,
    action: Action,
    data: &str,
    nonce: &Nonce,
) -> String {
    body(CONFIRM_HEADER, from, to, action, data, nonce)
}

pub fn pass_text(from: MachineId, to: MachineId, allows: Allows, nonce: &Nonce) -> String {
    let Base64Bytes(bytes) = nonce;
    format!(
        "{PASS_HEADER}\nfrom:{from}\nto:{to}\nallows:{}\nnonce:{}\n",
        allows.word(),
        encoded::text(bytes)
    )
}
