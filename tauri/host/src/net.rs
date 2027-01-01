use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use iroh::endpoint::{AfterHandshakeOutcome, Builder, Connection, EndpointHooks, Side, presets};
use iroh::tls::CaTlsConfig;
use iroh::{Endpoint, EndpointAddr, RelayConfig, RelayMap, RelayMode, RelayUrl, SecretKey};
use noq::crypto::rustls::HandshakeData;
use rustls::NamedGroup;
use rustls::crypto::{CryptoProvider, aws_lc_rs};
use serde::{Deserialize, Serialize};

use crate::about_you::{Stamp, Told};
use crate::called::Called;
use crate::confirm::Pass;
use crate::crossing::ledger::CrossingId;
use crate::crossing::parcel::PIECE;
use crate::forgetting::{Notice, ToDeliver};
use crate::hands::Outcome;
use crate::marks::{Holds, Mark, NextMark, Took};
use crate::order::{Base64Bytes, MAX_ORDER_BYTES, Nonce, Order, OrderSignature};
use crate::peers::MachineId;
use crate::told_names::ToldName;
use crate::vouching::{Landed, Of, Petitions, Verdict};

mod caller;
mod frame;
mod host;
mod origin;
mod road;
mod tally;
#[cfg(test)]
mod tests;

pub use caller::{CallError, Caller, NoPiece, ShownOut};
pub use host::{Host, Journal};
pub use road::Road;
pub use tally::{Refused, TELL_EVERY, Tally};

pub const WITHOUT_MARKS: &[u8] = b"kiwibridge/host/1";
pub const ALPN: &[u8] = b"kiwibridge/host/2";
pub const UNKNOWN_MACHINE: u32 = 41;
pub const WEAK_GROUP: u32 = 42;
pub const NOT_AN_ORDER: u32 = 43;
pub const FORGOTTEN: u32 = 44;
pub const NEWER_LINE: u32 = 45;
pub const NO_ACCOUNT: u32 = 46;
pub const PATIENCE: Duration = Duration::from_secs(10);
pub const LONGEST_ACTION: Duration = Duration::from_mins(4);
pub const PIECE_BY_THE_RELAY: usize = 384 * 1024;
pub const PIECE_PATIENCE: Duration = Duration::from_mins(1);
const GROUP: NamedGroup = NamedGroup::X25519MLKEM768;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Seen {
    pub version: String,
    pub system: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Answer {
    Ready,
    Number(Nonce),
    Seen(Seen),
    PassTaken,
    SameBridge(Base64Bytes<32>),
    Holds(Holds),
    Took(Took),
    Forgot(Vec<Notice>),
    Stood,
    ShownOut {
        signature: OrderSignature,
        by: Option<MachineId>,
    },
    IAm(Called),
    AboutYou(Told),
    YourNames(Vec<ToldName>),
    Petitions(Petitions),
    Vouched(Landed),
    NeedsPass,
    NeedsConfirmation,
    Outcome(Outcome),
    Expired,
    Refused,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Asked {
    Number,
    Order(Order),
    Pass(Pass),
    Piece {
        crossing: CrossingId,
        at: u64,
    },
    SameBridge(Base64Bytes<32>),
    SameBridgeMarked {
        exchange: Base64Bytes<32>,
        mark: Mark,
    },
    Mark,
    TakeMark(NextMark),
    Forgot(Vec<Notice>),
    Stand(ToDeliver),
    WhoAreYou,
    AboutYou,
    YourNames,
    PhotoOfYou(Stamp),
    Petitions,
    Vouch {
        of: Of,
        says: Verdict,
    },
}

impl Asked {
    pub fn read(bytes: &[u8]) -> Option<Self> {
        (bytes.len() <= MAX_ORDER_BYTES)
            .then(|| serde_json::from_slice(bytes).ok())
            .flatten()
    }
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone, Debug, Default)]
pub struct Guests {
    machines: Arc<Mutex<BTreeSet<MachineId>>>,
    waiting: Arc<Mutex<BTreeSet<MachineId>>>,
    shown_out: Arc<Mutex<BTreeSet<MachineId>>>,
    only_called: Arc<Mutex<BTreeSet<MachineId>>>,
    missed: Arc<Mutex<Tally>>,
    is_closed: Arc<AtomicBool>,
}

impl Guests {
    pub fn new(machines: impl IntoIterator<Item = MachineId>) -> Self {
        Self {
            machines: Arc::new(Mutex::new(machines.into_iter().collect())),
            waiting: Arc::default(),
            shown_out: Arc::default(),
            only_called: Arc::default(),
            missed: Arc::default(),
            is_closed: Arc::default(),
        }
    }

    fn close(&self, is_closed: bool) {
        self.is_closed.store(is_closed, Ordering::SeqCst);
    }

    fn is_closed(&self) -> bool {
        self.is_closed.load(Ordering::SeqCst)
    }

    pub fn has(&self, machine: MachineId) -> bool {
        !self.is_closed() && held(&self.machines).contains(&machine)
    }

    pub fn expect(&self, machine: MachineId) {
        held(&self.waiting).insert(machine);
    }

    pub fn may_knock(&self, machine: MachineId) -> bool {
        !self.is_closed()
            && (self.has(machine)
                || held(&self.waiting).contains(&machine)
                || self.was_shown_out(machine))
    }

    fn was_shown_out(&self, machine: MachineId) -> bool {
        !self.is_closed() && held(&self.shown_out).contains(&machine)
    }

    fn only_these_are_out(&self, machines: impl IntoIterator<Item = MachineId>) {
        *held(&self.shown_out) = machines.into_iter().collect();
    }

    fn may_be_called(&self, machine: MachineId) -> bool {
        !self.is_closed() && (self.may_knock(machine) || held(&self.only_called).contains(&machine))
    }

    fn only_these_are_called(&self, machines: impl IntoIterator<Item = MachineId>) {
        *held(&self.only_called) = machines.into_iter().collect();
    }

    fn miss(&self, count: impl FnOnce(&mut Tally) -> &mut u32) {
        let mut tally = held(&self.missed);
        let one = count(&mut tally);
        *one = one.saturating_add(1);
    }

    pub fn take_missed(&self) -> Tally {
        std::mem::take(&mut held(&self.missed))
    }

    pub fn add(&self, machine: MachineId) {
        held(&self.machines).insert(machine);
        held(&self.waiting).remove(&machine);
    }

    pub fn remove(&self, machine: MachineId) {
        held(&self.machines).remove(&machine);
        held(&self.waiting).remove(&machine);
    }
}

#[derive(Debug)]
struct Gate(Guests);

impl EndpointHooks for Gate {
    async fn after_handshake<'a>(&'a self, line: &'a Connection) -> AfterHandshakeOutcome {
        if group_of(line) != Some(GROUP) {
            self.0.miss(|tally| &mut tally.weak);
            return AfterHandshakeOutcome::Reject {
                error_code: WEAK_GROUP.into(),
                reason: b"weak group".to_vec(),
            };
        }
        let is_welcome = match line.side() {
            Side::Client => self.0.may_be_called(peer_of(line)),
            Side::Server => self.0.may_knock(peer_of(line)),
        };
        if !is_welcome {
            self.0.miss(|tally| &mut tally.strangers);
            return AfterHandshakeOutcome::Reject {
                error_code: UNKNOWN_MACHINE.into(),
                reason: b"unknown machine".to_vec(),
            };
        }
        AfterHandshakeOutcome::accept()
    }
}

