use std::collections::BTreeMap;
use std::fmt::{self, Write};
use std::net::{IpAddr, Ipv6Addr};
use std::time::{Duration, Instant};

use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::hmac::{self, HMAC_SHA256, Key};
use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};

#[cfg(test)]
mod tests;

pub const HEADER: &str = "kiwibridge-accounts-v1";
pub const NONCE_LIFE: Duration = Duration::from_secs(60);
pub const NONCE_BYTES: usize = 16 + 8 + 32;
const SWEEP_MILLIS: u64 = 1_000;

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

#[derive(Clone, Copy)]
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

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    Known(Identity),
    Stranger(IpAddr),
}

shows_only_its_name!(Source, Site);

impl fmt::Debug for Request<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Request")
    }
}

impl Source {
    pub fn stranger(address: IpAddr) -> Self {
        Self::Stranger(cut(address, 4))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Site(IpAddr);

impl Site {
    pub fn of(address: IpAddr) -> Self {
        Self(cut(address, 3))
    }
}

fn cut(address: IpAddr, kept: usize) -> IpAddr {
    match address.to_canonical() {
        IpAddr::V6(it) => {
            let mut segments = it.segments();
            for segment in segments.iter_mut().skip(kept) {
                *segment = 0;
            }
            IpAddr::V6(Ipv6Addr::from(segments))
        }
        it @ IpAddr::V4(_) => it,
    }
}

#[derive(Clone, Copy, Debug)]
struct Most {
    known: usize,
    stranger: usize,
    site: usize,
    strangers: usize,
}

const MOST: Most = Most {
    known: 600,
    stranger: 60,
    site: 600,
    strangers: 50_000,
};

pub struct Counter {
    server: String,
    key: Key,
    opened: Instant,
    used: BTreeMap<[u8; 16], (u64, Source)>,
    by_source: BTreeMap<Source, usize>,
    by_site: BTreeMap<Site, usize>,
    strangers: usize,
    swept: u64,
    most: Most,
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
            by_source: BTreeMap::new(),
            by_site: BTreeMap::new(),
            strangers: 0,
            swept: 0,
            most: MOST,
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

    pub fn accept(
        &mut self,
        request: &Request<'_>,
        source: Source,
        now: Instant,
    ) -> Result<(), Refusal> {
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
        self.sweep(now);
        if self.is_full_for(source) {
            return Err(Refusal::Busy);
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
        self.used.insert(drawn, (made_at, source));
        self.count(source);
        Ok(())
    }

    fn count(&mut self, source: Source) {
        *self.by_source.entry(source).or_default() += 1;
        if let Source::Stranger(address) = source {
            *self.by_site.entry(Site::of(address)).or_default() += 1;
            self.strangers += 1;
        }
    }

    fn is_full_for(&self, source: Source) -> bool {
        let used = self.by_source.get(&source).copied().unwrap_or(0);
        match source {
            Source::Known(_) => used >= self.most.known,
            Source::Stranger(address) => {
                let site = self.by_site.get(&Site::of(address)).copied().unwrap_or(0);
                used >= self.most.stranger
                    || site >= self.most.site
                    || self.strangers >= self.most.strangers
            }
        }
    }

    fn sweep(&mut self, now: u64) {
        if now.saturating_sub(self.swept) < SWEEP_MILLIS {
            return;
        }
        self.swept = now;
        self.used.retain(|_, (made_at, _)| is_alive(*made_at, now));
        self.by_source.clear();
        self.strangers = 0;
        self.by_site.clear();
        let sources: Vec<Source> = self.used.values().map(|(_, source)| *source).collect();
        for source in sources {
            self.count(source);
        }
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
