use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use bridge_accounts::web::RELAY;
use data_encoding::HEXLOWER;
use iroh_base::EndpointId;
use iroh_relay::server::{Access, AccessControl, ClientRequest, ConnectionId};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tokio::sync::Notify;

use crate::gate::{Gate, LINE};

const PATIENCE: Duration = Duration::from_secs(5);
const AT_ONCE: usize = 100;
pub const MOST_EACH: usize = 2;
const MOST_A_MINUTE: usize = 20;
const A_MINUTE: Duration = Duration::from_secs(60);
pub const YES_LASTS: Duration = Duration::from_secs(60 * 60);

pub trait Asks: Send + Sync + 'static {
    fn may(
        &self,
        machines: &[EndpointId],
    ) -> impl Future<Output = Option<BTreeSet<EndpointId>>> + Send;
    fn passed(
        &self,
        _batch: &str,
        _passed: &BTreeMap<EndpointId, u64>,
    ) -> impl Future<Output = Option<BTreeSet<EndpointId>>> + Send {
        std::future::ready(Some(BTreeSet::new()))
    }
}

pub struct Accounts {
    client: reqwest::Client,
    place: String,
    key: String,
}

#[derive(Serialize)]
struct Relayed {
    machines: Vec<String>,
}

#[derive(Serialize)]
struct Passed<'a> {
    batch: &'a str,
    passed: BTreeMap<String, u64>,
}

#[derive(Deserialize)]
struct Slow {
    slow: Vec<String>,
}

#[derive(Deserialize)]
struct May {
    may: Vec<String>,
}

impl Accounts {
    pub fn new(place: &str, key: &[u8; 32]) -> Option<Self> {
        let client = reqwest::Client::builder().timeout(PATIENCE).no_proxy();
        Some(Self {
            client: client.build().ok()?,
            place: place.to_owned(),
            key: HEXLOWER.encode(key),
        })
    }

    async fn asks<T: DeserializeOwned>(&self, what: &str, body: &impl Serialize) -> Option<T> {
        let body = serde_json::to_vec(body).ok()?;
        let place = format!("{}/{what}", self.place);
        let request = self.client.post(place).header(RELAY, &self.key);
        let answer = request.body(body).send().await.ok()?;
        let answer = answer.error_for_status().ok()?.bytes().await.ok()?;
        serde_json::from_slice(&answer).ok()
    }
}

fn hex(machine: &EndpointId) -> String {
    HEXLOWER.encode(machine.as_bytes())
}

fn read(machines: &[String]) -> Option<BTreeSet<EndpointId>> {
    let read = |text: &String| {
        let bytes = HEXLOWER.decode(text.as_bytes()).ok()?;
        EndpointId::from_bytes(&bytes.try_into().ok()?).ok()
    };
    machines.iter().map(read).collect()
}

impl Asks for Accounts {
    async fn may(&self, machines: &[EndpointId]) -> Option<BTreeSet<EndpointId>> {
        let machines = machines.iter().map(hex).collect();
        let May { may } = self.asks("relay-may", &Relayed { machines }).await?;
        read(&may)
    }

    async fn passed(
        &self,
        batch: &str,
        passed: &BTreeMap<EndpointId, u64>,
    ) -> Option<BTreeSet<EndpointId>> {
        let passed = passed.iter().map(|(it, bytes)| (hex(it), *bytes)).collect();
        let Slow { slow } = self.asks("relay-passed", &Passed { batch, passed }).await?;
        read(&slow)
    }
}

struct Known<C> {
    inside: BTreeMap<EndpointId, Vec<C>>,
    over: Vec<(EndpointId, C)>,
    lately: BTreeMap<EndpointId, VecDeque<Instant>>,
    said_yes: BTreeMap<EndpointId, Instant>,
}

pub struct Door<A, C = ConnectionId> {
    pub(crate) asks: A,
    gate: Arc<Gate>,
    known: Mutex<Known<C>>,
    is_over: Notify,
    refused: AtomicU64,
}

impl<A, C> fmt::Debug for Door<A, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Door")
    }
}

