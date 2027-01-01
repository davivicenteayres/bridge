use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED, ED25519, UnparsedPublicKey};
use serde::{Deserialize, Serialize, Serializer};

use crate::confirm::{Confirmation, Role};
use crate::join::Card;
use crate::order::{Base64Bytes, FORGET_HEADER, OrderSignature, STAND_HEADER};
use crate::peers::MachineId;

pub const MOST_AT_ONCE: usize = 64;
pub const MOST_IN_THE_MAIL: usize = 10;
const ONE: usize = 32 + 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Notice {
    pub gone: MachineId,
    pub signature: OrderSignature,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Stand {
    pub by: MachineId,
    pub gone: MachineId,
    pub signature: Confirmation,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ToDeliver {
    pub at: MachineId,
    pub stand: Stand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Standing {
    pub at: MachineId,
    pub by: MachineId,
    pub gone: MachineId,
    #[serde(serialize_with = "in_hex")]
    pub bridge: [u8; 32],
}

fn in_hex<S: Serializer>(bytes: &[u8; 32], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&hex(bytes))
}

fn hex(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl Standing {
    pub fn text(&self) -> String {
        let Self {
            at,
            by,
            gone,
            bridge,
        } = self;
        let bridge = hex(bridge);
        format!("{STAND_HEADER}\nat:{at}\nby:{by}\ngone:{gone}\nbridge:{bridge}\n")
    }

    pub const fn signed(self, signature: Vec<u8>) -> ToDeliver {
        let Self { at, by, gone, .. } = self;
        let signature = Confirmation(signature);
        let stand = Stand {
            by,
            gone,
            signature,
        };
        ToDeliver { at, stand }
    }

    pub fn is_by(&self, card: &Card, signature: &Confirmation) -> bool {
        let is_theirs = card.identity == self.by && card.role == Role::Controls;
        let key = card.confirms.as_ref().filter(|_| is_theirs);
        key.is_some_and(|key| key.verifies(&self.text(), &signature.0))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mail {
    pub notices: Vec<Notice>,
    pub forgets: bool,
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

pub fn mailed(notices: &[Notice]) -> Vec<u8> {
    let some = notices.iter().take(MOST_IN_THE_MAIL);
    let some = some.flat_map(|it| [&it.gone.bytes()[..], &it.signature.0].concat());
    some.collect()
}

pub fn opened(mail: &[u8]) -> Vec<Notice> {
    let some = mail.as_chunks::<ONE>().0.iter().take(MOST_IN_THE_MAIL);
    let read = |one: &[u8; ONE]| {
        let (gone, signature) = one.split_first_chunk::<32>()?;
        Some(Notice {
            gone: MachineId::new(*gone),
            signature: Base64Bytes(signature.try_into().ok()?),
        })
    };
    some.filter_map(read).collect()
}

#[cfg(test)]
mod tests {
    use fake_accounts::LONGEST_NOTICE;

    use super::*;

    #[test]
    fn a_full_mail_fits_the_server_and_comes_back_whole() {
        let one = |number: u8| Notice {
            gone: MachineId::new([number; 32]),
            signature: Base64Bytes([number; 64]),
        };
        let all: Vec<Notice> = (0..20).map(one).collect();
        let mail = mailed(&all);
        assert!(mail.len() <= LONGEST_NOTICE);
        assert_eq!(opened(&mail), all[..MOST_IN_THE_MAIL]);
        assert_eq!(opened(&mail[..mail.len() - 1]).len(), MOST_IN_THE_MAIL - 1);
    }
}
