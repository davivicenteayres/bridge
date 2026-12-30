use std::collections::BTreeMap;

use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
use rustls::crypto::aws_lc_rs::hpke::DH_KEM_X25519_HKDF_SHA256_AES_256 as SUITE;
use rustls::crypto::hpke::{EncapsulatedSecret, Hpke, HpkePrivateKey, HpkePublicKey};
use serde::{Deserialize, Serialize};

use crate::order::encoded;
use crate::peers::MachineId;

#[cfg(test)]
mod tests;

pub const KEY_HEADER: &str = "kiwibridge-address-key-v1";
pub const LETTER_HEADER: &str = "kiwibridge-address-letter-v1";
pub const LIFE_MILLIS: u64 = 24 * 60 * 60 * 1000;
pub const SKEW_MILLIS: u64 = 5 * 60 * 1000;
pub const LONGEST_ADDRESS: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LetterError {
    NoKey,
    NotUnderstood,
    NotSigned,
    OutOfTime,
    Older,
    ForAnotherKey,
    NotForUs,
    TooLong,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SignedKey {
    #[serde(with = "encoded")]
    key: Vec<u8>,
    made: u64,
    #[serde(with = "encoded")]
    signature: Vec<u8>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Letter {
    #[serde(with = "encoded")]
    key: Vec<u8>,
    sent: u64,
    #[serde(with = "encoded")]
    opens: Vec<u8>,
    #[serde(with = "encoded")]
    sealed: Vec<u8>,
    #[serde(with = "encoded")]
    signature: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TheirKey {
    of: MachineId,
    key: Vec<u8>,
}

pub struct LetterBox {
    ours: MachineId,
    public: Vec<u8>,
    private: HpkePrivateKey,
    last_sent: BTreeMap<MachineId, u64>,
    last_opened: BTreeMap<MachineId, u64>,
}

impl LetterBox {
    pub fn new(ours: MachineId) -> Result<Self, LetterError> {
        let pair = SUITE.generate_key_pair();
        let (public, private) = pair.map_err(|_| LetterError::NoKey)?;
        Ok(Self {
            ours,
            public: public.0,
            private,
            last_sent: BTreeMap::new(),
            last_opened: BTreeMap::new(),
        })
    }

    pub fn key(
        &self,
        now: u64,
        sign: impl FnOnce(&str) -> Vec<u8>,
    ) -> Result<Vec<u8>, LetterError> {
        let signature = sign(&key_text(self.ours, &self.public, now));
        written(&SignedKey {
            key: self.public.clone(),
            made: now,
            signature,
        })
    }

    pub fn seal(
        &mut self,
        address: &[u8],
        their: &TheirKey,
        now: u64,
        sign: impl FnOnce(&str) -> Vec<u8>,
    ) -> Result<Vec<u8>, LetterError> {
        let filled = filled(address)?;
        let last = self.last_sent.get(&their.of).copied().unwrap_or(0);
        let is_last_wrong = last.saturating_sub(now) > SKEW_MILLIS;
        let next = if is_last_wrong { now } else { last + 1 };
        let sent = now.max(next);
        let info = info(self.ours, their.of, &their.key, sent);
        let key = HpkePublicKey(their.key.clone());
        let sealed = SUITE.seal(info.as_bytes(), &[], &filled, &key);
        let (opens, sealed) = sealed.map_err(|_| LetterError::NoKey)?;
        self.last_sent.insert(their.of, sent);
        let signature = sign(&letter_text(&info, &opens.0, &sealed));
        written(&Letter {
            key: their.key.clone(),
            sent,
            opens: opens.0,
            sealed,
            signature,
        })
    }

    pub fn open(
        &mut self,
        letter: &[u8],
        from: MachineId,
        now: u64,
    ) -> Result<Vec<u8>, LetterError> {
        let letter: Letter = read(letter)?;
        if letter.key != self.public {
            return Err(LetterError::ForAnotherKey);
        }
        let info = info(from, self.ours, &letter.key, letter.sent);
        let text = letter_text(&info, &letter.opens, &letter.sealed);
        is_signed(from, &text, &letter.signature)?;
        is_in_time(letter.sent, now)?;
        let last = self.last_opened.get(&from);
        if last.is_some_and(|last| letter.sent <= *last) {
            return Err(LetterError::Older);
        }
        let opens = EncapsulatedSecret(letter.opens);
        let address = SUITE.open(&opens, info.as_bytes(), &[], &letter.sealed, &self.private);
        let address = address.map_err(|_| LetterError::NotForUs)?;
        let address = emptied(&address).ok_or(LetterError::NotUnderstood)?;
        self.last_opened.insert(from, letter.sent);
        Ok(address)
    }
}

impl TheirKey {
    pub fn read(key: &[u8], of: MachineId, now: u64) -> Result<Self, LetterError> {
        let signed: SignedKey = read(key)?;
        let text = key_text(of, &signed.key, signed.made);
        is_signed(of, &text, &signed.signature)?;
        is_in_time(signed.made, now)?;
        Ok(Self {
            of,
            key: signed.key,
        })
    }
}

fn key_text(of: MachineId, key: &[u8], made: u64) -> String {
    let key = encoded::text(key);
    format!("{KEY_HEADER}\nof:{of}\nkey:{key}\nmade:{made}\n")
}

fn info(from: MachineId, to: MachineId, key: &[u8], sent: u64) -> String {
    let key = encoded::text(key);
    format!("{LETTER_HEADER}\nfrom:{from}\nto:{to}\nkey:{key}\nsent:{sent}\n")
}

fn letter_text(info: &str, opens: &[u8], sealed: &[u8]) -> String {
    let hash = |bytes| encoded::text(digest(&SHA256, bytes).as_ref());
    let (opens, sealed) = (hash(opens), hash(sealed));
    format!("{info}opens:{opens}\nsealed:{sealed}\n")
}

fn is_signed(by: MachineId, text: &str, signature: &[u8]) -> Result<(), LetterError> {
    let key = UnparsedPublicKey::new(&ED25519, by.bytes());
    let checked = key.verify(text.as_bytes(), signature);
    checked.map_err(|_| LetterError::NotSigned)
}

fn is_in_time(at: u64, now: u64) -> Result<(), LetterError> {
    let is_old = now.saturating_sub(at) >= LIFE_MILLIS;
    let is_ahead = at.saturating_sub(now) > SKEW_MILLIS;
    let is_good = !is_old && !is_ahead;
    is_good.then_some(()).ok_or(LetterError::OutOfTime)
}

fn filled(address: &[u8]) -> Result<Vec<u8>, LetterError> {
    let length = u16::try_from(address.len()).map_err(|_| LetterError::TooLong)?;
    if address.len() > LONGEST_ADDRESS {
        return Err(LetterError::TooLong);
    }
    let mut filled = length.to_be_bytes().to_vec();
    filled.extend_from_slice(address);
    filled.resize(2 + LONGEST_ADDRESS, 0);
    Ok(filled)
}

fn emptied(filled: &[u8]) -> Option<Vec<u8>> {
    if filled.len() != 2 + LONGEST_ADDRESS {
        return None;
    }
    let (length, rest) = filled.split_first_chunk()?;
    let length = usize::from(u16::from_be_bytes(*length));
    Some(rest.get(..length)?.to_vec())
}

fn written(what: &impl Serialize) -> Result<Vec<u8>, LetterError> {
    serde_json::to_vec(what).map_err(|_| LetterError::NotUnderstood)
}

fn read<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Result<T, LetterError> {
    serde_json::from_slice(bytes).map_err(|_| LetterError::NotUnderstood)
}