impl<A: Asks, C: Copy + PartialEq> Door<A, C> {
    pub fn new(asks: A, gate: Arc<Gate>) -> Self {
        Self {
            asks,
            gate,
            known: Mutex::new(Known {
                inside: BTreeMap::new(),
                over: Vec::new(),
                lately: BTreeMap::new(),
                said_yes: BTreeMap::new(),
            }),
            is_over: Notify::new(),
            refused: AtomicU64::new(0),
        }
    }

    fn known(&self) -> MutexGuard<'_, Known<C>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn inside(&self) -> usize {
        self.known().inside.len()
    }

    pub fn refused(&self) -> u64 {
        self.refused.load(Ordering::Relaxed)
    }

    async fn lets_in(&self, machine: EndpointId, connection: C, now: Instant) -> bool {
        if !self.known().comes_seldom(machine, now) {
            return false;
        }
        let may = self.asks.may(&[machine]).await;
        let mut known = self.known();
        let is_in = known.hears(&[machine], may.as_ref(), now).is_empty();
        if is_in {
            let inside = known.inside.entry(machine).or_default();
            inside.push(connection);
            if inside.len() > MOST_EACH {
                let oldest = inside.remove(0);
                known.over.push((machine, oldest));
                self.is_over.notify_one();
            }
        }
        is_in
    }

    fn left(&self, machine: EndpointId, connection: C) {
        let mut known = self.known();
        known.over.retain(|(_, it)| *it != connection);
        if let Some(inside) = known.inside.get_mut(&machine) {
            inside.retain(|it| *it != connection);
            if inside.is_empty() {
                known.inside.remove(&machine);
            }
        }
    }

    pub async fn too_many(&self) -> Vec<(EndpointId, C)> {
        loop {
            let over = self.known().over.clone();
            if !over.is_empty() {
                return over;
            }
            self.is_over.notified().await;
        }
    }

    pub async fn no_longer(&self) -> Vec<EndpointId> {
        self.no_longer_at(Instant::now()).await
    }

    async fn no_longer_at(&self, now: Instant) -> Vec<EndpointId> {
        let inside: Vec<EndpointId> = self.known().inside.keys().copied().collect();
        let mut gone = Vec::new();
        for some in inside.chunks(AT_ONCE) {
            let may = self.asks.may(some).await;
            gone.extend(self.known().hears(some, may.as_ref(), now));
        }
        let still = |since: &Instant| now.saturating_duration_since(*since) < YES_LASTS;
        let mut known = self.known();
        known.said_yes.retain(|_, since| still(since));
        known.lately.retain(|_, all| {
            let last = all.back();
            last.is_some_and(|it| now.saturating_duration_since(*it) < A_MINUTE)
        });
        gone
    }
}

impl<C> Known<C> {
    fn comes_seldom(&mut self, machine: EndpointId, now: Instant) -> bool {
        let lately = self.lately.entry(machine).or_default();
        lately.retain(|it| now.saturating_duration_since(*it) < A_MINUTE);
        let is_seldom = lately.len() < MOST_A_MINUTE;
        if is_seldom {
            lately.push_back(now);
        }
        is_seldom
    }

    fn hears(
        &mut self,
        asked: &[EndpointId],
        may: Option<&BTreeSet<EndpointId>>,
        now: Instant,
    ) -> Vec<EndpointId> {
        let refused = |machine: &&EndpointId| {
            let Some(may) = may else {
                let since = self.said_yes.get(*machine);
                return since.is_none_or(|it| now.saturating_duration_since(*it) >= YES_LASTS);
            };
            if may.contains(*machine) {
                self.said_yes.insert(**machine, now);
                return false;
            }
            self.said_yes.remove(*machine);
            true
        };
        asked.iter().filter(refused).copied().collect()
    }
}

impl<A: Asks> AccessControl for Door<A> {
    async fn on_connect(&self, request: &ClientRequest) -> Access {
        let (machine, connection) = (request.endpoint_id(), request.connection_id());
        let line = request.headers().get(LINE).and_then(|it| it.to_str().ok());
        if let Some(line) = line
            && self.lets_in(machine, connection, Instant::now()).await
        {
            if self.gate.knows(line, machine) {
                return Access::Allow;
            }
            self.left(machine, connection);
        }
        self.refused.fetch_add(1, Ordering::Relaxed);
        Access::Deny { reason: None }
    }

    fn on_disconnect(&self, machine: EndpointId, connection: ConnectionId) {
        self.left(machine, connection);
    }
}

