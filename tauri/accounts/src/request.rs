use std::collections::BTreeMap;
use std::fmt::Write;
use std::time::{Duration, Instant};

use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::hmac::{self, HMAC_SHA256, Key};
use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};

#[cfg(test)]
mod tests;

pub const HEADER: &str = "kiwibridge-accounts-v1";
pub const NONCE_LIFE: Duration = Duration::from_secs(60);
pub const NONCE_BYTES: usize = 16 + 8 + 32;
const MOST_USED: usize = 100_000;

pub type Nonce = [u8; NONCE_BYTES];
pub type Identity = [u8; 32];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    BadNonce,
    Expired,
    Repeated,
    BadSignature,
    Busy,
}

#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    pub from: Identity,
    pub action: &'a str,
    pub body: &'a [u8],
    pub nonce: &'a [u8],
    pub signature: &'a [u8],
}

pub fn signed_text(
    server: &str,
    from: &Identity,
    action: &str,
    body: &[u8],
    nonce: &[u8],
) -> String {
    let body = digest(&SHA256, body);
    let (from, body, nonce) = (hex(from), hex(body.as_ref()), hex(nonce));
    format!("{HEADER}\nserver:{server}\nfrom:{from}\naction:{action}\nbody:{body}\nnonce:{nonce}\n")
}

pub struct Counter {
    server: String,
    key: Key,
    opened: Instant,
    used: BTreeMap<[u8; 16], u64>,
    most_used: usize,
}

impl Counter {
    pub fn new(server: &str, now: Instant) -> Option<Self> {
        let mut secret = [0; 32];
        aws_lc_rs::rand::fill(&mut secret).ok()?;
        Some(Self {
            server: server.to_owned(),
            key: Key::new(HMAC_SHA256, &secret),
            opened: now,
            used: BTreeMap::new(),
            most_used: MOST_USED,
        })
    }

    pub fn nonce(&self, now: Instant) -> Option<Nonce> {
        let mut nonce = [0; NONCE_BYTES];
        let (drawn, rest) = nonce.split_at_mut(16);
        aws_lc_rs::rand::fill(drawn).ok()?;
        rest[..8].copy_from_slice(&self.millis(now).to_be_bytes());
        let tag = hmac::sign(&self.key, &nonce[..24]);
        nonce[24..].copy_from_slice(tag.as_ref());
        Some(nonce)
    }

    pub fn accept(&mut self, request: &Request<'_>, now: Instant) -> Result<(), Refusal> {
        let nonce: &Nonce = request.nonce.try_into().map_err(|_| Refusal::BadNonce)?;
        let (made, tag) = nonce.split_at(24);
        hmac::verify(&self.key, made, tag).map_err(|_| Refusal::BadNonce)?;
        let (drawn, made_at) = made.split_at(16);
        let drawn: [u8; 16] = drawn.try_into().map_err(|_| Refusal::BadNonce)?;
        let made_at: [u8; 8] = made_at.try_into().map_err(|_| Refusal::BadNonce)?;
        let made_at = u64::from_be_bytes(made_at);
        let now = self.millis(now);
        if !is_alive(made_at, now) {
            return Err(Refusal::Expired);
        }
        if self.used.contains_key(&drawn) {
            return Err(Refusal::Repeated);
        }
        let text = signed_text(
            &self.server,
            &request.from,
            request.action,
            request.body,
            request.nonce,
        );
        UnparsedPublicKey::new(&ED25519, request.from)
            .verify(text.as_bytes(), request.signature)
            .map_err(|_| Refusal::BadSignature)?;
        if self.used.len() >= self.most_used {
            self.used.retain(|_, made_at| is_alive(*made_at, now));
        }
        if self.used.len() >= self.most_used {
            return Err(Refusal::Busy);
        }
        self.used.insert(drawn, made_at);
        Ok(())
    }

    fn millis(&self, now: Instant) -> u64 {
        let since = now.saturating_duration_since(self.opened).as_millis();
        u64::try_from(since).unwrap_or(u64::MAX)
    }
}

fn is_alive(made_at: u64, now: u64) -> bool {
    now.checked_sub(made_at)
        .is_some_and(|age| u128::from(age) < NONCE_LIFE.as_millis())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}
