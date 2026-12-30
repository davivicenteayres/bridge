use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};

use crate::confirm::{ConfirmKey, Role};
use crate::peers::{MachineId, OrderKey, Peer};

#[cfg(test)]
pub(crate) mod tests;

pub const JOIN_HEADER: &str = "kiwibridge-host-join-v1";
pub const LASTS_SECONDS: u64 = 5 * 60;
const COMMIT_LABEL: &[u8] = b"kiwibridge-host-join-v1 commitment";
const TRANSCRIPT_LABEL: &[u8] = b"kiwibridge-host-join-v1 transcript";
const NUMBER_LABEL: &[u8] = b"kiwibridge-host-join-v1 number";
const NUMBERS: u64 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Expired,
    NoRandom,
    BadCard,
    NeedsAPerson,
    NobodyControls,
    Reflected,
    BrokenCommitment,
    WrongNumber,
    BadSignature,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asks {
    APerson,
    TheTerminal,
}

impl Asks {
    pub const fn here() -> Self {
        if cfg!(any(windows, target_os = "macos")) {
            Self::APerson
        } else {
            Self::TheTerminal
        }
    }

    pub fn allows(self, ours: &Card) -> bool {
        self == Self::TheTerminal || ours.confirms.is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    A,
    B,
}

impl Side {
    pub const fn other(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::A,
        }
    }

