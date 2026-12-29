use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use iroh::Endpoint;
use iroh::endpoint::{ConnectingError, Connection, Incoming};
use tokio::sync::Semaphore;
use tokio::time::{MissedTickBehavior, interval, timeout};

use super::{
    Answer, FORGOTTEN, Guests, NOT_AN_ORDER, PATIENCE, Said, Seen, TELL_EVERY, held, peer_of,
};
use crate::desk::{Desk, Line, Moment};
use crate::order::{Action, MAX_ORDER_BYTES, Order};
use crate::peers::MachineId;

const MAX_LINES: usize = 32;

pub type Journal = Box<dyn Fn(&str) + Send + Sync>;

pub struct Host {
    desk: Mutex<Desk>,
    guests: Guests,
    open: Mutex<BTreeMap<u64, Connection>>,
    count: AtomicU64,
    room: Arc<Semaphore>,
    journal: Journal,
}

impl Host {
    pub fn new(desk: Desk, journal: Journal) -> Arc<Self> {
        Arc::new(Self {
            guests: Guests::new(desk.peers().machines()),
            desk: Mutex::new(desk),
            open: Mutex::default(),
            count: AtomicU64::new(0),
            room: Arc::new(Semaphore::new(MAX_LINES)),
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
            let Ok(place) = Arc::clone(&self.room).try_acquire_owned() else {
                self.guests.miss(|tally| &mut tally.full);
                incoming.refuse();
                continue;
            };
            let host = Arc::clone(&self);
            tokio::spawn(async move {
                host.attend(incoming).await;
                drop(place);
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

    async fn attend(&self, incoming: Incoming) {
        let connection = match timeout(PATIENCE, incoming).await {
            Ok(Ok(connection)) => connection,
            Ok(Err(why)) => {
                if !matches!(why, ConnectingError::LocallyRejected { .. }) {
                    self.guests.miss(|tally| &mut tally.unproven);
                }
                return;
            }
            Err(_) => {
                self.guests.miss(|tally| &mut tally.late);
                return;
            }
        };
        let line = Line {
            peer: peer_of(&connection),
            number: self.count.fetch_add(1, Ordering::Relaxed),
        };
        held(&self.open).insert(line.number, connection.clone());
        if self.guests.has(line.peer) {
            self.talk(&connection, line).await;
        }
        held(&self.open).remove(&line.number);
        held(&self.desk).hang_up(line);
        connection.close(NOT_AN_ORDER.into(), b"done");
    }

    async fn talk(&self, connection: &Connection, line: Line) -> Option<()> {
        let mut greeting = connection.open_uni().await.ok()?;
        greeting
            .write_all(&self.words(Answer::Ready, line)?)
            .await
            .ok()?;
        greeting.finish().ok()?;
        loop {
            let (mut send, mut recv) = connection.accept_bi().await.ok()?;
            let bytes = timeout(PATIENCE, recv.read_to_end(MAX_ORDER_BYTES))
                .await
                .ok()?
                .ok()?;
            let order = Order::read(&bytes)?;
            let taken = held(&self.desk).accept(line, &order, Moment::now());
            let answer = match taken {
                Ok(Action::See) => Answer::Seen(Seen {
                    version: env!("CARGO_PKG_VERSION").to_owned(),
                    system: std::env::consts::OS.to_owned(),
                }),
                Err(_) => Answer::Refused,
            };
            send.write_all(&self.words(answer, line)?).await.ok()?;
            send.finish().ok()?;
        }
    }

    fn words(&self, answer: Answer, line: Line) -> Option<Vec<u8>> {
        let next = held(&self.desk).nonce_for(line, Moment::now()).ok()?;
        serde_json::to_vec(&Said { answer, next }).ok()
    }
}
