use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use iroh::Endpoint;
use iroh::endpoint::{ConnectingError, Connection, Incoming, ReadToEndError};
use tokio::sync::Semaphore;
use tokio::time::{MissedTickBehavior, interval, timeout};

use super::origin::{Crowd, Origin};
use super::{
    Answer, Asked, FORGOTTEN, Guests, NEWER_LINE, NOT_AN_ORDER, PATIENCE, Seen, TELL_EVERY, held,
    peer_of,
};
use crate::desk::{Desk, Line, Moment, Refusal};
use crate::order::{Action, MAX_ORDER_BYTES};
use crate::peers::MachineId;

const HANDSHAKES: usize = 32;
const UNPROVEN_ADDRESSES: usize = 8;
const LINES_PER_PEER: usize = 4;

pub type Journal = Box<dyn Fn(&str) + Send + Sync>;

pub(super) struct Rules {
    pub(super) clock: Box<dyn Fn() -> Moment + Send + Sync>,
    pub(super) unproven_addresses: usize,
}

pub struct Host {
    desk: Mutex<Desk>,
    guests: Guests,
    open: Mutex<BTreeMap<u64, Connection>>,
    count: AtomicU64,
    pub(super) hands: Arc<Semaphore>,
    pub(super) crowd: Crowd,
    rules: Rules,
    journal: Journal,
}

impl Host {
    pub fn new(desk: Desk, journal: Journal) -> Arc<Self> {
        let rules = Rules {
            clock: Box::new(Moment::now),
            unproven_addresses: UNPROVEN_ADDRESSES,
        };
        Self::with(desk, journal, rules)
    }

    pub(super) fn with(desk: Desk, journal: Journal, rules: Rules) -> Arc<Self> {
        Arc::new(Self {
            guests: Guests::new(desk.peers().machines()),
            desk: Mutex::new(desk),
            open: Mutex::default(),
            count: AtomicU64::new(0),
            hands: Arc::new(Semaphore::new(HANDSHAKES)),
            crowd: Crowd::default(),
            rules,
            journal,
        })
    }

    pub fn guests(&self) -> Guests {
        self.guests.clone()
    }

    pub async fn serve(self: Arc<Self>, endpoint: Endpoint) {
        let mut tick = interval(TELL_EVERY);
        tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            let incoming = tokio::select! {
                incoming = endpoint.accept() => incoming,
                _ = tick.tick() => {
                    self.tell_missed();
                    continue;
                }
            };
            let Some(incoming) = incoming else { break };
            let origin = Origin::of(&incoming.remote_addr());
            if matches!(origin, Origin::Relayed(machine) if !self.guests.has(machine)) {
                self.guests.miss(|tally| &mut tally.strangers);
                incoming.refuse();
                continue;
            }
            let busy = HANDSHAKES.saturating_sub(self.hands.available_permits());
            if busy >= self.rules.unproven_addresses && !incoming.remote_addr_validated() {
                drop(incoming.retry());
                continue;
            }
            let hand = Arc::clone(&self.hands).try_acquire_owned().ok();
            let is_proven = incoming.remote_addr_validated();
            let place = is_proven.then(|| self.crowd.enter(origin));
            let (Some(hand), None | Some(Some(_))) = (hand, &place) else {
                self.guests.miss(|tally| &mut tally.full);
                incoming.refuse();
                continue;
            };
            let host = Arc::clone(&self);
            tokio::spawn(async move {
                let shaken = host.shake(incoming).await;
                drop((hand, place));
                if let Some(connection) = shaken {
                    host.attend(connection).await;
                }
            });
        }
        self.tell_missed();
    }

    fn tell_missed(&self) {
        if let Some(line) = self.guests.take_missed().line() {
            (self.journal)(&line);
        }
    }

    pub fn forget(&self, peer: MachineId) {
        self.guests.remove(peer);
        held(&self.desk).forget(peer);
        for line in held(&self.open).values() {
            if peer_of(line) == peer {
                line.close(FORGOTTEN.into(), b"forgotten");
            }
        }
    }

    async fn shake(&self, incoming: Incoming) -> Option<Connection> {
        match timeout(PATIENCE, incoming).await {
            Ok(Ok(connection)) => Some(connection),
            Ok(Err(why)) => {
                if !matches!(why, ConnectingError::LocallyRejected { .. }) {
                    self.guests.miss(|tally| &mut tally.unproven);
                }
                None
            }
            Err(_) => {
                self.guests.miss(|tally| &mut tally.late);
                None
            }
        }
    }

    async fn attend(&self, connection: Connection) {
        let line = Line {
            peer: peer_of(&connection),
            number: self.count.fetch_add(1, Ordering::Relaxed),
        };
        self.seat(line, &connection);
        if self.guests.has(line.peer) {
            self.talk(&connection, line).await;
        }
        held(&self.open).remove(&line.number);
        held(&self.desk).hang_up(line);
        connection.close(NOT_AN_ORDER.into(), b"done");
    }

    fn seat(&self, line: Line, connection: &Connection) {
        let mut open = held(&self.open);
        open.insert(line.number, connection.clone());
        let theirs: Vec<u64> = open
            .iter()
            .filter(|(_, other)| peer_of(other) == line.peer)
            .map(|(&number, _)| number)
            .collect();
        for number in theirs.iter().rev().skip(LINES_PER_PEER) {
            if let Some(oldest) = open.remove(number) {
                oldest.close(NEWER_LINE.into(), b"newer line");
            }
        }
    }

    async fn talk(&self, connection: &Connection, line: Line) -> Option<()> {
        let mut greeting = connection.open_uni().await.ok()?;
        greeting.write_all(&words(&Answer::Ready)?).await.ok()?;
        greeting.finish().ok()?;
        loop {
            let (mut send, mut recv) = connection.accept_bi().await.ok()?;
            let answer = match timeout(PATIENCE, recv.read_to_end(MAX_ORDER_BYTES))
                .await
                .ok()?
            {
                Ok(bytes) => self.answer(&bytes, line),
                Err(ReadToEndError::TooLong) => None,
                Err(ReadToEndError::Read(_)) => return None,
            };
            let Some(answer) = answer else {
                self.guests.miss(|tally| &mut tally.orders.garbled);
                return None;
            };
            send.write_all(&words(&answer)?).await.ok()?;
            send.finish().ok()?;
        }
    }

    fn answer(&self, bytes: &[u8], line: Line) -> Option<Answer> {
        let asked = Asked::read(bytes)?;
        let now = (self.rules.clock)();
        let mut desk = held(&self.desk);
        let answer = match asked {
            Asked::Number => desk.nonce_for(line, now).map(Answer::Number),
            Asked::Pass(pass) => desk.take_pass(line, &pass, now).map(|()| Answer::PassTaken),
            Asked::Order(order) => desk.accept(line, &order, now).map(done),
        };
        drop(desk);
        Some(answer.unwrap_or_else(|why| {
            self.guests.miss(|tally| tally.orders.count_of(why));
            match why {
                Refusal::Expired => Answer::Expired,
                Refusal::NeedsPass => Answer::NeedsPass,
                Refusal::NeedsConfirmation => Answer::NeedsConfirmation,
                _ => Answer::Refused,
            }
        }))
    }
}

fn done(action: Action) -> Answer {
    match action {
        Action::See => Answer::Seen(Seen {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            system: std::env::consts::OS.to_owned(),
        }),
        Action::Agents | Action::Stop | Action::Open | Action::Message | Action::Move => {
            Answer::NotYet
        }
    }
}

fn words(answer: &Answer) -> Option<Vec<u8>> {
    serde_json::to_vec(answer).ok()
}