    const fn word(self) -> &'static str {
        match self {
            Self::A => "a",
            Self::B => "b",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Session(pub [u8; 32]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Commitment(pub [u8; 32]);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub identity: MachineId,
    pub orders: Option<OrderKey>,
    pub confirms: Option<ConfirmKey>,
    pub role: Role,
}

impl Card {
    fn is_whole(&self) -> bool {
        match self.role {
            Role::Controls => match (&self.orders, &self.confirms) {
                (Some(orders), Some(confirms)) => orders.bytes() != confirm_bytes(confirms),
                _ => false,
            },
            Role::Receives => self.orders.is_none(),
        }
    }

    fn keys(&self) -> impl Iterator<Item = &[u8]> {
        let orders = self.orders.as_ref().map(OrderKey::bytes);
        orders
            .into_iter()
            .chain(self.confirms.as_ref().map(confirm_bytes))
    }

    fn shares_a_key_with(&self, other: &Self) -> bool {
        self.identity == other.identity || self.keys().any(|key| other.keys().any(|it| it == key))
    }

    fn bytes(&self) -> Vec<u8> {
        let (kind, confirms): (&[u8], &[u8]) = match &self.confirms {
            None => (b"none", b""),
            Some(ConfirmKey::Enclave(key)) => (b"enclave", key.bytes()),
            Some(ConfirmKey::Hello(spki)) => (b"hello", spki),
        };
        let role: &[u8] = match self.role {
            Role::Controls => b"controls",
            Role::Receives => b"receives",
        };
        let orders = self.orders.as_ref().map_or(&b""[..], OrderKey::bytes);
        framed(&[self.identity.bytes(), orders, kind, confirms, role])
    }

    fn signed(&self, text: &str, signature: &[u8]) -> bool {
        match &self.confirms {
            Some(key) => key.verifies(text, signature),
            None => UnparsedPublicKey::new(&ED25519, self.identity.bytes())
                .verify(text.as_bytes(), signature)
                .is_ok(),
        }
    }

    fn peer(&self) -> Peer {
        Peer {
            orders: self.orders.clone(),
            confirms: self.confirms.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opening {
    pub card: Card,
    pub salt: [u8; 32],
}

impl Opening {
    fn commitment(&self, session: Session, side: Side) -> Commitment {
        Commitment(hash(&[
            COMMIT_LABEL,
            &session.0,
            side.word().as_bytes(),
            &self.card.bytes(),
            &self.salt,
        ]))
    }
}

#[derive(Clone, Copy, Debug)]
struct Clock(u64);

impl Clock {
    fn check(self, now: u64) -> Result<(), Failure> {
        match now.checked_sub(self.0) {
            Some(passed) if passed < LASTS_SECONDS => Ok(()),
            _ => Err(Failure::Expired),
        }
    }
}

#[derive(Debug)]
pub struct Committed {
    session: Session,
    side: Side,
    ours: Opening,
    since: Clock,
}

impl Committed {
    pub fn start(
        session: Session,
        side: Side,
        card: Card,
        asks: Asks,
        now: u64,
    ) -> Result<(Self, Commitment), Failure> {
        if !asks.allows(&card) {
            return Err(Failure::NeedsAPerson);
        }
        if !card.is_whole() {
            return Err(Failure::BadCard);
        }
        let mut salt = [0; 32];
        aws_lc_rs::rand::fill(&mut salt).map_err(|_| Failure::NoRandom)?;
        let ours = Opening { card, salt };
        let commitment = ours.commitment(session, side);
        let committed = Self {
            session,
            side,
            ours,
            since: Clock(now),
        };
        Ok((committed, commitment))
    }

    pub fn receive(self, theirs: Commitment, now: u64) -> Result<(Opened, Opening), Failure> {
        self.since.check(now)?;
        if theirs == self.ours.commitment(self.session, self.side) {
            return Err(Failure::Reflected);
        }
        let ours = self.ours.clone();
        Ok((
            Opened {
                start: self,
                theirs,
            },
            ours,
        ))
    }
}

#[derive(Debug)]
pub struct Opened {
    start: Committed,
    theirs: Commitment,
}

impl Opened {
    pub fn receive(self, theirs: Opening, now: u64) -> Result<Compared, Failure> {
        let Committed {
            session,
            side,
            ours,
            since,
        } = self.start;
        since.check(now)?;
        if theirs.commitment(session, side.other()) != self.theirs {
            return Err(Failure::BrokenCommitment);
        }
        let exchange = Exchange::new(session, side, ours, theirs)?;
        Ok(Compared { exchange, since })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Exchange {
    session: Session,
    side: Side,
    ours: Opening,
    theirs: Opening,
    transcript: [u8; 32],
}

impl Exchange {
    fn new(session: Session, side: Side, ours: Opening, theirs: Opening) -> Result<Self, Failure> {
        if !ours.card.is_whole() || !theirs.card.is_whole() {
            return Err(Failure::BadCard);
        }
        if ours.card.role == Role::Receives && theirs.card.role == Role::Receives {
            return Err(Failure::NobodyControls);
        }
        if ours.card.shares_a_key_with(&theirs.card) {
            return Err(Failure::Reflected);
        }
        let (a, b) = match side {
            Side::A => (&ours, &theirs),
            Side::B => (&theirs, &ours),
        };
        let transcript = hash(&[
            TRANSCRIPT_LABEL,
            &session.0,
            &a.commitment(session, Side::A).0,
            &b.commitment(session, Side::B).0,
            &a.card.bytes(),
            &a.salt,
            &b.card.bytes(),
            &b.salt,
        ]);
        Ok(Self {
            session,
            side,
            ours,
            theirs,
            transcript,
        })
    }

    fn number(&self, side: Side) -> String {
        let [a, b, c, d, e, f, g, h, ..] =
            hash(&[NUMBER_LABEL, &self.transcript, side.word().as_bytes()]);
        let number = u64::from_be_bytes([a, b, c, d, e, f, g, h]) % NUMBERS;
        format!("{number:06}")
    }

    fn text(&self, side: Side) -> String {
        let side = side.word();
        format!("{JOIN_HEADER}\nside:{side}\n{}accepted\n", self.about())
    }

    fn vouch_text(&self, by: MachineId) -> String {
        format!("{JOIN_HEADER}\nvouch:{by}\n{}vouched\n", self.about())
    }

    fn about(&self) -> String {
        let (a, b) = match self.side {
            Side::A => (self.ours.card.identity, self.theirs.card.identity),
            Side::B => (self.theirs.card.identity, self.ours.card.identity),
        };
        let transcript: String = self
            .transcript
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        format!("transcript:{transcript}\na:{a}\nb:{b}\n")
    }
}

#[derive(Debug)]
pub struct Compared {
    exchange: Exchange,
    since: Clock,
}

impl Compared {
    pub const fn machine(&self) -> MachineId {
        self.exchange.theirs.card.identity
    }

    pub const fn role(&self) -> Role {
        self.exchange.theirs.card.role
    }

    pub fn shown_here(&self) -> String {
        self.exchange.number(self.exchange.side)
    }

    pub fn typed(self, number: &str, now: u64) -> Result<Accepting, Failure> {
        self.since.check(now)?;
        if number != self.exchange.number(self.exchange.side.other()) {
            return Err(Failure::WrongNumber);
        }
        Ok(Accepting {
            exchange: self.exchange,
            since: self.since,
        })
    }
}

#[derive(Debug)]
pub struct Accepting {
    exchange: Exchange,
    since: Clock,
}

impl Accepting {
    pub const fn parts(&self) -> (Session, Side, &Opening, &Opening) {
        let of = &self.exchange;
        (of.session, of.side, &of.ours, &of.theirs)
    }

    pub fn to_sign(&self) -> String {
        self.exchange.text(self.exchange.side)
    }

    pub fn signed(self, ours: Vec<u8>, now: u64) -> Result<Accepted, Failure> {
        self.since.check(now)?;
        if !self.exchange.ours.card.signed(&self.to_sign(), &ours) {
            return Err(Failure::BadSignature);
        }
        Ok(Accepted {
            exchange: self.exchange,
            since: self.since,
            ours,
        })
    }
}

#[derive(Debug)]
pub struct Accepted {
    exchange: Exchange,
    since: Clock,
    ours: Vec<u8>,
}

impl Accepted {
    pub fn signature(&self) -> &[u8] {
        &self.ours
    }

    pub fn receive(self, theirs: &[u8], now: u64) -> Result<Proof, Failure> {
        self.since.check(now)?;
        let Exchange {
            session,
            side,
            ours,
            theirs: opened,
            ..
        } = self.exchange;
        let proof = Proof {
            session,
            side,
            ours,
            theirs: opened,
            signed_here: self.ours,
            signed_there: theirs.to_vec(),
        };
        proof.check()?;
        Ok(proof)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proof {
    pub session: Session,
    pub side: Side,
    pub ours: Opening,
    pub theirs: Opening,
    pub signed_here: Vec<u8>,
    pub signed_there: Vec<u8>,
}

impl Proof {
    fn exchange(&self) -> Result<Exchange, Failure> {
        let (ours, theirs) = (self.ours.clone(), self.theirs.clone());
        Exchange::new(self.session, self.side, ours, theirs)
    }

    pub fn vouch_text(&self, by: MachineId, asker: &Card, typed: &str) -> Result<String, Failure> {
        self.check()?;
        let ours = &self.ours.card;
        let is_the_asker = ours.identity == asker.identity
            && ours.role == asker.role
            && ours.orders == asker.orders;
        if !is_the_asker {
            return Err(Failure::BadCard);
        }
        let exchange = self.exchange()?;
        if typed != exchange.number(self.side.other()) {
            return Err(Failure::WrongNumber);
        }
        Ok(exchange.vouch_text(by))
    }

    pub fn is_vouched(&self, by: &Card, signature: &[u8]) -> bool {
        let text = self.exchange().map(|it| it.vouch_text(by.identity));
        let may_vouch = by.role == Role::Controls && by.identity != self.machine();
        may_vouch && text.is_ok_and(|text| by.signed(&text, signature))
    }

    pub fn check(&self) -> Result<(), Failure> {
        let exchange = self.exchange()?;
        let here = exchange.text(self.side);
        let there = exchange.text(self.side.other());
        let is_signed = self.ours.card.signed(&here, &self.signed_here)
            && self.theirs.card.signed(&there, &self.signed_there);
        is_signed.then_some(()).ok_or(Failure::BadSignature)
    }

    pub fn transcript(&self) -> Result<[u8; 32], Failure> {
        Ok(self.exchange()?.transcript)
    }

    pub const fn machine(&self) -> MachineId {
        self.theirs.card.identity
    }

    pub const fn role(&self) -> Role {
        self.theirs.card.role
    }

    pub fn peer(&self) -> Peer {
        self.theirs.card.peer()
    }
}

fn confirm_bytes(key: &ConfirmKey) -> &[u8] {
    match key {
        ConfirmKey::Enclave(key) => key.bytes(),
        ConfirmKey::Hello(spki) => spki,
    }
}

fn framed(fields: &[&[u8]]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for field in fields {
        bytes.extend_from_slice(&(field.len() as u64).to_be_bytes());
        bytes.extend_from_slice(field);
    }
    bytes
}

fn hash(fields: &[&[u8]]) -> [u8; 32] {
    let mut bytes = [0; 32];
    bytes.copy_from_slice(digest(&SHA256, &framed(fields)).as_ref());
    bytes
}