#[cfg(test)]
mod tests {
    use iroh_base::SecretKey;

    use super::*;

    #[derive(Default)]
    struct Says(Mutex<Option<BTreeSet<EndpointId>>>);

    impl Asks for Says {
        async fn may(&self, machines: &[EndpointId]) -> Option<BTreeSet<EndpointId>> {
            let says = self.0.lock().unwrap().clone()?;
            let asked: BTreeSet<EndpointId> = machines.iter().copied().collect();
            Some(&says & &asked)
        }
    }

    fn gate() -> Arc<Gate> {
        Gate::new(crate::gate::Speeds { total: 1, slow: 1 })
    }

    fn machine(seed: u8) -> EndpointId {
        SecretKey::from_bytes(&[seed; 32]).public()
    }

    #[tokio::test]
    async fn only_whom_the_accounts_say_enters_and_one_forgotten_is_cut() {
        let (one, other, now) = (machine(1), machine(2), Instant::now());
        let door = Door::new(Says::default(), gate());
        assert!(!door.lets_in(one, 1, now).await, "no answer, nobody new");
        let says = |all: &[EndpointId]| {
            *door.asks.0.lock().unwrap() = Some(all.iter().copied().collect());
        };
        says(&[one]);
        assert!(door.lets_in(one, 2, now).await && door.lets_in(one, 3, now).await);
        assert!(!door.lets_in(other, 4, now).await);
        assert_eq!(door.no_longer_at(now).await, []);
        says(&[other]);
        assert_eq!(door.no_longer_at(now).await, [one]);
        door.left(one, 2);
        assert_eq!(door.inside(), 1);
        door.left(one, 3);
        assert_eq!(door.inside(), 0);
        *door.asks.0.lock().unwrap() = None;
        assert!(!door.lets_in(one, 5, now).await, "a no is not forgotten");
    }

    #[tokio::test]
    async fn with_the_accounts_away_a_yes_lasts_an_hour() {
        let (one, now) = (machine(1), Instant::now());
        let door = Door::new(Says(Mutex::new(Some(BTreeSet::from([one])))), gate());
        assert!(door.lets_in(one, 1, now).await);
        *door.asks.0.lock().unwrap() = None;
        let almost = now + YES_LASTS - Duration::from_secs(1);
        assert!(door.lets_in(one, 2, almost).await);
        assert_eq!(door.no_longer_at(almost).await, []);
        assert_eq!(door.no_longer_at(now + YES_LASTS).await, [one]);
        assert!(!door.lets_in(one, 3, now + YES_LASTS).await);
    }

    #[tokio::test]
    async fn a_third_connection_drops_the_oldest_and_a_hurried_one_waits() {
        let (one, other, now) = (machine(1), machine(2), Instant::now());
        let door = Door::new(Says(Mutex::new(Some(BTreeSet::from([one, other])))), gate());
        for connection in 1..=4 {
            assert!(door.lets_in(one, connection, now).await);
        }
        assert!(door.lets_in(other, 5, now).await);
        assert_eq!(door.too_many().await, [(one, 1), (one, 2)]);
        door.left(one, 1);
        assert_eq!(door.too_many().await, [(one, 2)]);
        assert_eq!(door.known().inside.get(&one), Some(&vec![3, 4]));
        for connection in 6..6 + MOST_A_MINUTE - 4 {
            assert!(door.lets_in(one, connection, now).await);
        }
        assert!(!door.lets_in(one, 99, now).await);
        assert!(door.lets_in(other, 100, now).await);
        assert!(door.lets_in(one, 101, now + A_MINUTE).await);
    }

    #[tokio::test]
    async fn many_are_asked_about_in_bodies_the_accounts_take() {
        let hex = HEXLOWER.encode(machine(1).as_bytes());
        let machines = vec![hex; AT_ONCE];
        let body = serde_json::to_vec(&Relayed { machines }).unwrap();
        assert!(body.len() <= bridge_accounts::web::LONGEST_BODY);
        let all = (0..crate::toll::AT_ONCE).map(|it| (format!("{it:064}"), u64::MAX));
        let batch = &"a".repeat(32);
        let body = serde_json::to_vec(&Passed {
            batch,
            passed: all.collect(),
        });
        assert!(body.unwrap().len() <= bridge_accounts::web::LONGEST_BODY);
    }
}