fn group_of(line: &Connection) -> Option<NamedGroup> {
    line.handshake_data()?
        .downcast::<HandshakeData>()
        .ok()?
        .negotiated_key_exchange_group
}

fn peer_of(line: &Connection) -> MachineId {
    MachineId::new(*line.remote_id().as_bytes())
}

fn machine_of_address(address: &EndpointAddr) -> MachineId {
    MachineId::new(*address.id.as_bytes())
}

pub fn machine_of(endpoint: &Endpoint) -> MachineId {
    MachineId::new(*endpoint.id().as_bytes())
}

fn provider() -> Arc<CryptoProvider> {
    Arc::new(CryptoProvider {
        kx_groups: vec![aws_lc_rs::kx_group::X25519MLKEM768],
        ..aws_lc_rs::default_provider()
    })
}

fn relay_authorities() -> CaTlsConfig {
    #[cfg(feature = "relay-trusts-the-system")]
    return CaTlsConfig::system();
    #[cfg(not(feature = "relay-trusts-the-system"))]
    CaTlsConfig::embedded()
}

pub fn secured(identity: SecretKey, relays: &[RelayUrl], guests: Guests) -> Builder {
    let relay_mode = if relays.is_empty() {
        RelayMode::Disabled
    } else {
        RelayMode::Custom(RelayMap::from_iter(relays.iter().map(relay_config)))
    };
    Endpoint::builder(presets::Empty)
        .crypto_provider(provider())
        .secret_key(identity)
        .alpns(vec![ALPN.to_vec(), WITHOUT_MARKS.to_vec()])
        .relay_mode(relay_mode)
        .ca_tls_config(relay_authorities())
        .max_tls_tickets(0)
        .hooks(Gate(guests))
}

pub fn is_direct_now(connection: &Connection) -> bool {
    let paths = connection.paths();
    paths.iter().any(|path| path.is_selected() && path.is_ip())
}

pub fn most_in_a_piece(connection: &Connection) -> usize {
    if is_direct_now(connection) {
        PIECE
    } else {
        PIECE_BY_THE_RELAY
    }
}

pub fn relay_config(url: &RelayUrl) -> RelayConfig {
    RelayConfig::new(url.clone(), Some(Default::default()))
}

pub fn with_relays_later(builder: Builder) -> Builder {
    builder.relay_mode(RelayMode::Custom(RelayMap::empty()))
}

pub fn stays_in(relays: &[RelayUrl], address: &EndpointAddr) -> bool {
    address.relay_urls().all(|url| relays.contains(url))
}
